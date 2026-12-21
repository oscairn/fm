// SPDX-License-Identifier: AGPL-3.0-or-later
//! Integration tests for RFC 0052 FM model items (`org.oscairn.fm.model`):
//! built-in `Oscairn` default, `Models-Yamaha/Yamaha FM-X.ofm-model/model.json`,
//! `oscairn.assets/draft-5` (`item_count`/`item_get`) discovery, `oscairn.item-choice/draft-1`
//! (`set_item`/`get_item`, null/built-in, invalid item refusals, lock-free active switching),
//! hidden read-only legacy `Model` parameter (id 10001), state save/load with `id` + `sha256`,
//! legacy state load + missing-model fallback, and per-note latching.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use core::ffi::{c_char, c_void, CStr};
use fm_clap::model::{self, BUILT_IN_ID, BUILT_IN_NAME};
use fm_clap::shell::{MODEL_ID, PARAM_COUNT};
use fm_clap::{
    clap_entry, OscairnHostAssetsDraft5, OscairnItem, OscairnPluginItemChoice, MODEL_PICKER_ID,
    OSCAIRN_EXT_ASSETS_DRAFT_5, OSCAIRN_EXT_ITEM_CHOICE, PLUGIN_ID,
};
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

fn copy_cstr(dst: &mut [c_char], s: &str) {
    let bytes = s.as_bytes();
    let n = bytes.len().min(dst.len().saturating_sub(1));
    for (d, &b) in dst.iter_mut().zip(bytes.iter().take(n)) {
        *d = b as c_char;
    }
    dst[n] = 0;
}

fn make_item(id: &str, name: &str, sha256: &str, path: &Path) -> OscairnItem {
    let mut item: OscairnItem = unsafe { core::mem::zeroed() };
    copy_cstr(&mut item.type_, model::FORMAT);
    copy_cstr(&mut item.id, id);
    copy_cstr(&mut item.name, name);
    copy_cstr(&mut item.sha256, sha256);
    copy_cstr(&mut item.library, "org.oscairn.fm.yamaha");
    copy_cstr(&mut item.path, path.to_str().unwrap());
    item.version = 1;
    item
}

#[test]
fn yamaha_fm_x_model_item_loads_and_matches_core_laws() {
    let folder = Path::new("../../Models-Yamaha/Yamaha FM-X.ofm-model");
    let loaded = model::read(folder).expect("Yamaha FM-X.ofm-model must be valid");
    assert_eq!(loaded.id, "org.oscairn.fm.yamaha-fm-x");
    assert_eq!(loaded.name, "Yamaha FM-X");
    assert_eq!(loaded.model, Model::neutral());

    let doc = folder.join("model.json");
    let loaded_doc = model::read(&doc).expect("Yamaha FM-X model.json must be valid");
    assert_eq!(loaded_doc, loaded);
}

#[test]
fn list_sorts_by_id_after_built_in_and_deduplicates() {
    let root = temp_dir("sort");
    let shipped = root.join("shipped");
    let user = root.join("user");
    std::fs::create_dir_all(shipped.join("Yamaha FM-X.ofm-model")).unwrap();
    std::fs::create_dir_all(&user).unwrap();

    std::fs::write(
        shipped.join("Yamaha FM-X.ofm-model/model.json"),
        r#"{"format":"org.oscairn.fm.model","version":1,"info":{"id":"org.oscairn.fm.yamaha-fm-x","name":"Yamaha FM-X"}}"#,
    )
    .unwrap();
    // Legacy flat JSON file still works too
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
        r#"{"format":"org.oscairn.fm.model","version":1,"info":{"id":"com.example.fm.bad","name":"Bad"},"bogus":1}"#,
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

    // Reference: note played entirely under built-in Oscairn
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

    // Test engine: start note 1 under Oscairn, render 1 block, switch to `loud`, render 4 more blocks.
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

// ---- CLAP host harness with mock `oscairn.assets/draft-5` + `CLAP_EXT_STATE` ----

struct Draft5Host {
    host: clap_host,
    assets: OscairnHostAssetsDraft5,
    state_ext: clap_host_state,
    items: Vec<OscairnItem>,
    dirty: AtomicBool,
}

unsafe extern "C" fn mock_get_extension(h: *const clap_host, id: *const c_char) -> *const c_void {
    if h.is_null() || id.is_null() {
        return core::ptr::null();
    }
    let id = unsafe { CStr::from_ptr(id) };
    let dh = unsafe { &*((*h).host_data as *const Draft5Host) };
    if id == OSCAIRN_EXT_ASSETS_DRAFT_5 {
        return (&dh.assets as *const OscairnHostAssetsDraft5).cast();
    }
    if id == CLAP_EXT_STATE {
        return (&dh.state_ext as *const clap_host_state).cast();
    }
    core::ptr::null()
}

unsafe extern "C" fn mock_mark_dirty(h: *const clap_host) {
    if !h.is_null() {
        let dh = unsafe { &*((*h).host_data as *const Draft5Host) };
        dh.dirty.store(true, Relaxed);
    }
}

unsafe extern "C" fn mock_item_count(h: *const clap_host, type_: *const c_char, max_version: u32) -> u32 {
    if h.is_null() || type_.is_null() || max_version < 1 {
        return 0;
    }
    let ty = unsafe { CStr::from_ptr(type_) }.to_str().unwrap_or("");
    if ty != model::FORMAT {
        return 0;
    }
    let dh = unsafe { &*((*h).host_data as *const Draft5Host) };
    dh.items.len() as u32
}

unsafe extern "C" fn mock_item_get(h: *const clap_host, index: u32, out: *mut OscairnItem) -> bool {
    if h.is_null() || out.is_null() {
        return false;
    }
    let dh = unsafe { &*((*h).host_data as *const Draft5Host) };
    let Some(item) = dh.items.get(index as usize) else {
        return false;
    };
    unsafe { core::ptr::copy_nonoverlapping(item, out, 1) };
    true
}

fn create_plugin_with_draft5(items: Vec<OscairnItem>) -> (Box<Draft5Host>, *const clap_plugin) {
    let mut dh = Box::new(Draft5Host {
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
            request_callback: None,
        },
        assets: OscairnHostAssetsDraft5 {
            resolve: core::ptr::null(),
            library_root: None,
            create: core::ptr::null(),
            resolve_sample: core::ptr::null(),
            item_count: Some(mock_item_count),
            item_get: Some(mock_item_get),
        },
        state_ext: clap_host_state {
            mark_dirty: Some(mock_mark_dirty),
        },
        items,
        dirty: AtomicBool::new(false),
    });
    dh.host.host_data = (&mut *dh as *mut Draft5Host).cast();
    let factory =
        unsafe { (clap_entry.get_factory.unwrap())(CLAP_PLUGIN_FACTORY_ID.as_ptr()) as *const clap_plugin_factory };
    let plugin = unsafe { (factory.as_ref().unwrap().create_plugin.unwrap())(factory, &dh.host, PLUGIN_ID.as_ptr()) };
    assert!(!plugin.is_null());
    assert!(unsafe { ((*plugin).init.unwrap())(plugin) });
    (dh, plugin)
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

fn get_active_item(choice: *const OscairnPluginItemChoice, plugin: *const clap_plugin) -> Option<(String, String)> {
    let mut id_buf = [0 as c_char; 65];
    let mut sha_buf = [0 as c_char; 65];
    let picker = std::ffi::CString::new(MODEL_PICKER_ID).unwrap();
    let ok =
        unsafe { ((*choice).get_item.unwrap())(plugin, picker.as_ptr(), id_buf.as_mut_ptr(), sha_buf.as_mut_ptr()) };
    if !ok {
        return None;
    }
    let id = unsafe { CStr::from_ptr(id_buf.as_ptr()) }.to_str().unwrap().to_string();
    let sha = unsafe { CStr::from_ptr(sha_buf.as_ptr()) }
        .to_str()
        .unwrap()
        .to_string();
    Some((id, sha))
}

#[test]
fn item_choice_set_get_refusals_state_and_lock_free_switching() {
    let root = temp_dir("item-choice");
    let yamaha_dir = root.join("Yamaha FM-X.ofm-model");
    let loud_dir = root.join("Custom Loud.ofm-model");
    let bad_dir = root.join("Broken.ofm-model");
    std::fs::create_dir_all(&yamaha_dir).unwrap();
    std::fs::create_dir_all(&loud_dir).unwrap();
    std::fs::create_dir_all(&bad_dir).unwrap();

    std::fs::copy(
        Path::new("../../Models-Yamaha/Yamaha FM-X.ofm-model/model.json"),
        yamaha_dir.join("model.json"),
    )
    .unwrap();
    std::fs::write(
        loud_dir.join("model.json"),
        r#"{"format":"org.oscairn.fm.model","version":1,"info":{"id":"com.example.fm.loud","name":"Custom Loud"},"carrier_full_dbfs":-11.62}"#,
    )
    .unwrap();
    std::fs::write(
        bad_dir.join("model.json"),
        r#"{"format":"org.oscairn.fm.model","version":1,"info":{"id":"com.example.fm.bad","name":"Bad"},"unknown_field":1}"#,
    )
    .unwrap();

    let sha_yamaha = "1111111111111111111111111111111111111111111111111111111111111111";
    let sha_loud = "2222222222222222222222222222222222222222222222222222222222222222";
    let item_yamaha = make_item("org.oscairn.fm.yamaha-fm-x", "Yamaha FM-X", sha_yamaha, &yamaha_dir);
    let item_loud = make_item("com.example.fm.loud", "Custom Loud", sha_loud, &loud_dir);

    let (dh, plugin) = create_plugin_with_draft5(vec![
        make_item("org.oscairn.fm.yamaha-fm-x", "Yamaha FM-X", sha_yamaha, &yamaha_dir),
        make_item("com.example.fm.loud", "Custom Loud", sha_loud, &loud_dir),
    ]);

    let params_ext =
        unsafe { ((*plugin).get_extension.unwrap())(plugin, CLAP_EXT_PARAMS.as_ptr()) as *const clap_plugin_params };
    let choice_ext = unsafe {
        ((*plugin).get_extension.unwrap())(plugin, OSCAIRN_EXT_ITEM_CHOICE.as_ptr()) as *const OscairnPluginItemChoice
    };
    assert!(!choice_ext.is_null(), "plugin must expose oscairn.item-choice/draft-1");

    // Legacy Model parameter (10001) is hidden, stepped, and read-only.
    assert_eq!(unsafe { ((*params_ext).count.unwrap())(plugin) }, PARAM_COUNT as u32);
    let mut info: clap_param_info = unsafe { core::mem::zeroed() };
    assert!(unsafe { ((*params_ext).get_info.unwrap())(plugin, (PARAM_COUNT - 1) as u32, &mut info) });
    assert_eq!(info.id, MODEL_ID);
    assert_eq!(
        info.flags,
        CLAP_PARAM_IS_HIDDEN | CLAP_PARAM_IS_STEPPED | CLAP_PARAM_IS_READONLY
    );
    assert_eq!(info.min_value, 0.0);
    assert_eq!(info.max_value, 2.0); // 0: Oscairn, 1: Custom Loud, 2: Yamaha FM-X
    assert_eq!(info.default_value, 0.0);

    // Incoming param events on read-only MODEL_ID are ignored.
    flush_param(plugin, MODEL_ID, 1.0);
    let mut val = -1.0;
    assert!(unsafe { ((*params_ext).get_value.unwrap())(plugin, MODEL_ID, &mut val) });
    assert_eq!(val, 0.0);

    // Initially built-in Oscairn: get_item returns false, state omits `model`.
    assert_eq!(get_active_item(choice_ext, plugin), None);
    let built_in_state = save_state(plugin);
    assert!(!built_in_state.contains("\nmodel "));
    assert!(!built_in_state.contains("\nmodel_sha256 "));

    let picker = c"model";
    let ty = c"org.oscairn.fm.model";
    let mut msg = [0 as c_char; 256];

    // Select Custom Loud via set_item.
    dh.dirty.store(false, Relaxed);
    assert!(unsafe {
        ((*choice_ext).set_item.unwrap())(plugin, picker.as_ptr(), ty.as_ptr(), &item_loud, msg.as_mut_ptr(), 256)
    });
    assert!(dh.dirty.load(Relaxed), "set_item must call mark_dirty");
    assert_eq!(
        get_active_item(choice_ext, plugin),
        Some(("com.example.fm.loud".into(), sha_loud.into()))
    );
    assert!(unsafe { ((*params_ext).get_value.unwrap())(plugin, MODEL_ID, &mut val) });
    assert_eq!(val, 1.0);

    // State persists model id + sha256.
    let loud_state = save_state(plugin);
    assert!(loud_state.contains("\nmodel com.example.fm.loud\n"));
    assert!(loud_state.contains(&format!("\nmodel_sha256 {sha_loud}\n")));

    // Invalid item refusals leave active model untouched and populate `message`.
    let bad_item = make_item("com.example.fm.bad", "Bad", sha_loud, &bad_dir);
    let wrong_id_item = make_item("com.example.fm.other", "Other", sha_loud, &loud_dir);
    let mut future_item = make_item("com.example.fm.loud", "Custom Loud", sha_loud, &loud_dir);
    future_item.version = 2;
    let built_in_item = make_item(BUILT_IN_ID, BUILT_IN_NAME, sha_loud, &loud_dir);

    for (p, t, it, why) in [
        (c"wrong", ty, &item_yamaha as *const OscairnItem, "unknown picker"),
        (
            picker,
            c"org.oscairn.organ.voicing",
            &item_yamaha,
            "unsupported item type",
        ),
        (picker, ty, &bad_item, "unknown field"),
        (picker, ty, &wrong_id_item, "expected com.example.fm.other"),
        (picker, ty, &future_item, "unsupported FM model version"),
        (picker, ty, &built_in_item, "invalid FM model item id"),
    ] {
        msg.fill(0);
        let ok =
            unsafe { ((*choice_ext).set_item.unwrap())(plugin, p.as_ptr(), t.as_ptr(), it, msg.as_mut_ptr(), 256) };
        assert!(!ok, "expected refusal for {why}");
        let err = unsafe { CStr::from_ptr(msg.as_ptr()) }.to_str().unwrap();
        assert!(err.contains(why), "error {err:?} should mention {why:?}");
    }
    // Active item is still Custom Loud.
    assert_eq!(
        get_active_item(choice_ext, plugin),
        Some(("com.example.fm.loud".into(), sha_loud.into()))
    );

    // Activate and switch lock-free to Yamaha FM-X while active, then render a block.
    assert!(unsafe { ((*plugin).activate.unwrap())(plugin, 48000.0, 64, 128) });
    assert!(unsafe {
        ((*choice_ext).set_item.unwrap())(
            plugin,
            picker.as_ptr(),
            ty.as_ptr(),
            &item_yamaha,
            msg.as_mut_ptr(),
            256,
        )
    });
    assert_eq!(
        get_active_item(choice_ext, plugin),
        Some(("org.oscairn.fm.yamaha-fm-x".into(), sha_yamaha.into()))
    );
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

    // Null item selects built-in Oscairn (`get_item` returns false).
    assert!(unsafe {
        ((*choice_ext).set_item.unwrap())(
            plugin,
            picker.as_ptr(),
            ty.as_ptr(),
            core::ptr::null(),
            msg.as_mut_ptr(),
            256,
        )
    });
    assert_eq!(get_active_item(choice_ext, plugin), None);
    assert!(unsafe { ((*params_ext).get_value.unwrap())(plugin, MODEL_ID, &mut val) });
    assert_eq!(val, 0.0);

    // Restore new state (`model` + `model_sha256`).
    assert!(load_state(plugin, &loud_state));
    assert_eq!(
        get_active_item(choice_ext, plugin),
        Some(("com.example.fm.loud".into(), sha_loud.into()))
    );

    // Restore legacy state (`model` without `model_sha256`).
    let legacy_state = loud_state.replace(&format!("model_sha256 {sha_loud}\n"), "");
    assert!(load_state(plugin, &legacy_state));
    assert_eq!(
        get_active_item(choice_ext, plugin),
        Some(("com.example.fm.loud".into(), sha_loud.into()))
    );

    // Load state with missing model id -> falls back safely to built-in Oscairn.
    let missing_state = legacy_state.replace("com.example.fm.loud", "com.example.fm.does-not-exist");
    assert!(load_state(plugin, &missing_state));
    assert_eq!(get_active_item(choice_ext, plugin), None);
    assert!(unsafe { ((*params_ext).get_value.unwrap())(plugin, MODEL_ID, &mut val) });
    assert_eq!(val, 0.0);

    unsafe { ((*plugin).deactivate.unwrap())(plugin) };
    unsafe { ((*plugin).destroy.unwrap())(plugin) };
    drop(dh);
    let _ = std::fs::remove_dir_all(&root);
}
