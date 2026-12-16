// SPDX-License-Identifier: AGPL-3.0-or-later
//! The compiled-in instrument models (`docs/models.md`).

/// The CLAP parameter and binary-blob id for the model selector (right after the shell's output
/// bus id 10,000, above every sound-format parameter id).
pub const PARAM_ID: u16 = 10_001;

/// Number of compiled-in models.
pub const COUNT: usize = 2;

/// Compiled-in instrument model.
///
/// Every new sound and every sound saved without a model defaults to [`Model::Neutral`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Model {
    /// The engine's laws without reference-specific output conditioning (the pre-model behavior).
    #[default]
    Neutral = 0,
    /// Full measured FM-X laws plus the reference's 10.3 Hz first-order output high-pass.
    YamahaFmx = 1,
}

/// Every compiled-in model, in parameter-value order.
pub const ALL: [Model; COUNT] = [Model::Neutral, Model::YamahaFmx];

impl Model {
    /// Converts a stepped parameter value (`0..COUNT`) to a model.
    pub const fn from_u8(v: u8) -> Option<Model> {
        match v {
            0 => Some(Model::Neutral),
            1 => Some(Model::YamahaFmx),
            _ => None,
        }
    }

    /// The model's numeric value (`0` Neutral, `1` Yamaha FM-X).
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    /// The stable machine identifier (`"neutral"`, `"yamaha-fm-x"`).
    pub const fn id(self) -> &'static str {
        match self {
            Model::Neutral => "neutral",
            Model::YamahaFmx => "yamaha-fm-x",
        }
    }

    /// The display name (`"Neutral"`, `"Yamaha FM-X"`).
    pub const fn name(self) -> &'static str {
        match self {
            Model::Neutral => "Neutral",
            Model::YamahaFmx => "Yamaha FM-X",
        }
    }

    /// Parses a model from its stable id (`"neutral"`, `"yamaha-fm-x"`), case-insensitively.
    pub fn from_id(s: &str) -> Option<Model> {
        ALL.into_iter().find(|m| m.id().eq_ignore_ascii_case(s))
    }

    /// Parses a model from its display name or stable id, case-insensitively.
    pub fn from_name(s: &str) -> Option<Model> {
        ALL.into_iter()
            .find(|m| m.name().eq_ignore_ascii_case(s) || m.id().eq_ignore_ascii_case(s))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_names_and_round_trip() {
        assert_eq!(Model::default(), Model::Neutral);
        assert_eq!(Model::from_u8(0), Some(Model::Neutral));
        assert_eq!(Model::from_u8(1), Some(Model::YamahaFmx));
        assert_eq!(Model::from_u8(2), None);
        assert_eq!(Model::Neutral.id(), "neutral");
        assert_eq!(Model::Neutral.name(), "Neutral");
        assert_eq!(Model::YamahaFmx.id(), "yamaha-fm-x");
        assert_eq!(Model::YamahaFmx.name(), "Yamaha FM-X");
        for m in ALL {
            assert_eq!(Model::from_u8(m.as_u8()), Some(m));
            assert_eq!(Model::from_id(m.id()), Some(m));
            assert_eq!(Model::from_name(m.name()), Some(m));
            assert_eq!(Model::from_name(m.id()), Some(m));
        }
        assert_eq!(Model::from_name("yamaha fm-x"), Some(Model::YamahaFmx));
        assert_eq!(Model::from_name("YAMAHA-FM-X"), Some(Model::YamahaFmx));
        assert_eq!(Model::from_name("unknown"), None);
    }
}
