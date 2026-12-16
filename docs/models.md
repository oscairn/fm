# Models, presets and hidden settings

This plugin has **no model, preset or voicing data**. There is no model struct, no model
file format, no model asset type, no model selector and no shipped preset: the engine is
activated with the sound contexts' parameter values and plays nothing else
(`crates/fm-clap/src/shell.rs`, `activate`, `publish` and `load`; the core's `Engine::new`
takes a sample rate only). Every parameter's default comes from the parameter table
(`crates/fm-core/src/params.rs`, `PARAMS`) and no parameter's default is set by a model, so
the "Model default" column of [parameters.md](parameters.md) says No on every row.

What the repository does hold is data of other kinds, and the settings that are not CLAP
parameters. They are listed here because a reader who wants to make their own sound has to
know which of them are fixed and which are written per sound.

## The fixed data (not settings)

| Data | Where | What it is |
|---|---|---|
| The 88 routings | `crates/fm-core/src/routing.rs` | which operator modulates which, the carriers and the feedback path, as data; the `algorithm` parameter picks one |
| The operator forms | `crates/fm-core/src/forms_data.rs`, `forms_build.rs` | the Q14 single-cycle tables of the seven forms, written by the build script from the measured data |
| The laws | `crates/fm-core/src/laws.rs` | the measured level, envelope, feedback, pitch, LFO, filter and pan tables and curves |
| The controller box curves | `crates/fm-core/src/curves_data.rs` | the measured preset curves a box's bank, type and parameters select |
| The controller box sources and destinations | `crates/fm-core/src/boxes.rs` | the reference's source and destination numbers the box parameters use |

None of these is a parameter and none is written by a sound or a state; a change to any of
them is a change to the code.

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
| Layout format | `oscairn.layout` | `Layouts/fm.json`, `Layouts/fm-compact.json` |
| Layout version | 2 | `Layouts/fm.json`, `Layouts/fm-compact.json` |
| Layout pages | `operators`, `voice`, `filter`, `part` | `Layouts/fm.json`, `Layouts/fm-compact.json` |
| Layout screen modes | `full`, `compact` | `Layouts/fm.json` (`full`), `Layouts/fm-compact.json` (`compact`) |
| Layout element kinds | `knob`, `label`, `list`, `selection`, `switch`, `widget` | `Layouts/fm.json`, `Layouts/fm-compact.json` |

The output bus is a CLAP parameter (id 10000) but not a sound parameter: it is not in the
sound format, it is held per sound context (`Slot::bus`) and it appears in a state's `sound`
line. The sound name is held per sound context (`Main::names`) and appears in a state's
`sound` line; it is not a parameter either. A sound's name is at most 63 bytes
(`crates/fm-clap/src/ffi.rs`, `contexts_prepare`); the limit is code, not a setting, so it has
no row in the table.

The layout files are not read by the plugin: they are the host's and the editor's. Their
`pages` hold `label`, `list`, `knob`, `switch`, `selection` and `widget` elements. The operators page is
five `widget` elements sharing one `selection` named `operator` (the operator table chooses it; the selection's own
buttons are hidden by a rule that is never true), whose files are in `Layouts/widgets/` and which name the parameters they
draw by id: `operators.slint` (each operator's level, coarse ratio, fine, mode and detune: 40
parameters), `algorithm.slint` (the algorithm and feedback, ids 30 and 31), `envelopes.slint` (each
operator's four envelope times and levels and its output level: 72 parameters), `stages.slint` (the chosen operator's
envelope stages: 64) and `scaling.slint` (its key scaling and velocity: 64), each in the order its file says.
Each has a `fallback` element (a `list` or a `label`) for a host that does not draw widgets. The
widgets' parameters are the ones the plugin reports through `oscairn.ui`'s `param_hint`
(`crates/fm-clap/src/ffi.rs`, `view_field` and `FM_VIEW`, view 1), by their ids; that mapping is
code, not a setting, and no file states it.

The algorithm widget's table of the 88 routings is made from `fm_core::routing::ROUTINGS` by
`crates/fm-clap/tests/widget_tables.rs`, which fails when `algorithm.slint` differs from it
(`FM_WRITE_TABLE=1` rewrites it).

## Making your own sound

There is no model to make. A sound is the parameter values of a sound context, and the
plugin, the sound format and the state format take them in three ways:

1. **In the host**, through the parameters: every parameter is automatable and stepped
   ([parameters.md](parameters.md)); a `CLAP_EVENT_PARAM_VALUE` acts on the sound its
   `channel` selects, or with channel -1 on every sound a channel selects.
2. **As a sound**, in the sound format's text form (`docs/sound-format.md`): a first line
   `fm-sound/1`, then `name=value` items, operator parameters as `op1.name` to `op8.name`.
   `oscairn.sound-contexts`' `prepare` takes that text and parameter values
   (`crates/fm-clap/src/ffi.rs`, `contexts_prepare`), and `tools/fmbench` reads the same
   form (`fmbench coverage SOUND`).
3. **As a state**, in the state text form (`crates/fm-clap/src/state.rs`, and
   `docs/plugin.md`, "State"): `fm-state 1`, a `selected` line with the sound each MIDI
   channel selects, then each prepared sound with its slot, output bus and name, its sound in
   the sound format's text form, and `end`.

A sound that names no parameter keeps every default in [parameters.md](parameters.md); a
state that names no sound leaves slot 0 at its defaults. Both forms refuse anything
malformed whole (`crates/fm-clap/src/state.rs`, `read`; `crates/fm-core/src/sound.rs`,
`from_text` and `from_blob`).

## Adding a parameter

A parameter is a row in `crates/fm-core/src/params.rs` (`COMMON`, `FILTER`, `PART`, `BOX`
or `OP`), a status in `crates/fm-core/src/coverage.rs`, a row in `docs/coverage.md`, a row in
the table of [parameters.md](parameters.md) and, if it is to be shown, an element in both
layout files. `crates/fm-clap/tests/docs.rs` fails when the table in parameters.md and the parameter list
disagree, and the existing `params` tests fail when the table is not sorted, an id is reused
or a default is outside its range.