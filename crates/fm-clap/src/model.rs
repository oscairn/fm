// SPDX-License-Identifier: AGPL-3.0-or-later
//! FM model items: type `org.oscairn.fm.model`, version 1 (RFC 0052, `docs/models.md`).
//!
//! A model item is a `<name>.ofm-model` folder holding `model.json` (`docs/model.schema.json`);
//! legacy flat `.json` files of kind `org.oscairn.fm/model` are also accepted for backward
//! compatibility. A file is untrusted input, so the reader checks everything before the engine
//! sees it: symlinks, size, format/kind, version, every field's type, range and length, and it
//! refuses any unknown field. A field the file leaves out takes the built-in `Oscairn` model's
//! value, so a file written before a field existed still loads.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

use fm_core::model::{Model, CARRIER_LEVEL_KNOTS, FEEDBACK_LEVELS, MODULATOR_LEVEL_KNOTS};

use crate::json::{self, Value};

/// The RFC 0052 item type and format every FM model document declares.
pub const FORMAT: &str = "org.oscairn.fm.model";
/// The folder suffix of an FM model item and the name of its document.
pub const FOLDER_SUFFIX: &str = ".ofm-model";
pub const DOCUMENT: &str = "model.json";
/// The legacy flat-file kind accepted for backward compatibility.
pub const KIND: &str = "org.oscairn.fm/model";
/// The format version this reader reads.
pub const VERSION: u64 = 1;
/// The largest file the reader opens (1 MiB).
pub const MAX_FILE_BYTES: usize = 1 << 20;
/// Maximum number of models listed by an instance, including the built-in `Oscairn` model.
pub const MAX_MODELS: usize = 64;

/// The id of the built-in model, always present at index 0 with zero files installed.
pub const BUILT_IN_ID: &str = "org.oscairn.fm.neutral";
/// The display name of the built-in model.
pub const BUILT_IN_NAME: &str = "Oscairn";

/// Every allowed top-level field of an RFC 0052 FM model item document, in the order
/// `docs/models.md` lists them.
pub const FIELDS: [&str; 16] = [
    "format",
    "version",
    "info",
    "carrier_full_dbfs",
    "carrier_level_db",
    "modulator_level_db",
    "feedback_scale",
    "carrier_feedback",
    "attack_time_scale",
    "decay_time_scale",
    "release_time_scale",
    "attack_over_db",
    "attack_start_db",
    "velocity_scale",
    "filter_cutoff_offset_cents",
    "filter_resonance_scale",
];

/// Every allowed top-level field of a legacy flat FM model file (`kind: "org.oscairn.fm/model"`).
const LEGACY_FIELDS: [&str; 18] = [
    "kind",
    "version",
    "id",
    "name",
    "notes",
    "carrier_full_dbfs",
    "carrier_level_db",
    "modulator_level_db",
    "feedback_scale",
    "carrier_feedback",
    "attack_time_scale",
    "decay_time_scale",
    "release_time_scale",
    "attack_over_db",
    "attack_start_db",
    "velocity_scale",
    "filter_cutoff_offset_cents",
    "filter_resonance_scale",
];

/// Allowed members of an RFC 0052 document's `info` block.
const INFO_FIELDS: [&str; 9] = [
    "id",
    "name",
    "description",
    "tags",
    "color",
    "revision",
    "parent",
    "hash",
    "origin",
];

/// A validated model read from a file (or the built-in `Oscairn` model).
#[derive(Clone, Debug, PartialEq)]
pub struct LoadedModel {
    pub id: String,
    pub name: String,
    pub model: Model,
}

impl LoadedModel {
    /// The built-in `Oscairn` model.
    pub fn built_in() -> LoadedModel {
        LoadedModel {
            id: BUILT_IN_ID.into(),
            name: BUILT_IN_NAME.into(),
            model: Model::neutral(),
        }
    }
}

/// One model an instance lists: the built-in one (`path: None`) or a file/item folder's
/// (`path: Some(...)`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub id: String,
    pub name: String,
    pub sha256: String,
    pub path: Option<PathBuf>,
}

impl Listed {
    pub fn built_in() -> Listed {
        Listed {
            id: BUILT_IN_ID.into(),
            name: BUILT_IN_NAME.into(),
            sha256: String::new(),
            path: None,
        }
    }
}

/// Whether `id` is a valid model identifier (1..=128 ASCII chars in `A-Z`, `a-z`, `0-9`, `.`,
/// `-`, `_`).
pub fn is_valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

/// The models in `folders`: the built-in `Oscairn` model first (index 0), then every valid
/// `<name>.ofm-model/model.json` folder or legacy flat `.json` file found across `folders`,
/// deduplicated by `id` (keeping the first seen) and sorted by `id`, at most `MAX_MODELS` in all.
/// A file the reader refuses, or whose id an earlier model already has, is left out and its reason
/// pushed to `refused`. Missing folders are skipped.
pub fn list(folders: &[PathBuf], refused: &mut Vec<String>) -> Vec<Listed> {
    let mut out = vec![Listed::built_in()];
    let mut discovered: Vec<Listed> = Vec::new();
    for folder in folders {
        let Ok(entries) = std::fs::read_dir(folder) else {
            continue;
        };
        let mut candidates: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                let is_item_dir = p.is_dir()
                    && p.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.ends_with(FOLDER_SUFFIX) && n.len() > FOLDER_SUFFIX.len());
                let is_legacy_json = p.is_file() && p.extension().is_some_and(|x| x == "json");
                is_item_dir || is_legacy_json
            })
            .collect();
        candidates.sort();
        for path in candidates {
            match read(&path) {
                Ok(m) if m.id == BUILT_IN_ID || discovered.iter().any(|l| l.id == m.id) => {
                    refused.push(format!(
                        "{}: id {} is already another model's; the first one is kept",
                        path.display(),
                        m.id
                    ));
                }
                Ok(m) => discovered.push(Listed {
                    id: m.id,
                    name: m.name,
                    sha256: String::new(),
                    path: Some(path),
                }),
                Err(e) => refused.push(e),
            }
        }
    }
    discovered.sort_by(|a, b| a.id.cmp(&b.id));
    for item in discovered {
        if out.len() == MAX_MODELS {
            if let Some(p) = &item.path {
                refused.push(format!(
                    "{}: more than {MAX_MODELS} models; this one and any after it are left out",
                    p.display()
                ));
            }
            break;
        }
        out.push(item);
    }
    out
}

/// Read and check the model item folder (`<name>.ofm-model`) or document file at `path`.
/// Refuses symlinks. The error names the path and what is wrong with it.
pub fn read(path: &Path) -> Result<LoadedModel, String> {
    let fail = |p: &Path, e: String| format!("{}: {e}", p.display());
    let meta = std::fs::symlink_metadata(path).map_err(|e| fail(path, e.to_string()))?;
    if meta.file_type().is_symlink() {
        return Err(fail(path, "symlinks are not allowed".into()));
    }
    let doc_path = if meta.is_dir() {
        let p = path.join(DOCUMENT);
        let dmeta = std::fs::symlink_metadata(&p).map_err(|e| fail(&p, e.to_string()))?;
        if dmeta.file_type().is_symlink() {
            return Err(fail(&p, "symlinks are not allowed".into()));
        }
        p
    } else {
        path.to_path_buf()
    };
    let mut text = String::new();
    std::fs::File::open(&doc_path)
        .and_then(|f| f.take(MAX_FILE_BYTES as u64 + 1).read_to_string(&mut text))
        .map_err(|e| fail(&doc_path, e.to_string()))?;
    if text.len() > MAX_FILE_BYTES {
        return Err(fail(&doc_path, format!("larger than {MAX_FILE_BYTES} bytes")));
    }
    parse(&text).map_err(|e| fail(&doc_path, e))
}

/// Check a model file's JSON text (RFC 0052 `org.oscairn.fm.model` or legacy `org.oscairn.fm/model`)
/// and build its [`LoadedModel`].
pub fn parse(text: &str) -> Result<LoadedModel, String> {
    if text.len() > MAX_FILE_BYTES {
        return Err(format!("larger than {MAX_FILE_BYTES} bytes"));
    }
    let root = json::parse(text).map_err(|e| format!("not valid JSON: {e}"))?;
    let obj = root.as_object().ok_or("not a JSON object")?;

    let (id, name) = if obj.contains_key("format") {
        parse_rfc52_header(obj)?
    } else if obj.contains_key("kind") {
        parse_legacy_header(obj)?
    } else {
        return Err(format!("no `format`: an FM model says \"format\": \"{FORMAT}\""));
    };

    let mut m = Model::neutral();
    if let Some(x) = obj.get("carrier_full_dbfs") {
        m.carrier_full_dbfs = number(x, "carrier_full_dbfs", -48.0, 0.0)?;
    }
    if let Some(x) = obj.get("carrier_level_db") {
        let curve = numbers::<CARRIER_LEVEL_KNOTS>(x, "carrier_level_db", -120.0, 0.0)?;
        check_non_decreasing(&curve, "carrier_level_db")?;
        if curve.last().copied() != Some(0.0) {
            return Err(format!(
                "`carrier_level_db` ends at {}: it ends at 0",
                curve.last().copied().unwrap_or(0.0)
            ));
        }
        m.carrier_level_db = curve;
    }
    if let Some(x) = obj.get("modulator_level_db") {
        let curve = numbers::<MODULATOR_LEVEL_KNOTS>(x, "modulator_level_db", -120.0, 12.0)?;
        check_non_decreasing(&curve, "modulator_level_db")?;
        m.modulator_level_db = curve;
    }
    if let Some(x) = obj.get("feedback_scale") {
        m.feedback_scale = number(x, "feedback_scale", 0.0, 4.0)?;
    }
    if let Some(x) = obj.get("carrier_feedback") {
        m.carrier_feedback = numbers::<FEEDBACK_LEVELS>(x, "carrier_feedback", 0.0, 4.0)?;
    }
    if let Some(x) = obj.get("attack_time_scale") {
        m.attack_time_scale = number(x, "attack_time_scale", 0.25, 4.0)?;
    }
    if let Some(x) = obj.get("decay_time_scale") {
        m.decay_time_scale = number(x, "decay_time_scale", 0.25, 4.0)?;
    }
    if let Some(x) = obj.get("release_time_scale") {
        m.release_time_scale = number(x, "release_time_scale", 0.25, 4.0)?;
    }
    if let Some(x) = obj.get("attack_over_db") {
        m.attack_over_db = number(x, "attack_over_db", 0.1, 12.0)?;
    }
    if let Some(x) = obj.get("attack_start_db") {
        m.attack_start_db = number(x, "attack_start_db", 24.0, 96.0)?;
    }
    if let Some(x) = obj.get("velocity_scale") {
        m.velocity_scale = number(x, "velocity_scale", 0.0, 2.0)?;
    }
    if let Some(x) = obj.get("filter_cutoff_offset_cents") {
        m.filter_cutoff_offset_cents = number(x, "filter_cutoff_offset_cents", -2400.0, 2400.0)?;
    }
    if let Some(x) = obj.get("filter_resonance_scale") {
        m.filter_resonance_scale = number(x, "filter_resonance_scale", 0.25, 4.0)?;
    }

    Ok(LoadedModel { id, name, model: m })
}

fn parse_rfc52_header(obj: &BTreeMap<String, Value>) -> Result<(String, String), String> {
    if let Some(key) = obj.keys().find(|k| !FIELDS.contains(&k.as_str())) {
        return Err(format!("unknown field `{key}`"));
    }
    match obj.get("format") {
        Some(Value::String(k)) if k == FORMAT => {}
        Some(other) => return Err(format!("format is {other}, not \"{FORMAT}\": not an FM model")),
        None => return Err(format!("no `format`: an FM model says \"format\": \"{FORMAT}\"")),
    }
    match obj.get("version") {
        Some(v) if v.as_u64() == Some(VERSION) => {}
        Some(v) => return Err(format!("version {v}: this FM plugin reads version {VERSION}")),
        None => return Err("no `version`".into()),
    }
    let info = obj.get("info").and_then(Value::as_object).ok_or("no `info` object")?;
    if let Some(key) = info.keys().find(|k| !INFO_FIELDS.contains(&k.as_str())) {
        return Err(format!("unknown field `info.{key}`"));
    }
    let id = text_field(info, "id", 128)?.ok_or("no `info.id`")?;
    if !is_valid_id(&id) {
        return Err(format!(
            "`info.id` {id:?} has a character other than A-Z, a-z, 0-9, '.', '-' and '_'"
        ));
    }
    let name = text_field(info, "name", 256)?.ok_or("no `info.name`")?;
    if let Some(d) = info.get("description") {
        let s = d.as_str().ok_or("`info.description` is not a string")?;
        if s.len() > 4096 {
            return Err(format!("`info.description` is {} bytes: at most 4096", s.len()));
        }
    }
    if let Some(tags) = info.get("tags") {
        let a = tags.as_array().ok_or("`info.tags` is not an array")?;
        for (i, t) in a.iter().enumerate() {
            if t.as_str().is_none() {
                return Err(format!("`info.tags[{i}]` is not a string"));
            }
        }
    }
    for key in ["color", "revision", "parent", "hash"] {
        if let Some(v) = info.get(key) {
            if v.as_str().is_none() {
                return Err(format!("`info.{key}` is not a string"));
            }
        }
    }
    if let Some(origin) = info.get("origin") {
        if !matches!(origin, Value::Null | Value::Object(_)) {
            return Err("`info.origin` is not null or an object".into());
        }
    }
    Ok((id, name))
}

fn parse_legacy_header(obj: &BTreeMap<String, Value>) -> Result<(String, String), String> {
    if let Some(key) = obj.keys().find(|k| !LEGACY_FIELDS.contains(&k.as_str())) {
        return Err(format!("unknown field `{key}`"));
    }
    match obj.get("kind") {
        Some(Value::String(k)) if k == KIND => {}
        Some(other) => return Err(format!("kind is {other}, not \"{KIND}\": not an FM model")),
        None => return Err(format!("no `kind`: an FM model says \"kind\": \"{KIND}\"")),
    }
    match obj.get("version") {
        Some(v) if v.as_u64() == Some(VERSION) => {}
        Some(v) => return Err(format!("version {v}: this FM plugin reads version {VERSION}")),
        None => return Err("no `version`".into()),
    }
    let id = text_field(obj, "id", 128)?.ok_or("no `id`")?;
    if !is_valid_id(&id) {
        return Err(format!(
            "`id` {id:?} has a character other than A-Z, a-z, 0-9, '.', '-' and '_'"
        ));
    }
    let name = text_field(obj, "name", 64)?.ok_or("no `name`")?;
    text_field(obj, "notes", 4096)?;
    Ok((id, name))
}

fn text_field(obj: &BTreeMap<String, Value>, key: &str, max: usize) -> Result<Option<String>, String> {
    let Some(x) = obj.get(key) else {
        return Ok(None);
    };
    let s = x.as_str().ok_or_else(|| format!("`{key}` is not a string"))?;
    if s.is_empty() || s.len() > max {
        return Err(format!("`{key}` is {} bytes: 1 to {max}", s.len()));
    }
    if s.chars().any(char::is_control) && key != "notes" {
        return Err(format!("`{key}` has a control character"));
    }
    Ok(Some(s.to_string()))
}

fn number(x: &Value, at: &str, min: f64, max: f64) -> Result<f64, String> {
    let n = x.as_f64().ok_or_else(|| format!("`{at}` is {x}, not a number"))?;
    if !(min..=max).contains(&n) {
        return Err(format!("`{at}` is {n}: {min} to {max}"));
    }
    Ok(n)
}

fn numbers<const N: usize>(x: &Value, at: &str, min: f64, max: f64) -> Result<[f64; N], String> {
    let a = x.as_array().ok_or_else(|| format!("`{at}` is not an array"))?;
    if a.len() != N {
        return Err(format!("`{at}` has {} entries: it has {N}", a.len()));
    }
    let mut out = [0.0f64; N];
    for (i, (o, n)) in out.iter_mut().zip(a).enumerate() {
        *o = number(n, &format!("{at}[{i}]"), min, max)?;
    }
    Ok(out)
}

fn check_non_decreasing(a: &[f64], at: &str) -> Result<(), String> {
    for (i, w) in a.windows(2).enumerate() {
        if let (Some(&prev), Some(&cur)) = (w.first(), w.get(1)) {
            if cur < prev {
                return Err(format!("`{at}[{}]` is {cur}: it is below `{at}[{i}]` ({prev})", i + 1));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINIMAL: &str = r#"{"format": "org.oscairn.fm.model", "version": 1, "info": {"id": "com.example.fm.test", "name": "Test", "description": "", "tags": [], "color": "", "revision": "", "parent": "", "hash": "", "origin": null}}"#;
    const MINIMAL_LEGACY: &str =
        r#"{"kind": "org.oscairn.fm/model", "version": 1, "id": "com.example.fm.test", "name": "Test"}"#;

    fn with(extra: &str) -> String {
        format!("{}, {extra}}}", MINIMAL.strip_suffix('}').unwrap())
    }

    #[test]
    fn a_minimal_file_is_the_built_in_model() {
        let m = parse(MINIMAL).unwrap();
        assert_eq!((m.id.as_str(), m.name.as_str()), ("com.example.fm.test", "Test"));
        assert_eq!(m.model, Model::neutral());

        let leg = parse(MINIMAL_LEGACY).unwrap();
        assert_eq!(leg, m);
    }

    #[test]
    fn every_field_reads() {
        let carrier = (0..CARRIER_LEVEL_KNOTS)
            .map(|i| format!("{}", -80.0 + i as f64 * 5.0))
            .collect::<Vec<_>>()
            .join(", ");
        let modulator = (0..MODULATOR_LEVEL_KNOTS)
            .map(|i| format!("{}", -62.0 + i as f64 * 2.0))
            .collect::<Vec<_>>()
            .join(", ");
        let text = with(&format!(
            r#""carrier_full_dbfs": -12.0, "carrier_level_db": [{carrier}],
            "modulator_level_db": [{modulator}], "feedback_scale": 1.5,
            "carrier_feedback": [1.0, 0.2, 0.2, 0.2, 0.2, 0.2, 0.2, 0.2],
            "attack_time_scale": 0.5, "decay_time_scale": 1.25, "release_time_scale": 2.0,
            "attack_over_db": 2.0, "attack_start_db": 48.0, "velocity_scale": 1.2,
            "filter_cutoff_offset_cents": -300.0, "filter_resonance_scale": 1.5"#
        ));
        let m = parse(&text).unwrap().model;
        assert_eq!(m.carrier_full_dbfs, -12.0);
        assert_eq!(m.carrier_level_db[0], -80.0);
        assert_eq!(m.carrier_level_db[CARRIER_LEVEL_KNOTS - 1], 0.0);
        assert_eq!(m.modulator_level_db[0], -62.0);
        assert_eq!(m.feedback_scale, 1.5);
        assert_eq!(m.carrier_feedback[1], 0.2);
        assert_eq!(m.attack_time_scale, 0.5);
        assert_eq!(m.decay_time_scale, 1.25);
        assert_eq!(m.release_time_scale, 2.0);
        assert_eq!(m.attack_over_db, 2.0);
        assert_eq!(m.attack_start_db, 48.0);
        assert_eq!(m.velocity_scale, 1.2);
        assert_eq!(m.filter_cutoff_offset_cents, -300.0);
        assert_eq!(m.filter_resonance_scale, 1.5);
    }

    #[test]
    fn a_bad_file_is_refused_saying_why() {
        let short_carrier = vec!["0"; CARRIER_LEVEL_KNOTS - 1].join(",");
        let non_mono_carrier = [
            -70.0, -60.0, -65.0, -50.0, -45.0, -40.0, -35.0, -30.0, -25.0, -20.0, -15.0, -12.0, -9.0, -6.0, -4.0, -2.0,
            0.0,
        ]
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(",");
        let bad_end_carrier = vec!["-1.0"; CARRIER_LEVEL_KNOTS].join(",");
        let cases = [
            ("[]".to_string(), "not a JSON object"),
            ("{".to_string(), "not valid JSON"),
            (
                MINIMAL.replace("org.oscairn.fm.model", "org.oscairn.organ.voicing"),
                "not an FM model",
            ),
            (
                MINIMAL_LEGACY.replace("org.oscairn.fm/model", "org.oscairn.organ/voicing"),
                "not an FM model",
            ),
            (MINIMAL.replace(r#""version": 1"#, r#""version": 2"#), "reads version 1"),
            (MINIMAL.replace(r#""id": "com.example.fm.test", "#, ""), "no `info.id`"),
            (MINIMAL.replace("com.example.fm.test", "bad/id"), "has a character"),
            (with(r#""colour": 1"#), "unknown field `colour`"),
            (with(r#""carrier_full_dbfs": 1"#), "-48 to 0"),
            (
                with(&format!(r#""carrier_level_db": [{short_carrier}]"#)),
                "has 16 entries",
            ),
            (
                with(&format!(r#""carrier_level_db": [{non_mono_carrier}]"#)),
                "is below",
            ),
            (
                with(&format!(r#""carrier_level_db": [{bad_end_carrier}]"#)),
                "ends at 0",
            ),
            (with(r#""feedback_scale": 5"#), "0 to 4"),
            (with(r#""attack_time_scale": 0.1"#), "0.25 to 4"),
            (with(r#""velocity_scale": -0.5"#), "0 to 2"),
            (with(r#""filter_cutoff_offset_cents": 3000"#), "-2400 to 2400"),
            (with(r#""filter_resonance_scale": 10"#), "0.25 to 4"),
        ];
        for (text, want) in &cases {
            match parse(text) {
                Ok(_) => panic!("accepted: {text}"),
                Err(e) => assert!(e.contains(want), "{text}: {e:?} does not say {want:?}"),
            }
        }
        let control = r#"{"format": "org.oscairn.fm.model", "version": 1, "info": {"id": "x.y", "name": "a\u0007b"}}"#;
        assert!(parse(control).err().unwrap().contains("control character"));
        let big = format!("{}{}", MINIMAL, " ".repeat(MAX_FILE_BYTES));
        assert!(parse(&big).err().unwrap().contains("larger than"));
    }
}
