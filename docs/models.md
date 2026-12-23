# Models and hidden settings

An FM **model** is the instrument-specific data applied when turning raw parameter values into
physical quantities: carrier and modulator level curves, feedback scaling, envelope time scaling
and attack rise constants, velocity sensitivity scaling, and filter cutoff and resonance scaling.
In the core it is `fm_core::model::Model` (`crates/fm-core/src/model.rs`); sounds are prepared
with `Prepared::new_with_model` (`crates/fm-core/src/engine.rs`).

The parameters are in [parameters.md](parameters.md). No model sets a parameter's default: every
parameter default comes from `crates/fm-core/src/params.rs` (`PARAMS`), so the "Model default"
column of [parameters.md](parameters.md) says No on every row.

## What a model is

A model is a **data item**, not compiled code: an RFC 0052 managed item folder
`<name>.ofm-model/model.json` of format `org.oscairn.fm.model`, version 1 (declared in
`Types/org.oscairn.fm/model.json` and read by `crates/fm-clap/src/model.rs`).
`docs/model.schema.json` is its schema. Legacy flat `.json` files of kind `org.oscairn.fm/model`
are also accepted by the reader for backward compatibility.

The Yamaha FM-X model (`Models-Yamaha/Yamaha FM-X.ofm-model/model.json`) ships as the separate
model package `org.oscairn.fm.yamaha` (`kind: "models"`, `tools/release/models/yamaha.conf`; see
[Packaging](#packaging)).

The one model in the code is the **built-in** model, `Model::neutral()`, id
`org.oscairn.fm.neutral`, name `Oscairn`: what the plugin plays with zero model packages
installed, and the value of every field a model document leaves out.

## The file format

```json
{
  "format": "org.oscairn.fm.model",
  "version": 1,
  "info": {
    "id": "com.example.fm.bright",
    "name": "Bright",
    "description": "",
    "tags": [],
    "color": "",
    "revision": "",
    "parent": "",
    "hash": "",
    "origin": null
  }
}
```

That is a whole, valid model: the built-in `Oscairn` model under another name. The rules, which
both the reader (`crates/fm-clap/src/model.rs`) and `docs/model.schema.json` enforce:

- The file is a JSON object of at most 1 MiB (`MAX_FILE_BYTES`); symlinks are refused.
- `format` must be `"org.oscairn.fm.model"` and `version` must be `1` (or legacy `"kind":
  "org.oscairn.fm/model"` with `"version": 1`); anything else is refused.
- Any member not defined by the format is refused (`unknown field ...`).
- Every member is checked for its type, range and exact array length. A value out of range is
  refused, not clamped.
- Any optional member left out takes `Model::neutral()`'s value, so older files continue to load.

| Member | Type | Required | Range | Meaning |
| --- | --- | --- | --- | --- |
| `format` | const | yes | `"org.oscairn.fm.model"` | The RFC 0052 item type and format. |
| `version` | const | yes | `1` | The format version. |
| `info` | object | yes | `id` (1..=128 ASCII `A-Z`, `a-z`, `0-9`, `.`, `-`, `_`), `name` (1..=256 bytes, no control chars), optional `description`, `tags`, `color`, `revision`, `parent`, `hash`, `origin` | Standard RFC 0052 item metadata. Saved states name the model by `info.id`. |
| `carrier_full_dbfs` | number | no | -48 to 0 | `Model.carrier_full_dbfs`: peak level of a lone full-level sine carrier on routing 1, in dBFS (default `-17.64`). |
| `carrier_level_db` | array | no | 17 numbers, -120 to 0, non-decreasing, last entry 0 | `Model.carrier_level_db`: carrier level curve (dB re 99) at knots 12..20, 30..90, 99. |
| `modulator_level_db` | array | no | 32 numbers, -120 to 12, non-decreasing | `Model.modulator_level_db`: modulator level curve (dB re 4 pi rad) at knots 6, 9, ..., 99. |
| `feedback_scale` | number | no | 0 to 4 | `Model.feedback_scale`: multiplier on operator feedback phase deviation (default `1.0`). |
| `carrier_feedback` | array | no | 8 numbers, 0 to 4 | `Model.carrier_feedback`: carrier self-feedback scaling at feedback levels 0 to 7. |
| `attack_time_scale` | number | no | 0.25 to 4 | `Model.attack_time_scale`: multiplier on operator envelope attack times (default `1.0`). |
| `decay_time_scale` | number | no | 0.25 to 4 | `Model.decay_time_scale`: multiplier on operator envelope decay 1 and decay 2 times (default `1.0`). |
| `release_time_scale` | number | no | 0.25 to 4 | `Model.release_time_scale`: multiplier on operator envelope release times (default `1.0`). |
| `attack_over_db` | number | no | 0.1 to 12 | `Model.attack_over_db`: overshoot above full level approached by rising envelope segments, in dB (default `1.52`). |
| `attack_start_db` | number | no | 24 to 96 | `Model.attack_start_db`: minimum depth below full level where an attack starts, in dB (default `56.3`). |
| `velocity_scale` | number | no | 0 to 2 | `Model.velocity_scale`: multiplier on operator level velocity sensitivity in dB (default `1.0`). |
| `filter_cutoff_offset_cents` | number | no | -2400 to 2400 | `Model.filter_cutoff_offset_cents`: offset added to filter cutoff frequency, in cents (default `0.0`). |
| `filter_resonance_scale` | number | no | 0.25 to 4 | `Model.filter_resonance_scale`: multiplier on filter Q (default `1.0`). |

## Shipped models

| File | Id | Name | Package | Summary |
| --- | --- | --- | --- | --- |
| (built in) | `org.oscairn.fm.neutral` | Oscairn | `org.oscairn.fm` | Built-in defaults (`Model::neutral()`). Always available with zero model packages installed. |
| `Models-Yamaha/Yamaha FM-X.ofm-model/model.json` | `org.oscairn.fm.yamaha-fm-x` | Yamaha FM-X | `org.oscairn.fm.yamaha` | Measured Yamaha FM-X level curves, carrier self-feedback ratios, and envelope rise constants. |

## A complete model

`crates/fm-clap/tests/docs.rs` reads this block with the plugin's reader so it stays valid:

```json
{
  "format": "org.oscairn.fm.model",
  "version": 1,
  "info": {
    "id": "com.example.fm.worked-example",
    "name": "Worked example",
    "description": "Illustrative values only: slightly brighter filter and snappier attack.",
    "tags": [],
    "color": "",
    "revision": "",
    "parent": "",
    "hash": "",
    "origin": null
  },
  "carrier_full_dbfs": -17.64,
  "carrier_level_db": [
    -74.03, -70.67, -69.53, -68.86, -68.61, -65.8, -63.84, -63.38, -61.06,
    -52.81, -44.84, -37.14, -29.55, -21.99, -14.45, -6.921, 0.0
  ],
  "modulator_level_db": [
    -83.86, -77.63, -71.98, -66.41, -63.35, -60.17, -57.84, -55.5,
    -53.21, -50.92, -48.63, -46.36, -44.08, -41.81, -39.55, -37.28,
    -35.02, -32.76, -30.5, -28.24, -25.98, -23.72, -21.46, -19.2,
    -16.94, -14.68, -12.42, -10.17, -7.909, -5.651, -3.393, -1.132
  ],
  "feedback_scale": 1.1,
  "carrier_feedback": [1.0, 0.18451, 0.18445, 0.18446, 0.18446, 0.18446, 0.18453, 0.18554],
  "attack_time_scale": 0.8,
  "decay_time_scale": 1.0,
  "release_time_scale": 1.0,
  "attack_over_db": 1.52,
  "attack_start_db": 56.3,
  "velocity_scale": 1.0,
  "filter_cutoff_offset_cents": 200.0,
  "filter_resonance_scale": 1.0
}
```

## Validating

```sh
cargo run --release -p fmbench --bin model-check -- "Models-Yamaha/Yamaha FM-X.ofm-model/model.json"
```

prints `<file>: ok, <id> "<name>"`, or `refused:` and why, with the same reader the plugin uses,
and exits non-zero when a file is refused.

## Packaging

- The main plugin package (`org.oscairn.fm`, `tools/release/release.conf`) declares the
  `org.oscairn.fm.model` managed item type (`Types/org.oscairn.fm/model.json`) in its Format 4
  init library part (`org.oscairn.fm.init`).
- The Yamaha FM-X model ships separately as `org.oscairn.fm.yamaha` (`kind: "models"`,
  `tools/release/models/yamaha.conf`, tagged `yamaha-v*`), built by
  `.github/workflows/release-models.yml` and `tools/release/manifest.py --model`.

## Installing

When an instance starts (`init`), it lists `Oscairn` at index 0 and discovers installed models:

- **Under Oscairn** (a host providing `oscairn.assets/draft-5`): `item_count`/`item_get` for type
  `org.oscairn.fm.model`, version 1.
- **Under older Oscairn hosts** (`oscairn.assets` draft 2 to 4): `library_root` for
  `org.oscairn.fm.models` (version `1.0.0` or later) and `org.oscairn.fm.user-models`.
- **Under any other CLAP host:** `Oscairn FM/Items/org.oscairn.fm.model`, `Oscairn FM/Models`,
  `Items/org.oscairn.fm.model`, and `Models` beside the `.clap` bundle.

Valid models are deduplicated by `id` (keeping the first seen), sorted by `id` after `Oscairn`,
and capped at 64 models (`MAX_MODELS`). Refused files are logged via `CLAP_EXT_LOG` (or stderr).

## Selecting and per-note latching

Models are chosen through the RFC 0052 `oscairn.item-choice/draft-1` extension (`set_item` /
`get_item`) for picker `"model"` and type `"org.oscairn.fm.model"`, bound to the `"item-picker"`
element in `Layouts/fm.json` and `Layouts/fm-compact.json`. The legacy `model` CLAP parameter
(id `10001`, module `Model`) is kept as hidden, stepped, and read-only for backward compatibility
with saved states.

1. On the main thread, `set_item` validates the item document (or selects built-in `Oscairn` when
   `item` is null) and publishes the new `Model` to the audio thread through a wait-free triple
   buffer (no locks, no allocations on the audio thread).
2. At the start of the next block, the engine latches every currently sounding lane onto the
   prepared sound it started with and re-prepares the sound contexts for the new model. Sounding
   notes keep the model they started with through release; new notes play the newly selected model.

## Compatibility of saved states

States (`crates/fm-clap/src/state.rs`) save the active model's stable `id` on a `model <id>` line
(and `model_sha256 <hex>` when a content hash is known) after `selected ...`, and omit both lines
when the active model is built-in `Oscairn` so every state saved under `Oscairn` remains
byte-for-byte compatible with prior versions. Loading a state whose model id is not installed logs
a warning and falls back safely to `Oscairn`.

## The fixed data (not settings)

| Data | Where | What it is |
|---|---|---|
| The 88 routings | `crates/fm-core/src/routing.rs` | which operator modulates which, the carriers and the feedback path, as data; the `algorithm` parameter picks one |
| The operator forms | `crates/fm-core/src/forms_data.rs`, `forms_build.rs` | the Q14 single-cycle tables of the seven forms, written by the build script from the measured data |
| The laws | `crates/fm-core/src/laws.rs` | the measured level, envelope, feedback, pitch, LFO, filter and pan tables and curves |
| The controller box curves | `crates/fm-core/src/curves_data.rs` | the measured preset curves a box's bank, type and parameters select |
| The controller box sources and destinations | `crates/fm-core/src/boxes.rs` | the reference's source and destination numbers the box parameters use |

## Hidden settings

These are the settings a sound or a state carries that no CLAP parameter exposes. The table
is checked against the code by `crates/fm-clap/tests/docs.rs`: the value column must match the constant or
file the row names.

| Setting | Value | Where |
|---|---|---|
| State header | `fm-state 1` | `crates/fm-clap/src/state.rs`, `HEADER` |
| State size limit | 1048576 | `crates/fm-clap/src/state.rs`, `MAX_BYTES` (bytes) |
| Sound blob magic | `OFMS` | `crates/fm-core/src/sound.rs`, `MAGIC` |
| Sound blob version | 1 | `crates/fm-core/src/sound.rs`, `VERSION` |
| Sound text header | `fm-sound/1` | `crates/fm-core/src/sound.rs`, `from_text` (the first line) |
| Sound blob header size | 20 | `crates/fm-core/src/sound.rs`, `blob_len` (the header before the count x (id, value) items) |
| Output bus id | 10000 | `crates/fm-clap/src/shell.rs`, `BUS_ID` |
| Output bus range | 0 to 8 | `crates/fm-clap/src/ffi.rs`, `params_info` (0 to `PORTS` - 1, `PORTS` 9) |
| Model id | 10001 | `crates/fm-clap/src/shell.rs`, `MODEL_ID` |
| Layout format | `oscairn.layout` | `Layouts/fm.json`, `Layouts/fm-compact.json` |
| Layout version | 2 | `Layouts/fm.json`, `Layouts/fm-compact.json` |
| Layout pages | `operators`, `voice`, `filter`, `part` | `Layouts/fm.json`, `Layouts/fm-compact.json` |
| Layout screen modes | `full`, `compact` | `Layouts/fm.json` (`full`), `Layouts/fm-compact.json` (`compact`) |
| Layout element kinds | `item-picker`, `knob`, `label`, `list`, `selection`, `switch`, `widget` | `Layouts/fm.json`, `Layouts/fm-compact.json` |

## Adding a parameter

A parameter is a row in `crates/fm-core/src/params.rs` (`COMMON`, `FILTER`, `PART`, `BOX`
or `OP`), a status in `crates/fm-core/src/coverage.rs`, a row in `docs/coverage.md`, a row in
the table of [parameters.md](parameters.md) and, if it is to be shown, an element in both
layout files. `crates/fm-clap/tests/docs.rs` fails when the table in parameters.md and the parameter list
disagree, and the existing `params` tests fail when the table is not sorted, an id is reused
or a default is outside its range.
