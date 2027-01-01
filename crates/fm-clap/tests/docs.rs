//! docs/parameters.md and docs/models.md agree with the code (the oscairn/organ#2 pattern, oscairn/fm#18).
//!
//! Checked against the code: every CLAP parameter's id, name, module, minimum, maximum,
//! default, stepped flag and layout pages (against `fm_core::params::PARAMS`, the name and
//! module rules of `crates/fm-clap/src/ffi.rs` and both layout files), and the hidden
//! settings of `docs/models.md` (against the constants and files the table names), and
//! whether a parameter's "What it does" says it is not played yet (against
//! `fm_core::coverage::status`). Not checked: the "Unit / value labels" and "Model default"
//! columns, the rest of the "What it does" column and the prose.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use fm_clap::model;
use fm_clap::shell::{BUS_ID, MODEL_ID, PORTS};
use fm_clap::state;
use fm_core::coverage;
use fm_core::params::PARAMS;
use fm_core::sound::{self, Sound};
use std::collections::{BTreeSet, HashMap};
use std::fs;

/// The cells of every table row of `path` whose first cell passes `keep`.
fn rows(path: &str, keep: impl Fn(&str) -> bool) -> Vec<Vec<String>> {
    fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("{path}: {e}"))
        .lines()
        .filter(|l| l.starts_with('|'))
        .map(|l| {
            l.trim()
                .trim_matches('|')
                .split('|')
                .map(|c| c.trim().replace('`', ""))
                .collect::<Vec<_>>()
        })
        .filter(|cells| keep(&cells[0]))
        .collect()
}

/// A layout file: its format, version, screen mode, page ids and the parameter ids each page
/// shows (the file's `"id"` is a page's string id or a parameter's number).
fn layout(path: &str) -> (String, String, String, Vec<String>, HashMap<u32, Vec<String>>) {
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut format = String::new();
    let mut version = String::new();
    let mut mode = String::new();
    let mut pages: Vec<String> = Vec::new();
    let mut ids: HashMap<u32, Vec<String>> = HashMap::new();
    let mut page = String::new();
    for raw in text.lines() {
        let line = raw.trim();
        if let Some(rest) = line.strip_prefix("\"format\": \"") {
            format = rest.split('"').next().unwrap_or("").to_string();
        } else if let Some(rest) = line.strip_prefix("\"version\": ") {
            version = rest.split([',', ' ']).next().unwrap_or("").to_string();
        } else if let Some(rest) = line.strip_prefix("\"mode\": \"") {
            mode = rest.split('"').next().unwrap_or("").to_string();
        } else if let (Some(rest), true) = (line.strip_prefix("\"id\": \""), raw.starts_with("   \"id\"")) {
            // a page's id is the one at the pages' depth (a table's is a string too)
            page = rest.split('"').next().unwrap_or("").to_string();
            if !pages.contains(&page) {
                pages.push(page.clone());
            }
        } else if let Some(rest) = line.strip_prefix("\"id\": ") {
            if let Ok(id) = rest.split([',', ' ']).next().unwrap_or("").parse::<u32>() {
                let slot = ids.entry(id).or_default();
                if !slot.contains(&page) {
                    slot.push(page.clone());
                }
            }
        }
    }
    (format, version, mode, pages, ids)
}

#[test]
fn parameters_md_matches_the_parameter_list() {
    let doc = rows("../../docs/parameters.md", |c| c.parse::<u32>().is_ok());
    let (format, version, mode, pages, ids) = layout("../../Layouts/fm.json");
    let compact = layout("../../Layouts/fm-compact.json");
    assert_eq!(
        (format.as_str(), version.as_str()),
        ("oscairn.layout", "2"),
        "Layouts/fm.json: format or version"
    );
    assert_eq!(mode, "full", "Layouts/fm.json: screen mode");
    assert_eq!(compact.2, "compact", "Layouts/fm-compact.json: screen mode");
    // Compact splits the desktop "operators" page into three legible sub-tabs while keeping every parameter.
    let compact_norm_pages: Vec<String> = compact
        .3
        .iter()
        .filter_map(|p| match p.as_str() {
            "envelopes" => Some("operators".to_string()),
            "operators" | "scaling_algo" => None,
            _ => Some(p.clone()),
        })
        .collect();
    assert_eq!(
        pages, compact_norm_pages,
        "the two layout files do not have matching pages (allowing compact operator sub-tabs)"
    );
    let compact_norm_ids: HashMap<u32, Vec<String>> = compact
        .4
        .into_iter()
        .map(|(k, v)| {
            let mut mapped: Vec<String> = Vec::new();
            for p in v {
                let norm = match p.as_str() {
                    "envelopes" | "operators" | "scaling_algo" => "operators".to_string(),
                    _ => p,
                };
                if !mapped.contains(&norm) {
                    mapped.push(norm);
                }
            }
            (k, mapped)
        })
        .collect();
    assert_eq!(
        ids, compact_norm_ids,
        "the two layout files put parameters on different pages"
    );
    let expected: Vec<u32> = PARAMS
        .iter()
        .map(|p| u32::from(p.id))
        .chain([BUS_ID, MODEL_ID])
        .collect();
    let got: Vec<u32> = doc.iter().map(|c| c[0].parse().unwrap()).collect();
    assert_eq!(
        got, expected,
        "docs/parameters.md must list every parameter id once, in code order (the core's PARAMS, then the output bus, then model)"
    );
    for (p, cells) in PARAMS.iter().zip(&doc) {
        let id = u32::from(p.id);
        let name = p.op.map_or(p.name.to_string(), |o| format!("op{}.{}", o + 1, p.name));
        let module = match (p.op, p.id) {
            (Some(o), _) => format!("Operator {}", o + 1),
            (None, 0..100) => "Common".to_string(),
            (None, 100..200) => "Filter".to_string(),
            (None, 256..1000) => "Controllers".to_string(),
            _ => "Part".to_string(),
        };
        assert!(
            cells.len() >= 11,
            "parameter {id}: the row has {} cells, expected 11",
            cells.len()
        );
        assert_eq!(cells[1], name, "parameter {id}: name");
        assert_eq!(cells[2], module, "parameter {id} ({name}): module");
        assert_eq!(cells[3], format!("{}", p.min), "parameter {id} ({name}): min");
        assert_eq!(cells[4], format!("{}", p.max), "parameter {id} ({name}): max");
        assert_eq!(cells[5], format!("{}", p.default), "parameter {id} ({name}): default");
        assert_eq!(cells[6], "yes", "parameter {id} ({name}): stepped");
        let played = !cells[10].starts_with("Not played yet");
        assert_eq!(
            played,
            coverage::status(p) == coverage::PLAYED,
            "parameter {id} ({name}): played or not"
        );
        let shown = ids.get(&id).map_or("none".to_string(), |v| v.join(", "));
        assert_eq!(cells[8], shown, "parameter {id} ({name}): pages");
    }
    let bus = &doc[doc.len() - 2];
    assert_eq!(bus[1], "output_bus", "the output bus row: name");
    assert_eq!(bus[2], "Output", "the output bus row: module");
    assert_eq!(
        (bus[3].as_str(), bus[4].as_str(), bus[5].as_str()),
        ("0", "8", "0"),
        "the output bus row: min, max, default"
    );
    assert_eq!(bus[6], "yes", "the output bus row: stepped");

    let model_row = doc.last().unwrap();
    assert_eq!(model_row[1], "model", "the model row: name");
    assert_eq!(model_row[2], "Model", "the model row: module");
    assert_eq!(
        (model_row[3].as_str(), model_row[5].as_str()),
        ("0", "0"),
        "the model row: min, default"
    );
    assert_eq!(model_row[6], "yes", "the model row: stepped");
    assert_eq!(model_row[8], "none", "the model row: not on player layout pages");
    assert!(
        !ids.contains_key(&MODEL_ID),
        "Model parameter must not appear on Layouts/fm.json player pages"
    );
}

#[test]
fn models_md_matches_the_hidden_settings() {
    let doc = rows("../../docs/models.md", |c| {
        [
            "State header",
            "State size limit",
            "Sound blob magic",
            "Sound blob version",
            "Sound text header",
            "Sound blob header size",
            "Output bus id",
            "Output bus range",
            "Model id",
            "Layout format",
            "Layout version",
            "Layout pages",
            "Layout screen modes",
            "Layout element kinds",
        ]
        .contains(&c)
    });
    let names: BTreeSet<&str> = doc.iter().map(|c| c[0].as_str()).collect();
    let expected: BTreeSet<&str> = [
        "State header",
        "State size limit",
        "Sound blob magic",
        "Sound blob version",
        "Sound text header",
        "Sound blob header size",
        "Output bus id",
        "Output bus range",
        "Model id",
        "Layout format",
        "Layout version",
        "Layout pages",
        "Layout screen modes",
        "Layout element kinds",
    ]
    .into_iter()
    .collect();
    assert_eq!(doc.len(), names.len(), "docs/models.md lists a hidden setting twice");
    assert_eq!(names, expected, "docs/models.md's hidden-settings table and this test list different settings (left: the docs, right: the test)");
    let value = |name: &str| doc.iter().find(|c| c[0] == name).unwrap()[1].clone();
    assert_eq!(value("State header"), state::HEADER, "State header");
    assert_eq!(
        value("State size limit"),
        state::MAX_BYTES.to_string(),
        "State size limit"
    );
    assert_eq!(
        value("Sound blob magic"),
        String::from_utf8(sound::MAGIC.to_vec()).unwrap(),
        "Sound blob magic"
    );
    assert_eq!(
        value("Sound blob version"),
        sound::VERSION.to_string(),
        "Sound blob version"
    );
    assert_eq!(
        value("Sound blob header size"),
        Sound::default().blob_len().to_string(),
        "Sound blob header size"
    );
    let text = value("Sound text header");
    assert!(
        Sound::from_text(&format!("{text}\n")).is_ok(),
        "Sound text header: {text} is not the sound text header"
    );
    assert!(
        Sound::from_text(&format!("{text}x\n")).is_err(),
        "Sound text header: {text} accepts a longer header"
    );
    assert_eq!(value("Output bus id"), BUS_ID.to_string(), "Output bus id");
    assert_eq!(
        value("Output bus range"),
        format!("0 to {}", PORTS - 1),
        "Output bus range"
    );
    assert_eq!(value("Model id"), MODEL_ID.to_string(), "Model id");
    let (format, version, mode, pages, _) = layout("../../Layouts/fm.json");
    let compact = layout("../../Layouts/fm-compact.json");
    assert_eq!(value("Layout format"), format, "Layout format");
    assert_eq!(value("Layout version"), version, "Layout version");
    assert_eq!(value("Layout pages"), pages.join(", "), "Layout pages");
    assert_eq!(
        value("Layout screen modes"),
        format!("{mode}, {}", compact.2),
        "Layout screen modes"
    );
    let element_kinds = |path: &str| -> BTreeSet<String> {
        fs::read_to_string(path)
            .unwrap()
            .lines()
            .filter_map(|l| l.trim().strip_prefix("\"element\": \""))
            .map(|r| r.split('"').next().unwrap_or("").to_string())
            .collect()
    };
    let kinds = element_kinds("../../Layouts/fm.json");
    let compact_kinds = element_kinds("../../Layouts/fm-compact.json");
    assert_eq!(
        kinds, compact_kinds,
        "the two layout files do not use the same element kinds"
    );
    let documented: BTreeSet<String> = value("Layout element kinds").split(", ").map(str::to_string).collect();
    assert_eq!(documented, kinds, "Layout element kinds");
}

#[test]
fn models_md_and_schema_agree_with_reader() {
    // Every member in `model::FIELDS` appears in docs/model.schema.json and docs/models.md.
    let schema = fs::read_to_string("../../docs/model.schema.json").unwrap();
    for field in model::FIELDS {
        assert!(
            schema.contains(&format!("\"{field}\"")),
            "docs/model.schema.json is missing field {field}"
        );
    }
    let md = fs::read_to_string("../../docs/models.md").unwrap();
    let table_fields: Vec<String> = rows("../../docs/models.md", |c| model::FIELDS.contains(&c))
        .into_iter()
        .map(|r| r[0].clone())
        .collect();
    let expected: Vec<String> = model::FIELDS.iter().map(|s| (*s).to_string()).collect();
    assert_eq!(
        table_fields, expected,
        "docs/models.md member table must match model::FIELDS"
    );

    // Every ```json block in docs/models.md parses with the plugin's strict reader.
    let mut blocks = 0usize;
    let mut in_json = false;
    let mut buf = String::new();
    for line in md.lines() {
        if line.trim() == "```json" {
            in_json = true;
            buf.clear();
        } else if in_json && line.trim() == "```" {
            in_json = false;
            model::parse(&buf).unwrap_or_else(|e| panic!("docs/models.md JSON block failed to parse: {e}"));
            blocks += 1;
        } else if in_json {
            buf.push_str(line);
            buf.push('\n');
        }
    }
    assert!(
        blocks >= 2,
        "expected minimal and complete model JSON blocks in docs/models.md"
    );
}
