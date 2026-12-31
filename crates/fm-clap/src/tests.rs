// SPDX-License-Identifier: AGPL-3.0-or-later
//! An in-process CLAP host: the plugin through its C entry, as a host sees it. The audio thread's
//! calls run under a counting allocator: any allocation in them fails the test.

use crate::ffi::{clap_entry, this};
use crate::shell::{BUS_ID, PARAM_COUNT, PORTS};
use core::ffi::{c_char, c_void, CStr};
use fm_core::engine::{Engine, Event, Kind, Prepared, BLOCK};
use fm_core::simd::Native;
use fm_core::sound::Sound;
use oscairn_clap_sys::clap_sys::{
    audio_buffer::clap_audio_buffer,
    events::*,
    ext::{audio_ports::*, audio_ports_activation::*, event_registry::*, note_ports::*, params::*, state::*},
    factory::plugin_factory::*,
    host::clap_host,
    plugin::clap_plugin,
    process::*,
    stream::{clap_istream, clap_ostream},
    version::CLAP_VERSION,
};
use oscairn_clap_sys::*;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::Relaxed};

// ---- the audio thread's allocations ------------------------------------------------------------

struct Counting;
static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
thread_local!(static IN_AUDIO: Cell<bool> = const { Cell::new(false) });

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if IN_AUDIO.with(Cell::get) {
            ALLOCATIONS.fetch_add(1, Relaxed);
        }
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Runs an audio-thread call, failing on an allocation in it.
fn audio<R>(f: impl FnOnce() -> R) -> R {
    let before = ALLOCATIONS.load(Relaxed);
    IN_AUDIO.with(|x| x.set(true));
    let r = f();
    IN_AUDIO.with(|x| x.set(false));
    assert_eq!(ALLOCATIONS.load(Relaxed), before, "the audio thread allocated");
    r
}

// ---- events ---------------------------------------------------------------------------------------

#[derive(Clone, Copy)]
enum Ev {
    Note(clap_event_note),
    Param(clap_event_param_value),
    Midi(clap_event_midi),
    Expr(clap_event_note_expression),
}

impl Ev {
    fn header(&self) -> *const clap_event_header {
        match self {
            Ev::Note(e) => &e.header,
            Ev::Param(e) => &e.header,
            Ev::Midi(e) => &e.header,
            Ev::Expr(e) => &e.header,
        }
    }
}

fn expression(t: u32, kind: i32, ch: i16, id: i32, value: f64) -> Ev {
    Ev::Expr(clap_event_note_expression {
        header: header::<clap_event_note_expression>(t, CLAP_EVENT_NOTE_EXPRESSION),
        expression_id: kind,
        note_id: id,
        port_index: 0,
        channel: ch,
        key: -1,
        value,
    })
}

fn header<T>(time: u32, kind: u16) -> clap_event_header {
    clap_event_header {
        size: size_of::<T>() as u32,
        time,
        space_id: CLAP_CORE_EVENT_SPACE_ID,
        type_: kind,
        flags: 0,
    }
}

fn note(kind: u16, t: u32, ch: i16, key: i16, id: i32, vel: f64) -> Ev {
    Ev::Note(clap_event_note {
        header: header::<clap_event_note>(t, kind),
        note_id: id,
        port_index: 0,
        channel: ch,
        key,
        velocity: vel,
    })
}
fn on(t: u32, ch: i16, key: i16, id: i32) -> Ev {
    note(CLAP_EVENT_NOTE_ON, t, ch, key, id, 100.0 / 127.0)
}
fn off(t: u32, ch: i16, key: i16, id: i32) -> Ev {
    note(CLAP_EVENT_NOTE_OFF, t, ch, key, id, 0.0)
}
fn param(t: u32, id: u32, ch: i16, value: f64) -> Ev {
    Ev::Param(clap_event_param_value {
        header: header::<clap_event_param_value>(t, CLAP_EVENT_PARAM_VALUE),
        param_id: id,
        cookie: core::ptr::null_mut(),
        note_id: -1,
        port_index: -1,
        channel: ch,
        key: -1,
        value,
    })
}
fn midi(t: u32, data: [u8; 3]) -> Ev {
    Ev::Midi(clap_event_midi {
        header: header::<clap_event_midi>(t, CLAP_EVENT_MIDI),
        port_index: 0,
        data,
    })
}

unsafe fn list<'a>(l: *const clap_input_events) -> &'a Vec<Ev> {
    unsafe { &*(*l).ctx.cast::<Vec<Ev>>() }
}
unsafe extern "C" fn in_size(l: *const clap_input_events) -> u32 {
    unsafe { list(l) }.len() as u32
}
unsafe extern "C" fn in_get(l: *const clap_input_events, i: u32) -> *const clap_event_header {
    unsafe { list(l) }.get(i as usize).map_or(core::ptr::null(), Ev::header)
}

const PARAM_TARGET_SPACE: u16 = 1000;

#[derive(Clone, Copy, Debug)]
struct ParamTargetEvent {
    time: u32,
    lane: u32,
    mode: u32,
    note_id: i32,
    port_index: i16,
    channel: i16,
    key: i16,
    value: f64,
}

#[derive(Default)]
struct Log {
    /// NOTE_ENDs: time, note id, channel, key.
    ends: Vec<(u32, i32, i16, i16)>,
    params: Vec<(u32, f64)>,
    /// `oscairn.param-target` events.
    param_targets: Vec<ParamTargetEvent>,
}

unsafe extern "C" fn out_push(l: *const clap_output_events, h: *const clap_event_header) -> bool {
    // (the host's own allocations are not the plugin's)
    let was = IN_AUDIO.with(|x| x.replace(false));
    let r = unsafe { log_event(l, h) };
    IN_AUDIO.with(|x| x.set(was));
    r
}

unsafe fn log_event(l: *const clap_output_events, h: *const clap_event_header) -> bool {
    let log = unsafe { &mut *(*l).ctx.cast::<Log>() };
    let h = unsafe { &*h };
    if h.space_id == CLAP_CORE_EVENT_SPACE_ID && h.type_ == CLAP_EVENT_NOTE_END {
        let n = unsafe { &*(h as *const clap_event_header).cast::<clap_event_note>() };
        log.ends.push((h.time, n.note_id, n.channel, n.key));
    } else if h.space_id == CLAP_CORE_EVENT_SPACE_ID && h.type_ == CLAP_EVENT_PARAM_VALUE {
        let p = unsafe { &*(h as *const clap_event_header).cast::<clap_event_param_value>() };
        log.params.push((p.param_id, p.value));
    } else if h.space_id == PARAM_TARGET_SPACE && h.type_ == OSCAIRN_EVENT_PARAM_TARGET as u16 {
        let t = unsafe { &*(h as *const clap_event_header).cast::<oscairn_event_param_target>() };
        log.param_targets.push(ParamTargetEvent {
            time: h.time,
            lane: t.lane,
            mode: t.mode,
            note_id: t.note_id,
            port_index: t.port_index,
            channel: t.channel,
            key: t.key,
            value: t.value,
        });
    }
    true
}

// ---- streams -------------------------------------------------------------------------------------

unsafe extern "C" fn write(s: *const clap_ostream, b: *const c_void, n: u64) -> i64 {
    let v = unsafe { &mut *(*s).ctx.cast::<Vec<u8>>() };
    let n = n.min(100); // a host that takes a little at a time
    v.extend_from_slice(unsafe { core::slice::from_raw_parts(b.cast::<u8>(), n as usize) });
    n as i64
}
unsafe extern "C" fn read(s: *const clap_istream, b: *mut c_void, n: u64) -> i64 {
    let (v, at) = unsafe { &mut *(*s).ctx.cast::<(Vec<u8>, usize)>() };
    let k = (v.len() - *at).min(n as usize).min(77);
    unsafe { core::ptr::copy_nonoverlapping(v.as_ptr().add(*at), b.cast::<u8>(), k) };
    *at += k;
    k as i64
}

// ---- the host and an instance ----------------------------------------------------------------------

unsafe extern "C" fn host_ext(_: *const clap_host, _: *const c_char) -> *const c_void {
    core::ptr::null()
}
unsafe extern "C" fn event_registry_query(_: *const clap_host, name: *const c_char, space_id: *mut u16) -> bool {
    if name.is_null() || space_id.is_null() {
        return false;
    }
    if unsafe { CStr::from_ptr(name) } == ids::OSCAIRN_EVENT_SPACE_PARAM_TARGET {
        unsafe { *space_id = PARAM_TARGET_SPACE };
        true
    } else {
        false
    }
}
static EVENT_REGISTRY: clap_host_event_registry = clap_host_event_registry {
    query: Some(event_registry_query),
};
unsafe extern "C" fn host_ext_param_target(_: *const clap_host, id: *const c_char) -> *const c_void {
    if !id.is_null() && unsafe { CStr::from_ptr(id) } == CLAP_EXT_EVENT_REGISTRY {
        (&EVENT_REGISTRY as *const clap_host_event_registry).cast()
    } else {
        core::ptr::null()
    }
}
unsafe extern "C" fn host_request(h: *const clap_host) {
    unsafe { &*(*h).host_data.cast::<AtomicU32>() }.fetch_add(1, Relaxed);
}
unsafe extern "C" fn host_nothing(_: *const clap_host) {}

struct Inst {
    p: *const clap_plugin,
    _host: Box<clap_host>,
    wakes: Box<AtomicU32>,
    steady: i64,
    /// Every bus's output so far (0 main, 1..=8 context buses), left and right.
    out: Vec<[Vec<f32>; 2]>,
    status: clap_process_status,
    log: Log,
    /// Number of stereo context output buses passed via `context_outputs` before each `process()`.
    context_buses: u32,
    /// The tempo the transport gives (none: no transport).
    tempo: Option<f64>,
}

impl Inst {
    fn new() -> Inst {
        Self::with_ext(host_ext)
    }

    fn new_with_param_target() -> Inst {
        Self::with_ext(host_ext_param_target)
    }

    fn with_ext(get_extension: unsafe extern "C" fn(*const clap_host, *const c_char) -> *const c_void) -> Inst {
        let wakes = Box::new(AtomicU32::new(0));
        let host = Box::new(clap_host {
            clap_version: CLAP_VERSION,
            host_data: (&*wakes as *const AtomicU32).cast_mut().cast(),
            name: c"test".as_ptr(),
            vendor: c"".as_ptr(),
            url: c"".as_ptr(),
            version: c"1".as_ptr(),
            get_extension: Some(get_extension),
            request_restart: Some(host_nothing),
            request_process: Some(host_request),
            request_callback: Some(host_nothing),
        });
        let p = unsafe {
            let f = clap_entry.get_factory.unwrap()(CLAP_PLUGIN_FACTORY_ID.as_ptr()).cast::<clap_plugin_factory>();
            let p = (*f).create_plugin.unwrap()(f, &*host, crate::PLUGIN_ID.as_ptr());
            assert!((*p).init.unwrap()(p));
            assert!((*p).activate.unwrap()(p, 48000.0, 1, 4096));
            assert!((*p).start_processing.unwrap()(p));
            p
        };
        Inst {
            p,
            _host: host,
            wakes,
            steady: 0,
            out: vec![[vec![], vec![]]; PORTS],
            status: 0,
            log: Log::default(),
            context_buses: 0,
            tempo: None,
        }
    }

    fn ext<T>(&self, id: &CStr) -> &'static T {
        let t = unsafe { (*self.p).get_extension.unwrap()(self.p, id.as_ptr()) };
        assert!(!t.is_null(), "{id:?}");
        unsafe { &*t.cast::<T>() }
    }
    fn contexts(&self) -> &'static oscairn_plugin_sound_contexts {
        self.ext(ids::OSCAIRN_EXT_SOUND_CONTEXTS)
    }
    fn snapshots(&self) -> &'static oscairn_plugin_sound_snapshots {
        self.ext(ids::OSCAIRN_EXT_SOUND_SNAPSHOTS)
    }
    fn budget(&self) -> &'static oscairn_plugin_voice_budget {
        self.ext(ids::OSCAIRN_EXT_VOICE_BUDGET)
    }

    /// One block of `frames`; the ports' buffers start filled with 123, as a host's may be.
    fn block(&mut self, frames: usize, events: Vec<Ev>) -> clap_process_status {
        self.block_at(self.steady, frames, events)
    }

    fn block_at(&mut self, steady: i64, frames: usize, events: Vec<Ev>) -> clap_process_status {
        let mut bufs: Vec<[Vec<f32>; 2]> = (0..PORTS).map(|_| [vec![123.0; frames], vec![123.0; frames]]).collect();
        let mut ptrs: Vec<[*mut f32; 2]> = bufs.iter_mut().map(|[l, r]| [l.as_mut_ptr(), r.as_mut_ptr()]).collect();
        let audio_out: Vec<clap_audio_buffer> = ptrs
            .iter_mut()
            .map(|c| clap_audio_buffer {
                data32: c.as_mut_ptr(),
                data64: core::ptr::null_mut(),
                channel_count: 2,
                latency: 0,
                constant_mask: 0,
            })
            .collect();
        let mut events = events;
        let input = clap_input_events {
            ctx: (&mut events as *mut Vec<Ev>).cast(),
            size: Some(in_size),
            get: Some(in_get),
        };
        let output = clap_output_events {
            ctx: (&mut self.log as *mut Log).cast(),
            try_push: Some(out_push),
        };
        let transport = self.tempo.map(|tempo| clap_event_transport {
            header: clap_event_header {
                size: core::mem::size_of::<clap_event_transport>() as u32,
                time: 0,
                space_id: CLAP_CORE_EVENT_SPACE_ID,
                type_: CLAP_EVENT_TRANSPORT,
                flags: 0,
            },
            flags: CLAP_TRANSPORT_HAS_TEMPO,
            song_pos_beats: 0,
            song_pos_seconds: 0,
            tempo,
            tempo_inc: 0.0,
            loop_start_beats: 0,
            loop_end_beats: 0,
            loop_start_seconds: 0,
            loop_end_seconds: 0,
            bar_start: 0,
            bar_number: 0,
            tsig_num: 4,
            tsig_denom: 4,
        });
        let pr = clap_process {
            steady_time: steady,
            frames_count: frames as u32,
            transport: transport.as_ref().map_or(core::ptr::null(), |t| t),
            audio_inputs: core::ptr::null(),
            audio_outputs: audio_out.as_ptr().cast_mut(),
            audio_inputs_count: 0,
            audio_outputs_count: 1,
            in_events: &input,
            out_events: &output,
        };
        if self.context_buses > 0 {
            let s = self.snapshots();
            audio(|| unsafe {
                s.context_outputs.unwrap()(self.p, audio_out[1..].as_ptr(), self.context_buses);
            });
        }
        self.status = audio(|| unsafe { (*self.p).process.unwrap()(self.p, &pr) });
        // the host reads its report after every block
        let b = self.budget();
        let mut notes = [oscairn_voice_budget_note::default(); 64];
        audio(|| unsafe {
            b.active_voices.unwrap()(self.p, &mut 0.0);
            b.notes.unwrap()(self.p, notes.as_mut_ptr(), 64);
        });
        for (o, b) in self.out.iter_mut().zip(bufs) {
            for (o, b) in o.iter_mut().zip(b) {
                o.extend(b);
            }
        }
        self.steady = steady + frames as i64;
        self.status
    }

    fn set_context_buses(&mut self, count: u32) {
        self.context_buses = count;
    }

    fn prepare(&self, name: &CStr, patch: &CStr) -> u32 {
        let mut msg = [0 as c_char; 128];
        let c = self.contexts();
        let id = unsafe {
            c.prepare.unwrap()(
                self.p,
                name.as_ptr(),
                core::ptr::null(),
                0,
                patch.as_ptr(),
                core::ptr::null(),
                msg.as_mut_ptr(),
                128,
            )
        };
        assert_ne!(id, u32::MAX, "{:?}", unsafe { CStr::from_ptr(msg.as_ptr()) });
        id
    }

    fn save(&self) -> Vec<u8> {
        let mut v = Vec::new();
        let s = clap_ostream {
            ctx: (&mut v as *mut Vec<u8>).cast(),
            write: Some(write),
        };
        let st: &clap_plugin_state = self.ext(CLAP_EXT_STATE);
        assert!(unsafe { st.save.unwrap()(self.p, &s) });
        v
    }

    fn load(&self, data: &[u8]) -> bool {
        let mut ctx = (data.to_vec(), 0usize);
        let s = clap_istream {
            ctx: (&mut ctx as *mut (Vec<u8>, usize)).cast(),
            read: Some(read),
        };
        let st: &clap_plugin_state = self.ext(CLAP_EXT_STATE);
        unsafe { st.load.unwrap()(self.p, &s) }
    }

    fn ended(&self, id: i32) -> usize {
        self.log.ends.iter().filter(|e| e.1 == id).count()
    }

    fn prepares(&self) -> u64 {
        unsafe { this(self.p) }.with_audio(|a| a.prepares).unwrap()
    }
}

impl Drop for Inst {
    fn drop(&mut self) {
        unsafe {
            (*self.p).stop_processing.unwrap()(self.p);
            (*self.p).deactivate.unwrap()(self.p);
            (*self.p).destroy.unwrap()(self.p);
        }
    }
}

fn peak(v: &[f32]) -> f32 {
    v.iter().fold(0.0, |m, x| m.max(x.abs()))
}

const LEAD: &CStr = c"fm-sound/1\nalgorithm=12 feedback=5\nop1.level=99 op2.level=80 op1.eg_time_release=60\n";

// ---- the tests -----------------------------------------------------------------------------------

#[test]
fn descriptor_and_every_required_callback() {
    unsafe {
        assert_eq!(clap_entry.clap_version.major, CLAP_VERSION.major);
        let f = clap_entry.get_factory.unwrap()(CLAP_PLUGIN_FACTORY_ID.as_ptr()).cast::<clap_plugin_factory>();
        assert_eq!((*f).get_plugin_count.unwrap()(f), 1);
        let d = &*(*f).get_plugin_descriptor.unwrap()(f, 0);
        assert_eq!(CStr::from_ptr(d.id), c"org.oscairn.fm");
        assert_eq!(CStr::from_ptr(d.name), c"Oscairn FM");
        assert_eq!(CStr::from_ptr(d.vendor), c"Oscairn");
        assert_eq!(CStr::from_ptr(d.version).to_str().unwrap(), env!("CARGO_PKG_VERSION"));
        assert!((*f).create_plugin.unwrap()(f, core::ptr::null(), c"org.oscairn.other".as_ptr()).is_null());
    }
    let a = Inst::new();
    let p = unsafe { &*a.p };
    assert!(p.init.is_some() && p.destroy.is_some() && p.activate.is_some() && p.deactivate.is_some());
    assert!(p.start_processing.is_some() && p.stop_processing.is_some() && p.reset.is_some());
    assert!(p.process.is_some() && p.get_extension.is_some() && p.on_main_thread.is_some());
    let ports: &clap_plugin_audio_ports = a.ext(CLAP_EXT_AUDIO_PORTS);
    assert!(ports.count.is_some() && ports.get.is_some());
    let (n_in, n_out) = unsafe { (ports.count.unwrap()(a.p, true), ports.count.unwrap()(a.p, false)) };
    assert_eq!((n_in, n_out), (0, 1));
    let mut info: clap_audio_port_info = unsafe { core::mem::zeroed() };
    assert!(unsafe { ports.get.unwrap()(a.p, 0, false, &mut info) });
    assert_eq!(
        (info.id, info.channel_count, info.flags == CLAP_AUDIO_PORT_IS_MAIN),
        (0, 2, true)
    );
    assert_eq!(unsafe { CStr::from_ptr(info.name.as_ptr()) }, c"Main");
    assert!(!unsafe { ports.get.unwrap()(a.p, 1, false, &mut info) });
    let act: &clap_plugin_audio_ports_activation = a.ext(CLAP_EXT_AUDIO_PORTS_ACTIVATION);
    assert!(act.can_activate_while_processing.is_some() && act.set_active.is_some());
    assert!(audio(|| unsafe { act.set_active.unwrap()(a.p, false, 0, true, 32) }));
    assert!(!audio(|| unsafe { act.set_active.unwrap()(a.p, false, 1, true, 32) }));
    let notes: &clap_plugin_note_ports = a.ext(CLAP_EXT_NOTE_PORTS);
    assert_eq!(
        unsafe { (notes.count.unwrap()(a.p, true), notes.count.unwrap()(a.p, false)) },
        (1, 0)
    );
    let params: &clap_plugin_params = a.ext(CLAP_EXT_PARAMS);
    assert!(
        params.count.is_some() && params.get_info.is_some() && params.get_value.is_some() && params.flush.is_some()
    );
    assert!(params.value_to_text.is_some() && params.text_to_value.is_some());
    // every parameter with info, a unique id, min <= default <= max; the bus role
    let n = unsafe { params.count.unwrap()(a.p) };
    assert_eq!(n as usize, PARAM_COUNT);
    let mut ids = std::collections::HashSet::new();
    let ui: &oscairn_plugin_ui = a.ext(ids::OSCAIRN_EXT_UI);
    for i in 0..n {
        let mut pi: clap_param_info = unsafe { core::mem::zeroed() };
        assert!(unsafe { params.get_info.unwrap()(a.p, i, &mut pi) });
        assert!(ids.insert(pi.id) && pi.min_value <= pi.default_value && pi.default_value <= pi.max_value);
        let mut v = f64::NAN;
        assert!(unsafe { params.get_value.unwrap()(a.p, pi.id, &mut v) } && v == pi.default_value);
        let mut h = oscairn_param_hint::default();
        assert!(unsafe { ui.param_hint.unwrap()(a.p, pi.id, &mut h) });
        assert_eq!(h.role == oscairn_role::OSCAIRN_ROLE_OUTPUT_BUS, pi.id == BUS_ID);
    }
    let mut t = [0 as c_char; 32];
    assert!(unsafe { params.value_to_text.unwrap()(a.p, BUS_ID, 3.0, t.as_mut_ptr(), 32) });
    assert_eq!(unsafe { CStr::from_ptr(t.as_ptr()) }, c"Bus 3");
    let mut v = 0.0;
    assert!(unsafe { params.text_to_value.unwrap()(a.p, 1042, c"7".as_ptr(), &mut v) } && v == 7.0);
    let st: &clap_plugin_state = a.ext(CLAP_EXT_STATE);
    assert!(st.save.is_some() && st.load.is_some());
    let c = a.contexts();
    assert!(
        c.capacity.is_some() && c.get.is_some() && c.prepare.is_some() && c.select.is_some() && c.discard.is_some()
    );
    assert_eq!(unsafe { c.capacity.unwrap()(a.p) }, 8);
    let s = a.snapshots();
    assert!(s.prepare.is_some() && s.ring_out.is_some() && s.choke_retiring.is_some());
    assert!(s.save_sound.is_some() && s.sound_values.is_some());
    assert!(s.context_bus_count.is_some() && s.context_outputs.is_some());
    assert_eq!(audio(|| unsafe { s.context_bus_count.unwrap()(a.p) }), 8);
    let s4: &oscairn_plugin_sound_snapshots = a.ext(ids::OSCAIRN_EXT_SOUND_SNAPSHOTS_DRAFT_4);
    assert!(core::ptr::eq(s, s4));
    let b = a.budget();
    assert!(b.honors_volume.is_some() && b.set_limits.is_some() && b.active_voices.is_some() && b.notes.is_some());
    let m: &oscairn_plugin_memory = a.ext(ids::OSCAIRN_EXT_MEMORY);
    assert!(m.estimate.is_some() && m.current.is_some());
    assert!(ui.param_hint.is_some());
}

// The FM operator view: the algorithm and feedback are the view's own, an operator's fields carry its number, and
// every algorithm gives its routing.
#[test]
fn the_operator_view_is_hinted() {
    let a = Inst::new();
    let ui: &oscairn_plugin_ui = a.ext(ids::OSCAIRN_EXT_UI);
    let hint = |id: u32| {
        let mut h = oscairn_param_hint::default();
        assert!(unsafe { ui.param_hint.unwrap()(a.p, id, &mut h) });
        (h.view, h.field, h.index)
    };
    assert_eq!(hint(30), (1, oscairn_field::OSCAIRN_FIELD_ALGORITHM, 0));
    assert_eq!(
        hint(1000 + 100 * 2 + 40 + 24),
        (1, oscairn_field::OSCAIRN_FIELD_OPERATOR_LEVEL, 3)
    );
    assert_eq!(
        hint(1000 + 100 * 7 + 40 + 21),
        (1, oscairn_field::OSCAIRN_FIELD_TIME_1 + 3, 8)
    );
    assert_eq!(
        hint(1000 + 40 + 7),
        (0, 0, 0),
        "an operator's form is no field of the view"
    );
    assert_eq!(hint(10000), (0, 0, 0));
    let mut r = oscairn_fm_algorithm::default();
    assert!(unsafe { ui.algorithm.unwrap()(a.p, 30, 12, &mut r) });
    assert_eq!((r.carriers, r.feedback_from, r.feedback_to), (0x93, 5, 3));
    assert!(
        !unsafe { ui.algorithm.unwrap()(a.p, 30, 89, &mut r) }
            && !unsafe { ui.algorithm.unwrap()(a.p, 31, 12, &mut r) }
    );
}

#[test]
fn a_note_through_the_shell_is_the_cores_render() {
    let sound = Sound::from_text(LEAD.to_str().unwrap()).unwrap();
    let mut a = Inst::new();
    let text = format!(
        "fm-state 1\nselected{}\nsound 0 bus 0 Default\n{}end\n",
        " 0".repeat(16),
        LEAD.to_str().unwrap()
    );
    assert!(a.load(text.as_bytes()));
    let mut e = Engine::new(48000.0);
    e.set_sound(0, &Prepared::new(&sound));
    let mut want = [vec![], vec![]];
    for b in 0..40 {
        let ev = match b {
            1 => vec![on(5, 0, 60, 7)],
            12 => vec![off(37, 0, 60, 7)],
            _ => vec![],
        };
        a.block(BLOCK, ev);
        let core: Vec<Event> = match b {
            1 => vec![Event {
                frame: 5,
                sound: 0,
                kind: Kind::On {
                    id: 0,
                    key: 60,
                    velocity: 100.0,
                },
            }],
            12 => vec![Event {
                frame: 37,
                sound: 0,
                kind: Kind::Off { id: 0 },
            }],
            _ => vec![],
        };
        let mut o = [[0.0; BLOCK]; 2];
        e.render_events::<Native>(&mut o, &core, &mut |_| {});
        want[0].extend(o[0]);
        want[1].extend(o[1]);
    }
    assert!(peak(&want[0]) > 0.01);
    for (got, want) in a.out[0].iter().zip(&want) {
        assert!(got.iter().zip(want).all(|(x, y)| x.to_bits() == y.to_bits()));
    }
    assert!(
        a.out[1..].iter().all(|p| p[0].iter().all(|&x| x == 123.0)),
        "inactive ports untouched"
    );
}

/// A key-on delay with tempo sync counts its note length at the transport's tempo: a quarter at
/// 240 starts the note 12,000 frames on; with no transport, at 120, it has not started by then.
#[test]
fn the_transports_tempo_times_a_synced_key_on_delay() {
    let text = format!(
        "fm-state 1\nselected{}\nsound 0 bus 0 Default\nfm-sound/1\nkey_on_delay_sync=1 key_on_delay_length=11\nend\n",
        " 0".repeat(16)
    );
    for (tempo, want) in [(Some(240.0), Some(12_001)), (None, None)] {
        let mut a = Inst::new();
        a.tempo = tempo;
        assert!(a.load(text.as_bytes()));
        a.block(BLOCK, vec![on(0, 0, 60, 1)]);
        for _ in 1..100 {
            a.block(BLOCK, vec![]);
        }
        assert_eq!(a.out[0][0].iter().position(|&x| x != 0.0), want, "{tempo:?}");
    }
}

#[test]
fn shared_sounds_play_on_their_own_bus_ports() {
    let mut a = Inst::new();
    let x = a.prepare(c"x", LEAD);
    let y = a.prepare(c"y", c"fm-sound/1\nalgorithm=1\nop1.level=99 op1.coarse=2\n");
    let c = a.contexts();
    assert!(unsafe { c.select.unwrap()(a.p, x, 1) && c.select.unwrap()(a.p, y, 2) });
    a.set_context_buses(2);
    // the host's one channel-addressed bus value for each, in the first block after the selects
    a.block(
        BLOCK,
        vec![
            param(0, BUS_ID, 1, 1.0),
            param(0, BUS_ID, 2, 2.0),
            on(3, 1, 60, 1),
            on(9, 2, 64, 2),
        ],
    );
    for _ in 0..8 {
        a.block(BLOCK, vec![]);
    }
    assert!(peak(&a.out[1][0]) > 0.01 && peak(&a.out[2][0]) > 0.01);
    assert_eq!((peak(&a.out[0][0]), peak(&a.out[0][1])), (0.0, 0.0), "main is silent");
    assert!(
        a.out[3..].iter().all(|p| p[0].iter().all(|&v| v == 123.0)),
        "other buses untouched"
    );
    // each bus is its sound alone: x's bus as an instance playing x on main
    let mut b = Inst::new();
    let text = format!(
        "fm-state 1\nselected{}\nsound 0 bus 0 Default\n{}end\n",
        " 0".repeat(16),
        LEAD.to_str().unwrap()
    );
    assert!(b.load(text.as_bytes()));
    b.block(BLOCK, vec![on(3, 0, 60, 1)]);
    for _ in 0..8 {
        b.block(BLOCK, vec![]);
    }
    assert!(a.out[1][0]
        .iter()
        .zip(&b.out[0][0])
        .all(|(p, q)| p.to_bits() == q.to_bits()));
    // bus > count falls back cleanly to main while bus <= count keeps routing to its context buffer
    a.set_context_buses(1);
    a.block(BLOCK, vec![]);
    assert!(peak(&a.out[0][0][9 * BLOCK..]) > 0.0, "bus 2 fell back to main");
    assert!(peak(&a.out[1][0][9 * BLOCK..]) > 0.0, "bus 1 still plays on bus 1");
    assert!(
        a.out[2][0][9 * BLOCK..].iter().all(|&v| v == 123.0),
        "bus 2 buffer untouched when count == 1"
    );
    // context_outputs is cleared after process(): omitting it on the next block falls back to main
    a.set_context_buses(0);
    a.block(BLOCK, vec![]);
    assert!(peak(&a.out[0][0][10 * BLOCK..]) > 0.0, "both fell back to main");
    assert!(
        a.out[1][0][10 * BLOCK..].iter().all(|&v| v == 123.0),
        "bus 1 buffer untouched without context_outputs"
    );
    // explicit (null, 0) also falls back cleanly to main
    let s = a.snapshots();
    audio(|| unsafe { s.context_outputs.unwrap()(a.p, core::ptr::null(), 0) });
    a.block(BLOCK, vec![]);
    assert!(peak(&a.out[0][0][11 * BLOCK..]) > 0.0, "(null, 0) fell back to main");
    let mut info = oscairn_sound_context_info {
        id: 0,
        name: [0; 64],
        selected_channels: 0,
        active_voices: 0,
        idle: false,
    };
    assert!(
        unsafe { c.get.unwrap()(a.p, 1, &mut info) } && info.selected_channels == 1 << 1 && info.active_voices == 1
    );
}

/// Each controller reaches the sound its channel selects and no other: expression (CC 11) and a
/// note's volume expression silence what they address, while the other channel's sound plays the
/// same bits as without them; the other controllers and pressure leave a sound without routes as
/// it was.
#[test]
fn controllers_reach_their_channels_sound_only() {
    let run = |events: Vec<Ev>| {
        let mut a = Inst::new();
        let x = a.prepare(c"x", LEAD);
        let y = a.prepare(c"y", c"fm-sound/1\nalgorithm=1\nop1.level=99 op1.coarse=2\n");
        let c = a.contexts();
        assert!(unsafe { c.select.unwrap()(a.p, x, 1) && c.select.unwrap()(a.p, y, 2) });
        a.set_context_buses(2);
        let first = vec![
            param(0, BUS_ID, 1, 1.0),
            param(0, BUS_ID, 2, 2.0),
            on(0, 1, 60, 1),
            on(0, 2, 64, 2),
        ];
        a.block(BLOCK, first);
        a.block(BLOCK, events);
        for _ in 0..4 {
            a.block(BLOCK, vec![]);
        }
        a
    };
    let bits = |v: &[f32]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
    let plain = run(vec![]);
    let tail = |a: &Inst, port: usize| a.out[port][0][3 * BLOCK..].to_vec();
    assert!(peak(&tail(&plain, 1)) > 0.01 && peak(&tail(&plain, 2)) > 0.01);
    for events in [
        vec![midi(0, [0xb1, 11, 0])],
        vec![expression(0, CLAP_NOTE_EXPRESSION_VOLUME, 1, 1, 0.0)],
        vec![expression(0, CLAP_NOTE_EXPRESSION_VOLUME, -1, 1, 0.0)],
    ] {
        let a = run(events);
        assert_eq!(peak(&tail(&a, 1)), 0.0, "channel 1's sound silenced");
        assert_eq!(
            bits(&a.out[2][0]),
            bits(&plain.out[2][0]),
            "channel 2's sound untouched"
        );
    }
    let others = vec![
        midi(0, [0xb1, 1, 100]),
        midi(0, [0xb1, 2, 100]),
        midi(0, [0xb1, 4, 100]),
        midi(0, [0xb1, 67, 127]),
        midi(0, [0xd1, 90, 0]),
        midi(0, [0xa1, 60, 90]),
        expression(0, CLAP_NOTE_EXPRESSION_PRESSURE, 1, -1, 0.5),
    ];
    let a = run(others);
    assert_eq!(bits(&a.out[1][0]), bits(&plain.out[1][0]));
}

#[test]
fn snapshot_save_and_prepare_round_trip() {
    let mut a = Inst::new();
    let x = a.prepare(c"lead", LEAD);
    let s = a.snapshots();
    let mut v = Vec::new();
    let out = clap_ostream {
        ctx: (&mut v as *mut Vec<u8>).cast(),
        write: Some(write),
    };
    assert!(unsafe { s.save_sound.unwrap()(a.p, x, &out) });
    let mut ctx = (v.clone(), 0usize);
    let input = clap_istream {
        ctx: (&mut ctx as *mut (Vec<u8>, usize)).cast(),
        read: Some(read),
    };
    let mut sel = [0u32; 16];
    let mut msg = [0 as c_char; 128];
    assert!(unsafe { s.prepare.unwrap()(a.p, &input, sel.as_mut_ptr(), msg.as_mut_ptr(), 128) });
    let y = sel[0];
    assert!(sel.iter().all(|&i| i == y) && y != x);
    let values = |id| {
        let mut out: Vec<_> = (0..PARAM_COUNT)
            .map(|_| oscairn_sound_parameter { id: 0, value: 0.0 })
            .collect();
        let n = unsafe { s.sound_values.unwrap()(a.p, id, out.as_mut_ptr(), PARAM_COUNT as u32) };
        assert_eq!(n as usize, PARAM_COUNT);
        out.iter().map(|p| (p.id, p.value)).collect::<Vec<_>>()
    };
    assert_eq!(values(x), values(y));
    // selected, a sound's values are not offered; its own saved text is the same
    let c = a.contexts();
    assert!(unsafe { c.select.unwrap()(a.p, y, 4) });
    a.block(BLOCK, vec![]);
    assert_eq!(unsafe { s.sound_values.unwrap()(a.p, y, core::ptr::null_mut(), 0) }, 0);
    // the default sound is never discarded, a selected one not while selected
    assert!(!unsafe { c.discard.unwrap()(a.p, 0) } && !unsafe { c.discard.unwrap()(a.p, y) });
    assert!(unsafe { c.discard.unwrap()(a.p, x) });
}

#[test]
fn prepare_refuses_break_points_out_of_order() {
    let a = Inst::new();
    let c = a.contexts();
    // the ids of cutoff_break1 to 4 are 126 to 129, their defaults 36, 48, 60 and 72
    let prepare = |values: &[(u32, f64)]| {
        let values: Vec<_> = values
            .iter()
            .map(|&(id, value)| oscairn_sound_parameter { id, value })
            .collect();
        let mut msg = [0 as c_char; 128];
        let id = unsafe {
            c.prepare.unwrap()(
                a.p,
                c"breaks".as_ptr(),
                values.as_ptr(),
                values.len() as u32,
                core::ptr::null(),
                core::ptr::null(),
                msg.as_mut_ptr(),
                128,
            )
        };
        (id, unsafe { CStr::from_ptr(msg.as_ptr()) }.to_owned())
    };
    for bad in [&[(126, 60.0)][..], &[(126, 48.0)], &[(129, 60.0)]] {
        let (id, why) = prepare(bad);
        assert_eq!(id, u32::MAX, "{bad:?}");
        assert_eq!(why.as_c_str(), c"cutoff break points not ascending");
    }
    // only the final values count: on the way these are out of order
    let (id, why) = prepare(&[(126, 60.0), (127, 61.0), (128, 62.0)]);
    assert_ne!(id, u32::MAX, "{why:?}");
    let saved = a.save();
    let b = Inst::new();
    assert!(b.load(&saved));
    assert_eq!(b.save(), saved);
}

#[test]
fn state_round_trip_and_a_load_owes_its_note_ends() {
    let mut a = Inst::new();
    let x = a.prepare(c"lead", LEAD);
    let c = a.contexts();
    assert!(unsafe { c.select.unwrap()(a.p, x, 3) });
    a.block(
        BLOCK,
        vec![param(0, BUS_ID, 3, 4.0), param(0, 1042, 3, 5.0), on(0, 3, 62, 11)],
    );
    let saved = a.save();
    let b = Inst::new();
    assert!(b.load(&saved));
    assert_eq!(b.save(), saved);
    assert!(std::str::from_utf8(&saved).unwrap().contains("op1.coarse=5"));
    // a load while a note sounds: the note's end goes out in the next block, which the plugin asks for
    let wakes = a.wakes.load(Relaxed);
    assert!(a.load(&b.save()));
    assert!(a.wakes.load(Relaxed) > wakes);
    a.block(BLOCK, vec![]);
    assert_eq!(a.ended(11), 1);
    assert!(!a.load(b"fm-state 1\nselected 0\n"));
    // a state under another plugin's format header is refused
    let foreign = [b"other-state".as_slice(), &saved[b"fm-state".len()..]].concat();
    assert!(!b.load(&foreign));
}

fn until_ended(a: &mut Inst, id: i32) {
    for _ in 0..2000 {
        if a.ended(id) > 0 {
            break;
        }
        a.block(BLOCK, vec![]);
    }
    a.block(BLOCK, vec![]);
}

#[test]
fn sleeps_after_the_release_ends() {
    let mut a = Inst::new();
    assert_eq!(a.block(BLOCK, vec![on(0, 0, 60, 1)]), CLAP_PROCESS_CONTINUE);
    assert_eq!(a.block(BLOCK, vec![off(0, 0, 60, 1)]), CLAP_PROCESS_CONTINUE);
    until_ended(&mut a, 1);
    assert_eq!(a.ended(1), 1);
    let from = a.out[0][0].len();
    for _ in 0..4 {
        assert_eq!(a.block(BLOCK, vec![]), CLAP_PROCESS_SLEEP);
    }
    assert_eq!(
        (peak(&a.out[0][0][from..]), peak(&a.out[0][1][from..])),
        (0.0, 0.0),
        "the 123s were cleared"
    );
}

#[test]
fn a_note_after_sleep_is_the_same_note() {
    // a: the idle blocks are called and sleep; b: the host skips them (its steady time counts on)
    let (mut a, mut b) = (Inst::new(), Inst::new());
    for _ in 0..10 {
        assert_eq!(a.block(BLOCK, vec![]), CLAP_PROCESS_SLEEP);
    }
    b.steady = 10 * BLOCK as i64;
    let from = a.out[0][0].len();
    for x in [&mut a, &mut b] {
        x.block(BLOCK, vec![on(5, 0, 60, 1)]);
        x.block(BLOCK, vec![off(0, 0, 60, 1)]);
        for _ in 0..40 {
            x.block(BLOCK, vec![]);
        }
    }
    assert!(peak(&a.out[0][0][from..]) > 0.01);
    for c in 0..2 {
        assert!(a.out[0][c][from..]
            .iter()
            .zip(&b.out[0][c])
            .all(|(p, q)| p.to_bits() == q.to_bits()));
    }
}

#[test]
fn a_selection_on_a_sleeping_plugin_is_applied_by_the_next_block() {
    let mut a = Inst::new();
    assert_eq!(a.block(BLOCK, vec![]), CLAP_PROCESS_SLEEP);
    let x = a.prepare(c"x", LEAD);
    let c = a.contexts();
    assert!(unsafe { c.select.unwrap()(a.p, x, 3) });
    // the host calls after an accepted select: it applies, nothing is left queued, nothing renders
    assert_eq!(a.block(BLOCK, vec![]), CLAP_PROCESS_SLEEP);
    let mut info = oscairn_sound_context_info {
        id: 0,
        name: [0; 64],
        selected_channels: 0,
        active_voices: 0,
        idle: true,
    };
    assert!(unsafe { c.get.unwrap()(a.p, 1, &mut info) } && info.selected_channels == 1 << 3 && !info.idle);
}

#[test]
fn selecting_two_distinct_patches_while_idle_emits_operator_and_envelope_param_values() {
    let mut a = Inst::new();
    assert_eq!(a.block(BLOCK, vec![]), CLAP_PROCESS_SLEEP);
    let patch_a = c"fm-sound/1\nalgorithm=5\nop1.level=77 op1.coarse=3 op1.eg_time_attack=12 op1.eg_level_attack=88\nop2.level=44 op2.coarse=7 op2.eg_time_attack=25 op2.eg_level_attack=66\nop8.level=10\n";
    let patch_b = c"fm-sound/1\nalgorithm=19\nop1.level=33 op1.coarse=9 op1.eg_time_attack=41 op1.eg_level_attack=55\nop2.level=91 op2.coarse=2 op2.eg_time_attack=63 op2.eg_level_attack=92\nop8.level=60\n";
    let id_a = a.prepare(c"patch_a", patch_a);
    let id_b = a.prepare(c"patch_b", patch_b);
    let c = a.contexts();
    let params: &clap_plugin_params = a.ext(CLAP_EXT_PARAMS);
    let get = |a: &Inst, id: u32| -> f64 {
        let mut v = -1.0;
        assert!(unsafe { params.get_value.unwrap()(a.p, id, &mut v) });
        v
    };

    // Switch to patch A while idle (no input events): must emit PARAM_VALUE even though the block sleeps.
    a.log.params.clear();
    assert!(unsafe { c.select.unwrap()(a.p, id_a, -1) });
    assert_eq!(a.block(BLOCK, vec![]), CLAP_PROCESS_SLEEP);
    let expected_a = [
        (30, 5.0),    // algorithm
        (1064, 77.0), // op1.level
        (1042, 3.0),  // op1.coarse
        (1058, 12.0), // op1.eg_time_attack
        (1054, 88.0), // op1.eg_level_attack
        (1164, 44.0), // op2.level
        (1142, 7.0),  // op2.coarse
        (1158, 25.0), // op2.eg_time_attack
        (1154, 66.0), // op2.eg_level_attack
        (1764, 10.0), // op8.level
    ];
    for (id, want) in expected_a {
        assert!(
            a.log.params.contains(&(id, want)),
            "patch A: expected emitted PARAM_VALUE ({id}, {want}), got {:?}",
            a.log.params.iter().filter(|(p, _)| *p == id).collect::<Vec<_>>()
        );
        assert_eq!(get(&a, id), want, "patch A: get_value({id})");
    }

    // Switch to patch B while still idle: must emit PARAM_VALUE for every changed operator & envelope param.
    a.log.params.clear();
    assert!(unsafe { c.select.unwrap()(a.p, id_b, -1) });
    assert_eq!(a.block(BLOCK, vec![]), CLAP_PROCESS_SLEEP);
    let expected_b = [
        (30, 19.0),
        (1064, 33.0),
        (1042, 9.0),
        (1058, 41.0),
        (1054, 55.0),
        (1164, 91.0),
        (1142, 2.0),
        (1158, 63.0),
        (1154, 92.0),
        (1764, 60.0),
    ];
    for ((id, want_b), (_, want_a)) in expected_b.into_iter().zip(expected_a) {
        assert_ne!(want_a, want_b);
        assert!(
            a.log.params.contains(&(id, want_b)),
            "patch B: expected emitted PARAM_VALUE ({id}, {want_b}), got {:?}",
            a.log.params.iter().filter(|(p, _)| *p == id).collect::<Vec<_>>()
        );
        assert_eq!(get(&a, id), want_b, "patch B: get_value({id})");
    }
}

#[test]
fn a_state_load_asks_for_a_block() {
    let mut a = Inst::new();
    a.block(BLOCK, vec![]);
    let wakes = a.wakes.load(Relaxed);
    assert!(a.load(&a.save()));
    assert!(a.wakes.load(Relaxed) > wakes);
}

#[test]
fn a_lowered_voice_limit_gives_voices_up_in_order() {
    let mut a = Inst::new();
    let keys = [48, 52, 55, 60, 64, 67, 72, 76];
    a.block(BLOCK, keys.iter().map(|&k| on(0, 0, k, i32::from(k))).collect());
    // the two lowest keys released: they go first
    a.block(BLOCK, vec![off(0, 0, 48, 48), off(0, 0, 52, 52)]);
    let b = a.budget();
    let all = oscairn_voice_budget_context {
        context: OSCAIRN_VOICE_BUDGET_SELECTED,
        limit: 0,
        reserve: 0,
        priority: 0,
        flags: 0,
    };
    audio(|| unsafe { b.set_limits.unwrap()(a.p, 4, &all, 1) });
    for _ in 0..4 {
        a.block(BLOCK, vec![]);
    }
    let mut cost = 0.0;
    assert_eq!(audio(|| unsafe { b.active_voices.unwrap()(a.p, &mut cost) }), 4);
    assert!(cost > 0.0);
    assert_eq!((a.ended(48), a.ended(52)), (1, 1), "released first");
    let mut notes = [oscairn_voice_budget_note::default(); 16];
    let n = audio(|| unsafe { b.notes.unwrap()(a.p, notes.as_mut_ptr(), 16) });
    assert_eq!(n, 4);
    assert!(notes[..4].iter().all(|n| n.loudness > 0.0 && n.voices == 1));
    assert_eq!(a.log.ends.len(), 4);
}

#[test]
fn both_voice_budget_ids_answer_with_the_importance_report() {
    let a = Inst::new();
    let one: &oscairn_plugin_voice_budget = a.ext(ids::OSCAIRN_EXT_VOICE_BUDGET);
    let two: &oscairn_plugin_voice_budget = a.ext(ids::OSCAIRN_EXT_VOICE_BUDGET_DRAFT_2);
    assert!(core::ptr::eq(one, two) && two.importance.is_some());
}

#[test]
fn a_limit_lowered_after_the_report_gives_up_the_voices_listed_first() {
    let mut a = Inst::new();
    let keys = [48i16, 52, 55, 60, 64, 67, 72, 76];
    let vel = |k: i16| f64::from(k) / 127.0;
    a.block(
        BLOCK,
        keys.iter()
            .map(|&k| note(CLAP_EVENT_NOTE_ON, 0, 0, k, i32::from(k), vel(k)))
            .collect(),
    );
    for _ in 0..20 {
        a.block(BLOCK, vec![]);
    }
    a.block(BLOCK, vec![off(0, 0, 76, 76)]);
    let b = a.budget();
    let mut lists = [oscairn_voice_budget_importance::default(); 4];
    assert_eq!(
        audio(|| unsafe { b.importance.unwrap()(a.p, lists.as_mut_ptr(), 4) }),
        1
    );
    let l = &lists[0];
    let s = unsafe { this(a.p) };
    let context = s.slots[s.selected(0)].id.load(Relaxed);
    assert_eq!((l.context, l.voices, l.count, l.weight), (context, 8, 8, 8.0));
    let least = &l.least[..8];
    assert!(
        least[0].tier == 0 && least[1..].iter().all(|x| x.tier == 2),
        "the released note first"
    );
    assert!(least.iter().all(|x| x.flags == 0
        && x.age_ms >= 50
        && x.age_ms < 100
        && x.level_db > -60.0
        && x.level_db <= 0.0
        && x.weight == 1.0));
    // the listed voices' notes, by their level (notes reports each one's), the first played first
    let mut notes = [oscairn_voice_budget_note::default(); 16];
    let n = audio(|| unsafe { b.notes.unwrap()(a.p, notes.as_mut_ptr(), 16) }) as usize;
    let mut left: Vec<_> = notes[..n].to_vec();
    let listed: Vec<i32> = least
        .iter()
        .map(|x| {
            let i = left
                .iter()
                .position(|n| (20.0 * f64::from(n.loudness).log10() - f64::from(x.level_db)).abs() < 1e-3)
                .expect("a note at the listed level");
            left.remove(i).note_id
        })
        .collect();
    assert_eq!(listed[0], 76);
    // the instance's limit lowered by three: exactly the first three listed end
    let all = oscairn_voice_budget_context {
        context: OSCAIRN_VOICE_BUDGET_SELECTED,
        limit: 0,
        reserve: 0,
        priority: 0,
        flags: 0,
    };
    audio(|| unsafe { b.set_limits.unwrap()(a.p, 5, &all, 1) });
    for _ in 0..4 {
        a.block(BLOCK, vec![]);
    }
    let mut ended: Vec<i32> = a.log.ends.iter().map(|e| e.1).collect();
    ended.sort();
    let mut want = listed[..3].to_vec();
    want.sort();
    assert_eq!(ended, want);
}

#[test]
fn the_selected_sounds_limit_reaches_a_sound_selected_after_it() {
    let mut a = Inst::new();
    let b = a.budget();
    let selected = oscairn_voice_budget_context {
        context: OSCAIRN_VOICE_BUDGET_SELECTED,
        limit: 2,
        reserve: 0,
        priority: 0,
        flags: 0,
    };
    audio(|| unsafe { b.set_limits.unwrap()(a.p, 16, &selected, 1) });
    // (a note on channel 0, so the block runs and the limits are made before the selection)
    a.block(BLOCK, vec![on(0, 0, 60, 60)]);
    let x = a.prepare(c"x", LEAD);
    assert!(unsafe { a.contexts().select.unwrap()(a.p, x, 1) });
    a.block(BLOCK, [48, 52, 55].iter().map(|&k| on(0, 1, k, i32::from(k))).collect());
    for _ in 0..4 {
        a.block(BLOCK, vec![]);
    }
    // two of the new sound's three and channel 0's note
    assert_eq!(audio(|| unsafe { b.active_voices.unwrap()(a.p, &mut 0.0) }), 3);
}

#[test]
fn a_blocks_parameter_events_prepare_a_sound_once() {
    let mut a = Inst::new();
    a.block(BLOCK, vec![on(0, 0, 60, 1)]);
    let before = a.prepares();
    a.block(BLOCK, (0..100).map(|i| param(i, 1043, 0, f64::from(i % 50))).collect());
    assert_eq!(a.prepares() - before, 1);
    let mut v = 0.0;
    let params: &clap_plugin_params = a.ext(CLAP_EXT_PARAMS);
    assert!(
        unsafe { params.get_value.unwrap()(a.p, 1043, &mut v) } && v == 49.0,
        "the last value"
    );
    // a longer block prepares once a stretch of 128 frames
    a.block(
        4 * BLOCK,
        (0..4 * BLOCK as u32)
            .map(|i| param(i, 1043, 0, f64::from(i % 20)))
            .collect(),
    );
    assert_eq!(a.prepares() - before, 5);
}

#[test]
fn midi_pedal_bend_and_all_notes_off() {
    let mut a = Inst::new();
    // MIDI note on, the pedal down, the key up: the note is held
    a.block(
        BLOCK,
        vec![
            midi(0, [0x90, 60, 100]),
            midi(1, [0xb0, 64, 127]),
            midi(2, [0x80, 60, 0]),
            midi(3, [0xe0, 0, 80]),
        ],
    );
    for _ in 0..20 {
        a.block(BLOCK, vec![]);
    }
    assert_eq!(a.ended(-1), 0, "the pedal holds it");
    // CC 120 cuts every note of the channel (a short fade)
    a.block(BLOCK, vec![midi(0, [0x90, 64, 90]), midi(1, [0xb0, 120, 0])]);
    a.block(BLOCK, vec![]);
    assert_eq!(a.ended(-1), 2);
    // a NOTE_CHOKE by id; a note on a key out of range ends at once
    a.block(
        BLOCK,
        vec![
            on(0, 0, 60, 5),
            note(CLAP_EVENT_NOTE_CHOKE, 4, -1, -1, 5, 0.0),
            on(5, 0, 200, 6),
        ],
    );
    a.block(BLOCK, vec![]);
    assert_eq!((a.ended(5), a.ended(6)), (1, 1));
}

#[test]
fn wildcard_choke_and_cc120_cc123_release_sustained_notes() {
    let cases: [(&str, Ev); 3] = [
        ("wildcard NOTE_CHOKE", note(CLAP_EVENT_NOTE_CHOKE, 0, -1, -1, -1, 0.0)),
        ("CC 120 All Sound Off", midi(0, [0xb0, 120, 0])),
        ("CC 123 All Notes Off", midi(0, [0xb0, 123, 0])),
    ];
    for (label, panic_ev) in cases {
        let mut a = Inst::new();
        // Hold sustain pedal, play key 60 and release it under sustain, keep key 64 held.
        a.block(
            BLOCK,
            vec![
                midi(0, [0xb0, 64, 127]),
                on(1, 0, 60, 10),
                on(2, 0, 64, 11),
                off(4, 0, 60, 10),
            ],
        );
        for _ in 0..20 {
            a.block(BLOCK, vec![]);
        }
        assert_eq!((a.ended(10), a.ended(11)), (0, 0), "{label}: sustain holds both notes");
        a.block(BLOCK, vec![panic_ev]);
        for _ in 0..2000 {
            if a.ended(10) > 0 && a.ended(11) > 0 {
                break;
            }
            a.block(BLOCK, vec![]);
        }
        assert_eq!(
            (a.ended(10), a.ended(11)),
            (1, 1),
            "{label}: must release both sustained and held notes"
        );
    }
}

#[test]
fn reset_ends_everything_silently() {
    let mut a = Inst::new();
    a.block(BLOCK, vec![on(0, 0, 60, 1), on(0, 0, 64, 2)]);
    audio(|| unsafe { (*a.p).reset.unwrap()(a.p) });
    assert_eq!(a.block(BLOCK, vec![]), CLAP_PROCESS_SLEEP);
    assert_eq!(a.log.ends.len(), 0);
    a.block(BLOCK, vec![on(0, 0, 60, 3)]);
    assert!(peak(&a.out[0][0][2 * BLOCK..]) > 0.0);
}

/// What each saved state in `tests/states/<version>/` sets from the defaults: (parameter id, value).
const SAVED_STATES: [(&str, &[(u16, i16)]); 3] = [
    ("default", &[]),
    ("lead", &[(30, 12), (31, 5), (1042, 5), (1064, 99), (1164, 80)]),
    (
        "mixed",
        &[
            (30, 40),
            (31, 3),
            (22, 2),
            (27, 40),
            (200, 0),
            (1243, 50),
            (1264, 70),
            (1064, 90),
        ],
    ),
];

/// A note on channel 0 through the plugin, after `first` in block 0.
fn rendered(mut a: Inst, first: Vec<Ev>) -> Vec<f32> {
    a.block(BLOCK, first);
    for b in 1..40 {
        let ev = match b {
            1 => vec![on(5, 0, 60, 7)],
            12 => vec![off(37, 0, 60, 7)],
            _ => vec![],
        };
        a.block(BLOCK, ev);
    }
    a.out.swap_remove(0).into_iter().flatten().collect()
}

/// Every state saved by an older release (docs: tests/states/README.md) opens with this build, reads
/// back the parameters it was saved with, writes back the same text, and renders as those
/// parameters set on a fresh instance do.
#[test]
fn saved_states_of_every_covered_version_open() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/states");
    let mut opened = 0;
    for dir in std::fs::read_dir(&root).unwrap() {
        let dir = dir.unwrap().path();
        if !dir.is_dir() {
            continue;
        }
        for (name, params) in SAVED_STATES {
            let file = dir.join(format!("{name}.state"));
            let bytes = std::fs::read(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
            let text = std::str::from_utf8(&bytes).unwrap();
            let what = file.display().to_string();
            let st = crate::state::read(text).unwrap_or_else(|e| panic!("{what}: {e}"));
            let mut want = Sound::default();
            for &(id, v) in params {
                want.set(id, v).unwrap();
            }
            assert!(
                st.sounds[0].as_ref().unwrap().sound == want,
                "{what}: parameters read back"
            );
            assert_eq!(
                crate::state::write(&st).unwrap(),
                bytes,
                "{what}: written back as it was"
            );
            let a = Inst::new();
            assert!(a.load(&bytes), "{what}: the plugin opens it");
            let got = rendered(a, vec![]);
            let set = params.iter().map(|&(id, v)| param(0, id.into(), 0, v.into())).collect();
            let expect = rendered(Inst::new(), set);
            assert!(peak(&got) > 0.01, "{what}: sounds");
            let worst = got.iter().zip(&expect).fold(0.0f32, |m, (x, y)| m.max((x - y).abs()));
            assert!(
                worst <= 1e-3 * peak(&expect),
                "{what}: renders as its parameters do ({worst})"
            );
            opened += 1;
        }
    }
    assert!(opened >= SAVED_STATES.len(), "no saved states found");
}

#[test]
fn activate_rejects_non_finite_and_non_positive_rates() {
    let factory = unsafe {
        assert!((clap_entry.init.unwrap())(c"".as_ptr()));
        (clap_entry.get_factory.unwrap())(CLAP_PLUGIN_FACTORY_ID.as_ptr()) as *const clap_plugin_factory
    };
    let host = clap_host {
        clap_version: CLAP_VERSION,
        host_data: core::ptr::null_mut(),
        name: c"t".as_ptr(),
        vendor: c"t".as_ptr(),
        url: c"".as_ptr(),
        version: c"0".as_ptr(),
        get_extension: None,
        request_restart: None,
        request_process: None,
        request_callback: None,
    };
    unsafe {
        let p = ((*factory).create_plugin.unwrap())(factory, &host, c"org.oscairn.fm".as_ptr());
        assert!(!p.is_null());
        assert!(((*p).init.unwrap())(p));
        let act = (*p).activate.unwrap();
        for bad in [0.0, -48_000.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e-40, 1e40] {
            assert!(!act(p, bad, 1, 256), "should reject rate={bad}");
        }
        for good in [44_100.0, 48_000.0, 88_200.0, 96_000.0, 192_000.0] {
            assert!(act(p, good, 1, 256), "should accept rate={good}");
            ((*p).deactivate.unwrap())(p);
        }
        assert!(act(p, 48_000.0, 1, 256));
        ((*p).deactivate.unwrap())(p);
        ((*p).destroy.unwrap())(p);
    }
}

#[test]
fn non_finite_note_on_velocity_renders_finite_audio() {
    let a = Inst::new();
    let out = rendered(
        a,
        vec![
            note(CLAP_EVENT_NOTE_ON, 0, 0, 60, 1, f64::NAN),
            note(CLAP_EVENT_NOTE_ON, 0, 0, 64, 2, f64::INFINITY),
            note(CLAP_EVENT_NOTE_ON, 0, 0, 67, 3, f64::NEG_INFINITY),
        ],
    );
    assert!(
        out.iter().all(|x| x.is_finite()),
        "non-finite sample from NaN/Inf velocity"
    );
}

#[test]
fn param_target_lanes_lists_sound_lfo() {
    let a = Inst::new_with_param_target();
    let lanes: &oscairn_plugin_param_target_lanes = a.ext(ids::OSCAIRN_EXT_PARAM_TARGET_LANES);
    assert_eq!(unsafe { lanes.count.unwrap()(a.p) }, 1);
    let mut info = oscairn_param_target_lane_info {
        lane: u32::MAX,
        name: [0; 256],
    };
    assert!(unsafe { lanes.get.unwrap()(a.p, 0, &mut info) });
    assert_eq!(info.lane, 0);
    let name = unsafe { CStr::from_ptr(info.name.as_ptr()) }.to_str().unwrap();
    assert_eq!(name, "Sound LFO");
    assert!(!unsafe { lanes.get.unwrap()(a.p, 1, &mut info) });
    assert!(!unsafe { lanes.get.unwrap()(a.p, 0, core::ptr::null_mut()) });
}

#[test]
fn sound_lfo_control_output_silent_without_event_registry() {
    let mut a = Inst::new();
    let p = fm_core::params::PARAMS
        .iter()
        .find(|p| p.name == "slfo_speed")
        .unwrap()
        .id;
    assert_eq!(
        a.block(BLOCK, vec![param(0, u32::from(p), 0, 55.0), on(0, 0, 60, 1)]),
        CLAP_PROCESS_CONTINUE
    );
    for _ in 0..8 {
        a.block(BLOCK, vec![]);
    }
    assert!(
        a.log.param_targets.is_empty(),
        "must not emit oscairn.param-target without CLAP_EXT_EVENT_REGISTRY"
    );
}

#[test]
fn sound_lfo_control_output_tracks_wave_speed_range_and_idle() {
    let id_of = |name: &str| u32::from(fm_core::params::PARAMS.iter().find(|p| p.name == name).expect(name).id);
    let slfo_wave = id_of("slfo_wave");
    let slfo_speed = id_of("slfo_speed");
    let slfo_reset = id_of("slfo_key_on_reset");
    let slfo_dest1 = id_of("slfo_dest1");
    let slfo_depth1 = id_of("slfo_depth1");
    let op1_rel = u32::from(
        fm_core::params::PARAMS
            .iter()
            .find(|p| p.op == Some(0) && p.name == "eg_time_release")
            .expect("op1 eg_time_release")
            .id,
    );

    // 1. Idle before any note: sleeps and emits nothing.
    let mut a = Inst::new_with_param_target();
    assert_eq!(a.block(BLOCK, vec![]), CLAP_PROCESS_SLEEP);
    assert!(a.log.param_targets.is_empty());

    // 2. Bipolar triangle wave (wave=0) with an effect-only destination (dest=12, not 70..=78)
    //    and fast release so we can also verify idle transition.
    let setup = vec![
        param(0, slfo_wave, 0, 0.0),
        param(0, slfo_speed, 0, 58.0),
        param(0, slfo_reset, 0, 1.0),
        param(0, slfo_dest1, 0, 12.0),
        param(0, slfo_depth1, 0, 64.0),
        param(0, op1_rel, 0, 99.0),
        on(0, 0, 60, 1),
    ];
    assert_eq!(a.block(BLOCK, setup), CLAP_PROCESS_CONTINUE);
    // ~0.5 s at 48 kHz = 375 blocks of 64 frames (at ~8.4 Hz -> ~4 cycles)
    for _ in 0..375 {
        assert_eq!(a.block(BLOCK, vec![]), CLAP_PROCESS_CONTINUE);
    }
    assert!(!a.log.param_targets.is_empty());
    let mut min_v = f64::INFINITY;
    let mut max_v = f64::NEG_INFINITY;
    let mut slow_crossings = 0usize;
    let mut prev = 0.0f64;
    for &e in &a.log.param_targets {
        assert!(e.time < BLOCK as u32);
        assert_eq!(e.lane, 0);
        #[allow(clippy::unnecessary_cast)]
        let modulate = oscairn_param_target_mode::OSCAIRN_PARAM_TARGET_MODULATE as u32;
        assert_eq!(e.mode, modulate);
        assert_eq!((e.note_id, e.port_index, e.channel, e.key), (-1, -1, -1, -1));
        assert!(
            e.value.is_finite() && (-1.0..=1.0).contains(&e.value),
            "out of range: {}",
            e.value
        );
        min_v = min_v.min(e.value);
        max_v = max_v.max(e.value);
        if prev <= 0.0 && e.value > 0.0 {
            slow_crossings += 1;
        }
        prev = e.value;
    }
    assert!(min_v < -0.9, "bipolar triangle should reach near -1, got min={min_v}");
    assert!(max_v > 0.9, "bipolar triangle should reach near +1, got max={max_v}");
    assert!(slow_crossings >= 3, "expected multiple cycles, got {slow_crossings}");

    // 3. Speed tracking: raising slfo_speed from 58 (~8.4 Hz) to 63 (~11.9 Hz) increases cycles.
    a.log.param_targets.clear();
    a.block(BLOCK, vec![param(0, slfo_speed, 0, 63.0)]);
    for _ in 0..375 {
        a.block(BLOCK, vec![]);
    }
    let mut fast_crossings = 0usize;
    let mut prev = 0.0f64;
    for &e in &a.log.param_targets {
        if prev <= 0.0 && e.value > 0.0 {
            fast_crossings += 1;
        }
        prev = e.value;
    }
    assert!(
        fast_crossings > slow_crossings,
        "faster speed should cross zero more often: fast={fast_crossings}, slow={slow_crossings}"
    );

    // 4. Waveform tracking: square 50% (wave=6) hits +1.0 and -1.0; unipolar saw up (wave=2) stays in 0..=1.
    a.log.param_targets.clear();
    a.block(BLOCK, vec![param(0, slfo_wave, 0, 6.0)]);
    for _ in 0..120 {
        a.block(BLOCK, vec![]);
    }
    assert!(a.log.param_targets.iter().any(|e| (e.value - 1.0).abs() < 1e-6));
    assert!(a.log.param_targets.iter().any(|e| (e.value + 1.0).abs() < 1e-6));
    assert!(a.log.param_targets.iter().all(|e| e.value.abs() > 0.999));

    a.log.param_targets.clear();
    a.block(BLOCK, vec![param(0, slfo_wave, 0, 2.0)]);
    for _ in 0..120 {
        a.block(BLOCK, vec![]);
    }
    assert!(a.log.param_targets.iter().all(|e| (0.0..=1.0).contains(&e.value)));
    assert!(a.log.param_targets.iter().any(|e| e.value > 0.8));

    // 5. Idle behavior: release note -> eventually sleeps, last emitted event zeros lane 0,
    //    and subsequent idle blocks emit nothing and sleep.
    a.log.param_targets.clear();
    a.block(BLOCK, vec![off(0, 0, 60, 1)]);
    let mut slept = false;
    for _ in 0..4000 {
        if a.block(BLOCK, vec![]) == CLAP_PROCESS_SLEEP {
            slept = true;
            break;
        }
    }
    assert!(slept, "plugin should sleep after note release finishes");
    assert_eq!(
        a.log.param_targets.last().map(|e| e.value),
        Some(0.0),
        "transition to idle should zero lane 0"
    );
    let count_at_idle = a.log.param_targets.len();
    for _ in 0..10 {
        assert_eq!(a.block(BLOCK, vec![]), CLAP_PROCESS_SLEEP);
    }
    assert_eq!(
        a.log.param_targets.len(),
        count_at_idle,
        "idle blocks must not emit param-target events"
    );
}

#[test]
fn params_from_text_rejects_non_finite_and_misplaced_bus_prefix() {
    let a = Inst::new();
    let params: &clap_plugin_params = a.ext(CLAP_EXT_PARAMS);
    let from_text = params.text_to_value.unwrap();
    let algo_id = u32::from(fm_core::params::Common::Algorithm as u16);
    let mut v = 0.0;
    for bad in [c"NaN", c"inf", c"-inf", c"infinity"] {
        assert!(!unsafe { from_text(a.p, algo_id, bad.as_ptr(), &mut v) });
        assert!(!unsafe { from_text(a.p, BUS_ID, bad.as_ptr(), &mut v) });
    }
    assert!(unsafe { from_text(a.p, BUS_ID, c"Bus 2".as_ptr(), &mut v) });
    assert_eq!(v, 2.0);
    assert!(!unsafe { from_text(a.p, algo_id, c"Bus 2".as_ptr(), &mut v) });
}

#[test]
fn non_finite_expressions_and_extreme_block_sizes() {
    let mut a = Inst::new();
    // 0-frame block with note-on and non-finite expressions
    a.block(
        0,
        vec![
            note(CLAP_EVENT_NOTE_ON, 0, 0, 60, 1, 0.8),
            expression(0, CLAP_NOTE_EXPRESSION_PRESSURE, 0, 1, f64::NAN),
            expression(0, CLAP_NOTE_EXPRESSION_PRESSURE, 0, 1, f64::INFINITY),
            expression(0, CLAP_NOTE_EXPRESSION_VOLUME, 0, 1, f64::NAN),
            expression(0, CLAP_NOTE_EXPRESSION_VOLUME, 0, 1, f64::INFINITY),
        ],
    );
    // 1-frame block and 4096-frame block
    a.block(1, vec![]);
    assert!(a.out[0][0].iter().chain(&a.out[0][1]).all(|x| x.is_finite()));
    a.block(4096, vec![]);
    assert_eq!(a.out[0][0].len(), 4097);
    assert!(a.out[0][0].iter().chain(&a.out[0][1]).all(|x| x.is_finite()));
    assert!(a.out[0][0].iter().any(|&x| x.abs() > 1e-4));
}

#[test]
fn contexts_prepare_rejects_huge_out_of_i16_values() {
    let a = Inst::new();
    let c = a.contexts();
    let algo_id = u32::from(fm_core::params::Common::Algorithm as u16);
    for bad in [1e20, -1e20, f64::NAN, f64::INFINITY] {
        let vals = [oscairn_sound_parameter {
            id: algo_id,
            value: bad,
        }];
        let mut msg = [0 as c_char; 128];
        let id = unsafe {
            c.prepare.unwrap()(
                a.p,
                c"bad".as_ptr(),
                vals.as_ptr(),
                vals.len() as u32,
                core::ptr::null(),
                core::ptr::null(),
                msg.as_mut_ptr(),
                msg.len() as u32,
            )
        };
        assert_eq!(id, oscairn_clap_sys::clap_sys::id::CLAP_INVALID_ID, "must reject {bad}");
    }
}

#[test]
fn draft5_context_outputs_all_buses_and_safety() {
    let mut a = Inst::new();
    let s = a.snapshots();
    assert_eq!(audio(|| unsafe { s.context_bus_count.unwrap()(a.p) }), 8);
    let x = a.prepare(c"x", LEAD);
    let c = a.contexts();
    assert!(unsafe { c.select.unwrap()(a.p, x, 0) });
    // Every bus 1..=8 routes to context_outputs[bus - 1] when provided, and falls back to Main otherwise.
    for bus in 1..=8u32 {
        a.set_context_buses(8);
        let start = a.out[0][0].len();
        a.block(
            BLOCK,
            vec![param(0, BUS_ID, 0, f64::from(bus)), on(0, 0, 60, bus as i32)],
        );
        a.block(BLOCK, vec![]);
        let end = a.out[0][0].len();
        assert!(
            peak(&a.out[bus as usize][0][start..end]) > 0.01,
            "bus {bus} routed to context_outputs[{}]",
            bus - 1
        );
        assert_eq!(
            peak(&a.out[0][0][start..end]),
            0.0,
            "main silent when bus {bus} routed to context_outputs"
        );
        // Without context_outputs (null, 0), falls back to Main.
        a.set_context_buses(0);
        let start_fb = a.out[0][0].len();
        audio(|| unsafe { s.context_outputs.unwrap()(a.p, core::ptr::null(), 8) });
        a.block(BLOCK, vec![]);
        let end_fb = a.out[0][0].len();
        assert!(
            peak(&a.out[0][0][start_fb..end_fb]) > 0.01,
            "bus {bus} fell back to main on (null, 8)"
        );
        a.block(BLOCK, vec![off(0, 0, 60, bus as i32)]);
    }
    // Invalid context_outputs entries (null data32, channel_count < 2, aliased L==R) fall back cleanly to Main.
    let mut main_l = vec![0.0f32; BLOCK];
    let mut main_r = vec![0.0f32; BLOCK];
    let mut main_ptrs = [main_l.as_mut_ptr(), main_r.as_mut_ptr()];
    let mut main_buf = clap_audio_buffer {
        data32: main_ptrs.as_mut_ptr(),
        data64: core::ptr::null_mut(),
        channel_count: 2,
        latency: 0,
        constant_mask: 0,
    };
    let mut alias_buf = vec![123.0f32; BLOCK];
    let mut alias_ptrs = [alias_buf.as_mut_ptr(), alias_buf.as_mut_ptr()];
    let bad_ctx = [
        clap_audio_buffer {
            data32: core::ptr::null_mut(),
            data64: core::ptr::null_mut(),
            channel_count: 2,
            latency: 0,
            constant_mask: 0,
        },
        clap_audio_buffer {
            data32: alias_ptrs.as_mut_ptr(),
            data64: core::ptr::null_mut(),
            channel_count: 1,
            latency: 0,
            constant_mask: 0,
        },
        clap_audio_buffer {
            data32: alias_ptrs.as_mut_ptr(),
            data64: core::ptr::null_mut(),
            channel_count: 2,
            latency: 0,
            constant_mask: 0,
        },
    ];
    for bus in 1..=3u32 {
        main_l.fill(0.0);
        main_r.fill(0.0);
        let mut events = vec![param(0, BUS_ID, 0, f64::from(bus)), on(0, 0, 60, 100 + bus as i32)];
        let input = clap_input_events {
            ctx: (&mut events as *mut Vec<Ev>).cast(),
            size: Some(in_size),
            get: Some(in_get),
        };
        let output = clap_output_events {
            ctx: (&mut a.log as *mut Log).cast(),
            try_push: Some(out_push),
        };
        let pr = clap_process {
            steady_time: a.steady,
            frames_count: BLOCK as u32,
            transport: core::ptr::null(),
            audio_inputs: core::ptr::null(),
            audio_outputs: &mut main_buf,
            audio_inputs_count: 0,
            audio_outputs_count: 1,
            in_events: &input,
            out_events: &output,
        };
        audio(|| unsafe {
            s.context_outputs.unwrap()(a.p, bad_ctx.as_ptr(), bad_ctx.len() as u32);
            (*a.p).process.unwrap()(a.p, &pr);
        });
        a.steady += BLOCK as i64;
        assert!(peak(&main_l) > 0.01, "invalid context buffer {bus} fell back to main");
        assert!(alias_buf.iter().all(|&v| v == 123.0), "invalid buffer untouched");
    }
}
