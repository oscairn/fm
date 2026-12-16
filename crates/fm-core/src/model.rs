// SPDX-License-Identifier: AGPL-3.0-or-later
//! The FM model data (`no_std`, `Copy`, fixed size): the instrument-specific law constants and
//! curves that [`crate::engine::Prepared::new_with_model`] applies when turning raw parameter
//! values into physical quantities.
//!
//! [`Model::neutral`] is the built-in model (`org.oscairn.fm.neutral`, "Neutral"): every field
//! takes the engine's default law, so `Prepared::new(s)` and
//! `Prepared::new_with_model(s, &Model::neutral())` are bit-identical. Model JSON files
//! (`kind: "org.oscairn.fm/model"`, version 1) are read by `fm-clap` and override any subset of
//! these fields.

use crate::laws;

/// Number of knots in [`Model::carrier_level_db`].
pub const CARRIER_LEVEL_KNOTS: usize = 17;
/// Number of knots in [`Model::modulator_level_db`].
pub const MODULATOR_LEVEL_KNOTS: usize = 32;
/// Number of entries in [`Model::carrier_feedback`] (feedback levels 0 to 7).
pub const FEEDBACK_LEVELS: usize = 8;

/// An FM instrument model: plain data applied when preparing a sound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Model {
    /// Peak level of a lone full-level sine carrier on routing 1 (dBFS).
    pub carrier_full_dbfs: f64,
    /// Carrier operator level curve (dB relative to level 99) at the 17 knots
    /// `12, 13, ..., 20, 30, ..., 99`.
    pub carrier_level_db: [f64; CARRIER_LEVEL_KNOTS],
    /// Modulator operator level curve (dB relative to 4π rad) at the 32 knots
    /// `6, 9, 12, ..., 99`.
    pub modulator_level_db: [f64; MODULATOR_LEVEL_KNOTS],
    /// Multiplier on operator feedback phase deviation.
    pub feedback_scale: f64,
    /// Carrier self-feedback scaling factor for feedback levels 0 to 7.
    pub carrier_feedback: [f64; FEEDBACK_LEVELS],
    /// Multiplier on operator envelope attack times.
    pub attack_time_scale: f64,
    /// Multiplier on operator envelope decay 1 and decay 2 times.
    pub decay_time_scale: f64,
    /// Multiplier on operator envelope release times.
    pub release_time_scale: f64,
    /// Overshoot above full level that a rising envelope segment approaches (dB).
    pub attack_over_db: f64,
    /// Minimum depth below full level where an attack segment starts (dB).
    pub attack_start_db: f64,
    /// Multiplier on operator level velocity sensitivity (dB).
    pub velocity_scale: f64,
    /// Offset added to the filter cutoff frequency (cents).
    pub filter_cutoff_offset_cents: f64,
    /// Multiplier on the filter Q.
    pub filter_resonance_scale: f64,
}

impl Model {
    /// The built-in `Neutral` model: the engine's own defaults.
    pub const fn neutral() -> Model {
        Model {
            carrier_full_dbfs: laws::CARRIER_FULL_DBFS,
            carrier_level_db: laws::CARRIER_LEVEL_DB,
            modulator_level_db: laws::MOD_LEVEL_DB,
            feedback_scale: 1.0,
            carrier_feedback: laws::CARRIER_FEEDBACK,
            attack_time_scale: 1.0,
            decay_time_scale: 1.0,
            release_time_scale: 1.0,
            attack_over_db: laws::ATTACK_OVER_DB,
            attack_start_db: laws::ATTACK_START_DB,
            velocity_scale: 1.0,
            filter_cutoff_offset_cents: 0.0,
            filter_resonance_scale: 1.0,
        }
    }
}

impl Default for Model {
    fn default() -> Self {
        Model::neutral()
    }
}
