// SPDX-License-Identifier: AGPL-3.0-or-later
//! The C side: the entry, the factory, the plugin's callbacks and every extension's table, each a
//! thin call into [`crate::shell`], and the host's events, buffers and streams read and written.
//! The CLAP types are clap-sys 0.5.0's, the platform's extensions those of its pre-generated
//! bindings (`oscairn-clap-sys`, built on the same clap-sys types: no casts between them).

use crate::model::{self, Listed, LoadedModel};
use crate::shell::{Audio, Plugin, BUS_ID, CONTEXT_BUSES, MODEL_ID, PARAM_COUNT, PORTS};
use crate::state;
use core::ffi::{c_char, c_void, CStr};
use core::sync::atomic::Ordering::{Acquire, Relaxed, Release};
use fm_core::engine::{Written, BLOCK, SOUNDS};
use fm_core::params::{index_of, COUNT, PARAMS};
use fm_core::sound::Sound;
use oscairn_clap_sys::clap_sys::{
    audio_buffer::clap_audio_buffer,
    entry::clap_plugin_entry,
    events::*,
    ext::{audio_ports::*, audio_ports_activation::*, event_registry::*, log::*, note_ports::*, params::*, state::*},
    factory::plugin_factory::*,
    host::clap_host,
    id::{clap_id, CLAP_INVALID_ID},
    plugin::{clap_plugin, clap_plugin_descriptor},
    plugin_features::*,
    process::*,
    stream::{clap_istream, clap_ostream},
    version::CLAP_VERSION,
};
use oscairn_clap_sys::*;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub const PLUGIN_ID: &CStr = c"org.oscairn.fm";
pub const PLUGIN_NAME: &CStr = c"Oscairn FM";
const VERSION: &CStr = match CStr::from_bytes_with_nul(concat!(env!("CARGO_PKG_VERSION"), "\0").as_bytes()) {
    Ok(v) => v,
    Err(_) => c"0",
};

struct Features([*const c_char; 4]);
// SAFETY: pointers to static strings
unsafe impl Sync for Features {}
static FEATURES: Features = Features([
    CLAP_PLUGIN_FEATURE_INSTRUMENT.as_ptr(),
    CLAP_PLUGIN_FEATURE_SYNTHESIZER.as_ptr(),
    CLAP_PLUGIN_FEATURE_STEREO.as_ptr(),
    core::ptr::null(),
]);

pub static DESCRIPTOR: clap_plugin_descriptor = clap_plugin_descriptor {
    clap_version: CLAP_VERSION,
    id: PLUGIN_ID.as_ptr(),
    name: PLUGIN_NAME.as_ptr(),
    vendor: c"Oscairn".as_ptr(),
    url: c"https://github.com/oscairn/fm".as_ptr(),
    manual_url: c"".as_ptr(),
    support_url: c"".as_ptr(),
    version: VERSION.as_ptr(),
    description: c"FM instrument".as_ptr(),
    features: FEATURES.0.as_ptr(),
};

/// The instance behind a plugin pointer, with the plugin struct the host holds.
#[repr(C)]
struct Instance {
    clap: clap_plugin,
    plugin: Box<Plugin>,
}

/// # Safety
/// `p` is a plugin this factory made and not yet destroyed.
pub(crate) unsafe fn this<'a>(p: *const clap_plugin) -> &'a Plugin {
    unsafe { &(*p.cast::<Instance>()).plugin }
}

/// Copies `s` (cut to fit) into a C string field.
fn copy(s: &[u8], to: &mut [c_char]) {
    let n = s.len().min(to.len().saturating_sub(1));
    for (d, &b) in to.iter_mut().zip(s.iter().take(n)) {
        *d = b as c_char;
    }
    if let Some(z) = to.get_mut(n) {
        *z = 0;
    }
}

/// A C string argument, if valid UTF-8.
///
/// # Safety
/// `s` is null or a NUL-terminated string.
unsafe fn text<'a>(s: *const c_char) -> Option<&'a str> {
    (!s.is_null())
        .then(|| unsafe { CStr::from_ptr(s) }.to_str().ok())
        .flatten()
}

fn fail(message: *mut c_char, capacity: u32, why: &str) {
    if !message.is_null() && capacity > 0 {
        // SAFETY: the host gave `capacity` bytes
        copy(why.as_bytes(), unsafe {
            core::slice::from_raw_parts_mut(message, capacity as usize)
        });
    }
}

// ---- the host's events and buffers -----------------------------------------------------------------

pub fn events_in(pr: &clap_process) -> Option<&clap_input_events> {
    unsafe { pr.in_events.as_ref() }
}

/// The host's tempo for the block (quarter notes a minute), if its transport gives one.
pub fn tempo(pr: &clap_process) -> Option<f64> {
    let t = unsafe { pr.transport.as_ref() }?;
    (t.flags & CLAP_TRANSPORT_HAS_TEMPO != 0).then_some(t.tempo)
}

pub fn count(e: &clap_input_events) -> usize {
    e.size.map_or(0, |f| unsafe { f(e) }) as usize
}

pub fn events(e: &clap_input_events) -> impl Iterator<Item = &clap_event_header> {
    let n = e.size.map_or(0, |f| unsafe { f(e) });
    (0..n).filter_map(move |i| event(e, i as usize))
}

pub fn event(e: &clap_input_events, i: usize) -> Option<&clap_event_header> {
    let n = e.size.map_or(0, |f| unsafe { f(e) });
    let i = u32::try_from(i).ok().filter(|&i| i < n)?;
    e.get.and_then(|f| unsafe { f(e, i).as_ref() })
}

fn is<T>(h: &clap_event_header, kind: u16) -> Option<&T> {
    (h.space_id == CLAP_CORE_EVENT_SPACE_ID && h.type_ == kind && h.size as usize >= core::mem::size_of::<T>())
        // SAFETY: the host's event of that type and size
        .then(|| unsafe { &*(h as *const clap_event_header).cast::<T>() })
}

pub fn param_value(h: &clap_event_header) -> Option<&clap_event_param_value> {
    is(h, CLAP_EVENT_PARAM_VALUE)
}

pub struct NoteRef {
    pub id: i32,
    pub port_index: i16,
    pub channel: i16,
    pub key: i16,
    pub velocity: f64,
}

pub fn note(h: &clap_event_header) -> Option<(u16, NoteRef)> {
    [CLAP_EVENT_NOTE_ON, CLAP_EVENT_NOTE_OFF, CLAP_EVENT_NOTE_CHOKE]
        .into_iter()
        .find_map(|k| {
            let n: &clap_event_note = is(h, k)?;
            Some((
                k,
                NoteRef {
                    id: n.note_id,
                    port_index: n.port_index,
                    channel: n.channel,
                    key: n.key,
                    velocity: n.velocity,
                },
            ))
        })
}

/// A note expression on port 0: its kind, note id, channel, key and value.
pub fn expression(h: &clap_event_header) -> Option<(i32, i32, i16, i16, f64)> {
    is::<clap_event_note_expression>(h, CLAP_EVENT_NOTE_EXPRESSION)
        .filter(|e| e.port_index <= 0)
        .map(|e| (e.expression_id, e.note_id, e.channel, e.key, e.value))
}

pub fn midi(h: &clap_event_header) -> Option<[u8; 3]> {
    is::<clap_event_midi>(h, CLAP_EVENT_MIDI)
        .filter(|m| m.port_index == 0)
        .map(|m| m.data)
}

/// The output event queue.
pub struct Out(*const clap_output_events);

pub fn out(pr: &clap_process) -> Option<Out> {
    (!pr.out_events.is_null()).then_some(Out(pr.out_events))
}

impl Out {
    fn push(&self, h: &clap_event_header) {
        // SAFETY: the host's queue, valid through this process call
        if let Some(f) = unsafe { (*self.0).try_push } {
            unsafe { f(self.0, h) };
        }
    }

    pub fn note_end(&self, time: u32, id: i32, channel: i16, key: i16) {
        let e = clap_event_note {
            header: header::<clap_event_note>(time, CLAP_EVENT_NOTE_END),
            note_id: id,
            port_index: 0,
            channel,
            key,
            velocity: 0.0,
        };
        self.push(&e.header);
    }

    pub fn param_value(&self, id: u32, value: f64) {
        let e = clap_event_param_value {
            header: header::<clap_event_param_value>(0, CLAP_EVENT_PARAM_VALUE),
            param_id: id,
            cookie: core::ptr::null_mut(),
            note_id: -1,
            port_index: -1,
            channel: -1,
            key: -1,
            value,
        };
        self.push(&e.header);
    }

    pub fn param_target(&self, space_id: u16, time: u32, lane: u32, mode: u32, value: f64) {
        let e = oscairn_event_param_target {
            header: clap_event_header {
                size: core::mem::size_of::<oscairn_event_param_target>() as u32,
                time,
                space_id,
                type_: OSCAIRN_EVENT_PARAM_TARGET as u16,
                flags: 0,
            },
            lane,
            mode,
            note_id: -1,
            port_index: -1,
            channel: -1,
            key: -1,
            value,
        };
        self.push(&e.header);
    }
}

fn header<T>(time: u32, kind: u16) -> clap_event_header {
    clap_event_header {
        size: core::mem::size_of::<T>() as u32,
        time,
        space_id: CLAP_CORE_EVENT_SPACE_ID,
        type_: kind,
        flags: 0,
    }
}

fn has(bits: u16, k: usize) -> bool {
    bits.checked_shr(k as u32).is_some_and(|b| b & 1 != 0)
}

/// This block's output buses: main (CLAP audio output port 0), and each stereo shared context
/// output bus (`1..=CONTEXT_BUSES`) the host passed via `context_outputs` for this `process()`
/// call.
pub struct Ports {
    ch: [[*mut f32; 2]; PORTS],
    on: u16,
}

impl Ports {
    pub fn new(pr: &clap_process, ctx_ptr: *const clap_audio_buffer, ctx_count: u32) -> Option<Ports> {
        let mut p = Ports {
            ch: [[core::ptr::null_mut(); 2]; PORTS],
            on: 0,
        };
        if !pr.audio_outputs.is_null() && pr.audio_outputs_count >= 1 {
            // SAFETY: `audio_outputs` is non-null with at least one buffer.
            let b = unsafe { &*pr.audio_outputs };
            if b.channel_count >= 2 && !b.data32.is_null() {
                // SAFETY: at least two channel pointers.
                let (l, r) = unsafe { (*b.data32, *b.data32.add(1)) };
                if !l.is_null() && !r.is_null() && (pr.frames_count == 0 || l != r) {
                    if let Some(ch) = p.ch.first_mut() {
                        *ch = [l, r];
                        p.on |= 1;
                    }
                }
            }
        }
        let n = if ctx_ptr.is_null() {
            0
        } else {
            (ctx_count as usize).min(CONTEXT_BUSES as usize)
        };
        let ctx: &[clap_audio_buffer] = if n == 0 {
            &[]
        } else {
            // SAFETY: `ctx_ptr` was passed by the host's `context_outputs` for this `process()`.
            unsafe { core::slice::from_raw_parts(ctx_ptr, n) }
        };
        // (ranges, not `enumerate`, whose counter is an overflow check)
        for (k, (b, ch)) in (1..PORTS as u32).zip(ctx.iter().zip(p.ch.iter_mut().skip(1))) {
            if b.channel_count < 2 || b.data32.is_null() {
                continue;
            }
            // SAFETY: at least two channel pointers.
            let (l, r) = unsafe { (*b.data32, *b.data32.add(1)) };
            if !l.is_null() && !r.is_null() && (pr.frames_count == 0 || l != r) {
                *ch = [l, r];
                p.on |= 1u16.checked_shl(k).unwrap_or(0);
            }
        }
        (p.on & 1 != 0).then_some(p)
    }

    pub fn active(&self, k: usize) -> bool {
        k < PORTS && self.on.checked_shr(k as u32).is_some_and(|b| b & 1 != 0)
    }

    fn channel<'a>(p: *mut f32, at: usize, n: usize) -> &'a mut [f32] {
        // SAFETY: the host's channel holds the block's frames; `at + n` is within them
        unsafe { core::slice::from_raw_parts_mut(p.add(at), n) }
    }

    /// Zeros every active port's first `frames` frames.
    pub fn clear(&self, frames: usize) {
        for (_, ch) in (0..PORTS).zip(&self.ch).filter(|(k, _)| self.active(*k)) {
            for &c in ch {
                Self::channel(c, 0, frames).fill(0.0);
            }
        }
    }

    /// Port `k`'s frames `at..at + n` from the engine's pair (silence where nothing was written).
    pub fn write(&self, k: usize, at: usize, n: usize, pair: &[[f32; BLOCK]; 2], w: Written) {
        let Some([l, r]) = self.ch.get(k).filter(|_| self.active(k)) else {
            return;
        };
        let (left, right) = (has(w.left, k), has(w.right, k));
        let (dl, dr) = (Self::channel(*l, at, n), Self::channel(*r, at, n));
        match (
            pair.first().and_then(|x| x.get(..n)),
            pair.get(1).and_then(|x| x.get(..n)),
        ) {
            (Some(sl), Some(sr)) if left => {
                dl.copy_from_slice(sl);
                dr.copy_from_slice(if right { sr } else { sl });
            }
            _ => {
                dl.fill(0.0);
                dr.fill(0.0);
            }
        }
    }

    /// Adds the engine's pair `k` (written) into ring-out pair `which` of `ring`'s four channels.
    pub fn add_ring(
        ring: *const *mut f32,
        which: usize,
        k: usize,
        at: usize,
        n: usize,
        pair: &[[f32; BLOCK]; 2],
        w: Written,
    ) {
        if ring.is_null() || !has(w.left, k) {
            return;
        }
        let right = has(w.right, k);
        for c in 0..2 {
            // SAFETY: ring_out checked four channels
            let d = unsafe { *ring.add(which.saturating_mul(2).saturating_add(c).min(3)) };
            let s = pair
                .get(if right { c } else { 0 })
                .and_then(|x| x.get(..n))
                .unwrap_or(&[]);
            for (d, s) in Self::channel(d, at, n).iter_mut().zip(s) {
                *d += *s;
            }
        }
    }
}

// ---- streams ------------------------------------------------------------------------------------

fn write_all(s: *const clap_ostream, data: &[u8]) -> bool {
    let Some(f) = (unsafe { s.as_ref() }).and_then(|x| x.write) else {
        return false;
    };
    let mut at = 0usize;
    while let Some(rest) = data.get(at..).filter(|r| !r.is_empty()) {
        let n = unsafe { f(s, rest.as_ptr().cast(), rest.len() as u64) };
        if n <= 0 || n as usize > rest.len() {
            return false;
        }
        at += n as usize;
    }
    true
}

fn read_all(s: *const clap_istream) -> Option<String> {
    let f = unsafe { s.as_ref() }.and_then(|x| x.read)?;
    let (mut data, mut buf) = (Vec::new(), [0u8; 4096]);
    loop {
        let n = unsafe { f(s, buf.as_mut_ptr().cast(), buf.len() as u64) };
        if n == 0 {
            break;
        }
        let chunk = buf.get(..usize::try_from(n).ok()?)?;
        data.extend_from_slice(chunk);
        if data.len() > state::MAX_BYTES {
            return None;
        }
    }
    String::from_utf8(data).ok()
}

/// The plugin file's path, from `clap_entry.init`: model files beside the bundle are searched
/// when running under a host without `oscairn.assets`.
static PLUGIN_PATH: OnceLock<PathBuf> = OnceLock::new();

/// `oscairn_item_t` of `assets.h` (RFC 0052).
#[repr(C)]
pub struct OscairnItem {
    pub type_: [c_char; 129],
    pub id: [c_char; 65],
    pub name: [c_char; 257],
    pub sha256: [c_char; 65],
    pub library: [c_char; 65],
    pub path: [c_char; 1024],
    pub version: u32,
}

/// Oscairn's host assets extension, `oscairn.assets/draft-5` (RFC 0052).
/// Matches `oscairn_host_assets_t` of `assets.h`: drafts 1..=4 (`resolve`, `library_root`,
/// `create`, `resolve_sample`) followed by draft 5 (`item_count`, `item_get`).
#[repr(C)]
pub struct OscairnHostAssetsDraft5 {
    pub resolve: *const c_void,
    pub library_root:
        Option<unsafe extern "C" fn(*const c_void, *const c_char, *const c_char, *mut c_char, u32) -> bool>,
    pub create: *const c_void,
    pub resolve_sample: *const c_void,
    pub item_count: Option<unsafe extern "C" fn(*const clap_host, *const c_char, u32) -> u32>,
    pub item_get: Option<unsafe extern "C" fn(*const clap_host, u32, *mut OscairnItem) -> bool>,
}

/// Oscairn's plugin item-choice extension, `oscairn.item-choice/draft-1` (RFC 0052).
#[repr(C)]
pub struct OscairnPluginItemChoice {
    pub set_item: Option<
        unsafe extern "C" fn(
            plugin: *const clap_plugin,
            picker: *const c_char,
            type_: *const c_char,
            item: *const OscairnItem,
            message: *mut c_char,
            message_capacity: u32,
        ) -> bool,
    >,
    pub get_item: Option<
        unsafe extern "C" fn(
            plugin: *const clap_plugin,
            picker: *const c_char,
            id: *mut c_char,
            sha256: *mut c_char,
        ) -> bool,
    >,
}

const _: () = {
    // Verify `OscairnHostAssetsDraft5` matches `oscairn_host_assets` for drafts 1..=4 plus
    // draft 5's two trailing function pointers (`item_count`, `item_get`).
    const PTR: usize = core::mem::size_of::<*const c_void>();
    assert!(core::mem::size_of::<OscairnHostAssetsDraft5>() == 6 * PTR);
    assert!(
        core::mem::offset_of!(OscairnHostAssetsDraft5, resolve) == core::mem::offset_of!(oscairn_host_assets, resolve)
    );
    assert!(
        core::mem::offset_of!(OscairnHostAssetsDraft5, library_root)
            == core::mem::offset_of!(oscairn_host_assets, library_root)
    );
    assert!(
        core::mem::offset_of!(OscairnHostAssetsDraft5, create) == core::mem::offset_of!(oscairn_host_assets, create)
    );
    assert!(
        core::mem::offset_of!(OscairnHostAssetsDraft5, resolve_sample)
            == core::mem::offset_of!(oscairn_host_assets, resolve_sample)
    );
    assert!(core::mem::offset_of!(OscairnHostAssetsDraft5, item_count) == 4 * PTR);
    assert!(core::mem::offset_of!(OscairnHostAssetsDraft5, item_get) == 5 * PTR);

    // Verify `OscairnItem` field offsets match `oscairn_item_t` of `assets.h`.
    assert!(core::mem::offset_of!(OscairnItem, type_) == 0);
    assert!(core::mem::offset_of!(OscairnItem, id) == 129);
    assert!(core::mem::offset_of!(OscairnItem, name) == 129 + 65);
    assert!(core::mem::offset_of!(OscairnItem, sha256) == 129 + 65 + 257);
    assert!(core::mem::offset_of!(OscairnItem, library) == 129 + 65 + 257 + 65);
    assert!(core::mem::offset_of!(OscairnItem, path) == 129 + 65 + 257 + 65 + 65);
    assert!(core::mem::offset_of!(OscairnItem, version) == 1608);
    assert!(core::mem::size_of::<OscairnItem>() == 1612);
};

pub const OSCAIRN_EXT_ASSETS_DRAFT_5: &CStr = c"oscairn.assets/draft-5";
pub const OSCAIRN_EXT_ITEM_CHOICE: &CStr = c"oscairn.item-choice/draft-1";
pub const MODEL_PICKER_ID: &str = "model";
const OSCAIRN_ITEMS_MAX: u32 = 1024;

/// Decode a NUL-terminated fixed-size C buffer from `OscairnItem` as UTF-8.
fn item_text(buf: &[c_char]) -> Option<String> {
    let end = buf.iter().position(|&c| c == 0)?;
    #[allow(clippy::unnecessary_cast)]
    let bytes: Vec<u8> = buf.get(..end)?.iter().map(|&c| c as u8).collect();
    String::from_utf8(bytes).ok()
}

/// Asset libraries searched for `Models/*.json` under `oscairn.assets` drafts 2..=4 (fallback).
const MODEL_LIBRARIES: [(&CStr, &CStr); 2] = [
    (c"org.oscairn.fm.models", c"1.0.0"),
    (c"org.oscairn.fm.user-models", c""),
];

/// Extension ids of `oscairn.assets` drafts that provide `library_root` (drafts 2 to 4).
const OSCAIRN_ASSETS_IDS: [&CStr; 3] = [
    ids::OSCAIRN_EXT_ASSETS,
    ids::OSCAIRN_EXT_ASSETS_DRAFT_3,
    ids::OSCAIRN_EXT_ASSETS_DRAFT_2,
];

/// Lists FM model items via `oscairn.assets/draft-5`; returns `None` when the host does not offer
/// draft 5.
pub(crate) fn host_items(host: *const clap_host, refused: &mut Vec<String>) -> Option<Vec<Listed>> {
    let get = unsafe { host.as_ref() }.and_then(|h| h.get_extension)?;
    let assets = unsafe { get(host, OSCAIRN_EXT_ASSETS_DRAFT_5.as_ptr()) }.cast::<OscairnHostAssetsDraft5>();
    let assets = unsafe { assets.as_ref() }?;
    let (item_count, item_get) = (assets.item_count?, assets.item_get?);
    let ty = std::ffi::CString::new(model::FORMAT).ok()?;
    let count = unsafe { item_count(host, ty.as_ptr(), model::VERSION as u32) }.min(OSCAIRN_ITEMS_MAX);
    let mut discovered: Vec<Listed> = Vec::new();
    for index in 0..count {
        // SAFETY: `OscairnItem` is plain C data; zero-initializing guarantees NUL termination.
        let mut item: OscairnItem = unsafe { core::mem::zeroed() };
        if !unsafe { item_get(host, index, &mut item) } {
            break;
        }
        let (Some(id), Some(path), Some(sha256)) =
            (item_text(&item.id), item_text(&item.path), item_text(&item.sha256))
        else {
            continue;
        };
        if id.is_empty() || path.is_empty() || id == model::BUILT_IN_ID {
            continue;
        }
        match model::read(Path::new(&path)) {
            Ok(m) => {
                if m.id != id {
                    refused.push(format!("{path}: id is {}, expected {id}", m.id));
                    continue;
                }
                if discovered.iter().any(|l| l.id == m.id) {
                    refused.push(format!("{path}: id {} is already loaded; keeping the first", m.id));
                    continue;
                }
                discovered.push(Listed {
                    id: m.id,
                    name: m.name,
                    sha256,
                    path: Some(PathBuf::from(path)),
                });
            }
            Err(e) => refused.push(e),
        }
    }
    discovered.sort_by(|a, b| a.id.cmp(&b.id));
    let mut out = vec![Listed::built_in()];
    for item in discovered {
        if out.len() == model::MAX_MODELS {
            if let Some(p) = &item.path {
                refused.push(format!(
                    "{}: more than {} models; this one and any after it are left out",
                    p.display(),
                    model::MAX_MODELS
                ));
            }
            break;
        }
        out.push(item);
    }
    Some(out)
}

/// Folders to search for FM models on hosts without `oscairn.assets/draft-5`: under drafts 2..=4,
/// the `Models` folder of each installed library in `MODEL_LIBRARIES`; otherwise
/// `Oscairn FM/Items/org.oscairn.fm.model`, `Oscairn FM/Models`, `Items/org.oscairn.fm.model` and
/// `Models` beside the `.clap` bundle.
fn model_folders(host: *const clap_host) -> Vec<PathBuf> {
    let get = unsafe { host.as_ref() }.and_then(|h| h.get_extension);
    let assets = get.and_then(|get| {
        OSCAIRN_ASSETS_IDS
            .iter()
            .map(|id| unsafe { get(host, id.as_ptr()) }.cast::<oscairn_host_assets>())
            .find(|p| !p.is_null())
    });
    match assets.and_then(|a| unsafe { (*a).library_root }) {
        Some(library_root) => MODEL_LIBRARIES
            .iter()
            .filter_map(|(id, version)| {
                let mut path = [0 as c_char; 4096];
                let found = unsafe {
                    library_root(
                        host.cast(),
                        id.as_ptr(),
                        version.as_ptr(),
                        path.as_mut_ptr(),
                        path.len() as u32,
                    )
                };
                if !found {
                    return None;
                }
                let root = unsafe { CStr::from_ptr(path.as_ptr()) }.to_str().ok()?;
                Some(PathBuf::from(root).join("Models"))
            })
            .collect(),
        None if assets.is_some() => Vec::new(),
        None => PLUGIN_PATH
            .get()
            .and_then(|p| p.parent())
            .map(|d| {
                vec![
                    d.join("Oscairn FM").join("Items").join("org.oscairn.fm.model"),
                    d.join("Oscairn FM").join("Models"),
                    d.join("Items").join("org.oscairn.fm.model"),
                    d.join("Models"),
                ]
            })
            .unwrap_or_default(),
    }
}

/// Discover models via `oscairn.assets/draft-5`, or fall back to `model_folders`.
fn discover_models(host: *const clap_host, refused: &mut Vec<String>) -> Vec<Listed> {
    if let Some(items) = host_items(host, refused) {
        return items;
    }
    let folders = model_folders(host);
    model::list(&folders, refused)
}

// ---- the plugin ---------------------------------------------------------------------------------

unsafe extern "C" fn init(p: *const clap_plugin) -> bool {
    let s = unsafe { this(p) };
    let mut host_params: *const clap_host_params = core::ptr::null();
    let mut host_state: *const clap_host_state = core::ptr::null();
    let mut host_log: *const clap_host_log = core::ptr::null();
    let mut param_target_space: Option<u16> = None;
    if let Some(get) = unsafe { s.host.as_ref() }.and_then(|h| h.get_extension) {
        host_params = unsafe { get(s.host, CLAP_EXT_PARAMS.as_ptr()) }.cast();
        host_state = unsafe { get(s.host, CLAP_EXT_STATE.as_ptr()) }.cast();
        host_log = unsafe { get(s.host, CLAP_EXT_LOG.as_ptr()) }.cast();
        let reg = unsafe { get(s.host, CLAP_EXT_EVENT_REGISTRY.as_ptr()) }.cast::<clap_host_event_registry>();
        if let Some(query) = unsafe { reg.as_ref() }.and_then(|r| r.query) {
            let mut space_id = 0u16;
            if unsafe { query(s.host, ids::OSCAIRN_EVENT_SPACE_PARAM_TARGET.as_ptr(), &mut space_id) } {
                param_target_space = Some(space_id);
            }
        }
    }
    s.set_param_target_space(param_target_space);
    let mut refused = Vec::new();
    let models = discover_models(s.host, &mut refused);
    s.init_models(host_params, host_state, host_log, models, refused);
    true
}

unsafe extern "C" fn destroy(p: *const clap_plugin) {
    drop(unsafe { Box::from_raw(p.cast_mut().cast::<Instance>()) });
}

unsafe extern "C" fn activate(p: *const clap_plugin, rate: f64, _: u32, max: u32) -> bool {
    if !rate.is_finite() || !(1.0..=1e7).contains(&rate) {
        return false;
    }
    let s = unsafe { this(p) };
    s.activate(rate, max);
    s.active.store(true, Relaxed);
    true
}

unsafe extern "C" fn deactivate(p: *const clap_plugin) {
    unsafe { this(p) }.active.store(false, Relaxed);
}

unsafe extern "C" fn start_processing(_: *const clap_plugin) -> bool {
    true
}

unsafe extern "C" fn stop_processing(_: *const clap_plugin) {}

// The audio-thread callbacks (reset, process, set_active, params_flush while active, ring_out and
// the voice budget's) are the roots of the link-time panic check (tools/check-no-panic.sh).

unsafe extern "C" fn reset(p: *const clap_plugin) {
    let s = unsafe { this(p) };
    s.with_audio(|a| s.silence(a));
}

unsafe extern "C" fn process(p: *const clap_plugin, pr: *const clap_process) -> clap_process_status {
    let s = unsafe { this(p) };
    let ctx_ptr = s.context_outputs.swap(core::ptr::null_mut(), Acquire);
    let ctx_count = s.context_outputs_count.swap(0, Relaxed);
    match unsafe { pr.as_ref() } {
        Some(pr) => match Ports::new(pr, ctx_ptr, ctx_count) {
            // a block the main thread holds the engine through (a state load) is silent
            Some(ports) => s.with_audio(|a| s.process(a, pr, &ports)).unwrap_or_else(|| {
                ports.clear(pr.frames_count as usize);
                CLAP_PROCESS_CONTINUE
            }),
            None => CLAP_PROCESS_ERROR,
        },
        None => CLAP_PROCESS_ERROR,
    }
}

unsafe extern "C" fn on_main_thread(_: *const clap_plugin) {}

unsafe extern "C" fn get_extension(_: *const clap_plugin, id: *const c_char) -> *const c_void {
    let Some(id) = (!id.is_null()).then(|| unsafe { CStr::from_ptr(id) }) else {
        return core::ptr::null();
    };
    let table: *const c_void = match id {
        x if x == CLAP_EXT_AUDIO_PORTS => (&AUDIO_PORTS as *const clap_plugin_audio_ports).cast(),
        x if x == CLAP_EXT_AUDIO_PORTS_ACTIVATION || x == CLAP_EXT_AUDIO_PORTS_ACTIVATION_COMPAT => {
            (&ACTIVATION as *const clap_plugin_audio_ports_activation).cast()
        }
        x if x == CLAP_EXT_NOTE_PORTS => (&NOTE_PORTS as *const clap_plugin_note_ports).cast(),
        x if x == CLAP_EXT_PARAMS => (&PARAMS_EXT as *const clap_plugin_params).cast(),
        x if x == CLAP_EXT_STATE => (&STATE as *const clap_plugin_state).cast(),
        x if x == ids::OSCAIRN_EXT_SOUND_CONTEXTS => (&CONTEXTS.0 as *const oscairn_plugin_sound_contexts).cast(),
        x if x == ids::OSCAIRN_EXT_SOUND_SNAPSHOTS || x == ids::OSCAIRN_EXT_SOUND_SNAPSHOTS_DRAFT_4 => {
            (&SNAPSHOTS as *const oscairn_plugin_sound_snapshots).cast()
        }
        x if x == ids::OSCAIRN_EXT_VOICE_BUDGET_DRAFT_2 || x == ids::OSCAIRN_EXT_VOICE_BUDGET => {
            (&BUDGET as *const oscairn_plugin_voice_budget).cast()
        }
        x if x == ids::OSCAIRN_EXT_MEMORY => (&MEMORY as *const oscairn_plugin_memory).cast(),
        x if x == ids::OSCAIRN_EXT_UI || x == ids::OSCAIRN_EXT_UI_DRAFT_5 || x == ids::OSCAIRN_EXT_UI_DRAFT_4 => {
            (&UI as *const oscairn_plugin_ui).cast()
        }
        x if x == OSCAIRN_EXT_ITEM_CHOICE => (&ITEM_CHOICE as *const OscairnPluginItemChoice).cast(),
        x if x == ids::OSCAIRN_EXT_PARAM_TARGET_LANES => {
            (&PARAM_TARGET_LANES as *const oscairn_plugin_param_target_lanes).cast()
        }
        _ => core::ptr::null(),
    };
    table
}

// ---- audio ports, their activation, the note port ----------------------------------------------

unsafe extern "C" fn audio_ports_count(_: *const clap_plugin, input: bool) -> u32 {
    u32::from(!input)
}

unsafe extern "C" fn audio_ports_get(
    _: *const clap_plugin,
    i: u32,
    input: bool,
    info: *mut clap_audio_port_info,
) -> bool {
    let Some(info) = (unsafe { info.as_mut() }).filter(|_| !input && i == 0) else {
        return false;
    };
    info.id = 0;
    copy(b"Main", &mut info.name);
    info.flags = CLAP_AUDIO_PORT_IS_MAIN;
    info.channel_count = 2;
    info.port_type = CLAP_PORT_STEREO.as_ptr();
    info.in_place_pair = CLAP_INVALID_ID;
    true
}

static AUDIO_PORTS: clap_plugin_audio_ports = clap_plugin_audio_ports {
    count: Some(audio_ports_count),
    get: Some(audio_ports_get),
};

unsafe extern "C" fn can_activate_while_processing(_: *const clap_plugin) -> bool {
    true
}

unsafe extern "C" fn set_active(_: *const clap_plugin, input: bool, i: u32, _: bool, _: u32) -> bool {
    !input && i == 0
}

static ACTIVATION: clap_plugin_audio_ports_activation = clap_plugin_audio_ports_activation {
    can_activate_while_processing: Some(can_activate_while_processing),
    set_active: Some(set_active),
};

unsafe extern "C" fn note_ports_count(_: *const clap_plugin, input: bool) -> u32 {
    u32::from(input)
}

unsafe extern "C" fn note_ports_get(
    _: *const clap_plugin,
    i: u32,
    input: bool,
    info: *mut clap_note_port_info,
) -> bool {
    let Some(info) = (unsafe { info.as_mut() }).filter(|_| input && i == 0) else {
        return false;
    };
    info.id = 0;
    info.supported_dialects = CLAP_NOTE_DIALECT_CLAP | CLAP_NOTE_DIALECT_MIDI;
    info.preferred_dialect = CLAP_NOTE_DIALECT_CLAP;
    copy(b"Notes", &mut info.name);
    true
}

static NOTE_PORTS: clap_plugin_note_ports = clap_plugin_note_ports {
    count: Some(note_ports_count),
    get: Some(note_ports_get),
};

// ---- parameters ---------------------------------------------------------------------------------

unsafe extern "C" fn params_count(_: *const clap_plugin) -> u32 {
    PARAM_COUNT as u32
}

unsafe extern "C" fn params_info(p: *const clap_plugin, i: u32, info: *mut clap_param_info) -> bool {
    let Some(info) = (unsafe { info.as_mut() }) else {
        return false;
    };
    let mut flags = CLAP_PARAM_IS_AUTOMATABLE | CLAP_PARAM_IS_STEPPED;
    let (id, name, module, min, max, def) = match PARAMS.get(i as usize) {
        Some(param) => {
            let module = match (param.op, param.id) {
                (Some(o), _) => format!("Operator {}", o + 1),
                (None, 0..100) => "Common".into(),
                (None, 100..200) => "Filter".into(),
                (None, 256..1000) => "Controllers".into(),
                _ => "Part".into(),
            };
            let name = param
                .op
                .map_or(param.name.to_string(), |o| format!("op{}.{}", o + 1, param.name));
            (u32::from(param.id), name, module, param.min, param.max, param.default)
        }
        None if i as usize == COUNT => (BUS_ID, "output_bus".into(), "Output".into(), 0, 8, 0),
        None if i as usize == COUNT + 1 => {
            flags = CLAP_PARAM_IS_HIDDEN | CLAP_PARAM_IS_STEPPED | CLAP_PARAM_IS_READONLY;
            let max = unsafe { this(p) }.model_count().saturating_sub(1).min(i16::MAX as u32) as i16;
            (MODEL_ID, "model".into(), "Model".into(), 0, max, 0)
        }
        None => return false,
    };
    info.id = id;
    info.flags = flags;
    info.cookie = core::ptr::null_mut();
    copy(name.as_bytes(), &mut info.name);
    copy(module.as_bytes(), &mut info.module);
    (info.min_value, info.max_value, info.default_value) = (f64::from(min), f64::from(max), f64::from(def));
    true
}

unsafe extern "C" fn params_value(p: *const clap_plugin, id: clap_id, value: *mut f64) -> bool {
    match (unsafe { this(p) }.value(id), unsafe { value.as_mut() }) {
        (Some(v), Some(out)) => {
            *out = v;
            true
        }
        _ => false,
    }
}

fn known(id: clap_id) -> bool {
    id == BUS_ID || id == MODEL_ID || u16::try_from(id).ok().and_then(index_of).is_some()
}

unsafe extern "C" fn params_to_text(p: *const clap_plugin, id: clap_id, v: f64, out: *mut c_char, n: u32) -> bool {
    if !known(id) || out.is_null() || n == 0 || !v.is_finite() {
        return false;
    }
    let t = if id == MODEL_ID {
        if p.is_null() {
            return false;
        }
        let idx = v.round();
        if idx < 0.0 {
            return false;
        }
        let Some(name) = unsafe { this(p) }.model_name(idx as usize) else {
            return false;
        };
        name
    } else {
        match v.round() as i64 {
            0 if id == BUS_ID => "Main".to_string(),
            b if id == BUS_ID => format!("Bus {b}"),
            x => x.to_string(),
        }
    };
    copy(t.as_bytes(), unsafe {
        core::slice::from_raw_parts_mut(out, n as usize)
    });
    true
}

unsafe extern "C" fn params_from_text(p: *const clap_plugin, id: clap_id, t: *const c_char, v: *mut f64) -> bool {
    let (Some(t), Some(v)) = (unsafe { text(t) }, unsafe { v.as_mut() }) else {
        return false;
    };
    let t = t.trim();
    if id == MODEL_ID {
        if p.is_null() {
            return false;
        }
        let Some(idx) = unsafe { this(p) }.model_index_from_text(t) else {
            return false;
        };
        *v = idx as f64;
        return true;
    }
    let x = match t {
        "Main" if id == BUS_ID => Some(0.0),
        _ if id == BUS_ID => t.strip_prefix("Bus ").unwrap_or(t).parse::<f64>().ok(),
        _ => t.parse::<f64>().ok(),
    };
    match x.filter(|x| x.is_finite() && known(id)) {
        Some(x) => {
            *v = x;
            true
        }
        None => false,
    }
}

unsafe extern "C" fn params_flush(
    p: *const clap_plugin,
    input: *const clap_input_events,
    _: *const clap_output_events,
) {
    let s = unsafe { this(p) };
    if let Some(e) = unsafe { input.as_ref() } {
        // the audio thread's while active, else the main thread's
        if s.active.load(Relaxed) {
            s.with_audio(|a| s.flush(a, e));
        } else {
            s.exclusive(|a| s.flush(a, e));
        }
    }
}

static PARAMS_EXT: clap_plugin_params = clap_plugin_params {
    count: Some(params_count),
    get_info: Some(params_info),
    get_value: Some(params_value),
    value_to_text: Some(params_to_text),
    text_to_value: Some(params_from_text),
    flush: Some(params_flush),
};

// ---- state (CLAP's, and the sound-contexts snapshot: the same text) -----------------------------

unsafe extern "C" fn state_save(p: *const clap_plugin, s: *const clap_ostream) -> bool {
    unsafe { this(p) }.save(None).is_some_and(|d| write_all(s, &d))
}

unsafe extern "C" fn state_load(p: *const clap_plugin, s: *const clap_istream) -> bool {
    match read_all(s).map(|t| state::read(&t)) {
        Some(Ok(st)) => {
            unsafe { this(p) }.load(st);
            true
        }
        _ => false,
    }
}

static STATE: clap_plugin_state = clap_plugin_state {
    save: Some(state_save),
    load: Some(state_load),
};

// ---- sound contexts and snapshots ---------------------------------------------------------------

unsafe extern "C" fn contexts_capacity(_: *const clap_plugin) -> u32 {
    SOUNDS as u32
}

unsafe extern "C" fn contexts_get(p: *const clap_plugin, slot: u32, info: *mut oscairn_sound_context_info) -> bool {
    let s = unsafe { this(p) };
    let m = unsafe { s.main() };
    let (Some(info), Some(c), Some(true), Some(name)) = (
        unsafe { info.as_mut() },
        s.slots.get(slot as usize),
        m.prepared.get(slot as usize),
        m.names.get(slot as usize),
    ) else {
        return false;
    };
    info.id = c.id.load(Relaxed);
    copy(name.as_bytes(), &mut info.name);
    info.selected_channels = c.channels.load(Relaxed);
    info.active_voices = c.voices.load(Relaxed);
    info.idle = c.users.load(core::sync::atomic::Ordering::Acquire) == 0;
    true
}

#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn contexts_prepare(
    p: *const clap_plugin,
    name: *const c_char,
    values: *const oscairn_sound_parameter,
    count: u32,
    patch: *const c_char,
    _: *const oscairn_asset_ref,
    message: *mut c_char,
    capacity: u32,
) -> u32 {
    let refuse = |why: &str| {
        fail(message, capacity, why);
        CLAP_INVALID_ID
    };
    let Some(name) = unsafe { text(name) }.filter(|n| n.len() <= 63) else {
        return refuse("invalid sound name");
    };
    let mut sound = Sound::default();
    if !patch.is_null() {
        let Some(t) = (unsafe { text(patch) }) else {
            return refuse("line 1: not UTF-8");
        };
        match Sound::from_text(t) {
            Ok(s) => sound = s,
            Err((line, e)) => return refuse(&format!("line {line}: {e:?}")),
        }
    }
    let values: &[oscairn_sound_parameter] = if values.is_null() || count == 0 {
        &[]
    } else {
        unsafe { core::slice::from_raw_parts(values, count as usize) }
    };
    let mut bus = 0u8;
    let model_count = unsafe { this(p) }.model_count();
    for v in values {
        let whole = v.value.is_finite() && v.value.fract() == 0.0;
        let ok = match u16::try_from(v.id) {
            _ if v.id == BUS_ID && whole && (0.0..PORTS as f64).contains(&v.value) => {
                bus = v.value as u8;
                true
            }
            _ if v.id == MODEL_ID && whole && (0.0..f64::from(model_count)).contains(&v.value) => true,
            Ok(id) => {
                whole
                    && (f64::from(i16::MIN)..=f64::from(i16::MAX)).contains(&v.value)
                    && sound.set(id, v.value as i16).is_ok()
            }
            Err(_) => false,
        };
        if !ok {
            return refuse("invalid parameter");
        }
    }
    // else its saved state would not load
    if sound.check().is_err() {
        return refuse("cutoff break points not ascending");
    }
    unsafe { this(p) }
        .publish(name, &sound, bus)
        .unwrap_or_else(|| refuse("no free sound context"))
}

unsafe extern "C" fn contexts_select(p: *const clap_plugin, id: u32, channel: i16) -> bool {
    unsafe { this(p) }.select(id, channel)
}

unsafe extern "C" fn contexts_discard(p: *const clap_plugin, id: u32) -> bool {
    unsafe { this(p) }.discard(id)
}

struct Contexts(oscairn_plugin_sound_contexts);
// SAFETY: a table of functions and a pointer to a static table
unsafe impl Sync for Contexts {}
static CONTEXTS: Contexts = Contexts(oscairn_plugin_sound_contexts {
    capacity: Some(contexts_capacity),
    get: Some(contexts_get),
    prepare: Some(contexts_prepare),
    select: Some(contexts_select),
    discard: Some(contexts_discard),
    state: &STATE,
    prepare_preset: None,
});

unsafe extern "C" fn snapshot_prepare(
    p: *const clap_plugin,
    snapshot: *const clap_istream,
    selected: *mut u32,
    message: *mut c_char,
    capacity: u32,
) -> bool {
    if selected.is_null() {
        fail(message, capacity, "invalid arguments");
        return false;
    }
    let st = match read_all(snapshot).map(|t| state::read(&t)) {
        Some(Ok(st)) => st,
        Some(Err(why)) => {
            fail(message, capacity, &format!("invalid snapshot: {why}"));
            return false;
        }
        None => {
            fail(message, capacity, "invalid snapshot");
            return false;
        }
    };
    match unsafe { this(p) }.prepare_state(&st) {
        Ok(ids) => {
            // SAFETY: the host gives 16
            unsafe { core::slice::from_raw_parts_mut(selected, 16) }.copy_from_slice(&ids);
            true
        }
        Err(why) => {
            fail(message, capacity, why);
            false
        }
    }
}

unsafe extern "C" fn snapshot_ring_out(p: *const clap_plugin, buffer: *const clap_audio_buffer) {
    let s = unsafe { this(p) };
    let ring = unsafe { buffer.as_ref() }
        .filter(|b| b.channel_count >= 4 && !b.data32.is_null())
        .map(|b| b.data32.cast_const())
        .filter(|&d| (0..4).all(|c| !unsafe { *d.add(c) }.is_null()))
        .unwrap_or(core::ptr::null());
    s.with_audio(|a: &mut Audio| a.ring = ring);
}

unsafe extern "C" fn snapshot_choke_retiring(p: *const clap_plugin) -> bool {
    unsafe { this(p) }.choke_retiring()
}

unsafe extern "C" fn snapshot_save_sound(p: *const clap_plugin, id: u32, s: *const clap_ostream) -> bool {
    let pl = unsafe { this(p) };
    pl.slot_of(id)
        .and_then(|slot| pl.save(Some(slot)))
        .is_some_and(|d| write_all(s, &d))
}

unsafe extern "C" fn snapshot_values(
    p: *const clap_plugin,
    id: u32,
    out: *mut oscairn_sound_parameter,
    capacity: u32,
) -> u32 {
    let s = unsafe { this(p) };
    let Some(slot) = s.slot_of(id).and_then(|i| s.slots.get(i)) else {
        return 0;
    };
    if slot.channels.load(Relaxed) != 0 {
        return 0;
    }
    let out: &mut [oscairn_sound_parameter] = if out.is_null() {
        &mut []
    } else {
        unsafe { core::slice::from_raw_parts_mut(out, capacity as usize) }
    };
    let all = PARAMS
        .iter()
        .zip(&slot.values)
        .map(|(p, v)| (u32::from(p.id), f64::from(v.load(Relaxed))))
        .chain(core::iter::once((BUS_ID, f64::from(slot.bus.load(Relaxed)))))
        .chain(core::iter::once((MODEL_ID, f64::from(s.model_index()))));
    for (o, (id, value)) in out.iter_mut().zip(all) {
        *o = oscairn_sound_parameter { id, value };
    }
    PARAM_COUNT as u32
}

unsafe extern "C" fn snapshot_context_bus_count(_: *const clap_plugin) -> u32 {
    CONTEXT_BUSES
}

unsafe extern "C" fn snapshot_context_outputs(p: *const clap_plugin, buffers: *const clap_audio_buffer, count: u32) {
    let s = unsafe { this(p) };
    let n = if buffers.is_null() { 0 } else { count.min(CONTEXT_BUSES) };
    s.context_outputs_count.store(n, Relaxed);
    s.context_outputs.store(
        if n == 0 {
            core::ptr::null_mut()
        } else {
            buffers.cast_mut()
        },
        Release,
    );
}

static SNAPSHOTS: oscairn_plugin_sound_snapshots = oscairn_plugin_sound_snapshots {
    prepare: Some(snapshot_prepare),
    ring_out: Some(snapshot_ring_out),
    choke_retiring: Some(snapshot_choke_retiring),
    save_sound: Some(snapshot_save_sound),
    sound_values: Some(snapshot_values),
    context_bus_count: Some(snapshot_context_bus_count),
    context_outputs: Some(snapshot_context_outputs),
};

// ---- voice budget, memory, editor hints ---------------------------------------------------------

unsafe extern "C" fn budget_honors_volume(_: *const clap_plugin) -> bool {
    false
}

unsafe extern "C" fn budget_set_limits(
    p: *const clap_plugin,
    limit: u32,
    list: *const oscairn_voice_budget_context,
    n: u32,
) {
    let list: &[oscairn_voice_budget_context] = if list.is_null() {
        &[]
    } else {
        unsafe { core::slice::from_raw_parts(list, (n as usize).min(16)) }
    };
    unsafe { this(p) }.with_audio(|a| Plugin::set_limits(a, limit, list));
}

unsafe extern "C" fn budget_active_voices(p: *const clap_plugin, cost: *mut f64) -> u32 {
    let s = unsafe { this(p) };
    let (n, c) = s.with_audio(|a| s.active_voices(a)).unwrap_or((0, 0.0));
    if let Some(x) = unsafe { cost.as_mut() } {
        *x = c;
    }
    n
}

unsafe extern "C" fn budget_notes(p: *const clap_plugin, out: *mut oscairn_voice_budget_note, capacity: u32) -> u32 {
    let s = unsafe { this(p) };
    let out: &mut [oscairn_voice_budget_note] = if out.is_null() {
        &mut []
    } else {
        unsafe { core::slice::from_raw_parts_mut(out, capacity as usize) }
    };
    s.with_audio(|a| s.notes(a, out)).unwrap_or(0)
}

unsafe extern "C" fn budget_importance(
    p: *const clap_plugin,
    out: *mut oscairn_voice_budget_importance,
    capacity: u32,
) -> u32 {
    let s = unsafe { this(p) };
    let out: &mut [oscairn_voice_budget_importance] = if out.is_null() {
        &mut []
    } else {
        unsafe { core::slice::from_raw_parts_mut(out, capacity as usize) }
    };
    s.with_audio(|a| s.importance(a, out)).unwrap_or(0)
}

// one table for both ids: draft 2's is draft 1's with importance after its last member
static BUDGET: oscairn_plugin_voice_budget = oscairn_plugin_voice_budget {
    honors_volume: Some(budget_honors_volume),
    set_limits: Some(budget_set_limits),
    active_voices: Some(budget_active_voices),
    notes: Some(budget_notes),
    importance: Some(budget_importance),
};

unsafe extern "C" fn memory_estimate(_: *const clap_plugin, _: f64, _: u32, out: *mut oscairn_memory) -> bool {
    let Some(o) = (unsafe { out.as_mut() }) else {
        return false;
    };
    *o = oscairn_memory {
        shared_bytes: Plugin::memory(),
        context_bytes: 0,
        asset_bytes: 0,
    };
    true
}

unsafe extern "C" fn memory_current(p: *const clap_plugin, out: *mut oscairn_memory) -> bool {
    unsafe { memory_estimate(p, 0.0, 0, out) }
}

static MEMORY: oscairn_plugin_memory = oscairn_plugin_memory {
    estimate: Some(memory_estimate),
    current: Some(memory_current),
};

/// The FM operator view's one view number: every parameter named in `view_field` belongs to it.
const FM_VIEW: u32 = 1;

/// A parameter's place in the FM operator view (field, index): the algorithm and feedback are the view's own
/// (index 0); an operator's level, frequency, four-stage envelope and key scaling carry the operator's number.
fn view_field(p: &fm_core::params::Param) -> Option<(u32, u32)> {
    let field = match (p.op, p.name) {
        (None, "algorithm") => (oscairn_field::OSCAIRN_FIELD_ALGORITHM, 0),
        (None, "feedback") => (oscairn_field::OSCAIRN_FIELD_FEEDBACK, 0),
        (Some(o), name) => {
            let f = match name {
                "level" => oscairn_field::OSCAIRN_FIELD_OPERATOR_LEVEL,
                "coarse" => oscairn_field::OSCAIRN_FIELD_RATIO,
                "fine" => oscairn_field::OSCAIRN_FIELD_FINE,
                "detune" => oscairn_field::OSCAIRN_FIELD_DETUNE,
                "mode" => oscairn_field::OSCAIRN_FIELD_FIXED,
                "eg_level_attack" => oscairn_field::OSCAIRN_FIELD_LEVEL_0 + 1,
                "eg_level_decay1" => oscairn_field::OSCAIRN_FIELD_LEVEL_0 + 2,
                "eg_level_decay2" => oscairn_field::OSCAIRN_FIELD_LEVEL_0 + 3,
                "eg_level_release" => oscairn_field::OSCAIRN_FIELD_LEVEL_0 + 4,
                "eg_time_attack" => oscairn_field::OSCAIRN_FIELD_TIME_1,
                "eg_time_decay1" => oscairn_field::OSCAIRN_FIELD_TIME_1 + 1,
                "eg_time_decay2" => oscairn_field::OSCAIRN_FIELD_TIME_1 + 2,
                "eg_time_release" => oscairn_field::OSCAIRN_FIELD_TIME_1 + 3,
                "scaling_break" => oscairn_field::OSCAIRN_FIELD_BREAKPOINT,
                "scaling_low_depth" => oscairn_field::OSCAIRN_FIELD_LEFT_DEPTH,
                "scaling_high_depth" => oscairn_field::OSCAIRN_FIELD_RIGHT_DEPTH,
                "scaling_low_curve" => oscairn_field::OSCAIRN_FIELD_LEFT_CURVE,
                "scaling_high_curve" => oscairn_field::OSCAIRN_FIELD_RIGHT_CURVE,
                "level_velocity" => oscairn_field::OSCAIRN_FIELD_VELOCITY_DEPTH,
                _ => return None,
            };
            return Some((f, u32::from(o) + 1));
        }
        _ => return None,
    };
    #[allow(clippy::unnecessary_cast)] // the bindings type the field u32 on some platforms, not on all
    Some((field.0 as u32, field.1))
}

unsafe extern "C" fn ui_hint(_: *const clap_plugin, id: clap_id, h: *mut oscairn_param_hint) -> bool {
    let Some(h) = (unsafe { h.as_mut() }).filter(|_| known(id)) else {
        return false;
    };
    *h = oscairn_param_hint {
        range_high: CLAP_INVALID_ID,
        ..Default::default()
    };
    if id == BUS_ID {
        h.role = oscairn_role::OSCAIRN_ROLE_OUTPUT_BUS;
    } else if let Some((field, index)) = u16::try_from(id)
        .ok()
        .and_then(index_of)
        .and_then(|i| PARAMS.get(i))
        .and_then(view_field)
    {
        (h.view, h.field, h.index) = (FM_VIEW, field, index);
    }
    true
}

/// The routing the algorithm parameter has at `value` (1 to 88), for the operator view.
unsafe extern "C" fn ui_algorithm(
    _: *const clap_plugin,
    id: clap_id,
    value: u32,
    out: *mut oscairn_fm_algorithm,
) -> bool {
    let (Some(out), Ok(v), true) = (unsafe { out.as_mut() }, i16::try_from(value), (1..=88).contains(&value)) else {
        return false;
    };
    if id != u32::from(fm_core::params::Common::Algorithm as u16) {
        return false;
    }
    let r = fm_core::routing::routing(v);
    // operators number from 1 here, from 0 in the table; the table always has a feedback path
    *out = oscairn_fm_algorithm {
        inputs: r.mods,
        carriers: r.carriers,
        feedback_from: r.fb_from + 1,
        feedback_to: r.fb_to + 1,
    };
    true
}

static UI: oscairn_plugin_ui = oscairn_plugin_ui {
    param_hint: Some(ui_hint),
    algorithm: Some(ui_algorithm),
    seconds: None,
    tab_count: None,
    tab: None,
    param_tab: None,
    value_icon: None,
};

// ---- item-choice (oscairn.item-choice/draft-1, RFC 0052) ----------------------------------------

unsafe extern "C" fn item_choice_set(
    p: *const clap_plugin,
    picker: *const c_char,
    type_: *const c_char,
    item: *const OscairnItem,
    message: *mut c_char,
    message_capacity: u32,
) -> bool {
    let refuse = |why: &str| {
        fail(message, message_capacity, why);
        false
    };
    if p.is_null() {
        return refuse("null plugin");
    }
    let Some(picker) = (unsafe { text(picker) }) else {
        return refuse("invalid picker id");
    };
    if picker != MODEL_PICKER_ID {
        return refuse(&format!("unknown picker '{picker}'"));
    }
    let Some(type_) = (unsafe { text(type_) }) else {
        return refuse("invalid item type");
    };
    if type_ != model::FORMAT {
        return refuse(&format!("unsupported item type '{type_}'"));
    }
    let s = unsafe { this(p) };
    if item.is_null() {
        s.apply_item(LoadedModel::built_in(), None, None);
        return true;
    }
    let item = unsafe { &*item };
    if item.type_.first().copied().unwrap_or(0) != 0 {
        match item_text(&item.type_) {
            Some(ref t) if t == model::FORMAT => {}
            _ => return refuse("item type does not match org.oscairn.fm.model"),
        }
    }
    if item.version > model::VERSION as u32 {
        return refuse(&format!(
            "unsupported FM model version {}: this plugin reads version {}",
            item.version,
            model::VERSION
        ));
    }
    let Some(id) = item_text(&item.id) else {
        return refuse("invalid FM model item id");
    };
    if id.is_empty() || id == model::BUILT_IN_ID || !model::is_valid_id(&id) {
        return refuse("invalid FM model item id");
    }
    let Some(sha256) = item_text(&item.sha256) else {
        return refuse("invalid FM model item sha256");
    };
    let Some(path) = item_text(&item.path) else {
        return refuse("invalid FM model item path");
    };
    if path.is_empty() {
        return refuse("empty FM model item path");
    }
    let loaded = match model::read(Path::new(&path)) {
        Ok(m) if m.id == id => m,
        Ok(m) => {
            let e = format!("{path}: its id is {}, expected {id}", m.id);
            s.log(CLAP_LOG_ERROR, &format!("FM model refused: {e}"));
            return refuse(&e);
        }
        Err(e) => {
            s.log(CLAP_LOG_ERROR, &format!("FM model refused: {e}"));
            return refuse(&e);
        }
    };
    s.apply_item(loaded, Some((id, sha256)), Some(PathBuf::from(path)));
    true
}

unsafe extern "C" fn item_choice_get(
    p: *const clap_plugin,
    picker: *const c_char,
    id: *mut c_char,
    sha256: *mut c_char,
) -> bool {
    if p.is_null() || picker.is_null() || id.is_null() || sha256.is_null() {
        return false;
    }
    let Some(picker) = (unsafe { text(picker) }) else {
        return false;
    };
    if picker != MODEL_PICKER_ID {
        return false;
    }
    let s = unsafe { this(p) };
    let Some((item_id, item_sha)) = s.active_item() else {
        return false;
    };
    // SAFETY: RFC 0052 `get_item` gives 65-byte buffers for `id` and `sha256`.
    copy(item_id.as_bytes(), unsafe { core::slice::from_raw_parts_mut(id, 65) });
    copy(item_sha.as_bytes(), unsafe {
        core::slice::from_raw_parts_mut(sha256, 65)
    });
    true
}

static ITEM_CHOICE: OscairnPluginItemChoice = OscairnPluginItemChoice {
    set_item: Some(item_choice_set),
    get_item: Some(item_choice_get),
};

// ---- param-target lanes (oscairn.param-target-lanes/draft, RFC 0002) ----------------------------

unsafe extern "C" fn param_target_lanes_count(_: *const clap_plugin) -> u32 {
    1
}

unsafe extern "C" fn param_target_lanes_get(
    _: *const clap_plugin,
    index: u32,
    info: *mut oscairn_param_target_lane_info,
) -> bool {
    let Some(info) = (unsafe { info.as_mut() }).filter(|_| index == 0) else {
        return false;
    };
    info.lane = 0;
    copy(b"Sound LFO", &mut info.name);
    true
}

static PARAM_TARGET_LANES: oscairn_plugin_param_target_lanes = oscairn_plugin_param_target_lanes {
    count: Some(param_target_lanes_count),
    get: Some(param_target_lanes_get),
};

// ---- factory and entry --------------------------------------------------------------------------

unsafe extern "C" fn factory_count(_: *const clap_plugin_factory) -> u32 {
    1
}

unsafe extern "C" fn factory_descriptor(_: *const clap_plugin_factory, i: u32) -> *const clap_plugin_descriptor {
    if i == 0 {
        &DESCRIPTOR
    } else {
        core::ptr::null()
    }
}

unsafe extern "C" fn factory_create(
    _: *const clap_plugin_factory,
    host: *const clap_host,
    id: *const c_char,
) -> *const clap_plugin {
    if id.is_null() || unsafe { CStr::from_ptr(id) } != PLUGIN_ID {
        return core::ptr::null();
    }
    let i = Box::new(Instance {
        clap: clap_plugin {
            desc: &DESCRIPTOR,
            plugin_data: core::ptr::null_mut(),
            init: Some(init),
            destroy: Some(destroy),
            activate: Some(activate),
            deactivate: Some(deactivate),
            start_processing: Some(start_processing),
            stop_processing: Some(stop_processing),
            reset: Some(reset),
            process: Some(process),
            get_extension: Some(get_extension),
            on_main_thread: Some(on_main_thread),
        },
        plugin: Plugin::new(host),
    });
    Box::into_raw(i).cast_const().cast()
}

static FACTORY: clap_plugin_factory = clap_plugin_factory {
    get_plugin_count: Some(factory_count),
    get_plugin_descriptor: Some(factory_descriptor),
    create_plugin: Some(factory_create),
};

unsafe extern "C" fn entry_init(path: *const c_char) -> bool {
    if let Some(p) = unsafe { text(path) } {
        let _ = PLUGIN_PATH.set(PathBuf::from(p));
    }
    true
}

unsafe extern "C" fn entry_deinit() {}

unsafe extern "C" fn entry_factory(id: *const c_char) -> *const c_void {
    if !id.is_null() && unsafe { CStr::from_ptr(id) } == CLAP_PLUGIN_FACTORY_ID {
        (&FACTORY as *const clap_plugin_factory).cast()
    } else {
        core::ptr::null()
    }
}

#[allow(non_upper_case_globals)]
#[no_mangle]
pub static clap_entry: clap_plugin_entry = clap_plugin_entry {
    clap_version: CLAP_VERSION,
    init: Some(entry_init),
    deinit: Some(entry_deinit),
    get_factory: Some(entry_factory),
};
