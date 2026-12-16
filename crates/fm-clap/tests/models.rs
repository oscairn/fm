// SPDX-License-Identifier: AGPL-3.0-or-later
//! Integration tests for asset-based models: Neutral default, shipped `Models/yamaha-fm-x.json`,
//! custom user model JSON, strict validation, `oscairn.assets` discovery and sorting by id,
//! CLAP `Model` parameter, state save/load by stable id, and per-note latching.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use core::ffi::{c_char, c_void, CStr};
use fm_clap::model::{self, BUILT_IN_ID, BUILT_IN_NAME};
use fm_clap::shell::{MODEL_ID, PARAM_COUNT};
use fm_clap::{clap_entry, PLUGIN_ID};
use fm_core::engine::{Engine, NoteEnd, Prepared, BLOCK};
use fm_core::model::Model;
use fm_core::simd::Native;
use fm_core::sound::Sound;
use oscairn_clap_sys::clap_sys::{
    audio_buffer::clap_audio_buffer,
    events::*,
    ext::{params::*, state::*},
    factory::plugin_factory::*,
    host::clap_host,
    plugin::clap_plugin,
    process::*,
    stream::{clap_istream, clap_ostream},
    version::CLAP_VERSION,
};
use oscairn_clap_sys::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "oscairn-fm-models-test-{}-{tag}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn shipped_yamaha_fm_x_model_loads_and_matches_core_laws() {
    let path = Path::new("../../Models/yamaha-fm-x.json");
    let loaded = model::read(path).expect("Models/yamaha-fm-x.json must be valid");
    assert_eq!(loaded.id, "org.oscairn.fm.yamaha-fm-x");
    assert_eq!(loaded.name, "Yamaha FM-X");
    assert_eq!(loaded.model, Model::neutral());
}

#[test]
fn list_sorts_by_id_after_neutral_and_deduplicates() {
    let root = temp_dir("sort");
    let shipped = root.join("shipped");
    let user = root.join("user");
    std::fs::create_dir_all(&shipped).unwrap();
    std::fs::create_dir_all(&user).unwrap();

    std::fs::write(
        shipped.join("z-last.json"),
        r#"{"kind":"org.oscairn.fm/model","version":1,"id":"org.oscairn.fm.yamaha-fm-x","name":"Yamaha FM-X"}"#,
    )
    .unwrap();
    std::fs::write(
        user.join("a-custom.json"),
        r#"{"kind":"org.oscairn.fm/model","version":1,"id":"com.example.fm.alpha","name":"Alpha","carrier_full_dbfs":-12.0}"#,
    )
    .unwrap();
    // Duplicate id in user folder must be refused (first seen wins)
    std::fs::write(
        user.join("dup.json"),
        r#"{"kind":"org.oscairn.fm/model","version":1,"id":"org.oscairn.fm.yamaha-fm-x","name":"Duplicate"}"#,
    )
    .unwrap();
    // Invalid model file must be refused without blocking valid ones
    std::fs::write(
        user.join("bad.json"),
        r#"{"kind":"org.oscairn.fm/model","version":1,"id":"com.example.fm.bad","name":"Bad","bogus":1}"#,
    )
    .unwrap();

    let mut refused = Vec::new();
    let listed = model::list(&[shipped, user], &mut refused);
    let ids: Vec<&str> = listed.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(
        ids,
        vec![BUILT_IN_ID, "com.example.fm.alpha", "org.oscairn.fm.yamaha-fm-x"]
    );
    assert_eq!(listed[0].name, BUILT_IN_NAME);
    assert_eq!(listed[1].name, "Alpha");
    assert_eq!(listed[2].name, "Yamaha FM-X");
    assert_eq!(
        refused.len(),
        2,
        "expected duplicate + unknown-field refusals: {refused:?}"
    );

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn per_note_latching_keeps_sounding_notes_on_their_starting_model() {
    let sound = Sound::from_text("fm-sound/1\nalgorithm=1\nop1.level=99\n").unwrap();

    // Reference: note played entirely under Neutral
    let mut ref_neutral = Engine::new(48000.0);
    ref_neutral.set_sound(0, &Prepared::new_with_model(&sound, &Model::neutral()));
    ref_neutral.note_on(0, 1, 60, 100.0, &mut |_: NoteEnd| {});

    // Custom louder model (+6 dB carrier_full_dbfs -> ~2x amplitude)
    let mut loud = Model::neutral();
    loud.carrier_full_dbfs = Model::neutral().carrier_full_dbfs + 6.020_599_913_279_624;

    let mut ref_loud = Engine::new(48000.0);
    ref_loud.set_model(loud);
    ref_loud.set_sound(0, &Prepared::new_with_model(&sound, &loud));
    ref_loud.note_on(0, 1, 60, 100.0, &mut |_: NoteEnd| {});

    // Test engine: start note 1 under Neutral, render 1 block, switch to `loud`, render 2 more blocks.
    let mut eng = Engine::new(48000.0);
    eng.set_sound(0, &Prepared::new_with_model(&sound, &Model::neutral()));
    eng.note_on(0, 1, 60, 100.0, &mut |_: NoteEnd| {});

    let mut out_ref = [[0.0f32; BLOCK]; 2];
    let mut out_eng = [[0.0f32; BLOCK]; 2];
    let mut out_loud = [[0.0f32; BLOCK]; 2];

    ref_neutral.render::<Native>(&mut out_ref, &mut |_: NoteEnd| {});
    eng.render::<Native>(&mut out_eng, &mut |_: NoteEnd| {});
    assert_eq!(out_eng[0], out_ref[0]);

    // Switch model while note 1 is still sounding!
    eng.set_model(loud);
    for _ in 0..4 {
        ref_neutral.render::<Native>(&mut out_ref, &mut |_: NoteEnd| {});
        eng.render::<Native>(&mut out_eng, &mut |_: NoteEnd| {});
        assert_eq!(
            out_eng[0], out_ref[0],
            "sounding note must keep the model it started with"
        );
    }

    // End note 1 and start note 2: note 2 must play the new `loud` model!
    eng.note_off(0, 1, &mut |_: NoteEnd| {});
    for _ in 0..200 {
        eng.render::<Native>(&mut out_eng, &mut |_: NoteEnd| {});
        if eng.active() == 0 {
            break;
        }
    }
    assert_eq!(eng.active(), 0);

    eng.note_on(0, 2, 60, 100.0, &mut |_: NoteEnd| {});
    ref_loud.render::<Native>(&mut out_loud, &mut |_: NoteEnd| {});
    eng.render::<Native>(&mut out_eng, &mut |_: NoteEnd| {});
    assert_eq!(
        out_eng[0], out_loud[0],
        "new note after model switch must use the new model"
    );
}

// ---- CLAP host harness with mock `oscairn.assets` extension ----

struct AssetsHost {
    host: clap_host,
    assets: oscairn_host_assets,
    shipped_root: PathBuf,
    user_root: PathBuf,
    callback_requested: AtomicBool,
}

unsafe extern "C" fn mock_get_extension(h: *const clap_host, id: *const c_char) -> *const c_void {
    if h.is_null() || id.is_null() {
        return core::ptr::null();
    }
    let id = unsafe { CStr::from_ptr(id) };
    if id == ids::OSCAIRN_EXT_ASSETS {
        let ah = unsafe { &*((*h).host_data as *const AssetsHost) };
        return (&ah.assets as *const oscairn_host_assets).cast();
    }
    core::ptr::null()
}

unsafe extern "C" fn mock_request_callback(h: *const clap_host) {
    if !h.is_null() {
        let ah = unsafe { &*((*h).host_data as *const AssetsHost) };
        ah.callback_requested.store(true, Relaxed);
    }
}

unsafe extern "C" fn mock_library_root(
    owner: *const c_void,
    library_id: *const c_char,
    _min_version: *const c_char,
    path: *mut c_char,
    cap: u32,
) -> bool {
    if owner.is_null() || library_id.is_null() || path.is_null() || cap == 0 {
        return false;
    }
    let host = owner.cast::<clap_host>();
    let ah = unsafe { &*((*host).host_data as *const AssetsHost) };
    let id = unsafe { CStr::from_ptr(library_id) }.to_str().unwrap_or("");
    let root = match id {
        "org.oscairn.fm.models" => &ah.shipped_root,
        "org.oscairn.fm.user-models" => &ah.user_root,
        _ => return false,
    };
    let s = root.to_str().unwrap().as_bytes();
    if s.len() + 1 > cap as usize {
        return false;
    }
    unsafe {
        core::ptr::copy_nonoverlapping(s.as_ptr().cast::<c_char>(), path, s.len());
        *path.add(s.len()) = 0;
    }
    true
}

fn create_plugin_with_assets(shipped_root: PathBuf, user_root: PathBuf) -> (Box<AssetsHost>, *const clap_plugin) {
    let mut ah = Box::new(AssetsHost {
        host: clap_host {
            clap_version: CLAP_VERSION,
            host_data: core::ptr::null_mut(),
            name: c"test-host".as_ptr(),
            vendor: c"Oscairn".as_ptr(),
            url: c"".as_ptr(),
            version: c"1.0.0".as_ptr(),
            get_extension: Some(mock_get_extension),
            request_restart: None,
            request_process: None,
            request_callback: Some(mock_request_callback),
        },
        assets: oscairn_host_assets {
            resolve: None,
            library_root: Some(mock_library_root),
            create: None,
            resolve_sample: None,
        },
        shipped_root,
        user_root,
        callback_requested: AtomicBool::new(false),
    });
    ah.host.host_data = (&mut *ah as *mut AssetsHost).cast();
    let factory =
        unsafe { (clap_entry.get_factory.unwrap())(CLAP_PLUGIN_FACTORY_ID.as_ptr()) as *const clap_plugin_factory };
    let plugin = unsafe { (factory.as_ref().unwrap().create_plugin.unwrap())(factory, &ah.host, PLUGIN_ID.as_ptr()) };
    assert!(!plugin.is_null());
    assert!(unsafe { ((*plugin).init.unwrap())(plugin) });
    (ah, plugin)
}

struct VecStream {
    data: Vec<u8>,
    pos: usize,
}

unsafe extern "C" fn vec_write(s: *const clap_ostream, buf: *const c_void, size: u64) -> i64 {
    let vs = unsafe { &mut *((*s).ctx as *mut VecStream) };
    let slice = unsafe { core::slice::from_raw_parts(buf.cast::<u8>(), size as usize) };
    vs.data.extend_from_slice(slice);
    size as i64
}

unsafe extern "C" fn vec_read(s: *const clap_istream, buf: *mut c_void, size: u64) -> i64 {
    let vs = unsafe { &mut *((*s).ctx as *mut VecStream) };
    let rem = vs.data.len().saturating_sub(vs.pos);
    let n = rem.min(size as usize);
    if n > 0 {
        unsafe { core::ptr::copy_nonoverlapping(vs.data.as_ptr().add(vs.pos), buf.cast::<u8>(), n) };
        vs.pos += n;
    }
    n as i64
}

fn save_state(plugin: *const clap_plugin) -> String {
    let state_ext =
        unsafe { ((*plugin).get_extension.unwrap())(plugin, CLAP_EXT_STATE.as_ptr()) as *const clap_plugin_state };
    let mut vs = VecStream {
        data: Vec::new(),
        pos: 0,
    };
    let ostream = clap_ostream {
        ctx: (&mut vs as *mut VecStream).cast(),
        write: Some(vec_write),
    };
    assert!(unsafe { ((*state_ext).save.unwrap())(plugin, &ostream) });
    String::from_utf8(vs.data).unwrap()
}

fn load_state(plugin: *const clap_plugin, text: &str) -> bool {
    let state_ext =
        unsafe { ((*plugin).get_extension.unwrap())(plugin, CLAP_EXT_STATE.as_ptr()) as *const clap_plugin_state };
    let mut vs = VecStream {
        data: text.as_bytes().to_vec(),
        pos: 0,
    };
    let istream = clap_istream {
        ctx: (&mut vs as *mut VecStream).cast(),
        read: Some(vec_read),
    };
    unsafe { ((*state_ext).load.unwrap())(plugin, &istream) }
}

unsafe extern "C" fn one_ev_size(_: *const clap_input_events) -> u32 {
    1
}

unsafe extern "C" fn one_ev_get(e: *const clap_input_events, i: u32) -> *const clap_event_header {
    if i == 0 {
        unsafe { (*e).ctx.cast::<clap_event_header>() }
    } else {
        core::ptr::null()
    }
}

fn flush_param(plugin: *const clap_plugin, id: u32, value: f64) {
    let params_ext =
        unsafe { ((*plugin).get_extension.unwrap())(plugin, CLAP_EXT_PARAMS.as_ptr()) as *const clap_plugin_params };
    let ev = clap_event_param_value {
        header: clap_event_header {
            size: size_of::<clap_event_param_value>() as u32,
            time: 0,
            space_id: CLAP_CORE_EVENT_SPACE_ID,
            type_: CLAP_EVENT_PARAM_VALUE,
            flags: 0,
        },
        param_id: id,
        cookie: core::ptr::null_mut(),
        note_id: -1,
        port_index: -1,
        channel: -1,
        key: -1,
        value,
    };
    let in_ev = clap_input_events {
        ctx: (&ev as *const clap_event_param_value).cast_mut().cast(),
        size: Some(one_ev_size),
        get: Some(one_ev_get),
    };
    unsafe { ((*params_ext).flush.unwrap())(plugin, &in_ev, core::ptr::null()) };
}

#[test]
fn clap_discovery_param_state_and_missing_model_fallback() {
    let root = temp_dir("clap-assets");
    let shipped_root = root.join("shipped-lib");
    let user_root = root.join("user-lib");
    std::fs::create_dir_all(shipped_root.join("Models")).unwrap();
    std::fs::create_dir_all(user_root.join("Models")).unwrap();

    // Copy shipped Yamaha FM-X model + add a custom user model that changes output level (+6 dB)
    std::fs::copy(
        Path::new("../../Models/yamaha-fm-x.json"),
        shipped_root.join("Models/yamaha-fm-x.json"),
    )
    .unwrap();
    std::fs::write(
        user_root.join("Models/custom-loud.json"),
        r#"{"kind":"org.oscairn.fm/model","version":1,"id":"com.example.fm.loud","name":"Custom Loud","carrier_full_dbfs":-11.62}"#,
    )
    .unwrap();

    let (ah, plugin) = create_plugin_with_assets(shipped_root.clone(), user_root.clone());
    let params_ext =
        unsafe { ((*plugin).get_extension.unwrap())(plugin, CLAP_EXT_PARAMS.as_ptr()) as *const clap_plugin_params };

    // Count and info of Model parameter
    assert_eq!(unsafe { ((*params_ext).count.unwrap())(plugin) }, PARAM_COUNT as u32);
    let mut info: clap_param_info = unsafe { core::mem::zeroed() };
    assert!(unsafe { ((*params_ext).get_info.unwrap())(plugin, (PARAM_COUNT - 1) as u32, &mut info) });
    assert_eq!(info.id, MODEL_ID);
    assert_eq!(info.min_value, 0.0);
    assert_eq!(info.max_value, 2.0); // 0: Neutral, 1: Custom Loud (com.example...), 2: Yamaha FM-X (org.oscairn...)
    assert_eq!(info.default_value, 0.0);

    // value_to_text & text_to_value
    let mut buf = [0 as c_char; 64];
    for (idx, want) in [(0.0, "Neutral"), (1.0, "Custom Loud"), (2.0, "Yamaha FM-X")] {
        assert!(unsafe { ((*params_ext).value_to_text.unwrap())(plugin, MODEL_ID, idx, buf.as_mut_ptr(), 64) });
        let text = unsafe { CStr::from_ptr(buf.as_ptr()) }.to_str().unwrap();
        assert_eq!(text, want);
        let mut parsed = -1.0;
        assert!(unsafe { ((*params_ext).text_to_value.unwrap())(plugin, MODEL_ID, buf.as_ptr(), &mut parsed) });
        assert_eq!(parsed, idx);
    }
    // Out-of-range index returns false
    assert!(!unsafe { ((*params_ext).value_to_text.unwrap())(plugin, MODEL_ID, 99.0, buf.as_mut_ptr(), 64) });

    // State when Neutral omits `model` line
    let neutral_state = save_state(plugin);
    assert!(!neutral_state.contains("\nmodel "));

    // Select "Custom Loud" (index 1) via flush -> requests on_main_thread callback
    ah.callback_requested.store(false, Relaxed);
    flush_param(plugin, MODEL_ID, 1.0);
    assert!(ah.callback_requested.load(Relaxed));
    unsafe { ((*plugin).on_main_thread.unwrap())(plugin) };
    let mut val = -1.0;
    assert!(unsafe { ((*params_ext).get_value.unwrap())(plugin, MODEL_ID, &mut val) });
    assert_eq!(val, 1.0);

    // State saves stable model ID string
    let loud_state = save_state(plugin);
    assert!(loud_state.contains("\nmodel com.example.fm.loud\n"));

    // Activate, switch to Yamaha FM-X (index 2) while active -> requests on_main_thread callback
    assert!(unsafe { ((*plugin).activate.unwrap())(plugin, 48000.0, 64, 128) });
    ah.callback_requested.store(false, Relaxed);
    flush_param(plugin, MODEL_ID, 2.0);
    assert!(ah.callback_requested.load(Relaxed));
    unsafe { ((*plugin).on_main_thread.unwrap())(plugin) };
    assert!(unsafe { ((*params_ext).get_value.unwrap())(plugin, MODEL_ID, &mut val) });
    assert_eq!(val, 2.0);

    // Process one empty block so the triple-buffered model is taken by the audio thread
    let mut l = [0.0f32; 64];
    let mut r = [0.0f32; 64];
    let mut ptrs = [l.as_mut_ptr(), r.as_mut_ptr()];
    let mut out_buf = clap_audio_buffer {
        data32: ptrs.as_mut_ptr(),
        data64: core::ptr::null_mut(),
        channel_count: 2,
        latency: 0,
        constant_mask: 0,
    };
    let pr = clap_process {
        steady_time: 0,
        frames_count: 64,
        transport: core::ptr::null(),
        audio_inputs: core::ptr::null(),
        audio_outputs: &mut out_buf,
        audio_inputs_count: 0,
        audio_outputs_count: 1,
        in_events: core::ptr::null(),
        out_events: core::ptr::null(),
    };
    unsafe { ((*plugin).process.unwrap())(plugin, &pr) };

    // Load saved `loud_state` -> restores index 1 ("com.example.fm.loud")
    assert!(load_state(plugin, &loud_state));
    assert!(unsafe { ((*params_ext).get_value.unwrap())(plugin, MODEL_ID, &mut val) });
    assert_eq!(val, 1.0);

    // Load state with missing model id -> falls back safely to Neutral (0)
    let missing_state = loud_state.replace("com.example.fm.loud", "com.example.fm.does-not-exist");
    assert!(load_state(plugin, &missing_state));
    assert!(unsafe { ((*params_ext).get_value.unwrap())(plugin, MODEL_ID, &mut val) });
    assert_eq!(val, 0.0);

    unsafe { ((*plugin).deactivate.unwrap())(plugin) };
    unsafe { ((*plugin).destroy.unwrap())(plugin) };
    drop(ah);
    let _ = std::fs::remove_dir_all(&root);
}
