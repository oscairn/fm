# Parameters

The FM plugin (`org.oscairn.fm`, `crates/fm-clap`) has 1017 CLAP parameters: every sound
parameter of the sound format (`crates/fm-core/src/params.rs`, `PARAMS`, 1015 of them),
the output bus (CLAP id 10000, `crates/fm-clap/src/shell.rs`, `BUS_ID`), and the model
selector (CLAP id 10001, `crates/fm-clap/src/shell.rs`, `MODEL_ID`). This file
lists every one. The table is checked against the code by `crates/fm-clap/tests/docs.rs`: the
ids, names, modules, minimums, maximums, defaults, stepped flags and layout pages must match
`fm_core::params::PARAMS`, the module and name rules in `crates/fm-clap/src/ffi.rs`
(`params_info`) and `Layouts/fm.json` and `Layouts/fm-compact.json`, and a row says "Not played
yet" exactly when `fm_core::coverage::status` says the engine does not play the parameter. The
"Unit / value labels", "Model default" and rest of the "What it does" columns are not checked by
a test.

The "What it does" column is the first clause of the parameter's row in `docs/coverage.md`
(the law the engine plays, whose status `crates/fm-core/src/coverage.rs` holds); a status other
than played is put in front of it. A text that starts "As X" gives the same law as X's row (`opN`
is any operator, `boxN` any box). It is not a new description of the model.

A parameter's id is its index in `PARAMS` and never moves: host automation and saved
states point at it. New parameters go at the end of their group (the sound format's id
ranges, `docs/sound-format.md`).

## How the host sees a parameter

- Every parameter is automatable and stepped (`CLAP_PARAM_IS_AUTOMATABLE |
  CLAP_PARAM_IS_STEPPED`, `crates/fm-clap/src/ffi.rs`, `params_info`); none is
  modulatable (`PARAM_MOD` is not taken).
- Inside the plugin a parameter is one `i16` in an atomic (`Slot::values`,
  `crates/fm-clap/src/shell.rs`); a host's double is rounded and clamped to the range
  (`raw`), and the cutoff break points are taken only while they stay ascending.
- Value text is the integer (`params_to_text`); the output bus shows `Main` for 0 and
  `Bus n` otherwise, and text back is the integer or `Bus n` (`params_from_text`). The model
  parameter shows the model's display name (`Neutral` for 0) and accepts a model name, id, or
  index.
- A `CLAP_EVENT_PARAM_VALUE` acts on the sound its `channel` selects, or with channel -1
  on every sound a channel selects; `get_value` shows the sound channel 0 selects. A
  parameter takes effect at the start of the next stretch the sound renders in (a
  preparation), not at its frame (`docs/plugin.md`, "Coalescing").
- The module string is `Common` (ids 0-40), `Filter` (100-134), `Part` (200-255),
  `Controllers` (256-555, 600-627), `Operator n` (1000 + 100 op + k), `Output` (10000) or `Model` (10001).
- The saved state (`crates/fm-clap/src/state.rs`) holds every sound parameter of a sound
  in the sound format's text form, not one value per parameter; a parameter a state does
  not name keeps the default below. The output bus is part of the state's `sound` line.

## Layout pages

Both layout files (`Layouts/fm.json`, full screen, and `Layouts/fm-compact.json`,
compact) have the same four pages; the compact file differs only in `screen`.

| Page id | Title | Holds |
| --- | --- | --- |
| `operators` | Operators | five widgets: a table of each operator's level, coarse ratio, fine, mode and detune (it chooses the operator), every operator's amplitude envelope, the chosen operator's envelope stages and its key scaling and velocity, and the algorithm (with the feedback) as a signal flow |
| `voice` | Voice | the voice LFO, the pitch, pan and key-on delay parameters |
| `filter` | Filter | the filter and filter envelope parameters |
| `part` | Part | the part, portamento, bend, velocity and sound LFO parameters |

Most parameters are on no page: the pages hold the controls the layout shows. The operators
page shows the algorithm, the feedback, and each operator's level, coarse ratio, fine, mode,
detune and four envelope times and levels; key scaling and level velocity are on no page.
"none" in the table means no page of either layout file shows the parameter.

## The table

"Model default" says whether a model sets the parameter's default. No FM model sets parameter
defaults: every parameter default comes from `crates/fm-core/src/params.rs` (`PARAMS`), so every
row says No. See [models.md](models.md).

| Id | Name | Module | Min | Max | Default | Stepped | Unit / value labels | Pages | Model default | What it does |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | random_pan | Common | 0 | 127 | 0 | yes | depth 0 to 127 (a note moves up to depth / 2 pan positions either way) | voice | No | Uniform within depth / 2 positions either way, a draw a note from the sound's own source (only when the depth is above 0) |
| 1 | alternate_pan | Common | -64 | 63 | 0 | yes | pan positions, -64 to 63 (0 centre) | voice | No | The first note of the sound at its side, the next at the other, and so on (the alternation itself unmeasured: the existing profile's choice) |
| 2 | scaling_pan | Common | -64 | 63 | 0 | yes | pan positions, -64 to 63 (0 centre) | voice | No | Depth / 32 positions a key below key 60 and above key 64 (note shift applied), none between, +63 as 64 |
| 3 | key_on_delay | Common | 0 | 127 | 0 | yes | time value 0 to 127 | voice | No | The note starts this long after its note-on, to the frame (the existing profile's measured table of 64-frame blocks at 44.1 kHz, as time: 0 to 8.08 s, the same time at every rate) |
| 4 | key_on_delay_sync | Common | 0 | 1 | 0 | yes | 0 off, 1 on | voice | No | On: the note waits key_on_delay_length at the host's tempo instead of key_on_delay's time (the plugin takes the tempo from the host's transport each block; 120 quarter notes a minute until a host gives one) |
| 5 | key_on_delay_length | Common | 5 | 21 | 14 | yes | 5 to 21: 1/16, 1/8 triplet, dotted 1/16, 1/8, 1/4 triplet, dotted 1/8, 1/4, 1/2 triplet, dotted 1/4, 1/2, whole triplet, dotted 1/2, 4 to 8 quarters | voice | No | 1/16, 1/8 triplet, dotted 1/16, 1/8, 1/4 triplet, dotted 1/8, 1/4, 1/2 triplet, dotted 1/4, 1/2, whole triplet, dotted 1/2, 4 to 8 quarters, with key_on_delay_sync on (off, it changes nothing: measured, length 21 at time 0 starts at once and length 5 at time 40 waits time 40's 1.43 s) |
| 6 | pitch_velocity | Common | -64 | 63 | 0 | yes | sensitivity, -64 to 63 | voice | No | Measured depth table times a measured velocity curve, cents, every operator, on the grid |
| 7 | random_pitch | Common | 0 | 127 | 0 | yes | depth 0 to 127 | voice | No | Whole steps of 18.75 cents, uniform within depth / 4 steps either way, cut towards 0, ratio-mode operators, a draw a note from the sound's own source (started again when the sound is installed) |
| 8 | pitch_key_follow | Common | 0 | 127 | 96 | yes | 0 to 127 is -200 % to +200 % by a measured table (96 is 100 %) | voice | No | Measured percent table (96 is 100 %), straight in cents about the centre key, ratio-mode operators |
| 9 | pitch_key_centre | Common | 0 | 127 | 60 | yes | key, 0 to 127 (60 is C4) | voice | No | As pitch_key_follow |
| 10 | pitch_eg_level_initial | Common | -50 | 50 | 0 | yes | pitch envelope level, -50 to 50 | none | No | The common pitch envelope (ratio-mode operators): 37.5-cent steps at depth 8 octaves (wider beyond +-35), straight in cents between levels |
| 11 | pitch_eg_level_attack | Common | -50 | 50 | 0 | yes | pitch envelope level, -50 to 50 | none | No | As pitch_eg_level_initial |
| 12 | pitch_eg_level_decay1 | Common | -50 | 50 | 0 | yes | pitch envelope level, -50 to 50 | none | No | As pitch_eg_level_initial |
| 13 | pitch_eg_level_decay2 | Common | -50 | 50 | 0 | yes | pitch envelope level, -50 to 50 | none | No | As pitch_eg_level_initial |
| 14 | pitch_eg_level_release | Common | -50 | 50 | 0 | yes | pitch envelope level, -50 to 50 | none | No | As pitch_eg_level_initial |
| 15 | pitch_eg_time_attack | Common | 0 | 99 | 0 | yes | time value 0 to 99 | none | No | A constant rate, a whole multiple of 0.05619 cents/ms (time 0 instant) |
| 16 | pitch_eg_time_decay1 | Common | 0 | 99 | 0 | yes | time value 0 to 99 | none | No | As pitch_eg_time_attack |
| 17 | pitch_eg_time_decay2 | Common | 0 | 99 | 0 | yes | time value 0 to 99 | none | No | As pitch_eg_time_attack |
| 18 | pitch_eg_time_release | Common | 0 | 99 | 0 | yes | time value 0 to 99 | none | No | As pitch_eg_time_attack |
| 19 | pitch_eg_depth_velocity | Common | 0 | 7 | 0 | yes | 0 to 7 | none | No | Levels and rates times the measured share left at the velocity (times unchanged) |
| 20 | pitch_eg_depth | Common | 0 | 3 | 0 | yes | 0 to 3: 8, 2, 1, 0.5 octaves | none | No | 1, 1/4, 1/8, 1/16 of the widest (8, 2, 1, 0.5 octaves) |
| 21 | pitch_eg_time_key_follow | Common | 0 | 7 | 0 | yes | 0 to 7 | none | No | Rates times 1 + s (key - 3) / 33 |
| 22 | lfo_wave | Common | 0 | 5 | 0 | yes | 0 triangle, 1 saw down, 2 saw up, 3 square, 4 sine, 5 sample and hold | voice | No | The voice LFO, one a voice, evaluated every 16 frames (docs/design.md, 2.3): triangle, saw down, saw up, square, sine, sample and hold (a new value each cycle), from phase 0 the triangle and saw down at their top, saw up and square at their bottom (as measured) |
| 23 | lfo_speed | Common | 0 | 99 | 30 | yes | rate value 0 to 99 (normal range) | voice | No | The normal range's measured rate table (speed range normal only) |
| 24 | lfo_phase | Common | 0 | 3 | 0 | yes | 0 to 3: 0, 90, 180, 270 degrees | voice | No | Starts a quarter of a cycle further per value |
| 25 | lfo_delay | Common | 0 | 99 | 0 | yes | time value 0 to 99 | voice | No | The six-operator model's hold, then a fade in as long (straight, at control rate) |
| 26 | lfo_key_on_reset | Common | 0 | 1 | 0 | yes | 0 off, 1 on | voice | No | On: each note's LFO from its start phase |
| 27 | lfo_pitch_depth | Common | 0 | 99 | 0 | yes | depth 0 to 99 | voice | No | Twice the six-operator depth (depth × 165 / 64 steps, 99 as 256) times each operator's offset, ratio-mode operators |
| 28 | lfo_amp_depth | Common | 0 | 99 | 0 | yes | depth 0 to 99 | voice | No | Each operator loses, straight in dB from the LFO's top, the measured offset-7 swing times its offset's eighths, through the carrier envelope's bend below about 45 dB |
| 29 | lfo_filter_depth | Common | 0 | 99 | 0 | yes | depth 0 to 99 | voice | No | The voice LFO's value at each step's end (as its pitch route: the triangle from its top) moves the cutoff 68 cents a depth step at its peak |
| 30 | algorithm | Common | 1 | 88 | 69 | yes | routing 1 to 88 | operators | No | The 88 routings as data, checked against the model's documented chart (routing 70 as the reference plays it: 1 and 2 both modulate 3) |
| 31 | feedback | Common | 0 | 7 | 0 | yes | 0 to 7 | operators | No | A modulator feeds back its own output: 2^(f - 9) cycles of phase per unit of the sum of its last two outputs |
| 32 | lfo_speed_range | Common | 0 | 1 | 1 | yes | 0 normal, 1 extended | none | No | Normal or extended |
| 33 | lfo_extended_speed | Common | 0 | 415 | 60 | yes | rate value 0 to 415 (extended range) | none | No | The extended range's measured rate table, every fifth value, straight between (0.002 to 1357 Hz) |
| 34 | macro_depth | Common | -99 | 99 | 0 | yes | macro value -99 to 99 | none | No | Added to modulators' levels, divided by 1 + feedback (cut towards 0) on the operator that feeds back, per sound |
| 35 | macro_ratio | Common | -99 | 99 | 0 | yes | macro value -99 to 99 | none | No | Ratio-mode modulators: a measured table at 9 ratios and 79 values, straight between both, at least 0.5, then on the grid |
| 36 | macro_attack | Common | -99 | 99 | 0 | yes | macro value -99 to 99 | none | No | Added to modulators' attack time values (0-99) |
| 37 | macro_decay | Common | -99 | 99 | 0 | yes | macro value -99 to 99 | none | No | Added to modulators' decay 1 and decay 2 times |
| 38 | macro_sustain | Common | -99 | 99 | 0 | yes | macro value -99 to 99 | none | No | Added to modulators' decay 2 levels |
| 39 | macro_release | Common | -99 | 99 | 0 | yes | macro value -99 to 99 | none | No | Added to modulators' release times |
| 40 | macro_texture | Common | -99 | 99 | 0 | yes | macro value -99 to 99 | none | No | Moves the forms of the carriers (below 0) or the modulators (above) along the measured path of form places, coming round past +-99, per sound |
| 100 | filter_type | Filter | 0 | 21 | 21 | yes | 0 to 21: the model's 18 types in order, 21 thru (9, 18, 20 none: thru) | filter | No | The stored values 0-8, 10-17, 19 are the model's 18 types in its order, 21 thru (9, 18 and 20 are none: played as thru, reported) |
| 101 | cutoff | Filter | 0 | 1023 | 1023 | yes | cutoff value 0 to 1023 | filter | No | The existing profile's measured table (Hz at every value, each within 10 of a measured one), straight in Hz between its 193 measured points, 14.3 Hz to 7350 Hz (F = 1 at 44.1 kHz; at lower rates a sixth of the rate) |
| 102 | cutoff_velocity | Filter | -64 | 63 | 0 | yes | sensitivity, -64 to 63 | filter | No | At +63 a measured curve in cents (-9609 at velocity 1, 0 near 114, +1201 at 127), negative sensitivities mirroring the velocity, others scaling downward moves in cents and upward ones in frequency ratio |
| 103 | resonance | Filter | 0 | 127 | 10 | yes | resonance 0 to 127 | filter | No | Q 0.5 × 2^(r / 16), the damping held to the least Q at the cutoff |
| 104 | resonance_velocity | Filter | -64 | 63 | 0 | yes | sensitivity, -64 to 63 | none | No | The Q divided by 1 + share × h(127 - velocity), h measured (0.25 at 7, 1 at 31, 3 at 63, straight beyond), negative sensitivities mirroring the velocity |
| 105 | hpf_cutoff | Filter | 0 | 1023 | 0 | yes | cutoff value 0 to 1023 | filter | No | The high-pass (Q 1) after the low-pass of the 12 dB and 6 dB low-pass + high-pass types, the cutoff's table |
| 106 | distance | Filter | -128 | 127 | 0 | yes | -128 to 127 | filter | No | The dual types' second section at F × 2^(d / 16), up to F = 1.75, its damping limited only where it would turn unstable |
| 107 | filter_gain | Filter | 0 | 255 | 255 | yes | 0 to 255 (255 is 0 dB, 0.375 dB a step below) | filter | No | 0.375 dB a step below 255, 0 silent, through thru too (thru at 255 runs nothing) |
| 108 | filter_eg_time_hold | Filter | 0 | 127 | 0 | yes | time value 0 to 127 | filter | No | The hold at the hold level, measured every fourth value to 96 (straight between, held above) |
| 109 | filter_eg_time_attack | Filter | 0 | 127 | 0 | yes | time value 0 to 127 | filter | No | Each segment takes its time value's duration whatever its distance (one measured table for attack, decay 1, decay 2 and release: every second value 22-92 and 100, 108; 0-20 instant, 96 and up 11.85 s), straight in cents (the reference's segments bend up to about 90 cents), evaluated a step with the frames inside a step exact |
| 110 | filter_eg_time_decay1 | Filter | 0 | 127 | 0 | yes | time value 0 to 127 | filter | No | As filter_eg_time_attack |
| 111 | filter_eg_time_decay2 | Filter | 0 | 127 | 0 | yes | time value 0 to 127 | filter | No | As filter_eg_time_attack |
| 112 | filter_eg_time_release | Filter | 0 | 127 | 0 | yes | time value 0 to 127 | filter | No | As filter_eg_time_attack, from the level at the key's release (pedal: at the pedal's) |
| 113 | filter_eg_level_hold | Filter | -128 | 127 | 0 | yes | level -128 to 127 | none | No | 75 cents a step, times the depth's share |
| 114 | filter_eg_level_attack | Filter | -128 | 127 | 0 | yes | level -128 to 127 | filter | No | As filter_eg_level_hold |
| 115 | filter_eg_level_decay1 | Filter | -128 | 127 | 0 | yes | level -128 to 127 | filter | No | As filter_eg_level_hold |
| 116 | filter_eg_level_decay2 | Filter | -128 | 127 | 0 | yes | level -128 to 127 | filter | No | As filter_eg_level_hold |
| 117 | filter_eg_level_release | Filter | -128 | 127 | 0 | yes | level -128 to 127 | filter | No | As filter_eg_level_hold |
| 118 | filter_eg_depth | Filter | -64 | 63 | 40 | yes | -64 to 63 | filter | No | The share of the levels that moves the cutoff, measured at -64, -32, 0, 16, 32, 48, 63 (-1 to 1.004), straight between |
| 119 | filter_eg_time_velocity_segment | Filter | 0 | 4 | 4 | yes | 0 attack, 1 attack and decay, 2 decay, 3 attack and release, 4 all | none | No | The segments the time velocity reaches: attack |
| 120 | filter_eg_time_velocity | Filter | -64 | 63 | 0 | yes | -64 to 63 | none | No | Positive: sens × (velocity - 1) / 127 off the time values reached |
| 121 | filter_eg_depth_velocity | Filter | -64 | 63 | 0 | yes | -64 to 63 | none | No | The depth times 1 + share × (g(velocity) - 1), g measured per curve at +63, negative sensitivities mirroring the velocity |
| 122 | filter_eg_depth_velocity_curve | Filter | 0 | 4 | 2 | yes | 0 to 4 | none | No | As filter_eg_depth_velocity |
| 123 | filter_eg_time_key_follow | Filter | -64 | 63 | 0 | yes | -64 to 63 | none | No | Times 2^(-1.79 × sens / 63 × octaves from the centre key) |
| 124 | filter_eg_time_key_centre | Filter | 0 | 127 | 24 | yes | key, 0 to 127 (60 is C4) | none | No | As filter_eg_time_key_follow |
| 125 | cutoff_key_follow | Filter | -64 | 63 | 10 | yes | -64 to 63: 3.125 % a step about key 60 (+63 is 200 %) | filter | No | 3.125 % steps (+63 plays 200 %) about key 60 (note shift applied), straight in frequency within each octave, exact at whole octaves |
| 126 | cutoff_break1 | Filter | 0 | 124 | 36 | yes | key; the breaks stay ascending, so break n runs from n - 1 to 123 + n | none | No | The cutoff scaling offsets straight between the break points by key, held outside, 37.5 cents a step |
| 127 | cutoff_break2 | Filter | 1 | 125 | 48 | yes | key; the breaks stay ascending, so break n runs from n - 1 to 123 + n | none | No | As cutoff_break1 |
| 128 | cutoff_break3 | Filter | 2 | 126 | 60 | yes | key; the breaks stay ascending, so break n runs from n - 1 to 123 + n | none | No | As cutoff_break1 |
| 129 | cutoff_break4 | Filter | 3 | 127 | 72 | yes | key; the breaks stay ascending, so break n runs from n - 1 to 123 + n | none | No | As cutoff_break1 |
| 130 | cutoff_offset1 | Filter | -128 | 127 | 0 | yes | -128 to 127 | none | No | As cutoff_break1 |
| 131 | cutoff_offset2 | Filter | -128 | 127 | 0 | yes | -128 to 127 | none | No | As cutoff_break1 |
| 132 | cutoff_offset3 | Filter | -128 | 127 | 0 | yes | -128 to 127 | none | No | As cutoff_break1 |
| 133 | cutoff_offset4 | Filter | -128 | 127 | 0 | yes | -128 to 127 | none | No | As cutoff_break1 |
| 134 | hpf_key_follow | Filter | -64 | 63 | 0 | yes | -64 to 63: 3.125 % a step about key 60 (+63 is 200 %) | none | No | As cutoff_key_follow, on the high-pass of the low-pass + high-pass types |
| 200 | mono_poly | Part | 0 | 1 | 1 | yes | 0 mono, 1 poly | part | No | Mono: one voice, last-note priority |
| 201 | key_assign | Part | 0 | 1 | 1 | yes | 0 single, 1 multi | part | No | Single (poly): a key played again retriggers its sounding note (the same fade, unmeasured) |
| 202 | portamento | Part | 0 | 1 | 1 | yes | 0 off, 1 on | part | No | On (the documented default): from the pitch the sound's latest note has now, ratio-mode operators only |
| 203 | portamento_time | Part | 0 | 127 | 64 | yes | time value 0 to 127 | part | No | Measured rate table every fourth value, straight in log rate between, straight in semitones, in steps of 9.977 ms of a clock shared by every sound (the reference's period; its phase against a note is not known) |
| 204 | portamento_mode | Part | 0 | 1 | 1 | yes | 0 fingered, 1 full-time | part | No | Fingered, full-time |
| 205 | portamento_time_mode | Part | 0 | 3 | 0 | yes | 0 to 3 | part | No | Rate 1 keeps the rate |
| 206 | bend_up | Part | -48 | 24 | 2 | yes | semitones at full bend up, -48 to 24 | part | No | The pitch at full bend up (+8191), whole cents then whole steps, each cut towards 0, ratio-mode operators only (fixed-mode ones do not follow: measured), from the event's frame |
| 207 | bend_down | Part | -48 | 24 | -2 | yes | semitones at full bend down, -48 to 24 | part | No | The pitch at full bend down (-8192), as bend_up |
| 208 | detune | Part | -128 | 127 | 0 | yes | -128 to 127: cents by a measured table, none within 2 of 0 | part | No | Cents, not hertz (the same at every key): measured every eighth value, nothing within 2 of 0, straight between, ratio-mode operators |
| 209 | note_shift | Part | -48 | 48 | 0 | yes | semitones -48 to 48 | part | No | Whole semitones before the pitch grid |
| 210 | tuning_scale | Part | 0 | 212 | 0 | yes | 0 equal temperament, 1-5 pure major, pure minor, Werckmeister, Kirnberger, Valloti and Young, 6 quarter shift, 7 quarter tone, 8 eighth tone, 9 Indian, 10-12 Arabic 1-3 | none | No | Cents by pitch class from the root (the A stays), ratio-mode operators; 13 and up play as equal temperament |
| 211 | tuning_root | Part | 0 | 11 | 0 | yes | 0 C to 11 B | none | No | The tuning tables turn with the root |
| 212 | velocity_depth | Part | 0 | 127 | 64 | yes | 0 to 127 (64 is no change) | part | No | V d / 64 + 2 (o - 64), at most 127 |
| 213 | velocity_offset | Part | 0 | 127 | 64 | yes | 0 to 127 (64 is no change) | part | No | As velocity_depth |
| 214 | slfo_phase | Part | 0 | 5 | 0 | yes | 0 to 5: 0, 90, 120, 180, 240, 270 degrees | none | No | The sound LFO, one a sound, evaluated every 16 frames (docs/design.md, 3.6): starts at 0, 90, 120, 180, 240 or 270 degrees |
| 215 | slfo_wave | Part | 0 | 12 | 0 | yes | 0 to 12: triangle, triangle 0 to 1, saw up, saw down, squares 1/4, 1/3, 1/2, 2/3, 3/4, trapezoid, sample and hold, sample and hold 2, user | part | No | Triangle from 0 up, triangle 0 to 1, saw up 0 to 1, saw down 0 to -1, squares from their top for 1/4, 1/3, 1/2, 2/3, 3/4 of the cycle, trapezoid (the triangle doubled and clipped), two sample and holds (a uniform value a cycle; the second plays as the first: docs/known-differences.md), the user wave |
| 216 | slfo_speed | Part | 0 | 63 | 32 | yes | rate value 0 to 63 | part | No | Measured rate table, every value (0 stands still, 1 is 0.0019 Hz, 2 is 0.062 Hz, about a doubling every 8 values to 11.86 Hz) |
| 217 | slfo_tempo_sync | Part | 0 | 1 | 0 | yes | 0 off, 1 on | part | No | On: a cycle lasts slfo_tempo_speed's note length at the host's tempo (120 until a host gives one), set again when the host's tempo changes |
| 218 | slfo_tempo_speed | Part | 5 | 24 | 11 | yes | 5 to 24: 5 to 21 as key_on_delay_length, 22 to 24 are 16, 32, 64 quarters | none | No | As slfo_tempo_sync: 5-21 the key-on delay's note lengths (1/16 to 8 quarters), 22-24 16, 32 and 64 quarters |
| 219 | slfo_delay | Part | 0 | 127 | 0 | yes | time value 0 to 127 | part | No | An envelope on the LFO from its start: delay (0), fade in (straight up), hold (1; 127 for ever), fade out (straight down), then 0 |
| 220 | slfo_fade_in | Part | 0 | 127 | 0 | yes | time value 0 to 127 | part | No | As slfo_delay |
| 221 | slfo_hold | Part | 0 | 127 | 127 | yes | time value 0 to 127 | none | No | As slfo_fade_in |
| 222 | slfo_fade_out | Part | 0 | 127 | 64 | yes | time value 0 to 127 | none | No | As slfo_fade_in |
| 223 | slfo_key_on_reset | Part | 0 | 2 | 2 | yes | 0 each, 1 first, 2 off | none | No | Each: every note starts the phase and envelope again |
| 224 | slfo_dest1 | Part | 0 | 78 | 2 | yes | the reference's destination 0 to 78 | none | No | The reference's numbers: 71 the voice LFO's speed, 74 feedback, 75 operator frequency, 76 form, 77 detune, 78 level played |
| 225 | slfo_depth1 | Part | 0 | 127 | 0 | yes | depth 0 to 127 | none | No | At the LFO's top (bottom for level), after each operator's box and ratio: frequency 3600/127 cents a step (17 depths within 0.3 cents) |
| 226 | slfo_dest2 | Part | 0 | 78 | 4 | yes | the reference's destination 0 to 78 | none | No | As slfo_dest1 |
| 227 | slfo_depth2 | Part | 0 | 127 | 0 | yes | depth 0 to 127 | none | No | As slfo_depth1 |
| 228 | slfo_dest3 | Part | 0 | 78 | 4 | yes | the reference's destination 0 to 78 | none | No | As slfo_dest1 |
| 229 | slfo_depth3 | Part | 0 | 127 | 0 | yes | depth 0 to 127 | none | No | As slfo_depth1 |
| 230 | slfo_user_cycle | Part | 0 | 6 | 6 | yes | 0 to 6: 2, 3, 4, 6, 8, 12, 16 steps | none | No | The user wave: 2, 3, 4, 6, 8, 12 or 16 steps a cycle, a step s plays s / 64, +63 as full scale |
| 231 | slfo_user_slope | Part | 0 | 3 | 0 | yes | 0 off, 1 up, 2 down, 3 both | none | No | Off |
| 232 | slfo_step1 | Part | -64 | 63 | 0 | yes | -64 to 63: step s plays s / 64, +63 as full scale | none | No | As slfo_user_cycle |
| 233 | slfo_step2 | Part | -64 | 63 | 0 | yes | -64 to 63: step s plays s / 64, +63 as full scale | none | No | As slfo_user_cycle |
| 234 | slfo_step3 | Part | -64 | 63 | 0 | yes | -64 to 63: step s plays s / 64, +63 as full scale | none | No | As slfo_user_cycle |
| 235 | slfo_step4 | Part | -64 | 63 | 0 | yes | -64 to 63: step s plays s / 64, +63 as full scale | none | No | As slfo_user_cycle |
| 236 | slfo_step5 | Part | -64 | 63 | 0 | yes | -64 to 63: step s plays s / 64, +63 as full scale | none | No | As slfo_user_cycle |
| 237 | slfo_step6 | Part | -64 | 63 | 0 | yes | -64 to 63: step s plays s / 64, +63 as full scale | none | No | As slfo_user_cycle |
| 238 | slfo_step7 | Part | -64 | 63 | 0 | yes | -64 to 63: step s plays s / 64, +63 as full scale | none | No | As slfo_user_cycle |
| 239 | slfo_step8 | Part | -64 | 63 | 0 | yes | -64 to 63: step s plays s / 64, +63 as full scale | none | No | As slfo_user_cycle |
| 240 | slfo_step9 | Part | -64 | 63 | 0 | yes | -64 to 63: step s plays s / 64, +63 as full scale | none | No | As slfo_user_cycle |
| 241 | slfo_step10 | Part | -64 | 63 | 0 | yes | -64 to 63: step s plays s / 64, +63 as full scale | none | No | As slfo_user_cycle |
| 242 | slfo_step11 | Part | -64 | 63 | 0 | yes | -64 to 63: step s plays s / 64, +63 as full scale | none | No | As slfo_user_cycle |
| 243 | slfo_step12 | Part | -64 | 63 | 0 | yes | -64 to 63: step s plays s / 64, +63 as full scale | none | No | As slfo_user_cycle |
| 244 | slfo_step13 | Part | -64 | 63 | 0 | yes | -64 to 63: step s plays s / 64, +63 as full scale | none | No | As slfo_user_cycle |
| 245 | slfo_step14 | Part | -64 | 63 | 0 | yes | -64 to 63: step s plays s / 64, +63 as full scale | none | No | As slfo_user_cycle |
| 246 | slfo_step15 | Part | -64 | 63 | 0 | yes | -64 to 63: step s plays s / 64, +63 as full scale | none | No | As slfo_user_cycle |
| 247 | slfo_step16 | Part | -64 | 63 | 0 | yes | -64 to 63: step s plays s / 64, +63 as full scale | none | No | As slfo_user_cycle |
| 248 | slfo_random_speed | Part | 0 | 127 | 0 | yes | 0 to 127 | none | No | Each cycle runs at 1 + depth / 128 x a uniform value in [-1, 1) times the stored rate, drawn again at every cycle (and at a key-on with reset), without tempo sync only (not measured with it); measured 2026-12-15 on this part type: uniform over that span at depth 127 (speeds 32 and 48: Kolmogorov distance 0.15 and 0.07 of 54 and 65 cycles, the 5 % limits 0.19 and 0.17) and at 64 (speeds 40 and 48: 0.16 and 0.11 of 89 and 175 cycles, just over the limits 0.14 and 0.10, the means 0.97 and 0.98), rates above about 8 Hz not readable on the recorder (round 5's ceiling of 1.5 times the rate at speed 56 is that); at speed 24 the 45 cycles read wider (up to 2.5 times); the engine (test) |
| 249 | amp_eg_attack_offset | Part | -64 | 63 | 0 | yes | -64 to 63 | none | No | Every operator's attack time times 2^(offset / 4), held within attack times 0-99's, a positive offset on carriers only |
| 250 | amp_eg_decay_offset | Part | -64 | 63 | 0 | yes | -64 to 63 | none | No | 1.5 time values a step (rounded) added to every operator's decay 1 and decay 2 times |
| 251 | amp_eg_sustain_offset | Part | -64 | 63 | 0 | yes | -64 to 63 | none | No | Decay 2 level steps from a measured table at even offsets -22 to +32 (odd ones halfway, 1.5 a step beyond, unmeasured) |
| 252 | amp_eg_release_offset | Part | -64 | 63 | 0 | yes | -64 to 63 | none | No | As amp_eg_decay_offset, on release times |
| 253 | filter_eg_depth_offset | Part | -64 | 63 | 0 | yes | -64 to 63 | none | No | 2 depth values a step added to filter_eg_depth, held within -64..+63 |
| 254 | cutoff_offset | Part | -64 | 63 | 0 | yes | -64 to 63 | none | No | 8 cutoff values a step added to the cutoff, held within 0-1023 |
| 255 | resonance_offset | Part | -64 | 63 | 0 | yes | -64 to 63 | none | No | 2 resonance values a step added to the resonance (and the wide band-pass's width), held within 0-127 |
| 256 | knob1 | Controllers | 0 | 1023 | 512 | yes | 0 to 1023 (1023 plays as 1024) | none | No | Assignable knob 1 as a box source (8): the raw value, 1023 as 1024 |
| 257 | knob2 | Controllers | 0 | 1023 | 512 | yes | 0 to 1023 (1023 plays as 1024) | none | No | As knob1, source 9 |
| 258 | knob3 | Controllers | 0 | 1023 | 512 | yes | 0 to 1023 (1023 plays as 1024) | none | No | As knob1, source 10 |
| 259 | knob4 | Controllers | 0 | 1023 | 512 | yes | 0 to 1023 (1023 plays as 1024) | none | No | As knob1, source 11 |
| 260 | knob5 | Controllers | 0 | 1023 | 512 | yes | 0 to 1023 (1023 plays as 1024) | none | No | As knob1, source 12 |
| 261 | knob6 | Controllers | 0 | 1023 | 512 | yes | 0 to 1023 (1023 plays as 1024) | none | No | As knob1, source 13 |
| 262 | knob7 | Controllers | 0 | 1023 | 512 | yes | 0 to 1023 (1023 plays as 1024) | none | No | As knob1, source 14 |
| 263 | knob8 | Controllers | 0 | 1023 | 512 | yes | 0 to 1023 (1023 plays as 1024) | none | No | As knob1, source 15 |
| 264 | ribbon | Controllers | 0 | 127 | 0 | yes | 0 to 127 | none | No | The ribbon as a box source (6), by the controllers' map (below, box_src) |
| 265 | switch1 | Controllers | 0 | 1 | 0 | yes | 0 off, 1 on | none | No | Assignable switch 1 as a box source (16): off 0, on 1024 |
| 266 | switch2 | Controllers | 0 | 1 | 0 | yes | 0 off, 1 on | none | No | As switch1, source 17 |
| 267 | lane1 | Controllers | 0 | 1023 | 0 | yes | 0 to 1023 (1023 plays as 1024) | none | No | Motion sequence lane 1 as a box source (18), as the host computes it: as a knob, 0 a lane that is off |
| 268 | lane2 | Controllers | 0 | 1023 | 0 | yes | 0 to 1023 (1023 plays as 1024) | none | No | As lane1, source 19 |
| 269 | lane3 | Controllers | 0 | 1023 | 0 | yes | 0 to 1023 (1023 plays as 1024) | none | No | As lane1, source 20 |
| 270 | lane4 | Controllers | 0 | 1023 | 0 | yes | 0 to 1023 (1023 plays as 1024) | none | No | As lane1, source 21 |
| 300 | box1_src | Controllers | 0 | 41 | 1 | yes | 0 to 41: the reference's source number | none | No | The source, the reference's number: 0 pitch bend (its 14-bit value / 16), 1 mod wheel, 2 aftertouch, 3 foot controller 1 (CC 11), 4 foot controller 2 (CC 4), 7 breath, a controller's value v as 8 v up to 64 and 512 + (v - 64) x 512 / 63 above (measured on the reference through a sibling part's fine tune: 17 values within 0.1 cent) |
| 301 | box1_dst | Controllers | 0 | 413 | 0 | yes | 0 to 413: the reference's destination number (0 off) | none | No | The destination, the reference's number (0: off) |
| 302 | box1_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | A box's output (curve(c) + o - 1024) x ratio / 8 within +-8192 (o 1024 unipolar, 512 bipolar; +127 as +128), its destination moved by trunc(output x span / 8192), the boxes on one destination summed within +-span (measured on the reference through a sibling part; the limit at 8192 not measured on this part type) |
| 303 | box1_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_ratio) |
| 304 | box1_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | With boxN_curve and its parameters: bank 0 type 0 parameter 5 is linear (measured) |
| 305 | box1_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 306 | box1_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 307 | box1_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 308 | box2_src | Controllers | 0 | 41 | 1 | yes | 0 to 41: the reference's source number | none | No | The source, the reference's number: 0 pitch bend (its 14-bit value / 16), 1 mod wheel, 2 aftertouch, 3 foot controller 1 (CC 11), 4 foot controller 2 (CC 4), 7 breath, a controller's value v as 8 v up to 64 and 512 + (v - 64) x 512 / 63 above (measured on the reference through a sibling part's fine tune: 17 values within 0.1 cent) |
| 309 | box2_dst | Controllers | 0 | 413 | 0 | yes | 0 to 413: the reference's destination number (0 off) | none | No | The destination, the reference's number (0: off) |
| 310 | box2_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | A box's output (curve(c) + o - 1024) x ratio / 8 within +-8192 (o 1024 unipolar, 512 bipolar; +127 as +128), its destination moved by trunc(output x span / 8192), the boxes on one destination summed within +-span (measured on the reference through a sibling part; the limit at 8192 not measured on this part type) |
| 311 | box2_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_ratio) |
| 312 | box2_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | With boxN_curve and its parameters: bank 0 type 0 parameter 5 is linear (measured) |
| 313 | box2_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 314 | box2_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 315 | box2_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 316 | box3_src | Controllers | 0 | 41 | 1 | yes | 0 to 41: the reference's source number | none | No | The source, the reference's number: 0 pitch bend (its 14-bit value / 16), 1 mod wheel, 2 aftertouch, 3 foot controller 1 (CC 11), 4 foot controller 2 (CC 4), 7 breath, a controller's value v as 8 v up to 64 and 512 + (v - 64) x 512 / 63 above (measured on the reference through a sibling part's fine tune: 17 values within 0.1 cent) |
| 317 | box3_dst | Controllers | 0 | 413 | 0 | yes | 0 to 413: the reference's destination number (0 off) | none | No | The destination, the reference's number (0: off) |
| 318 | box3_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | A box's output (curve(c) + o - 1024) x ratio / 8 within +-8192 (o 1024 unipolar, 512 bipolar; +127 as +128), its destination moved by trunc(output x span / 8192), the boxes on one destination summed within +-span (measured on the reference through a sibling part; the limit at 8192 not measured on this part type) |
| 319 | box3_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_ratio) |
| 320 | box3_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | With boxN_curve and its parameters: bank 0 type 0 parameter 5 is linear (measured) |
| 321 | box3_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 322 | box3_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 323 | box3_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 324 | box4_src | Controllers | 0 | 41 | 1 | yes | 0 to 41: the reference's source number | none | No | The source, the reference's number: 0 pitch bend (its 14-bit value / 16), 1 mod wheel, 2 aftertouch, 3 foot controller 1 (CC 11), 4 foot controller 2 (CC 4), 7 breath, a controller's value v as 8 v up to 64 and 512 + (v - 64) x 512 / 63 above (measured on the reference through a sibling part's fine tune: 17 values within 0.1 cent) |
| 325 | box4_dst | Controllers | 0 | 413 | 0 | yes | 0 to 413: the reference's destination number (0 off) | none | No | The destination, the reference's number (0: off) |
| 326 | box4_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | A box's output (curve(c) + o - 1024) x ratio / 8 within +-8192 (o 1024 unipolar, 512 bipolar; +127 as +128), its destination moved by trunc(output x span / 8192), the boxes on one destination summed within +-span (measured on the reference through a sibling part; the limit at 8192 not measured on this part type) |
| 327 | box4_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_ratio) |
| 328 | box4_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | With boxN_curve and its parameters: bank 0 type 0 parameter 5 is linear (measured) |
| 329 | box4_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 330 | box4_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 331 | box4_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 332 | box5_src | Controllers | 0 | 41 | 1 | yes | 0 to 41: the reference's source number | none | No | The source, the reference's number: 0 pitch bend (its 14-bit value / 16), 1 mod wheel, 2 aftertouch, 3 foot controller 1 (CC 11), 4 foot controller 2 (CC 4), 7 breath, a controller's value v as 8 v up to 64 and 512 + (v - 64) x 512 / 63 above (measured on the reference through a sibling part's fine tune: 17 values within 0.1 cent) |
| 333 | box5_dst | Controllers | 0 | 413 | 0 | yes | 0 to 413: the reference's destination number (0 off) | none | No | The destination, the reference's number (0: off) |
| 334 | box5_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | A box's output (curve(c) + o - 1024) x ratio / 8 within +-8192 (o 1024 unipolar, 512 bipolar; +127 as +128), its destination moved by trunc(output x span / 8192), the boxes on one destination summed within +-span (measured on the reference through a sibling part; the limit at 8192 not measured on this part type) |
| 335 | box5_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_ratio) |
| 336 | box5_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | With boxN_curve and its parameters: bank 0 type 0 parameter 5 is linear (measured) |
| 337 | box5_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 338 | box5_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 339 | box5_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 340 | box6_src | Controllers | 0 | 41 | 1 | yes | 0 to 41: the reference's source number | none | No | The source, the reference's number: 0 pitch bend (its 14-bit value / 16), 1 mod wheel, 2 aftertouch, 3 foot controller 1 (CC 11), 4 foot controller 2 (CC 4), 7 breath, a controller's value v as 8 v up to 64 and 512 + (v - 64) x 512 / 63 above (measured on the reference through a sibling part's fine tune: 17 values within 0.1 cent) |
| 341 | box6_dst | Controllers | 0 | 413 | 0 | yes | 0 to 413: the reference's destination number (0 off) | none | No | The destination, the reference's number (0: off) |
| 342 | box6_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | A box's output (curve(c) + o - 1024) x ratio / 8 within +-8192 (o 1024 unipolar, 512 bipolar; +127 as +128), its destination moved by trunc(output x span / 8192), the boxes on one destination summed within +-span (measured on the reference through a sibling part; the limit at 8192 not measured on this part type) |
| 343 | box6_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_ratio) |
| 344 | box6_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | With boxN_curve and its parameters: bank 0 type 0 parameter 5 is linear (measured) |
| 345 | box6_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 346 | box6_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 347 | box6_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 348 | box7_src | Controllers | 0 | 41 | 1 | yes | 0 to 41: the reference's source number | none | No | The source, the reference's number: 0 pitch bend (its 14-bit value / 16), 1 mod wheel, 2 aftertouch, 3 foot controller 1 (CC 11), 4 foot controller 2 (CC 4), 7 breath, a controller's value v as 8 v up to 64 and 512 + (v - 64) x 512 / 63 above (measured on the reference through a sibling part's fine tune: 17 values within 0.1 cent) |
| 349 | box7_dst | Controllers | 0 | 413 | 0 | yes | 0 to 413: the reference's destination number (0 off) | none | No | The destination, the reference's number (0: off) |
| 350 | box7_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | A box's output (curve(c) + o - 1024) x ratio / 8 within +-8192 (o 1024 unipolar, 512 bipolar; +127 as +128), its destination moved by trunc(output x span / 8192), the boxes on one destination summed within +-span (measured on the reference through a sibling part; the limit at 8192 not measured on this part type) |
| 351 | box7_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_ratio) |
| 352 | box7_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | With boxN_curve and its parameters: bank 0 type 0 parameter 5 is linear (measured) |
| 353 | box7_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 354 | box7_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 355 | box7_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 356 | box8_src | Controllers | 0 | 41 | 1 | yes | 0 to 41: the reference's source number | none | No | The source, the reference's number: 0 pitch bend (its 14-bit value / 16), 1 mod wheel, 2 aftertouch, 3 foot controller 1 (CC 11), 4 foot controller 2 (CC 4), 7 breath, a controller's value v as 8 v up to 64 and 512 + (v - 64) x 512 / 63 above (measured on the reference through a sibling part's fine tune: 17 values within 0.1 cent) |
| 357 | box8_dst | Controllers | 0 | 413 | 0 | yes | 0 to 413: the reference's destination number (0 off) | none | No | The destination, the reference's number (0: off) |
| 358 | box8_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | A box's output (curve(c) + o - 1024) x ratio / 8 within +-8192 (o 1024 unipolar, 512 bipolar; +127 as +128), its destination moved by trunc(output x span / 8192), the boxes on one destination summed within +-span (measured on the reference through a sibling part; the limit at 8192 not measured on this part type) |
| 359 | box8_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_ratio) |
| 360 | box8_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | With boxN_curve and its parameters: bank 0 type 0 parameter 5 is linear (measured) |
| 361 | box8_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 362 | box8_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 363 | box8_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 364 | box9_src | Controllers | 0 | 41 | 1 | yes | 0 to 41: the reference's source number | none | No | The source, the reference's number: 0 pitch bend (its 14-bit value / 16), 1 mod wheel, 2 aftertouch, 3 foot controller 1 (CC 11), 4 foot controller 2 (CC 4), 7 breath, a controller's value v as 8 v up to 64 and 512 + (v - 64) x 512 / 63 above (measured on the reference through a sibling part's fine tune: 17 values within 0.1 cent) |
| 365 | box9_dst | Controllers | 0 | 413 | 0 | yes | 0 to 413: the reference's destination number (0 off) | none | No | The destination, the reference's number (0: off) |
| 366 | box9_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | A box's output (curve(c) + o - 1024) x ratio / 8 within +-8192 (o 1024 unipolar, 512 bipolar; +127 as +128), its destination moved by trunc(output x span / 8192), the boxes on one destination summed within +-span (measured on the reference through a sibling part; the limit at 8192 not measured on this part type) |
| 367 | box9_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_ratio) |
| 368 | box9_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | With boxN_curve and its parameters: bank 0 type 0 parameter 5 is linear (measured) |
| 369 | box9_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 370 | box9_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 371 | box9_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 372 | box10_src | Controllers | 0 | 41 | 1 | yes | 0 to 41: the reference's source number | none | No | The source, the reference's number: 0 pitch bend (its 14-bit value / 16), 1 mod wheel, 2 aftertouch, 3 foot controller 1 (CC 11), 4 foot controller 2 (CC 4), 7 breath, a controller's value v as 8 v up to 64 and 512 + (v - 64) x 512 / 63 above (measured on the reference through a sibling part's fine tune: 17 values within 0.1 cent) |
| 373 | box10_dst | Controllers | 0 | 413 | 0 | yes | 0 to 413: the reference's destination number (0 off) | none | No | The destination, the reference's number (0: off) |
| 374 | box10_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | A box's output (curve(c) + o - 1024) x ratio / 8 within +-8192 (o 1024 unipolar, 512 bipolar; +127 as +128), its destination moved by trunc(output x span / 8192), the boxes on one destination summed within +-span (measured on the reference through a sibling part; the limit at 8192 not measured on this part type) |
| 375 | box10_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_ratio) |
| 376 | box10_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | With boxN_curve and its parameters: bank 0 type 0 parameter 5 is linear (measured) |
| 377 | box10_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 378 | box10_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 379 | box10_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 380 | box11_src | Controllers | 0 | 41 | 1 | yes | 0 to 41: the reference's source number | none | No | The source, the reference's number: 0 pitch bend (its 14-bit value / 16), 1 mod wheel, 2 aftertouch, 3 foot controller 1 (CC 11), 4 foot controller 2 (CC 4), 7 breath, a controller's value v as 8 v up to 64 and 512 + (v - 64) x 512 / 63 above (measured on the reference through a sibling part's fine tune: 17 values within 0.1 cent) |
| 381 | box11_dst | Controllers | 0 | 413 | 0 | yes | 0 to 413: the reference's destination number (0 off) | none | No | The destination, the reference's number (0: off) |
| 382 | box11_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | A box's output (curve(c) + o - 1024) x ratio / 8 within +-8192 (o 1024 unipolar, 512 bipolar; +127 as +128), its destination moved by trunc(output x span / 8192), the boxes on one destination summed within +-span (measured on the reference through a sibling part; the limit at 8192 not measured on this part type) |
| 383 | box11_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_ratio) |
| 384 | box11_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | With boxN_curve and its parameters: bank 0 type 0 parameter 5 is linear (measured) |
| 385 | box11_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 386 | box11_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 387 | box11_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 388 | box12_src | Controllers | 0 | 41 | 1 | yes | 0 to 41: the reference's source number | none | No | The source, the reference's number: 0 pitch bend (its 14-bit value / 16), 1 mod wheel, 2 aftertouch, 3 foot controller 1 (CC 11), 4 foot controller 2 (CC 4), 7 breath, a controller's value v as 8 v up to 64 and 512 + (v - 64) x 512 / 63 above (measured on the reference through a sibling part's fine tune: 17 values within 0.1 cent) |
| 389 | box12_dst | Controllers | 0 | 413 | 0 | yes | 0 to 413: the reference's destination number (0 off) | none | No | The destination, the reference's number (0: off) |
| 390 | box12_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | A box's output (curve(c) + o - 1024) x ratio / 8 within +-8192 (o 1024 unipolar, 512 bipolar; +127 as +128), its destination moved by trunc(output x span / 8192), the boxes on one destination summed within +-span (measured on the reference through a sibling part; the limit at 8192 not measured on this part type) |
| 391 | box12_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_ratio) |
| 392 | box12_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | With boxN_curve and its parameters: bank 0 type 0 parameter 5 is linear (measured) |
| 393 | box12_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 394 | box12_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 395 | box12_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 396 | box13_src | Controllers | 0 | 41 | 1 | yes | 0 to 41: the reference's source number | none | No | The source, the reference's number: 0 pitch bend (its 14-bit value / 16), 1 mod wheel, 2 aftertouch, 3 foot controller 1 (CC 11), 4 foot controller 2 (CC 4), 7 breath, a controller's value v as 8 v up to 64 and 512 + (v - 64) x 512 / 63 above (measured on the reference through a sibling part's fine tune: 17 values within 0.1 cent) |
| 397 | box13_dst | Controllers | 0 | 413 | 0 | yes | 0 to 413: the reference's destination number (0 off) | none | No | The destination, the reference's number (0: off) |
| 398 | box13_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | A box's output (curve(c) + o - 1024) x ratio / 8 within +-8192 (o 1024 unipolar, 512 bipolar; +127 as +128), its destination moved by trunc(output x span / 8192), the boxes on one destination summed within +-span (measured on the reference through a sibling part; the limit at 8192 not measured on this part type) |
| 399 | box13_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_ratio) |
| 400 | box13_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | With boxN_curve and its parameters: bank 0 type 0 parameter 5 is linear (measured) |
| 401 | box13_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 402 | box13_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 403 | box13_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 404 | box14_src | Controllers | 0 | 41 | 1 | yes | 0 to 41: the reference's source number | none | No | The source, the reference's number: 0 pitch bend (its 14-bit value / 16), 1 mod wheel, 2 aftertouch, 3 foot controller 1 (CC 11), 4 foot controller 2 (CC 4), 7 breath, a controller's value v as 8 v up to 64 and 512 + (v - 64) x 512 / 63 above (measured on the reference through a sibling part's fine tune: 17 values within 0.1 cent) |
| 405 | box14_dst | Controllers | 0 | 413 | 0 | yes | 0 to 413: the reference's destination number (0 off) | none | No | The destination, the reference's number (0: off) |
| 406 | box14_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | A box's output (curve(c) + o - 1024) x ratio / 8 within +-8192 (o 1024 unipolar, 512 bipolar; +127 as +128), its destination moved by trunc(output x span / 8192), the boxes on one destination summed within +-span (measured on the reference through a sibling part; the limit at 8192 not measured on this part type) |
| 407 | box14_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_ratio) |
| 408 | box14_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | With boxN_curve and its parameters: bank 0 type 0 parameter 5 is linear (measured) |
| 409 | box14_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 410 | box14_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 411 | box14_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 412 | box15_src | Controllers | 0 | 41 | 1 | yes | 0 to 41: the reference's source number | none | No | The source, the reference's number: 0 pitch bend (its 14-bit value / 16), 1 mod wheel, 2 aftertouch, 3 foot controller 1 (CC 11), 4 foot controller 2 (CC 4), 7 breath, a controller's value v as 8 v up to 64 and 512 + (v - 64) x 512 / 63 above (measured on the reference through a sibling part's fine tune: 17 values within 0.1 cent) |
| 413 | box15_dst | Controllers | 0 | 413 | 0 | yes | 0 to 413: the reference's destination number (0 off) | none | No | The destination, the reference's number (0: off) |
| 414 | box15_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | A box's output (curve(c) + o - 1024) x ratio / 8 within +-8192 (o 1024 unipolar, 512 bipolar; +127 as +128), its destination moved by trunc(output x span / 8192), the boxes on one destination summed within +-span (measured on the reference through a sibling part; the limit at 8192 not measured on this part type) |
| 415 | box15_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_ratio) |
| 416 | box15_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | With boxN_curve and its parameters: bank 0 type 0 parameter 5 is linear (measured) |
| 417 | box15_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 418 | box15_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 419 | box15_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 420 | box16_src | Controllers | 0 | 41 | 1 | yes | 0 to 41: the reference's source number | none | No | The source, the reference's number: 0 pitch bend (its 14-bit value / 16), 1 mod wheel, 2 aftertouch, 3 foot controller 1 (CC 11), 4 foot controller 2 (CC 4), 7 breath, a controller's value v as 8 v up to 64 and 512 + (v - 64) x 512 / 63 above (measured on the reference through a sibling part's fine tune: 17 values within 0.1 cent) |
| 421 | box16_dst | Controllers | 0 | 413 | 0 | yes | 0 to 413: the reference's destination number (0 off) | none | No | The destination, the reference's number (0: off) |
| 422 | box16_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | A box's output (curve(c) + o - 1024) x ratio / 8 within +-8192 (o 1024 unipolar, 512 bipolar; +127 as +128), its destination moved by trunc(output x span / 8192), the boxes on one destination summed within +-span (measured on the reference through a sibling part; the limit at 8192 not measured on this part type) |
| 423 | box16_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_ratio) |
| 424 | box16_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | With boxN_curve and its parameters: bank 0 type 0 parameter 5 is linear (measured) |
| 425 | box16_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 426 | box16_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 427 | box16_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 428 | box17_src | Controllers | 0 | 41 | 1 | yes | 0 to 41: the reference's source number | none | No | The source, the reference's number: 0 pitch bend (its 14-bit value / 16), 1 mod wheel, 2 aftertouch, 3 foot controller 1 (CC 11), 4 foot controller 2 (CC 4), 7 breath, a controller's value v as 8 v up to 64 and 512 + (v - 64) x 512 / 63 above (measured on the reference through a sibling part's fine tune: 17 values within 0.1 cent) |
| 429 | box17_dst | Controllers | 0 | 413 | 0 | yes | 0 to 413: the reference's destination number (0 off) | none | No | The destination, the reference's number (0: off) |
| 430 | box17_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | A box's output (curve(c) + o - 1024) x ratio / 8 within +-8192 (o 1024 unipolar, 512 bipolar; +127 as +128), its destination moved by trunc(output x span / 8192), the boxes on one destination summed within +-span (measured on the reference through a sibling part; the limit at 8192 not measured on this part type) |
| 431 | box17_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_ratio) |
| 432 | box17_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | With boxN_curve and its parameters: bank 0 type 0 parameter 5 is linear (measured) |
| 433 | box17_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 434 | box17_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 435 | box17_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 436 | box18_src | Controllers | 0 | 41 | 1 | yes | 0 to 41: the reference's source number | none | No | The source, the reference's number: 0 pitch bend (its 14-bit value / 16), 1 mod wheel, 2 aftertouch, 3 foot controller 1 (CC 11), 4 foot controller 2 (CC 4), 7 breath, a controller's value v as 8 v up to 64 and 512 + (v - 64) x 512 / 63 above (measured on the reference through a sibling part's fine tune: 17 values within 0.1 cent) |
| 437 | box18_dst | Controllers | 0 | 413 | 0 | yes | 0 to 413: the reference's destination number (0 off) | none | No | The destination, the reference's number (0: off) |
| 438 | box18_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | A box's output (curve(c) + o - 1024) x ratio / 8 within +-8192 (o 1024 unipolar, 512 bipolar; +127 as +128), its destination moved by trunc(output x span / 8192), the boxes on one destination summed within +-span (measured on the reference through a sibling part; the limit at 8192 not measured on this part type) |
| 439 | box18_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_ratio) |
| 440 | box18_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | With boxN_curve and its parameters: bank 0 type 0 parameter 5 is linear (measured) |
| 441 | box18_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 442 | box18_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 443 | box18_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 444 | box19_src | Controllers | 0 | 41 | 1 | yes | 0 to 41: the reference's source number | none | No | The source, the reference's number: 0 pitch bend (its 14-bit value / 16), 1 mod wheel, 2 aftertouch, 3 foot controller 1 (CC 11), 4 foot controller 2 (CC 4), 7 breath, a controller's value v as 8 v up to 64 and 512 + (v - 64) x 512 / 63 above (measured on the reference through a sibling part's fine tune: 17 values within 0.1 cent) |
| 445 | box19_dst | Controllers | 0 | 413 | 0 | yes | 0 to 413: the reference's destination number (0 off) | none | No | The destination, the reference's number (0: off) |
| 446 | box19_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | A box's output (curve(c) + o - 1024) x ratio / 8 within +-8192 (o 1024 unipolar, 512 bipolar; +127 as +128), its destination moved by trunc(output x span / 8192), the boxes on one destination summed within +-span (measured on the reference through a sibling part; the limit at 8192 not measured on this part type) |
| 447 | box19_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_ratio) |
| 448 | box19_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | With boxN_curve and its parameters: bank 0 type 0 parameter 5 is linear (measured) |
| 449 | box19_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 450 | box19_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 451 | box19_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 452 | box20_src | Controllers | 0 | 41 | 1 | yes | 0 to 41: the reference's source number | none | No | The source, the reference's number: 0 pitch bend (its 14-bit value / 16), 1 mod wheel, 2 aftertouch, 3 foot controller 1 (CC 11), 4 foot controller 2 (CC 4), 7 breath, a controller's value v as 8 v up to 64 and 512 + (v - 64) x 512 / 63 above (measured on the reference through a sibling part's fine tune: 17 values within 0.1 cent) |
| 453 | box20_dst | Controllers | 0 | 413 | 0 | yes | 0 to 413: the reference's destination number (0 off) | none | No | The destination, the reference's number (0: off) |
| 454 | box20_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | A box's output (curve(c) + o - 1024) x ratio / 8 within +-8192 (o 1024 unipolar, 512 bipolar; +127 as +128), its destination moved by trunc(output x span / 8192), the boxes on one destination summed within +-span (measured on the reference through a sibling part; the limit at 8192 not measured on this part type) |
| 455 | box20_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_ratio) |
| 456 | box20_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | With boxN_curve and its parameters: bank 0 type 0 parameter 5 is linear (measured) |
| 457 | box20_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 458 | box20_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 459 | box20_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 460 | box21_src | Controllers | 0 | 41 | 1 | yes | 0 to 41: the reference's source number | none | No | The source, the reference's number: 0 pitch bend (its 14-bit value / 16), 1 mod wheel, 2 aftertouch, 3 foot controller 1 (CC 11), 4 foot controller 2 (CC 4), 7 breath, a controller's value v as 8 v up to 64 and 512 + (v - 64) x 512 / 63 above (measured on the reference through a sibling part's fine tune: 17 values within 0.1 cent) |
| 461 | box21_dst | Controllers | 0 | 413 | 0 | yes | 0 to 413: the reference's destination number (0 off) | none | No | The destination, the reference's number (0: off) |
| 462 | box21_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | A box's output (curve(c) + o - 1024) x ratio / 8 within +-8192 (o 1024 unipolar, 512 bipolar; +127 as +128), its destination moved by trunc(output x span / 8192), the boxes on one destination summed within +-span (measured on the reference through a sibling part; the limit at 8192 not measured on this part type) |
| 463 | box21_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_ratio) |
| 464 | box21_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | With boxN_curve and its parameters: bank 0 type 0 parameter 5 is linear (measured) |
| 465 | box21_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 466 | box21_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 467 | box21_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 468 | box22_src | Controllers | 0 | 41 | 1 | yes | 0 to 41: the reference's source number | none | No | The source, the reference's number: 0 pitch bend (its 14-bit value / 16), 1 mod wheel, 2 aftertouch, 3 foot controller 1 (CC 11), 4 foot controller 2 (CC 4), 7 breath, a controller's value v as 8 v up to 64 and 512 + (v - 64) x 512 / 63 above (measured on the reference through a sibling part's fine tune: 17 values within 0.1 cent) |
| 469 | box22_dst | Controllers | 0 | 413 | 0 | yes | 0 to 413: the reference's destination number (0 off) | none | No | The destination, the reference's number (0: off) |
| 470 | box22_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | A box's output (curve(c) + o - 1024) x ratio / 8 within +-8192 (o 1024 unipolar, 512 bipolar; +127 as +128), its destination moved by trunc(output x span / 8192), the boxes on one destination summed within +-span (measured on the reference through a sibling part; the limit at 8192 not measured on this part type) |
| 471 | box22_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_ratio) |
| 472 | box22_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | With boxN_curve and its parameters: bank 0 type 0 parameter 5 is linear (measured) |
| 473 | box22_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 474 | box22_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 475 | box22_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 476 | box23_src | Controllers | 0 | 41 | 1 | yes | 0 to 41: the reference's source number | none | No | The source, the reference's number: 0 pitch bend (its 14-bit value / 16), 1 mod wheel, 2 aftertouch, 3 foot controller 1 (CC 11), 4 foot controller 2 (CC 4), 7 breath, a controller's value v as 8 v up to 64 and 512 + (v - 64) x 512 / 63 above (measured on the reference through a sibling part's fine tune: 17 values within 0.1 cent) |
| 477 | box23_dst | Controllers | 0 | 413 | 0 | yes | 0 to 413: the reference's destination number (0 off) | none | No | The destination, the reference's number (0: off) |
| 478 | box23_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | A box's output (curve(c) + o - 1024) x ratio / 8 within +-8192 (o 1024 unipolar, 512 bipolar; +127 as +128), its destination moved by trunc(output x span / 8192), the boxes on one destination summed within +-span (measured on the reference through a sibling part; the limit at 8192 not measured on this part type) |
| 479 | box23_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_ratio) |
| 480 | box23_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | With boxN_curve and its parameters: bank 0 type 0 parameter 5 is linear (measured) |
| 481 | box23_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 482 | box23_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 483 | box23_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 484 | box24_src | Controllers | 0 | 41 | 1 | yes | 0 to 41: the reference's source number | none | No | The source, the reference's number: 0 pitch bend (its 14-bit value / 16), 1 mod wheel, 2 aftertouch, 3 foot controller 1 (CC 11), 4 foot controller 2 (CC 4), 7 breath, a controller's value v as 8 v up to 64 and 512 + (v - 64) x 512 / 63 above (measured on the reference through a sibling part's fine tune: 17 values within 0.1 cent) |
| 485 | box24_dst | Controllers | 0 | 413 | 0 | yes | 0 to 413: the reference's destination number (0 off) | none | No | The destination, the reference's number (0: off) |
| 486 | box24_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | A box's output (curve(c) + o - 1024) x ratio / 8 within +-8192 (o 1024 unipolar, 512 bipolar; +127 as +128), its destination moved by trunc(output x span / 8192), the boxes on one destination summed within +-span (measured on the reference through a sibling part; the limit at 8192 not measured on this part type) |
| 487 | box24_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_ratio) |
| 488 | box24_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | With boxN_curve and its parameters: bank 0 type 0 parameter 5 is linear (measured) |
| 489 | box24_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 490 | box24_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 491 | box24_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 492 | box25_src | Controllers | 0 | 41 | 1 | yes | 0 to 41: the reference's source number | none | No | The source, the reference's number: 0 pitch bend (its 14-bit value / 16), 1 mod wheel, 2 aftertouch, 3 foot controller 1 (CC 11), 4 foot controller 2 (CC 4), 7 breath, a controller's value v as 8 v up to 64 and 512 + (v - 64) x 512 / 63 above (measured on the reference through a sibling part's fine tune: 17 values within 0.1 cent) |
| 493 | box25_dst | Controllers | 0 | 413 | 0 | yes | 0 to 413: the reference's destination number (0 off) | none | No | The destination, the reference's number (0: off) |
| 494 | box25_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | A box's output (curve(c) + o - 1024) x ratio / 8 within +-8192 (o 1024 unipolar, 512 bipolar; +127 as +128), its destination moved by trunc(output x span / 8192), the boxes on one destination summed within +-span (measured on the reference through a sibling part; the limit at 8192 not measured on this part type) |
| 495 | box25_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_ratio) |
| 496 | box25_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | With boxN_curve and its parameters: bank 0 type 0 parameter 5 is linear (measured) |
| 497 | box25_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 498 | box25_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 499 | box25_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 500 | box26_src | Controllers | 0 | 41 | 1 | yes | 0 to 41: the reference's source number | none | No | The source, the reference's number: 0 pitch bend (its 14-bit value / 16), 1 mod wheel, 2 aftertouch, 3 foot controller 1 (CC 11), 4 foot controller 2 (CC 4), 7 breath, a controller's value v as 8 v up to 64 and 512 + (v - 64) x 512 / 63 above (measured on the reference through a sibling part's fine tune: 17 values within 0.1 cent) |
| 501 | box26_dst | Controllers | 0 | 413 | 0 | yes | 0 to 413: the reference's destination number (0 off) | none | No | The destination, the reference's number (0: off) |
| 502 | box26_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | A box's output (curve(c) + o - 1024) x ratio / 8 within +-8192 (o 1024 unipolar, 512 bipolar; +127 as +128), its destination moved by trunc(output x span / 8192), the boxes on one destination summed within +-span (measured on the reference through a sibling part; the limit at 8192 not measured on this part type) |
| 503 | box26_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_ratio) |
| 504 | box26_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | With boxN_curve and its parameters: bank 0 type 0 parameter 5 is linear (measured) |
| 505 | box26_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 506 | box26_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 507 | box26_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 508 | box27_src | Controllers | 0 | 41 | 1 | yes | 0 to 41: the reference's source number | none | No | The source, the reference's number: 0 pitch bend (its 14-bit value / 16), 1 mod wheel, 2 aftertouch, 3 foot controller 1 (CC 11), 4 foot controller 2 (CC 4), 7 breath, a controller's value v as 8 v up to 64 and 512 + (v - 64) x 512 / 63 above (measured on the reference through a sibling part's fine tune: 17 values within 0.1 cent) |
| 509 | box27_dst | Controllers | 0 | 413 | 0 | yes | 0 to 413: the reference's destination number (0 off) | none | No | The destination, the reference's number (0: off) |
| 510 | box27_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | A box's output (curve(c) + o - 1024) x ratio / 8 within +-8192 (o 1024 unipolar, 512 bipolar; +127 as +128), its destination moved by trunc(output x span / 8192), the boxes on one destination summed within +-span (measured on the reference through a sibling part; the limit at 8192 not measured on this part type) |
| 511 | box27_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_ratio) |
| 512 | box27_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | With boxN_curve and its parameters: bank 0 type 0 parameter 5 is linear (measured) |
| 513 | box27_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 514 | box27_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 515 | box27_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 516 | box28_src | Controllers | 0 | 41 | 1 | yes | 0 to 41: the reference's source number | none | No | The source, the reference's number: 0 pitch bend (its 14-bit value / 16), 1 mod wheel, 2 aftertouch, 3 foot controller 1 (CC 11), 4 foot controller 2 (CC 4), 7 breath, a controller's value v as 8 v up to 64 and 512 + (v - 64) x 512 / 63 above (measured on the reference through a sibling part's fine tune: 17 values within 0.1 cent) |
| 517 | box28_dst | Controllers | 0 | 413 | 0 | yes | 0 to 413: the reference's destination number (0 off) | none | No | The destination, the reference's number (0: off) |
| 518 | box28_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | A box's output (curve(c) + o - 1024) x ratio / 8 within +-8192 (o 1024 unipolar, 512 bipolar; +127 as +128), its destination moved by trunc(output x span / 8192), the boxes on one destination summed within +-span (measured on the reference through a sibling part; the limit at 8192 not measured on this part type) |
| 519 | box28_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_ratio) |
| 520 | box28_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | With boxN_curve and its parameters: bank 0 type 0 parameter 5 is linear (measured) |
| 521 | box28_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 522 | box28_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 523 | box28_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 524 | box29_src | Controllers | 0 | 41 | 1 | yes | 0 to 41: the reference's source number | none | No | The source, the reference's number: 0 pitch bend (its 14-bit value / 16), 1 mod wheel, 2 aftertouch, 3 foot controller 1 (CC 11), 4 foot controller 2 (CC 4), 7 breath, a controller's value v as 8 v up to 64 and 512 + (v - 64) x 512 / 63 above (measured on the reference through a sibling part's fine tune: 17 values within 0.1 cent) |
| 525 | box29_dst | Controllers | 0 | 413 | 0 | yes | 0 to 413: the reference's destination number (0 off) | none | No | The destination, the reference's number (0: off) |
| 526 | box29_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | A box's output (curve(c) + o - 1024) x ratio / 8 within +-8192 (o 1024 unipolar, 512 bipolar; +127 as +128), its destination moved by trunc(output x span / 8192), the boxes on one destination summed within +-span (measured on the reference through a sibling part; the limit at 8192 not measured on this part type) |
| 527 | box29_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_ratio) |
| 528 | box29_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | With boxN_curve and its parameters: bank 0 type 0 parameter 5 is linear (measured) |
| 529 | box29_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 530 | box29_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 531 | box29_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 532 | box30_src | Controllers | 0 | 41 | 1 | yes | 0 to 41: the reference's source number | none | No | The source, the reference's number: 0 pitch bend (its 14-bit value / 16), 1 mod wheel, 2 aftertouch, 3 foot controller 1 (CC 11), 4 foot controller 2 (CC 4), 7 breath, a controller's value v as 8 v up to 64 and 512 + (v - 64) x 512 / 63 above (measured on the reference through a sibling part's fine tune: 17 values within 0.1 cent) |
| 533 | box30_dst | Controllers | 0 | 413 | 0 | yes | 0 to 413: the reference's destination number (0 off) | none | No | The destination, the reference's number (0: off) |
| 534 | box30_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | A box's output (curve(c) + o - 1024) x ratio / 8 within +-8192 (o 1024 unipolar, 512 bipolar; +127 as +128), its destination moved by trunc(output x span / 8192), the boxes on one destination summed within +-span (measured on the reference through a sibling part; the limit at 8192 not measured on this part type) |
| 535 | box30_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_ratio) |
| 536 | box30_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | With boxN_curve and its parameters: bank 0 type 0 parameter 5 is linear (measured) |
| 537 | box30_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 538 | box30_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 539 | box30_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 540 | box31_src | Controllers | 0 | 41 | 1 | yes | 0 to 41: the reference's source number | none | No | The source, the reference's number: 0 pitch bend (its 14-bit value / 16), 1 mod wheel, 2 aftertouch, 3 foot controller 1 (CC 11), 4 foot controller 2 (CC 4), 7 breath, a controller's value v as 8 v up to 64 and 512 + (v - 64) x 512 / 63 above (measured on the reference through a sibling part's fine tune: 17 values within 0.1 cent) |
| 541 | box31_dst | Controllers | 0 | 413 | 0 | yes | 0 to 413: the reference's destination number (0 off) | none | No | The destination, the reference's number (0: off) |
| 542 | box31_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | A box's output (curve(c) + o - 1024) x ratio / 8 within +-8192 (o 1024 unipolar, 512 bipolar; +127 as +128), its destination moved by trunc(output x span / 8192), the boxes on one destination summed within +-span (measured on the reference through a sibling part; the limit at 8192 not measured on this part type) |
| 543 | box31_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_ratio) |
| 544 | box31_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | With boxN_curve and its parameters: bank 0 type 0 parameter 5 is linear (measured) |
| 545 | box31_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 546 | box31_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 547 | box31_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 548 | box32_src | Controllers | 0 | 41 | 1 | yes | 0 to 41: the reference's source number | none | No | The source, the reference's number: 0 pitch bend (its 14-bit value / 16), 1 mod wheel, 2 aftertouch, 3 foot controller 1 (CC 11), 4 foot controller 2 (CC 4), 7 breath, a controller's value v as 8 v up to 64 and 512 + (v - 64) x 512 / 63 above (measured on the reference through a sibling part's fine tune: 17 values within 0.1 cent) |
| 549 | box32_dst | Controllers | 0 | 413 | 0 | yes | 0 to 413: the reference's destination number (0 off) | none | No | The destination, the reference's number (0: off) |
| 550 | box32_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | A box's output (curve(c) + o - 1024) x ratio / 8 within +-8192 (o 1024 unipolar, 512 bipolar; +127 as +128), its destination moved by trunc(output x span / 8192), the boxes on one destination summed within +-span (measured on the reference through a sibling part; the limit at 8192 not measured on this part type) |
| 551 | box32_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_ratio) |
| 552 | box32_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | With boxN_curve and its parameters: bank 0 type 0 parameter 5 is linear (measured) |
| 553 | box32_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 554 | box32_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 555 | box32_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 600 | key_box1_dst | Controllers | 0 | 58 | 0 | yes | 0 to 58: key-controller destination number (0 off) | none | No | Key controller box 1 destination (per-key polyphonic aftertouch; 1 pitch, 12 pan, 13-16 voice LFO, 17-18 filter, 19 feedback, 20-26 operator) |
| 601 | key_box1_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | As boxN_ratio, applied to per-key polyphonic aftertouch |
| 602 | key_box1_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_pol) |
| 603 | key_box1_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | As boxN_bank |
| 604 | key_box1_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 605 | key_box1_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 606 | key_box1_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 607 | key_box2_dst | Controllers | 0 | 58 | 0 | yes | 0 to 58: key-controller destination number (0 off) | none | No | Key controller box 2 destination (per-key polyphonic aftertouch; 1 pitch, 12 pan, 13-16 voice LFO, 17-18 filter, 19 feedback, 20-26 operator) |
| 608 | key_box2_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | As boxN_ratio, applied to per-key polyphonic aftertouch |
| 609 | key_box2_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_pol) |
| 610 | key_box2_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | As boxN_bank |
| 611 | key_box2_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 612 | key_box2_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 613 | key_box2_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 614 | key_box3_dst | Controllers | 0 | 58 | 0 | yes | 0 to 58: key-controller destination number (0 off) | none | No | Key controller box 3 destination (per-key polyphonic aftertouch; 1 pitch, 12 pan, 13-16 voice LFO, 17-18 filter, 19 feedback, 20-26 operator) |
| 615 | key_box3_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | As boxN_ratio, applied to per-key polyphonic aftertouch |
| 616 | key_box3_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_pol) |
| 617 | key_box3_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | As boxN_bank |
| 618 | key_box3_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 619 | key_box3_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 620 | key_box3_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 621 | key_box4_dst | Controllers | 0 | 58 | 0 | yes | 0 to 58: key-controller destination number (0 off) | none | No | Key controller box 4 destination (per-key polyphonic aftertouch; 1 pitch, 12 pan, 13-16 voice LFO, 17-18 filter, 19 feedback, 20-26 operator) |
| 622 | key_box4_ratio | Controllers | -128 | 127 | 0 | yes | -128 to 127 (+127 plays as +128) | none | No | As boxN_ratio, applied to per-key polyphonic aftertouch |
| 623 | key_box4_pol | Controllers | 0 | 1 | 0 | yes | 0 unipolar, 1 bipolar | none | No | Bipolar: o 512 (as boxN_pol) |
| 624 | key_box4_bank | Controllers | 0 | 25 | 0 | yes | curve preset: bank, type and parameters, 0 to 25 | none | No | As boxN_bank |
| 625 | key_box4_curve | Controllers | 0 | 31 | 0 | yes | curve preset: bank, type and parameters, 0 to 31 | none | No | As boxN_bank |
| 626 | key_box4_p1 | Controllers | 0 | 127 | 5 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 627 | key_box4_p2 | Controllers | 0 | 127 | 0 | yes | curve preset: bank, type and parameters, 0 to 127 | none | No | As boxN_bank |
| 1000 | op1.ctrl_set1 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1001 | op1.ctrl_set2 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1002 | op1.ctrl_set3 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1003 | op1.ctrl_set4 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1004 | op1.ctrl_set5 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1005 | op1.ctrl_set6 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1006 | op1.ctrl_set7 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1007 | op1.ctrl_set8 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1008 | op1.ctrl_set9 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1009 | op1.ctrl_set10 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1010 | op1.ctrl_set11 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1011 | op1.ctrl_set12 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1012 | op1.ctrl_set13 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1013 | op1.ctrl_set14 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1014 | op1.ctrl_set15 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1015 | op1.ctrl_set16 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1016 | op1.ctrl_set17 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1017 | op1.ctrl_set18 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1018 | op1.ctrl_set19 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1019 | op1.ctrl_set20 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1020 | op1.ctrl_set21 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1021 | op1.ctrl_set22 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1022 | op1.ctrl_set23 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1023 | op1.ctrl_set24 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1024 | op1.ctrl_set25 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1025 | op1.ctrl_set26 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1026 | op1.ctrl_set27 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1027 | op1.ctrl_set28 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1028 | op1.ctrl_set29 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1029 | op1.ctrl_set30 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1030 | op1.ctrl_set31 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1031 | op1.ctrl_set32 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1032 | op1.key_ctrl_set1 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether key controller box 1 (`key_box1_*`) reaches the operator's per-operator destinations (20-26) |
| 1033 | op1.key_ctrl_set2 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As key_ctrl_set1 |
| 1034 | op1.key_ctrl_set3 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As key_ctrl_set1 |
| 1035 | op1.key_ctrl_set4 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As key_ctrl_set1 |
| 1036 | op1.slfo_box1 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Off: the sound LFO's destination 1 does not reach the operator (its operator destinations only) |
| 1037 | op1.slfo_box2 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As opN.slfo_box1, destination 2 |
| 1038 | op1.slfo_box3 | Operator 1 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As opN.slfo_box1, destination 3 |
| 1040 | op1.key_on_reset | Operator 1 | 0 | 1 | 1 | yes | 0 off (free-running phase), 1 on (phase 0 at key-on) | none | No | On: phase 0 at key-on |
| 1041 | op1.mode | Operator 1 | 0 | 1 | 0 | yes | 0 ratio, 1 fixed | operators | No | Ratio or fixed, as below |
| 1042 | op1.coarse | Operator 1 | 0 | 31 | 1 | yes | 0 to 31 | operators | No | The pitch grid of 1/2048 octave: keys rounded up to the 1/1024-octave grid from A, ratios to their nearest 1/1024-octave step (coarse 0-31 and fine 0-99 measured tables, fine 100 and above carries; past coarse 31 0.5, then a fixed ratio), fixed frequencies on 1/128-octave steps from A4's step (440.169 Hz), held at 22.04 kHz |
| 1043 | op1.fine | Operator 1 | 0 | 127 | 0 | yes | 0 to 127 | operators | No | As coarse |
| 1044 | op1.detune | Operator 1 | -15 | 15 | 0 | yes | -15 to 15: a measured table by key, in cents | operators | No | Measured table by key (cents), on 1/1024-octave steps |
| 1045 | op1.fixed_key_follow | Operator 1 | 0 | 99 | 0 | yes | 0 to 99 | none | No | Fixed-mode operators: measured cents a key about key 60, on the grid |
| 1046 | op1.pitch_velocity | Operator 1 | -7 | 7 | 0 | yes | sensitivity, -7 to 7 | operators | No | Fixed-mode operators: the measured cents at velocity 127, straight in velocity from 64 (4 and 6 halfway, unmeasured) |
| 1047 | op1.form | Operator 1 | 0 | 6 | 0 | yes | 0 sine, 1 all harmonics 1, 2 all harmonics 2, 3 odd harmonics 1, 4 odd harmonics 2, 5 resonant 1, 6 resonant 2 | none | No | Sine |
| 1048 | op1.spread | Operator 1 | 0 | 7 | 0 | yes | 0 to 7 | none | No | A table per form and spread |
| 1049 | op1.formant | Operator 1 | 0 | 99 | 0 | yes | 0 to 99 | none | No | The centre harmonic formant + 1 |
| 1050 | op1.pitch_eg_level_initial | Operator 1 | -50 | 50 | 0 | yes | pitch envelope level, -50 to 50 | none | No | The operator's pitch envelope (fixed-mode operators too): from the initial level to the attack level, then to 0, straight in cents, measured level table |
| 1051 | op1.pitch_eg_level_attack | Operator 1 | -50 | 50 | 0 | yes | pitch envelope level, -50 to 50 | none | No | As pitch_eg_level_initial |
| 1052 | op1.pitch_eg_time_attack | Operator 1 | 0 | 99 | 0 | yes | time value 0 to 99 | none | No | A constant rate in cents/ms, measured table |
| 1053 | op1.pitch_eg_time_decay | Operator 1 | 0 | 99 | 0 | yes | time value 0 to 99 | none | No | As pitch_eg_time_attack |
| 1054 | op1.eg_level_attack | Operator 1 | 0 | 99 | 99 | yes | level 0 to 99 | operators | No | Carrier curve (from 20 up in steps of two) and modulator curve (0.75 dB a step, in steps of two) |
| 1055 | op1.eg_level_decay1 | Operator 1 | 0 | 99 | 99 | yes | level 0 to 99 | operators | No | As eg_level_attack |
| 1056 | op1.eg_level_decay2 | Operator 1 | 0 | 99 | 99 | yes | level 0 to 99 | operators | No | As eg_level_attack |
| 1057 | op1.eg_level_release | Operator 1 | 0 | 99 | 0 | yes | level 0 to 99 | operators | No | As eg_level_attack |
| 1058 | op1.eg_time_attack | Operator 1 | 0 | 99 | 0 | yes | time value 0 to 99 | operators | No | Fitted rate table |
| 1059 | op1.eg_time_decay1 | Operator 1 | 0 | 99 | 0 | yes | time value 0 to 99 | operators | No | Fitted time table, straight in dB |
| 1060 | op1.eg_time_decay2 | Operator 1 | 0 | 99 | 0 | yes | time value 0 to 99 | operators | No | As eg_time_decay1 |
| 1061 | op1.eg_time_release | Operator 1 | 0 | 99 | 40 | yes | time value 0 to 99 | operators | No | As eg_time_decay1 |
| 1062 | op1.eg_time_hold | Operator 1 | 0 | 99 | 0 | yes | time value 0 to 99 | none | No | Fitted time table |
| 1063 | op1.eg_time_key_follow | Operator 1 | 0 | 7 | 0 | yes | 0 to 7 | operators | No | 8 steps a rate doubling, keys in groups of three around keys 64-69, every segment but the hold |
| 1064 | op1.level | Operator 1 | 0 | 99 | 0 | yes | level 0 to 99 | operators | No | Carrier curve |
| 1065 | op1.scaling_break | Operator 1 | 0 | 99 | 39 | yes | key 0 to 99 (39 is A-1) | operators | No | Documented, not measured: the six-operator model's level scaling (break point A-1 to C8, keys in groups of three, linear and exponential curves in its 0.7526 dB output level steps), added in dB at note-on at the key after note shift, raising a level to level 99's at most (as the existing profile, also unmeasured) |
| 1066 | op1.scaling_low_depth | Operator 1 | 0 | 99 | 0 | yes | 0 to 99 | operators | No | As opN.scaling_break, below it |
| 1067 | op1.scaling_high_depth | Operator 1 | 0 | 99 | 0 | yes | 0 to 99 | operators | No | As opN.scaling_break, above it |
| 1068 | op1.scaling_low_curve | Operator 1 | 0 | 3 | 0 | yes | 0 -linear, 1 -exponential, 2 +exponential, 3 +linear | operators | No | As opN.scaling_break: - linear, - exponential, + exponential, + linear |
| 1069 | op1.scaling_high_curve | Operator 1 | 0 | 3 | 0 | yes | 0 -linear, 1 -exponential, 2 +exponential, 3 +linear | operators | No | As opN.scaling_low_curve |
| 1070 | op1.level_velocity | Operator 1 | -7 | 7 | 0 | yes | -7 to 7 | operators | No | Measured table at 17 velocities, fractional velocities between |
| 1071 | op1.lfo_pitch_offset | Operator 1 | 0 | 7 | 3 | yes | 0 to 7 | none | No | The operator's share of the voice LFO's pitch depth: 0, 10, 20, 33, 56, 96, 160, 256 steps (measured at depths 30 and 99) |
| 1072 | op1.lfo_amp_offset | Operator 1 | 0 | 7 | 3 | yes | 0 to 7 | none | No | The operator's share of the voice LFO's amplitude loss: 0, 1, 2, 4, 5, 6, 7, 8 eighths (measured at depths 16, 30, 70 and 99) |
| 1073 | op1.pitch_ctrl_sens | Operator 1 | -7 | 7 | 0 | yes | -7 to 7 | none | No | The operator frequency boxes' share (destination 105, boxN_dst): sens / 7 of 3600 cents a full box, negative down, none at 0 (measured on the reference: 6 points within 1.5 cents) |
| 1074 | op1.level_ctrl_sens | Operator 1 | -7 | 7 | 0 | yes | -7 to 7 | none | No | The operator level offset boxes' share (destination 111, boxN_dst): sens / 7 of 96 level steps a full box, toward zero, nothing at 0 or below (measured on the reference: 20 and 48 steps at +3 and +7, nothing at 0; at -7 and -3 a lowering box left levels 99 and 40 as they were; a raising box at a positive sensitivity not measured) |
| 1075 | op1.slfo_ratio1 | Operator 1 | 0 | 127 | 127 | yes | 0 to 127 (127 is 128) | none | No | The operator's share of destination 1's depth: depth × ratio / 128 rounded down, 127 as 128 |
| 1076 | op1.slfo_ratio2 | Operator 1 | 0 | 127 | 127 | yes | 0 to 127 (127 is 128) | none | No | As opN.slfo_ratio1, destination 2 |
| 1077 | op1.slfo_ratio3 | Operator 1 | 0 | 127 | 127 | yes | 0 to 127 (127 is 128) | none | No | As opN.slfo_ratio1, destination 3 |
| 1100 | op2.ctrl_set1 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1101 | op2.ctrl_set2 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1102 | op2.ctrl_set3 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1103 | op2.ctrl_set4 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1104 | op2.ctrl_set5 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1105 | op2.ctrl_set6 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1106 | op2.ctrl_set7 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1107 | op2.ctrl_set8 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1108 | op2.ctrl_set9 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1109 | op2.ctrl_set10 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1110 | op2.ctrl_set11 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1111 | op2.ctrl_set12 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1112 | op2.ctrl_set13 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1113 | op2.ctrl_set14 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1114 | op2.ctrl_set15 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1115 | op2.ctrl_set16 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1116 | op2.ctrl_set17 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1117 | op2.ctrl_set18 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1118 | op2.ctrl_set19 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1119 | op2.ctrl_set20 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1120 | op2.ctrl_set21 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1121 | op2.ctrl_set22 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1122 | op2.ctrl_set23 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1123 | op2.ctrl_set24 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1124 | op2.ctrl_set25 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1125 | op2.ctrl_set26 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1126 | op2.ctrl_set27 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1127 | op2.ctrl_set28 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1128 | op2.ctrl_set29 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1129 | op2.ctrl_set30 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1130 | op2.ctrl_set31 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1131 | op2.ctrl_set32 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1132 | op2.key_ctrl_set1 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether key controller box 1 (`key_box1_*`) reaches the operator's per-operator destinations (20-26) |
| 1133 | op2.key_ctrl_set2 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As key_ctrl_set1 |
| 1134 | op2.key_ctrl_set3 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As key_ctrl_set1 |
| 1135 | op2.key_ctrl_set4 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As key_ctrl_set1 |
| 1136 | op2.slfo_box1 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Off: the sound LFO's destination 1 does not reach the operator (its operator destinations only) |
| 1137 | op2.slfo_box2 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As opN.slfo_box1, destination 2 |
| 1138 | op2.slfo_box3 | Operator 2 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As opN.slfo_box1, destination 3 |
| 1140 | op2.key_on_reset | Operator 2 | 0 | 1 | 1 | yes | 0 off (free-running phase), 1 on (phase 0 at key-on) | none | No | On: phase 0 at key-on |
| 1141 | op2.mode | Operator 2 | 0 | 1 | 0 | yes | 0 ratio, 1 fixed | operators | No | Ratio or fixed, as below |
| 1142 | op2.coarse | Operator 2 | 0 | 31 | 1 | yes | 0 to 31 | operators | No | The pitch grid of 1/2048 octave: keys rounded up to the 1/1024-octave grid from A, ratios to their nearest 1/1024-octave step (coarse 0-31 and fine 0-99 measured tables, fine 100 and above carries; past coarse 31 0.5, then a fixed ratio), fixed frequencies on 1/128-octave steps from A4's step (440.169 Hz), held at 22.04 kHz |
| 1143 | op2.fine | Operator 2 | 0 | 127 | 0 | yes | 0 to 127 | operators | No | As coarse |
| 1144 | op2.detune | Operator 2 | -15 | 15 | 0 | yes | -15 to 15: a measured table by key, in cents | operators | No | Measured table by key (cents), on 1/1024-octave steps |
| 1145 | op2.fixed_key_follow | Operator 2 | 0 | 99 | 0 | yes | 0 to 99 | none | No | Fixed-mode operators: measured cents a key about key 60, on the grid |
| 1146 | op2.pitch_velocity | Operator 2 | -7 | 7 | 0 | yes | sensitivity, -7 to 7 | operators | No | Fixed-mode operators: the measured cents at velocity 127, straight in velocity from 64 (4 and 6 halfway, unmeasured) |
| 1147 | op2.form | Operator 2 | 0 | 6 | 0 | yes | 0 sine, 1 all harmonics 1, 2 all harmonics 2, 3 odd harmonics 1, 4 odd harmonics 2, 5 resonant 1, 6 resonant 2 | none | No | Sine |
| 1148 | op2.spread | Operator 2 | 0 | 7 | 0 | yes | 0 to 7 | none | No | A table per form and spread |
| 1149 | op2.formant | Operator 2 | 0 | 99 | 0 | yes | 0 to 99 | none | No | The centre harmonic formant + 1 |
| 1150 | op2.pitch_eg_level_initial | Operator 2 | -50 | 50 | 0 | yes | pitch envelope level, -50 to 50 | none | No | The operator's pitch envelope (fixed-mode operators too): from the initial level to the attack level, then to 0, straight in cents, measured level table |
| 1151 | op2.pitch_eg_level_attack | Operator 2 | -50 | 50 | 0 | yes | pitch envelope level, -50 to 50 | none | No | As pitch_eg_level_initial |
| 1152 | op2.pitch_eg_time_attack | Operator 2 | 0 | 99 | 0 | yes | time value 0 to 99 | none | No | A constant rate in cents/ms, measured table |
| 1153 | op2.pitch_eg_time_decay | Operator 2 | 0 | 99 | 0 | yes | time value 0 to 99 | none | No | As pitch_eg_time_attack |
| 1154 | op2.eg_level_attack | Operator 2 | 0 | 99 | 99 | yes | level 0 to 99 | operators | No | Carrier curve (from 20 up in steps of two) and modulator curve (0.75 dB a step, in steps of two) |
| 1155 | op2.eg_level_decay1 | Operator 2 | 0 | 99 | 99 | yes | level 0 to 99 | operators | No | As eg_level_attack |
| 1156 | op2.eg_level_decay2 | Operator 2 | 0 | 99 | 99 | yes | level 0 to 99 | operators | No | As eg_level_attack |
| 1157 | op2.eg_level_release | Operator 2 | 0 | 99 | 0 | yes | level 0 to 99 | operators | No | As eg_level_attack |
| 1158 | op2.eg_time_attack | Operator 2 | 0 | 99 | 0 | yes | time value 0 to 99 | operators | No | Fitted rate table |
| 1159 | op2.eg_time_decay1 | Operator 2 | 0 | 99 | 0 | yes | time value 0 to 99 | operators | No | Fitted time table, straight in dB |
| 1160 | op2.eg_time_decay2 | Operator 2 | 0 | 99 | 0 | yes | time value 0 to 99 | operators | No | As eg_time_decay1 |
| 1161 | op2.eg_time_release | Operator 2 | 0 | 99 | 40 | yes | time value 0 to 99 | operators | No | As eg_time_decay1 |
| 1162 | op2.eg_time_hold | Operator 2 | 0 | 99 | 0 | yes | time value 0 to 99 | none | No | Fitted time table |
| 1163 | op2.eg_time_key_follow | Operator 2 | 0 | 7 | 0 | yes | 0 to 7 | operators | No | 8 steps a rate doubling, keys in groups of three around keys 64-69, every segment but the hold |
| 1164 | op2.level | Operator 2 | 0 | 99 | 0 | yes | level 0 to 99 | operators | No | Carrier curve |
| 1165 | op2.scaling_break | Operator 2 | 0 | 99 | 39 | yes | key 0 to 99 (39 is A-1) | operators | No | Documented, not measured: the six-operator model's level scaling (break point A-1 to C8, keys in groups of three, linear and exponential curves in its 0.7526 dB output level steps), added in dB at note-on at the key after note shift, raising a level to level 99's at most (as the existing profile, also unmeasured) |
| 1166 | op2.scaling_low_depth | Operator 2 | 0 | 99 | 0 | yes | 0 to 99 | operators | No | As opN.scaling_break, below it |
| 1167 | op2.scaling_high_depth | Operator 2 | 0 | 99 | 0 | yes | 0 to 99 | operators | No | As opN.scaling_break, above it |
| 1168 | op2.scaling_low_curve | Operator 2 | 0 | 3 | 0 | yes | 0 -linear, 1 -exponential, 2 +exponential, 3 +linear | operators | No | As opN.scaling_break: - linear, - exponential, + exponential, + linear |
| 1169 | op2.scaling_high_curve | Operator 2 | 0 | 3 | 0 | yes | 0 -linear, 1 -exponential, 2 +exponential, 3 +linear | operators | No | As opN.scaling_low_curve |
| 1170 | op2.level_velocity | Operator 2 | -7 | 7 | 0 | yes | -7 to 7 | operators | No | Measured table at 17 velocities, fractional velocities between |
| 1171 | op2.lfo_pitch_offset | Operator 2 | 0 | 7 | 3 | yes | 0 to 7 | none | No | The operator's share of the voice LFO's pitch depth: 0, 10, 20, 33, 56, 96, 160, 256 steps (measured at depths 30 and 99) |
| 1172 | op2.lfo_amp_offset | Operator 2 | 0 | 7 | 3 | yes | 0 to 7 | none | No | The operator's share of the voice LFO's amplitude loss: 0, 1, 2, 4, 5, 6, 7, 8 eighths (measured at depths 16, 30, 70 and 99) |
| 1173 | op2.pitch_ctrl_sens | Operator 2 | -7 | 7 | 0 | yes | -7 to 7 | none | No | The operator frequency boxes' share (destination 105, boxN_dst): sens / 7 of 3600 cents a full box, negative down, none at 0 (measured on the reference: 6 points within 1.5 cents) |
| 1174 | op2.level_ctrl_sens | Operator 2 | -7 | 7 | 0 | yes | -7 to 7 | none | No | The operator level offset boxes' share (destination 111, boxN_dst): sens / 7 of 96 level steps a full box, toward zero, nothing at 0 or below (measured on the reference: 20 and 48 steps at +3 and +7, nothing at 0; at -7 and -3 a lowering box left levels 99 and 40 as they were; a raising box at a positive sensitivity not measured) |
| 1175 | op2.slfo_ratio1 | Operator 2 | 0 | 127 | 127 | yes | 0 to 127 (127 is 128) | none | No | The operator's share of destination 1's depth: depth × ratio / 128 rounded down, 127 as 128 |
| 1176 | op2.slfo_ratio2 | Operator 2 | 0 | 127 | 127 | yes | 0 to 127 (127 is 128) | none | No | As opN.slfo_ratio1, destination 2 |
| 1177 | op2.slfo_ratio3 | Operator 2 | 0 | 127 | 127 | yes | 0 to 127 (127 is 128) | none | No | As opN.slfo_ratio1, destination 3 |
| 1200 | op3.ctrl_set1 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1201 | op3.ctrl_set2 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1202 | op3.ctrl_set3 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1203 | op3.ctrl_set4 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1204 | op3.ctrl_set5 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1205 | op3.ctrl_set6 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1206 | op3.ctrl_set7 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1207 | op3.ctrl_set8 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1208 | op3.ctrl_set9 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1209 | op3.ctrl_set10 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1210 | op3.ctrl_set11 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1211 | op3.ctrl_set12 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1212 | op3.ctrl_set13 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1213 | op3.ctrl_set14 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1214 | op3.ctrl_set15 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1215 | op3.ctrl_set16 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1216 | op3.ctrl_set17 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1217 | op3.ctrl_set18 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1218 | op3.ctrl_set19 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1219 | op3.ctrl_set20 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1220 | op3.ctrl_set21 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1221 | op3.ctrl_set22 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1222 | op3.ctrl_set23 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1223 | op3.ctrl_set24 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1224 | op3.ctrl_set25 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1225 | op3.ctrl_set26 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1226 | op3.ctrl_set27 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1227 | op3.ctrl_set28 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1228 | op3.ctrl_set29 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1229 | op3.ctrl_set30 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1230 | op3.ctrl_set31 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1231 | op3.ctrl_set32 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1232 | op3.key_ctrl_set1 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether key controller box 1 (`key_box1_*`) reaches the operator's per-operator destinations (20-26) |
| 1233 | op3.key_ctrl_set2 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As key_ctrl_set1 |
| 1234 | op3.key_ctrl_set3 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As key_ctrl_set1 |
| 1235 | op3.key_ctrl_set4 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As key_ctrl_set1 |
| 1236 | op3.slfo_box1 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Off: the sound LFO's destination 1 does not reach the operator (its operator destinations only) |
| 1237 | op3.slfo_box2 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As opN.slfo_box1, destination 2 |
| 1238 | op3.slfo_box3 | Operator 3 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As opN.slfo_box1, destination 3 |
| 1240 | op3.key_on_reset | Operator 3 | 0 | 1 | 1 | yes | 0 off (free-running phase), 1 on (phase 0 at key-on) | none | No | On: phase 0 at key-on |
| 1241 | op3.mode | Operator 3 | 0 | 1 | 0 | yes | 0 ratio, 1 fixed | operators | No | Ratio or fixed, as below |
| 1242 | op3.coarse | Operator 3 | 0 | 31 | 1 | yes | 0 to 31 | operators | No | The pitch grid of 1/2048 octave: keys rounded up to the 1/1024-octave grid from A, ratios to their nearest 1/1024-octave step (coarse 0-31 and fine 0-99 measured tables, fine 100 and above carries; past coarse 31 0.5, then a fixed ratio), fixed frequencies on 1/128-octave steps from A4's step (440.169 Hz), held at 22.04 kHz |
| 1243 | op3.fine | Operator 3 | 0 | 127 | 0 | yes | 0 to 127 | operators | No | As coarse |
| 1244 | op3.detune | Operator 3 | -15 | 15 | 0 | yes | -15 to 15: a measured table by key, in cents | operators | No | Measured table by key (cents), on 1/1024-octave steps |
| 1245 | op3.fixed_key_follow | Operator 3 | 0 | 99 | 0 | yes | 0 to 99 | none | No | Fixed-mode operators: measured cents a key about key 60, on the grid |
| 1246 | op3.pitch_velocity | Operator 3 | -7 | 7 | 0 | yes | sensitivity, -7 to 7 | operators | No | Fixed-mode operators: the measured cents at velocity 127, straight in velocity from 64 (4 and 6 halfway, unmeasured) |
| 1247 | op3.form | Operator 3 | 0 | 6 | 0 | yes | 0 sine, 1 all harmonics 1, 2 all harmonics 2, 3 odd harmonics 1, 4 odd harmonics 2, 5 resonant 1, 6 resonant 2 | none | No | Sine |
| 1248 | op3.spread | Operator 3 | 0 | 7 | 0 | yes | 0 to 7 | none | No | A table per form and spread |
| 1249 | op3.formant | Operator 3 | 0 | 99 | 0 | yes | 0 to 99 | none | No | The centre harmonic formant + 1 |
| 1250 | op3.pitch_eg_level_initial | Operator 3 | -50 | 50 | 0 | yes | pitch envelope level, -50 to 50 | none | No | The operator's pitch envelope (fixed-mode operators too): from the initial level to the attack level, then to 0, straight in cents, measured level table |
| 1251 | op3.pitch_eg_level_attack | Operator 3 | -50 | 50 | 0 | yes | pitch envelope level, -50 to 50 | none | No | As pitch_eg_level_initial |
| 1252 | op3.pitch_eg_time_attack | Operator 3 | 0 | 99 | 0 | yes | time value 0 to 99 | none | No | A constant rate in cents/ms, measured table |
| 1253 | op3.pitch_eg_time_decay | Operator 3 | 0 | 99 | 0 | yes | time value 0 to 99 | none | No | As pitch_eg_time_attack |
| 1254 | op3.eg_level_attack | Operator 3 | 0 | 99 | 99 | yes | level 0 to 99 | operators | No | Carrier curve (from 20 up in steps of two) and modulator curve (0.75 dB a step, in steps of two) |
| 1255 | op3.eg_level_decay1 | Operator 3 | 0 | 99 | 99 | yes | level 0 to 99 | operators | No | As eg_level_attack |
| 1256 | op3.eg_level_decay2 | Operator 3 | 0 | 99 | 99 | yes | level 0 to 99 | operators | No | As eg_level_attack |
| 1257 | op3.eg_level_release | Operator 3 | 0 | 99 | 0 | yes | level 0 to 99 | operators | No | As eg_level_attack |
| 1258 | op3.eg_time_attack | Operator 3 | 0 | 99 | 0 | yes | time value 0 to 99 | operators | No | Fitted rate table |
| 1259 | op3.eg_time_decay1 | Operator 3 | 0 | 99 | 0 | yes | time value 0 to 99 | operators | No | Fitted time table, straight in dB |
| 1260 | op3.eg_time_decay2 | Operator 3 | 0 | 99 | 0 | yes | time value 0 to 99 | operators | No | As eg_time_decay1 |
| 1261 | op3.eg_time_release | Operator 3 | 0 | 99 | 40 | yes | time value 0 to 99 | operators | No | As eg_time_decay1 |
| 1262 | op3.eg_time_hold | Operator 3 | 0 | 99 | 0 | yes | time value 0 to 99 | none | No | Fitted time table |
| 1263 | op3.eg_time_key_follow | Operator 3 | 0 | 7 | 0 | yes | 0 to 7 | operators | No | 8 steps a rate doubling, keys in groups of three around keys 64-69, every segment but the hold |
| 1264 | op3.level | Operator 3 | 0 | 99 | 0 | yes | level 0 to 99 | operators | No | Carrier curve |
| 1265 | op3.scaling_break | Operator 3 | 0 | 99 | 39 | yes | key 0 to 99 (39 is A-1) | operators | No | Documented, not measured: the six-operator model's level scaling (break point A-1 to C8, keys in groups of three, linear and exponential curves in its 0.7526 dB output level steps), added in dB at note-on at the key after note shift, raising a level to level 99's at most (as the existing profile, also unmeasured) |
| 1266 | op3.scaling_low_depth | Operator 3 | 0 | 99 | 0 | yes | 0 to 99 | operators | No | As opN.scaling_break, below it |
| 1267 | op3.scaling_high_depth | Operator 3 | 0 | 99 | 0 | yes | 0 to 99 | operators | No | As opN.scaling_break, above it |
| 1268 | op3.scaling_low_curve | Operator 3 | 0 | 3 | 0 | yes | 0 -linear, 1 -exponential, 2 +exponential, 3 +linear | operators | No | As opN.scaling_break: - linear, - exponential, + exponential, + linear |
| 1269 | op3.scaling_high_curve | Operator 3 | 0 | 3 | 0 | yes | 0 -linear, 1 -exponential, 2 +exponential, 3 +linear | operators | No | As opN.scaling_low_curve |
| 1270 | op3.level_velocity | Operator 3 | -7 | 7 | 0 | yes | -7 to 7 | operators | No | Measured table at 17 velocities, fractional velocities between |
| 1271 | op3.lfo_pitch_offset | Operator 3 | 0 | 7 | 3 | yes | 0 to 7 | none | No | The operator's share of the voice LFO's pitch depth: 0, 10, 20, 33, 56, 96, 160, 256 steps (measured at depths 30 and 99) |
| 1272 | op3.lfo_amp_offset | Operator 3 | 0 | 7 | 3 | yes | 0 to 7 | none | No | The operator's share of the voice LFO's amplitude loss: 0, 1, 2, 4, 5, 6, 7, 8 eighths (measured at depths 16, 30, 70 and 99) |
| 1273 | op3.pitch_ctrl_sens | Operator 3 | -7 | 7 | 0 | yes | -7 to 7 | none | No | The operator frequency boxes' share (destination 105, boxN_dst): sens / 7 of 3600 cents a full box, negative down, none at 0 (measured on the reference: 6 points within 1.5 cents) |
| 1274 | op3.level_ctrl_sens | Operator 3 | -7 | 7 | 0 | yes | -7 to 7 | none | No | The operator level offset boxes' share (destination 111, boxN_dst): sens / 7 of 96 level steps a full box, toward zero, nothing at 0 or below (measured on the reference: 20 and 48 steps at +3 and +7, nothing at 0; at -7 and -3 a lowering box left levels 99 and 40 as they were; a raising box at a positive sensitivity not measured) |
| 1275 | op3.slfo_ratio1 | Operator 3 | 0 | 127 | 127 | yes | 0 to 127 (127 is 128) | none | No | The operator's share of destination 1's depth: depth × ratio / 128 rounded down, 127 as 128 |
| 1276 | op3.slfo_ratio2 | Operator 3 | 0 | 127 | 127 | yes | 0 to 127 (127 is 128) | none | No | As opN.slfo_ratio1, destination 2 |
| 1277 | op3.slfo_ratio3 | Operator 3 | 0 | 127 | 127 | yes | 0 to 127 (127 is 128) | none | No | As opN.slfo_ratio1, destination 3 |
| 1300 | op4.ctrl_set1 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1301 | op4.ctrl_set2 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1302 | op4.ctrl_set3 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1303 | op4.ctrl_set4 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1304 | op4.ctrl_set5 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1305 | op4.ctrl_set6 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1306 | op4.ctrl_set7 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1307 | op4.ctrl_set8 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1308 | op4.ctrl_set9 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1309 | op4.ctrl_set10 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1310 | op4.ctrl_set11 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1311 | op4.ctrl_set12 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1312 | op4.ctrl_set13 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1313 | op4.ctrl_set14 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1314 | op4.ctrl_set15 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1315 | op4.ctrl_set16 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1316 | op4.ctrl_set17 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1317 | op4.ctrl_set18 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1318 | op4.ctrl_set19 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1319 | op4.ctrl_set20 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1320 | op4.ctrl_set21 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1321 | op4.ctrl_set22 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1322 | op4.ctrl_set23 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1323 | op4.ctrl_set24 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1324 | op4.ctrl_set25 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1325 | op4.ctrl_set26 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1326 | op4.ctrl_set27 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1327 | op4.ctrl_set28 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1328 | op4.ctrl_set29 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1329 | op4.ctrl_set30 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1330 | op4.ctrl_set31 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1331 | op4.ctrl_set32 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1332 | op4.key_ctrl_set1 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether key controller box 1 (`key_box1_*`) reaches the operator's per-operator destinations (20-26) |
| 1333 | op4.key_ctrl_set2 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As key_ctrl_set1 |
| 1334 | op4.key_ctrl_set3 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As key_ctrl_set1 |
| 1335 | op4.key_ctrl_set4 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As key_ctrl_set1 |
| 1336 | op4.slfo_box1 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Off: the sound LFO's destination 1 does not reach the operator (its operator destinations only) |
| 1337 | op4.slfo_box2 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As opN.slfo_box1, destination 2 |
| 1338 | op4.slfo_box3 | Operator 4 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As opN.slfo_box1, destination 3 |
| 1340 | op4.key_on_reset | Operator 4 | 0 | 1 | 1 | yes | 0 off (free-running phase), 1 on (phase 0 at key-on) | none | No | On: phase 0 at key-on |
| 1341 | op4.mode | Operator 4 | 0 | 1 | 0 | yes | 0 ratio, 1 fixed | operators | No | Ratio or fixed, as below |
| 1342 | op4.coarse | Operator 4 | 0 | 31 | 1 | yes | 0 to 31 | operators | No | The pitch grid of 1/2048 octave: keys rounded up to the 1/1024-octave grid from A, ratios to their nearest 1/1024-octave step (coarse 0-31 and fine 0-99 measured tables, fine 100 and above carries; past coarse 31 0.5, then a fixed ratio), fixed frequencies on 1/128-octave steps from A4's step (440.169 Hz), held at 22.04 kHz |
| 1343 | op4.fine | Operator 4 | 0 | 127 | 0 | yes | 0 to 127 | operators | No | As coarse |
| 1344 | op4.detune | Operator 4 | -15 | 15 | 0 | yes | -15 to 15: a measured table by key, in cents | operators | No | Measured table by key (cents), on 1/1024-octave steps |
| 1345 | op4.fixed_key_follow | Operator 4 | 0 | 99 | 0 | yes | 0 to 99 | none | No | Fixed-mode operators: measured cents a key about key 60, on the grid |
| 1346 | op4.pitch_velocity | Operator 4 | -7 | 7 | 0 | yes | sensitivity, -7 to 7 | operators | No | Fixed-mode operators: the measured cents at velocity 127, straight in velocity from 64 (4 and 6 halfway, unmeasured) |
| 1347 | op4.form | Operator 4 | 0 | 6 | 0 | yes | 0 sine, 1 all harmonics 1, 2 all harmonics 2, 3 odd harmonics 1, 4 odd harmonics 2, 5 resonant 1, 6 resonant 2 | none | No | Sine |
| 1348 | op4.spread | Operator 4 | 0 | 7 | 0 | yes | 0 to 7 | none | No | A table per form and spread |
| 1349 | op4.formant | Operator 4 | 0 | 99 | 0 | yes | 0 to 99 | none | No | The centre harmonic formant + 1 |
| 1350 | op4.pitch_eg_level_initial | Operator 4 | -50 | 50 | 0 | yes | pitch envelope level, -50 to 50 | none | No | The operator's pitch envelope (fixed-mode operators too): from the initial level to the attack level, then to 0, straight in cents, measured level table |
| 1351 | op4.pitch_eg_level_attack | Operator 4 | -50 | 50 | 0 | yes | pitch envelope level, -50 to 50 | none | No | As pitch_eg_level_initial |
| 1352 | op4.pitch_eg_time_attack | Operator 4 | 0 | 99 | 0 | yes | time value 0 to 99 | none | No | A constant rate in cents/ms, measured table |
| 1353 | op4.pitch_eg_time_decay | Operator 4 | 0 | 99 | 0 | yes | time value 0 to 99 | none | No | As pitch_eg_time_attack |
| 1354 | op4.eg_level_attack | Operator 4 | 0 | 99 | 99 | yes | level 0 to 99 | operators | No | Carrier curve (from 20 up in steps of two) and modulator curve (0.75 dB a step, in steps of two) |
| 1355 | op4.eg_level_decay1 | Operator 4 | 0 | 99 | 99 | yes | level 0 to 99 | operators | No | As eg_level_attack |
| 1356 | op4.eg_level_decay2 | Operator 4 | 0 | 99 | 99 | yes | level 0 to 99 | operators | No | As eg_level_attack |
| 1357 | op4.eg_level_release | Operator 4 | 0 | 99 | 0 | yes | level 0 to 99 | operators | No | As eg_level_attack |
| 1358 | op4.eg_time_attack | Operator 4 | 0 | 99 | 0 | yes | time value 0 to 99 | operators | No | Fitted rate table |
| 1359 | op4.eg_time_decay1 | Operator 4 | 0 | 99 | 0 | yes | time value 0 to 99 | operators | No | Fitted time table, straight in dB |
| 1360 | op4.eg_time_decay2 | Operator 4 | 0 | 99 | 0 | yes | time value 0 to 99 | operators | No | As eg_time_decay1 |
| 1361 | op4.eg_time_release | Operator 4 | 0 | 99 | 40 | yes | time value 0 to 99 | operators | No | As eg_time_decay1 |
| 1362 | op4.eg_time_hold | Operator 4 | 0 | 99 | 0 | yes | time value 0 to 99 | none | No | Fitted time table |
| 1363 | op4.eg_time_key_follow | Operator 4 | 0 | 7 | 0 | yes | 0 to 7 | operators | No | 8 steps a rate doubling, keys in groups of three around keys 64-69, every segment but the hold |
| 1364 | op4.level | Operator 4 | 0 | 99 | 0 | yes | level 0 to 99 | operators | No | Carrier curve |
| 1365 | op4.scaling_break | Operator 4 | 0 | 99 | 39 | yes | key 0 to 99 (39 is A-1) | operators | No | Documented, not measured: the six-operator model's level scaling (break point A-1 to C8, keys in groups of three, linear and exponential curves in its 0.7526 dB output level steps), added in dB at note-on at the key after note shift, raising a level to level 99's at most (as the existing profile, also unmeasured) |
| 1366 | op4.scaling_low_depth | Operator 4 | 0 | 99 | 0 | yes | 0 to 99 | operators | No | As opN.scaling_break, below it |
| 1367 | op4.scaling_high_depth | Operator 4 | 0 | 99 | 0 | yes | 0 to 99 | operators | No | As opN.scaling_break, above it |
| 1368 | op4.scaling_low_curve | Operator 4 | 0 | 3 | 0 | yes | 0 -linear, 1 -exponential, 2 +exponential, 3 +linear | operators | No | As opN.scaling_break: - linear, - exponential, + exponential, + linear |
| 1369 | op4.scaling_high_curve | Operator 4 | 0 | 3 | 0 | yes | 0 -linear, 1 -exponential, 2 +exponential, 3 +linear | operators | No | As opN.scaling_low_curve |
| 1370 | op4.level_velocity | Operator 4 | -7 | 7 | 0 | yes | -7 to 7 | operators | No | Measured table at 17 velocities, fractional velocities between |
| 1371 | op4.lfo_pitch_offset | Operator 4 | 0 | 7 | 3 | yes | 0 to 7 | none | No | The operator's share of the voice LFO's pitch depth: 0, 10, 20, 33, 56, 96, 160, 256 steps (measured at depths 30 and 99) |
| 1372 | op4.lfo_amp_offset | Operator 4 | 0 | 7 | 3 | yes | 0 to 7 | none | No | The operator's share of the voice LFO's amplitude loss: 0, 1, 2, 4, 5, 6, 7, 8 eighths (measured at depths 16, 30, 70 and 99) |
| 1373 | op4.pitch_ctrl_sens | Operator 4 | -7 | 7 | 0 | yes | -7 to 7 | none | No | The operator frequency boxes' share (destination 105, boxN_dst): sens / 7 of 3600 cents a full box, negative down, none at 0 (measured on the reference: 6 points within 1.5 cents) |
| 1374 | op4.level_ctrl_sens | Operator 4 | -7 | 7 | 0 | yes | -7 to 7 | none | No | The operator level offset boxes' share (destination 111, boxN_dst): sens / 7 of 96 level steps a full box, toward zero, nothing at 0 or below (measured on the reference: 20 and 48 steps at +3 and +7, nothing at 0; at -7 and -3 a lowering box left levels 99 and 40 as they were; a raising box at a positive sensitivity not measured) |
| 1375 | op4.slfo_ratio1 | Operator 4 | 0 | 127 | 127 | yes | 0 to 127 (127 is 128) | none | No | The operator's share of destination 1's depth: depth × ratio / 128 rounded down, 127 as 128 |
| 1376 | op4.slfo_ratio2 | Operator 4 | 0 | 127 | 127 | yes | 0 to 127 (127 is 128) | none | No | As opN.slfo_ratio1, destination 2 |
| 1377 | op4.slfo_ratio3 | Operator 4 | 0 | 127 | 127 | yes | 0 to 127 (127 is 128) | none | No | As opN.slfo_ratio1, destination 3 |
| 1400 | op5.ctrl_set1 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1401 | op5.ctrl_set2 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1402 | op5.ctrl_set3 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1403 | op5.ctrl_set4 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1404 | op5.ctrl_set5 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1405 | op5.ctrl_set6 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1406 | op5.ctrl_set7 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1407 | op5.ctrl_set8 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1408 | op5.ctrl_set9 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1409 | op5.ctrl_set10 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1410 | op5.ctrl_set11 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1411 | op5.ctrl_set12 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1412 | op5.ctrl_set13 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1413 | op5.ctrl_set14 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1414 | op5.ctrl_set15 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1415 | op5.ctrl_set16 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1416 | op5.ctrl_set17 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1417 | op5.ctrl_set18 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1418 | op5.ctrl_set19 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1419 | op5.ctrl_set20 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1420 | op5.ctrl_set21 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1421 | op5.ctrl_set22 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1422 | op5.ctrl_set23 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1423 | op5.ctrl_set24 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1424 | op5.ctrl_set25 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1425 | op5.ctrl_set26 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1426 | op5.ctrl_set27 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1427 | op5.ctrl_set28 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1428 | op5.ctrl_set29 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1429 | op5.ctrl_set30 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1430 | op5.ctrl_set31 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1431 | op5.ctrl_set32 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1432 | op5.key_ctrl_set1 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether key controller box 1 (`key_box1_*`) reaches the operator's per-operator destinations (20-26) |
| 1433 | op5.key_ctrl_set2 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As key_ctrl_set1 |
| 1434 | op5.key_ctrl_set3 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As key_ctrl_set1 |
| 1435 | op5.key_ctrl_set4 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As key_ctrl_set1 |
| 1436 | op5.slfo_box1 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Off: the sound LFO's destination 1 does not reach the operator (its operator destinations only) |
| 1437 | op5.slfo_box2 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As opN.slfo_box1, destination 2 |
| 1438 | op5.slfo_box3 | Operator 5 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As opN.slfo_box1, destination 3 |
| 1440 | op5.key_on_reset | Operator 5 | 0 | 1 | 1 | yes | 0 off (free-running phase), 1 on (phase 0 at key-on) | none | No | On: phase 0 at key-on |
| 1441 | op5.mode | Operator 5 | 0 | 1 | 0 | yes | 0 ratio, 1 fixed | operators | No | Ratio or fixed, as below |
| 1442 | op5.coarse | Operator 5 | 0 | 31 | 1 | yes | 0 to 31 | operators | No | The pitch grid of 1/2048 octave: keys rounded up to the 1/1024-octave grid from A, ratios to their nearest 1/1024-octave step (coarse 0-31 and fine 0-99 measured tables, fine 100 and above carries; past coarse 31 0.5, then a fixed ratio), fixed frequencies on 1/128-octave steps from A4's step (440.169 Hz), held at 22.04 kHz |
| 1443 | op5.fine | Operator 5 | 0 | 127 | 0 | yes | 0 to 127 | operators | No | As coarse |
| 1444 | op5.detune | Operator 5 | -15 | 15 | 0 | yes | -15 to 15: a measured table by key, in cents | operators | No | Measured table by key (cents), on 1/1024-octave steps |
| 1445 | op5.fixed_key_follow | Operator 5 | 0 | 99 | 0 | yes | 0 to 99 | none | No | Fixed-mode operators: measured cents a key about key 60, on the grid |
| 1446 | op5.pitch_velocity | Operator 5 | -7 | 7 | 0 | yes | sensitivity, -7 to 7 | operators | No | Fixed-mode operators: the measured cents at velocity 127, straight in velocity from 64 (4 and 6 halfway, unmeasured) |
| 1447 | op5.form | Operator 5 | 0 | 6 | 0 | yes | 0 sine, 1 all harmonics 1, 2 all harmonics 2, 3 odd harmonics 1, 4 odd harmonics 2, 5 resonant 1, 6 resonant 2 | none | No | Sine |
| 1448 | op5.spread | Operator 5 | 0 | 7 | 0 | yes | 0 to 7 | none | No | A table per form and spread |
| 1449 | op5.formant | Operator 5 | 0 | 99 | 0 | yes | 0 to 99 | none | No | The centre harmonic formant + 1 |
| 1450 | op5.pitch_eg_level_initial | Operator 5 | -50 | 50 | 0 | yes | pitch envelope level, -50 to 50 | none | No | The operator's pitch envelope (fixed-mode operators too): from the initial level to the attack level, then to 0, straight in cents, measured level table |
| 1451 | op5.pitch_eg_level_attack | Operator 5 | -50 | 50 | 0 | yes | pitch envelope level, -50 to 50 | none | No | As pitch_eg_level_initial |
| 1452 | op5.pitch_eg_time_attack | Operator 5 | 0 | 99 | 0 | yes | time value 0 to 99 | none | No | A constant rate in cents/ms, measured table |
| 1453 | op5.pitch_eg_time_decay | Operator 5 | 0 | 99 | 0 | yes | time value 0 to 99 | none | No | As pitch_eg_time_attack |
| 1454 | op5.eg_level_attack | Operator 5 | 0 | 99 | 99 | yes | level 0 to 99 | operators | No | Carrier curve (from 20 up in steps of two) and modulator curve (0.75 dB a step, in steps of two) |
| 1455 | op5.eg_level_decay1 | Operator 5 | 0 | 99 | 99 | yes | level 0 to 99 | operators | No | As eg_level_attack |
| 1456 | op5.eg_level_decay2 | Operator 5 | 0 | 99 | 99 | yes | level 0 to 99 | operators | No | As eg_level_attack |
| 1457 | op5.eg_level_release | Operator 5 | 0 | 99 | 0 | yes | level 0 to 99 | operators | No | As eg_level_attack |
| 1458 | op5.eg_time_attack | Operator 5 | 0 | 99 | 0 | yes | time value 0 to 99 | operators | No | Fitted rate table |
| 1459 | op5.eg_time_decay1 | Operator 5 | 0 | 99 | 0 | yes | time value 0 to 99 | operators | No | Fitted time table, straight in dB |
| 1460 | op5.eg_time_decay2 | Operator 5 | 0 | 99 | 0 | yes | time value 0 to 99 | operators | No | As eg_time_decay1 |
| 1461 | op5.eg_time_release | Operator 5 | 0 | 99 | 40 | yes | time value 0 to 99 | operators | No | As eg_time_decay1 |
| 1462 | op5.eg_time_hold | Operator 5 | 0 | 99 | 0 | yes | time value 0 to 99 | none | No | Fitted time table |
| 1463 | op5.eg_time_key_follow | Operator 5 | 0 | 7 | 0 | yes | 0 to 7 | operators | No | 8 steps a rate doubling, keys in groups of three around keys 64-69, every segment but the hold |
| 1464 | op5.level | Operator 5 | 0 | 99 | 0 | yes | level 0 to 99 | operators | No | Carrier curve |
| 1465 | op5.scaling_break | Operator 5 | 0 | 99 | 39 | yes | key 0 to 99 (39 is A-1) | operators | No | Documented, not measured: the six-operator model's level scaling (break point A-1 to C8, keys in groups of three, linear and exponential curves in its 0.7526 dB output level steps), added in dB at note-on at the key after note shift, raising a level to level 99's at most (as the existing profile, also unmeasured) |
| 1466 | op5.scaling_low_depth | Operator 5 | 0 | 99 | 0 | yes | 0 to 99 | operators | No | As opN.scaling_break, below it |
| 1467 | op5.scaling_high_depth | Operator 5 | 0 | 99 | 0 | yes | 0 to 99 | operators | No | As opN.scaling_break, above it |
| 1468 | op5.scaling_low_curve | Operator 5 | 0 | 3 | 0 | yes | 0 -linear, 1 -exponential, 2 +exponential, 3 +linear | operators | No | As opN.scaling_break: - linear, - exponential, + exponential, + linear |
| 1469 | op5.scaling_high_curve | Operator 5 | 0 | 3 | 0 | yes | 0 -linear, 1 -exponential, 2 +exponential, 3 +linear | operators | No | As opN.scaling_low_curve |
| 1470 | op5.level_velocity | Operator 5 | -7 | 7 | 0 | yes | -7 to 7 | operators | No | Measured table at 17 velocities, fractional velocities between |
| 1471 | op5.lfo_pitch_offset | Operator 5 | 0 | 7 | 3 | yes | 0 to 7 | none | No | The operator's share of the voice LFO's pitch depth: 0, 10, 20, 33, 56, 96, 160, 256 steps (measured at depths 30 and 99) |
| 1472 | op5.lfo_amp_offset | Operator 5 | 0 | 7 | 3 | yes | 0 to 7 | none | No | The operator's share of the voice LFO's amplitude loss: 0, 1, 2, 4, 5, 6, 7, 8 eighths (measured at depths 16, 30, 70 and 99) |
| 1473 | op5.pitch_ctrl_sens | Operator 5 | -7 | 7 | 0 | yes | -7 to 7 | none | No | The operator frequency boxes' share (destination 105, boxN_dst): sens / 7 of 3600 cents a full box, negative down, none at 0 (measured on the reference: 6 points within 1.5 cents) |
| 1474 | op5.level_ctrl_sens | Operator 5 | -7 | 7 | 0 | yes | -7 to 7 | none | No | The operator level offset boxes' share (destination 111, boxN_dst): sens / 7 of 96 level steps a full box, toward zero, nothing at 0 or below (measured on the reference: 20 and 48 steps at +3 and +7, nothing at 0; at -7 and -3 a lowering box left levels 99 and 40 as they were; a raising box at a positive sensitivity not measured) |
| 1475 | op5.slfo_ratio1 | Operator 5 | 0 | 127 | 127 | yes | 0 to 127 (127 is 128) | none | No | The operator's share of destination 1's depth: depth × ratio / 128 rounded down, 127 as 128 |
| 1476 | op5.slfo_ratio2 | Operator 5 | 0 | 127 | 127 | yes | 0 to 127 (127 is 128) | none | No | As opN.slfo_ratio1, destination 2 |
| 1477 | op5.slfo_ratio3 | Operator 5 | 0 | 127 | 127 | yes | 0 to 127 (127 is 128) | none | No | As opN.slfo_ratio1, destination 3 |
| 1500 | op6.ctrl_set1 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1501 | op6.ctrl_set2 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1502 | op6.ctrl_set3 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1503 | op6.ctrl_set4 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1504 | op6.ctrl_set5 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1505 | op6.ctrl_set6 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1506 | op6.ctrl_set7 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1507 | op6.ctrl_set8 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1508 | op6.ctrl_set9 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1509 | op6.ctrl_set10 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1510 | op6.ctrl_set11 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1511 | op6.ctrl_set12 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1512 | op6.ctrl_set13 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1513 | op6.ctrl_set14 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1514 | op6.ctrl_set15 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1515 | op6.ctrl_set16 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1516 | op6.ctrl_set17 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1517 | op6.ctrl_set18 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1518 | op6.ctrl_set19 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1519 | op6.ctrl_set20 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1520 | op6.ctrl_set21 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1521 | op6.ctrl_set22 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1522 | op6.ctrl_set23 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1523 | op6.ctrl_set24 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1524 | op6.ctrl_set25 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1525 | op6.ctrl_set26 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1526 | op6.ctrl_set27 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1527 | op6.ctrl_set28 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1528 | op6.ctrl_set29 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1529 | op6.ctrl_set30 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1530 | op6.ctrl_set31 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1531 | op6.ctrl_set32 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1532 | op6.key_ctrl_set1 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether key controller box 1 (`key_box1_*`) reaches the operator's per-operator destinations (20-26) |
| 1533 | op6.key_ctrl_set2 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As key_ctrl_set1 |
| 1534 | op6.key_ctrl_set3 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As key_ctrl_set1 |
| 1535 | op6.key_ctrl_set4 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As key_ctrl_set1 |
| 1536 | op6.slfo_box1 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Off: the sound LFO's destination 1 does not reach the operator (its operator destinations only) |
| 1537 | op6.slfo_box2 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As opN.slfo_box1, destination 2 |
| 1538 | op6.slfo_box3 | Operator 6 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As opN.slfo_box1, destination 3 |
| 1540 | op6.key_on_reset | Operator 6 | 0 | 1 | 1 | yes | 0 off (free-running phase), 1 on (phase 0 at key-on) | none | No | On: phase 0 at key-on |
| 1541 | op6.mode | Operator 6 | 0 | 1 | 0 | yes | 0 ratio, 1 fixed | operators | No | Ratio or fixed, as below |
| 1542 | op6.coarse | Operator 6 | 0 | 31 | 1 | yes | 0 to 31 | operators | No | The pitch grid of 1/2048 octave: keys rounded up to the 1/1024-octave grid from A, ratios to their nearest 1/1024-octave step (coarse 0-31 and fine 0-99 measured tables, fine 100 and above carries; past coarse 31 0.5, then a fixed ratio), fixed frequencies on 1/128-octave steps from A4's step (440.169 Hz), held at 22.04 kHz |
| 1543 | op6.fine | Operator 6 | 0 | 127 | 0 | yes | 0 to 127 | operators | No | As coarse |
| 1544 | op6.detune | Operator 6 | -15 | 15 | 0 | yes | -15 to 15: a measured table by key, in cents | operators | No | Measured table by key (cents), on 1/1024-octave steps |
| 1545 | op6.fixed_key_follow | Operator 6 | 0 | 99 | 0 | yes | 0 to 99 | none | No | Fixed-mode operators: measured cents a key about key 60, on the grid |
| 1546 | op6.pitch_velocity | Operator 6 | -7 | 7 | 0 | yes | sensitivity, -7 to 7 | operators | No | Fixed-mode operators: the measured cents at velocity 127, straight in velocity from 64 (4 and 6 halfway, unmeasured) |
| 1547 | op6.form | Operator 6 | 0 | 6 | 0 | yes | 0 sine, 1 all harmonics 1, 2 all harmonics 2, 3 odd harmonics 1, 4 odd harmonics 2, 5 resonant 1, 6 resonant 2 | none | No | Sine |
| 1548 | op6.spread | Operator 6 | 0 | 7 | 0 | yes | 0 to 7 | none | No | A table per form and spread |
| 1549 | op6.formant | Operator 6 | 0 | 99 | 0 | yes | 0 to 99 | none | No | The centre harmonic formant + 1 |
| 1550 | op6.pitch_eg_level_initial | Operator 6 | -50 | 50 | 0 | yes | pitch envelope level, -50 to 50 | none | No | The operator's pitch envelope (fixed-mode operators too): from the initial level to the attack level, then to 0, straight in cents, measured level table |
| 1551 | op6.pitch_eg_level_attack | Operator 6 | -50 | 50 | 0 | yes | pitch envelope level, -50 to 50 | none | No | As pitch_eg_level_initial |
| 1552 | op6.pitch_eg_time_attack | Operator 6 | 0 | 99 | 0 | yes | time value 0 to 99 | none | No | A constant rate in cents/ms, measured table |
| 1553 | op6.pitch_eg_time_decay | Operator 6 | 0 | 99 | 0 | yes | time value 0 to 99 | none | No | As pitch_eg_time_attack |
| 1554 | op6.eg_level_attack | Operator 6 | 0 | 99 | 99 | yes | level 0 to 99 | operators | No | Carrier curve (from 20 up in steps of two) and modulator curve (0.75 dB a step, in steps of two) |
| 1555 | op6.eg_level_decay1 | Operator 6 | 0 | 99 | 99 | yes | level 0 to 99 | operators | No | As eg_level_attack |
| 1556 | op6.eg_level_decay2 | Operator 6 | 0 | 99 | 99 | yes | level 0 to 99 | operators | No | As eg_level_attack |
| 1557 | op6.eg_level_release | Operator 6 | 0 | 99 | 0 | yes | level 0 to 99 | operators | No | As eg_level_attack |
| 1558 | op6.eg_time_attack | Operator 6 | 0 | 99 | 0 | yes | time value 0 to 99 | operators | No | Fitted rate table |
| 1559 | op6.eg_time_decay1 | Operator 6 | 0 | 99 | 0 | yes | time value 0 to 99 | operators | No | Fitted time table, straight in dB |
| 1560 | op6.eg_time_decay2 | Operator 6 | 0 | 99 | 0 | yes | time value 0 to 99 | operators | No | As eg_time_decay1 |
| 1561 | op6.eg_time_release | Operator 6 | 0 | 99 | 40 | yes | time value 0 to 99 | operators | No | As eg_time_decay1 |
| 1562 | op6.eg_time_hold | Operator 6 | 0 | 99 | 0 | yes | time value 0 to 99 | none | No | Fitted time table |
| 1563 | op6.eg_time_key_follow | Operator 6 | 0 | 7 | 0 | yes | 0 to 7 | operators | No | 8 steps a rate doubling, keys in groups of three around keys 64-69, every segment but the hold |
| 1564 | op6.level | Operator 6 | 0 | 99 | 0 | yes | level 0 to 99 | operators | No | Carrier curve |
| 1565 | op6.scaling_break | Operator 6 | 0 | 99 | 39 | yes | key 0 to 99 (39 is A-1) | operators | No | Documented, not measured: the six-operator model's level scaling (break point A-1 to C8, keys in groups of three, linear and exponential curves in its 0.7526 dB output level steps), added in dB at note-on at the key after note shift, raising a level to level 99's at most (as the existing profile, also unmeasured) |
| 1566 | op6.scaling_low_depth | Operator 6 | 0 | 99 | 0 | yes | 0 to 99 | operators | No | As opN.scaling_break, below it |
| 1567 | op6.scaling_high_depth | Operator 6 | 0 | 99 | 0 | yes | 0 to 99 | operators | No | As opN.scaling_break, above it |
| 1568 | op6.scaling_low_curve | Operator 6 | 0 | 3 | 0 | yes | 0 -linear, 1 -exponential, 2 +exponential, 3 +linear | operators | No | As opN.scaling_break: - linear, - exponential, + exponential, + linear |
| 1569 | op6.scaling_high_curve | Operator 6 | 0 | 3 | 0 | yes | 0 -linear, 1 -exponential, 2 +exponential, 3 +linear | operators | No | As opN.scaling_low_curve |
| 1570 | op6.level_velocity | Operator 6 | -7 | 7 | 0 | yes | -7 to 7 | operators | No | Measured table at 17 velocities, fractional velocities between |
| 1571 | op6.lfo_pitch_offset | Operator 6 | 0 | 7 | 3 | yes | 0 to 7 | none | No | The operator's share of the voice LFO's pitch depth: 0, 10, 20, 33, 56, 96, 160, 256 steps (measured at depths 30 and 99) |
| 1572 | op6.lfo_amp_offset | Operator 6 | 0 | 7 | 3 | yes | 0 to 7 | none | No | The operator's share of the voice LFO's amplitude loss: 0, 1, 2, 4, 5, 6, 7, 8 eighths (measured at depths 16, 30, 70 and 99) |
| 1573 | op6.pitch_ctrl_sens | Operator 6 | -7 | 7 | 0 | yes | -7 to 7 | none | No | The operator frequency boxes' share (destination 105, boxN_dst): sens / 7 of 3600 cents a full box, negative down, none at 0 (measured on the reference: 6 points within 1.5 cents) |
| 1574 | op6.level_ctrl_sens | Operator 6 | -7 | 7 | 0 | yes | -7 to 7 | none | No | The operator level offset boxes' share (destination 111, boxN_dst): sens / 7 of 96 level steps a full box, toward zero, nothing at 0 or below (measured on the reference: 20 and 48 steps at +3 and +7, nothing at 0; at -7 and -3 a lowering box left levels 99 and 40 as they were; a raising box at a positive sensitivity not measured) |
| 1575 | op6.slfo_ratio1 | Operator 6 | 0 | 127 | 127 | yes | 0 to 127 (127 is 128) | none | No | The operator's share of destination 1's depth: depth × ratio / 128 rounded down, 127 as 128 |
| 1576 | op6.slfo_ratio2 | Operator 6 | 0 | 127 | 127 | yes | 0 to 127 (127 is 128) | none | No | As opN.slfo_ratio1, destination 2 |
| 1577 | op6.slfo_ratio3 | Operator 6 | 0 | 127 | 127 | yes | 0 to 127 (127 is 128) | none | No | As opN.slfo_ratio1, destination 3 |
| 1600 | op7.ctrl_set1 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1601 | op7.ctrl_set2 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1602 | op7.ctrl_set3 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1603 | op7.ctrl_set4 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1604 | op7.ctrl_set5 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1605 | op7.ctrl_set6 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1606 | op7.ctrl_set7 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1607 | op7.ctrl_set8 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1608 | op7.ctrl_set9 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1609 | op7.ctrl_set10 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1610 | op7.ctrl_set11 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1611 | op7.ctrl_set12 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1612 | op7.ctrl_set13 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1613 | op7.ctrl_set14 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1614 | op7.ctrl_set15 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1615 | op7.ctrl_set16 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1616 | op7.ctrl_set17 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1617 | op7.ctrl_set18 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1618 | op7.ctrl_set19 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1619 | op7.ctrl_set20 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1620 | op7.ctrl_set21 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1621 | op7.ctrl_set22 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1622 | op7.ctrl_set23 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1623 | op7.ctrl_set24 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1624 | op7.ctrl_set25 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1625 | op7.ctrl_set26 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1626 | op7.ctrl_set27 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1627 | op7.ctrl_set28 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1628 | op7.ctrl_set29 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1629 | op7.ctrl_set30 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1630 | op7.ctrl_set31 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1631 | op7.ctrl_set32 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1632 | op7.key_ctrl_set1 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether key controller box 1 (`key_box1_*`) reaches the operator's per-operator destinations (20-26) |
| 1633 | op7.key_ctrl_set2 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As key_ctrl_set1 |
| 1634 | op7.key_ctrl_set3 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As key_ctrl_set1 |
| 1635 | op7.key_ctrl_set4 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As key_ctrl_set1 |
| 1636 | op7.slfo_box1 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Off: the sound LFO's destination 1 does not reach the operator (its operator destinations only) |
| 1637 | op7.slfo_box2 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As opN.slfo_box1, destination 2 |
| 1638 | op7.slfo_box3 | Operator 7 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As opN.slfo_box1, destination 3 |
| 1640 | op7.key_on_reset | Operator 7 | 0 | 1 | 1 | yes | 0 off (free-running phase), 1 on (phase 0 at key-on) | none | No | On: phase 0 at key-on |
| 1641 | op7.mode | Operator 7 | 0 | 1 | 0 | yes | 0 ratio, 1 fixed | operators | No | Ratio or fixed, as below |
| 1642 | op7.coarse | Operator 7 | 0 | 31 | 1 | yes | 0 to 31 | operators | No | The pitch grid of 1/2048 octave: keys rounded up to the 1/1024-octave grid from A, ratios to their nearest 1/1024-octave step (coarse 0-31 and fine 0-99 measured tables, fine 100 and above carries; past coarse 31 0.5, then a fixed ratio), fixed frequencies on 1/128-octave steps from A4's step (440.169 Hz), held at 22.04 kHz |
| 1643 | op7.fine | Operator 7 | 0 | 127 | 0 | yes | 0 to 127 | operators | No | As coarse |
| 1644 | op7.detune | Operator 7 | -15 | 15 | 0 | yes | -15 to 15: a measured table by key, in cents | operators | No | Measured table by key (cents), on 1/1024-octave steps |
| 1645 | op7.fixed_key_follow | Operator 7 | 0 | 99 | 0 | yes | 0 to 99 | none | No | Fixed-mode operators: measured cents a key about key 60, on the grid |
| 1646 | op7.pitch_velocity | Operator 7 | -7 | 7 | 0 | yes | sensitivity, -7 to 7 | operators | No | Fixed-mode operators: the measured cents at velocity 127, straight in velocity from 64 (4 and 6 halfway, unmeasured) |
| 1647 | op7.form | Operator 7 | 0 | 6 | 0 | yes | 0 sine, 1 all harmonics 1, 2 all harmonics 2, 3 odd harmonics 1, 4 odd harmonics 2, 5 resonant 1, 6 resonant 2 | none | No | Sine |
| 1648 | op7.spread | Operator 7 | 0 | 7 | 0 | yes | 0 to 7 | none | No | A table per form and spread |
| 1649 | op7.formant | Operator 7 | 0 | 99 | 0 | yes | 0 to 99 | none | No | The centre harmonic formant + 1 |
| 1650 | op7.pitch_eg_level_initial | Operator 7 | -50 | 50 | 0 | yes | pitch envelope level, -50 to 50 | none | No | The operator's pitch envelope (fixed-mode operators too): from the initial level to the attack level, then to 0, straight in cents, measured level table |
| 1651 | op7.pitch_eg_level_attack | Operator 7 | -50 | 50 | 0 | yes | pitch envelope level, -50 to 50 | none | No | As pitch_eg_level_initial |
| 1652 | op7.pitch_eg_time_attack | Operator 7 | 0 | 99 | 0 | yes | time value 0 to 99 | none | No | A constant rate in cents/ms, measured table |
| 1653 | op7.pitch_eg_time_decay | Operator 7 | 0 | 99 | 0 | yes | time value 0 to 99 | none | No | As pitch_eg_time_attack |
| 1654 | op7.eg_level_attack | Operator 7 | 0 | 99 | 99 | yes | level 0 to 99 | operators | No | Carrier curve (from 20 up in steps of two) and modulator curve (0.75 dB a step, in steps of two) |
| 1655 | op7.eg_level_decay1 | Operator 7 | 0 | 99 | 99 | yes | level 0 to 99 | operators | No | As eg_level_attack |
| 1656 | op7.eg_level_decay2 | Operator 7 | 0 | 99 | 99 | yes | level 0 to 99 | operators | No | As eg_level_attack |
| 1657 | op7.eg_level_release | Operator 7 | 0 | 99 | 0 | yes | level 0 to 99 | operators | No | As eg_level_attack |
| 1658 | op7.eg_time_attack | Operator 7 | 0 | 99 | 0 | yes | time value 0 to 99 | operators | No | Fitted rate table |
| 1659 | op7.eg_time_decay1 | Operator 7 | 0 | 99 | 0 | yes | time value 0 to 99 | operators | No | Fitted time table, straight in dB |
| 1660 | op7.eg_time_decay2 | Operator 7 | 0 | 99 | 0 | yes | time value 0 to 99 | operators | No | As eg_time_decay1 |
| 1661 | op7.eg_time_release | Operator 7 | 0 | 99 | 40 | yes | time value 0 to 99 | operators | No | As eg_time_decay1 |
| 1662 | op7.eg_time_hold | Operator 7 | 0 | 99 | 0 | yes | time value 0 to 99 | none | No | Fitted time table |
| 1663 | op7.eg_time_key_follow | Operator 7 | 0 | 7 | 0 | yes | 0 to 7 | operators | No | 8 steps a rate doubling, keys in groups of three around keys 64-69, every segment but the hold |
| 1664 | op7.level | Operator 7 | 0 | 99 | 0 | yes | level 0 to 99 | operators | No | Carrier curve |
| 1665 | op7.scaling_break | Operator 7 | 0 | 99 | 39 | yes | key 0 to 99 (39 is A-1) | operators | No | Documented, not measured: the six-operator model's level scaling (break point A-1 to C8, keys in groups of three, linear and exponential curves in its 0.7526 dB output level steps), added in dB at note-on at the key after note shift, raising a level to level 99's at most (as the existing profile, also unmeasured) |
| 1666 | op7.scaling_low_depth | Operator 7 | 0 | 99 | 0 | yes | 0 to 99 | operators | No | As opN.scaling_break, below it |
| 1667 | op7.scaling_high_depth | Operator 7 | 0 | 99 | 0 | yes | 0 to 99 | operators | No | As opN.scaling_break, above it |
| 1668 | op7.scaling_low_curve | Operator 7 | 0 | 3 | 0 | yes | 0 -linear, 1 -exponential, 2 +exponential, 3 +linear | operators | No | As opN.scaling_break: - linear, - exponential, + exponential, + linear |
| 1669 | op7.scaling_high_curve | Operator 7 | 0 | 3 | 0 | yes | 0 -linear, 1 -exponential, 2 +exponential, 3 +linear | operators | No | As opN.scaling_low_curve |
| 1670 | op7.level_velocity | Operator 7 | -7 | 7 | 0 | yes | -7 to 7 | operators | No | Measured table at 17 velocities, fractional velocities between |
| 1671 | op7.lfo_pitch_offset | Operator 7 | 0 | 7 | 3 | yes | 0 to 7 | none | No | The operator's share of the voice LFO's pitch depth: 0, 10, 20, 33, 56, 96, 160, 256 steps (measured at depths 30 and 99) |
| 1672 | op7.lfo_amp_offset | Operator 7 | 0 | 7 | 3 | yes | 0 to 7 | none | No | The operator's share of the voice LFO's amplitude loss: 0, 1, 2, 4, 5, 6, 7, 8 eighths (measured at depths 16, 30, 70 and 99) |
| 1673 | op7.pitch_ctrl_sens | Operator 7 | -7 | 7 | 0 | yes | -7 to 7 | none | No | The operator frequency boxes' share (destination 105, boxN_dst): sens / 7 of 3600 cents a full box, negative down, none at 0 (measured on the reference: 6 points within 1.5 cents) |
| 1674 | op7.level_ctrl_sens | Operator 7 | -7 | 7 | 0 | yes | -7 to 7 | none | No | The operator level offset boxes' share (destination 111, boxN_dst): sens / 7 of 96 level steps a full box, toward zero, nothing at 0 or below (measured on the reference: 20 and 48 steps at +3 and +7, nothing at 0; at -7 and -3 a lowering box left levels 99 and 40 as they were; a raising box at a positive sensitivity not measured) |
| 1675 | op7.slfo_ratio1 | Operator 7 | 0 | 127 | 127 | yes | 0 to 127 (127 is 128) | none | No | The operator's share of destination 1's depth: depth × ratio / 128 rounded down, 127 as 128 |
| 1676 | op7.slfo_ratio2 | Operator 7 | 0 | 127 | 127 | yes | 0 to 127 (127 is 128) | none | No | As opN.slfo_ratio1, destination 2 |
| 1677 | op7.slfo_ratio3 | Operator 7 | 0 | 127 | 127 | yes | 0 to 127 (127 is 128) | none | No | As opN.slfo_ratio1, destination 3 |
| 1700 | op8.ctrl_set1 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1701 | op8.ctrl_set2 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1702 | op8.ctrl_set3 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1703 | op8.ctrl_set4 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1704 | op8.ctrl_set5 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1705 | op8.ctrl_set6 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1706 | op8.ctrl_set7 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1707 | op8.ctrl_set8 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1708 | op8.ctrl_set9 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1709 | op8.ctrl_set10 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1710 | op8.ctrl_set11 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1711 | op8.ctrl_set12 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1712 | op8.ctrl_set13 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1713 | op8.ctrl_set14 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1714 | op8.ctrl_set15 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1715 | op8.ctrl_set16 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1716 | op8.ctrl_set17 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1717 | op8.ctrl_set18 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1718 | op8.ctrl_set19 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1719 | op8.ctrl_set20 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1720 | op8.ctrl_set21 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1721 | op8.ctrl_set22 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1722 | op8.ctrl_set23 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1723 | op8.ctrl_set24 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1724 | op8.ctrl_set25 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1725 | op8.ctrl_set26 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1726 | op8.ctrl_set27 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1727 | op8.ctrl_set28 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1728 | op8.ctrl_set29 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1729 | op8.ctrl_set30 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1730 | op8.ctrl_set31 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1731 | op8.ctrl_set32 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether controller box N reaches the operator's level or frequency (destinations 106, 105) |
| 1732 | op8.key_ctrl_set1 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Whether key controller box 1 (`key_box1_*`) reaches the operator's per-operator destinations (20-26) |
| 1733 | op8.key_ctrl_set2 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As key_ctrl_set1 |
| 1734 | op8.key_ctrl_set3 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As key_ctrl_set1 |
| 1735 | op8.key_ctrl_set4 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As key_ctrl_set1 |
| 1736 | op8.slfo_box1 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | Off: the sound LFO's destination 1 does not reach the operator (its operator destinations only) |
| 1737 | op8.slfo_box2 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As opN.slfo_box1, destination 2 |
| 1738 | op8.slfo_box3 | Operator 8 | 0 | 1 | 1 | yes | 0 off, 1 on | none | No | As opN.slfo_box1, destination 3 |
| 1740 | op8.key_on_reset | Operator 8 | 0 | 1 | 1 | yes | 0 off (free-running phase), 1 on (phase 0 at key-on) | none | No | On: phase 0 at key-on |
| 1741 | op8.mode | Operator 8 | 0 | 1 | 0 | yes | 0 ratio, 1 fixed | operators | No | Ratio or fixed, as below |
| 1742 | op8.coarse | Operator 8 | 0 | 31 | 1 | yes | 0 to 31 | operators | No | The pitch grid of 1/2048 octave: keys rounded up to the 1/1024-octave grid from A, ratios to their nearest 1/1024-octave step (coarse 0-31 and fine 0-99 measured tables, fine 100 and above carries; past coarse 31 0.5, then a fixed ratio), fixed frequencies on 1/128-octave steps from A4's step (440.169 Hz), held at 22.04 kHz |
| 1743 | op8.fine | Operator 8 | 0 | 127 | 0 | yes | 0 to 127 | operators | No | As coarse |
| 1744 | op8.detune | Operator 8 | -15 | 15 | 0 | yes | -15 to 15: a measured table by key, in cents | operators | No | Measured table by key (cents), on 1/1024-octave steps |
| 1745 | op8.fixed_key_follow | Operator 8 | 0 | 99 | 0 | yes | 0 to 99 | none | No | Fixed-mode operators: measured cents a key about key 60, on the grid |
| 1746 | op8.pitch_velocity | Operator 8 | -7 | 7 | 0 | yes | sensitivity, -7 to 7 | operators | No | Fixed-mode operators: the measured cents at velocity 127, straight in velocity from 64 (4 and 6 halfway, unmeasured) |
| 1747 | op8.form | Operator 8 | 0 | 6 | 0 | yes | 0 sine, 1 all harmonics 1, 2 all harmonics 2, 3 odd harmonics 1, 4 odd harmonics 2, 5 resonant 1, 6 resonant 2 | none | No | Sine |
| 1748 | op8.spread | Operator 8 | 0 | 7 | 0 | yes | 0 to 7 | none | No | A table per form and spread |
| 1749 | op8.formant | Operator 8 | 0 | 99 | 0 | yes | 0 to 99 | none | No | The centre harmonic formant + 1 |
| 1750 | op8.pitch_eg_level_initial | Operator 8 | -50 | 50 | 0 | yes | pitch envelope level, -50 to 50 | none | No | The operator's pitch envelope (fixed-mode operators too): from the initial level to the attack level, then to 0, straight in cents, measured level table |
| 1751 | op8.pitch_eg_level_attack | Operator 8 | -50 | 50 | 0 | yes | pitch envelope level, -50 to 50 | none | No | As pitch_eg_level_initial |
| 1752 | op8.pitch_eg_time_attack | Operator 8 | 0 | 99 | 0 | yes | time value 0 to 99 | none | No | A constant rate in cents/ms, measured table |
| 1753 | op8.pitch_eg_time_decay | Operator 8 | 0 | 99 | 0 | yes | time value 0 to 99 | none | No | As pitch_eg_time_attack |
| 1754 | op8.eg_level_attack | Operator 8 | 0 | 99 | 99 | yes | level 0 to 99 | operators | No | Carrier curve (from 20 up in steps of two) and modulator curve (0.75 dB a step, in steps of two) |
| 1755 | op8.eg_level_decay1 | Operator 8 | 0 | 99 | 99 | yes | level 0 to 99 | operators | No | As eg_level_attack |
| 1756 | op8.eg_level_decay2 | Operator 8 | 0 | 99 | 99 | yes | level 0 to 99 | operators | No | As eg_level_attack |
| 1757 | op8.eg_level_release | Operator 8 | 0 | 99 | 0 | yes | level 0 to 99 | operators | No | As eg_level_attack |
| 1758 | op8.eg_time_attack | Operator 8 | 0 | 99 | 0 | yes | time value 0 to 99 | operators | No | Fitted rate table |
| 1759 | op8.eg_time_decay1 | Operator 8 | 0 | 99 | 0 | yes | time value 0 to 99 | operators | No | Fitted time table, straight in dB |
| 1760 | op8.eg_time_decay2 | Operator 8 | 0 | 99 | 0 | yes | time value 0 to 99 | operators | No | As eg_time_decay1 |
| 1761 | op8.eg_time_release | Operator 8 | 0 | 99 | 40 | yes | time value 0 to 99 | operators | No | As eg_time_decay1 |
| 1762 | op8.eg_time_hold | Operator 8 | 0 | 99 | 0 | yes | time value 0 to 99 | none | No | Fitted time table |
| 1763 | op8.eg_time_key_follow | Operator 8 | 0 | 7 | 0 | yes | 0 to 7 | operators | No | 8 steps a rate doubling, keys in groups of three around keys 64-69, every segment but the hold |
| 1764 | op8.level | Operator 8 | 0 | 99 | 85 | yes | level 0 to 99 | operators | No | Carrier curve |
| 1765 | op8.scaling_break | Operator 8 | 0 | 99 | 39 | yes | key 0 to 99 (39 is A-1) | operators | No | Documented, not measured: the six-operator model's level scaling (break point A-1 to C8, keys in groups of three, linear and exponential curves in its 0.7526 dB output level steps), added in dB at note-on at the key after note shift, raising a level to level 99's at most (as the existing profile, also unmeasured) |
| 1766 | op8.scaling_low_depth | Operator 8 | 0 | 99 | 0 | yes | 0 to 99 | operators | No | As opN.scaling_break, below it |
| 1767 | op8.scaling_high_depth | Operator 8 | 0 | 99 | 0 | yes | 0 to 99 | operators | No | As opN.scaling_break, above it |
| 1768 | op8.scaling_low_curve | Operator 8 | 0 | 3 | 0 | yes | 0 -linear, 1 -exponential, 2 +exponential, 3 +linear | operators | No | As opN.scaling_break: - linear, - exponential, + exponential, + linear |
| 1769 | op8.scaling_high_curve | Operator 8 | 0 | 3 | 0 | yes | 0 -linear, 1 -exponential, 2 +exponential, 3 +linear | operators | No | As opN.scaling_low_curve |
| 1770 | op8.level_velocity | Operator 8 | -7 | 7 | 0 | yes | -7 to 7 | operators | No | Measured table at 17 velocities, fractional velocities between |
| 1771 | op8.lfo_pitch_offset | Operator 8 | 0 | 7 | 3 | yes | 0 to 7 | none | No | The operator's share of the voice LFO's pitch depth: 0, 10, 20, 33, 56, 96, 160, 256 steps (measured at depths 30 and 99) |
| 1772 | op8.lfo_amp_offset | Operator 8 | 0 | 7 | 3 | yes | 0 to 7 | none | No | The operator's share of the voice LFO's amplitude loss: 0, 1, 2, 4, 5, 6, 7, 8 eighths (measured at depths 16, 30, 70 and 99) |
| 1773 | op8.pitch_ctrl_sens | Operator 8 | -7 | 7 | 0 | yes | -7 to 7 | none | No | The operator frequency boxes' share (destination 105, boxN_dst): sens / 7 of 3600 cents a full box, negative down, none at 0 (measured on the reference: 6 points within 1.5 cents) |
| 1774 | op8.level_ctrl_sens | Operator 8 | -7 | 7 | 0 | yes | -7 to 7 | none | No | The operator level offset boxes' share (destination 111, boxN_dst): sens / 7 of 96 level steps a full box, toward zero, nothing at 0 or below (measured on the reference: 20 and 48 steps at +3 and +7, nothing at 0; at -7 and -3 a lowering box left levels 99 and 40 as they were; a raising box at a positive sensitivity not measured) |
| 1775 | op8.slfo_ratio1 | Operator 8 | 0 | 127 | 127 | yes | 0 to 127 (127 is 128) | none | No | The operator's share of destination 1's depth: depth × ratio / 128 rounded down, 127 as 128 |
| 1776 | op8.slfo_ratio2 | Operator 8 | 0 | 127 | 127 | yes | 0 to 127 (127 is 128) | none | No | As opN.slfo_ratio1, destination 2 |
| 1777 | op8.slfo_ratio3 | Operator 8 | 0 | 127 | 127 | yes | 0 to 127 (127 is 128) | none | No | As opN.slfo_ratio1, destination 3 |
| 10000 | output_bus | Output | 0 | 8 | 0 | yes | 0 main, 1 to 8 bus n | none | No | the output bus the sound plays on: 0 main, n the stereo shared context output bus n (`oscairn.sound-snapshots/draft-5`, else main); text `Main` or `Bus n` |
| 10001 | model | Model | 0 | 0 | 0 | yes | 0 `Oscairn`, 1..N-1 installed models sorted by id (max is dynamic, N-1) | none | No | hidden read-only legacy parameter reflecting the active instrument model chosen via `oscairn.item-choice/draft-1` (`docs/models.md`); saved by stable model id in states; sounding notes latch the model they started with |
