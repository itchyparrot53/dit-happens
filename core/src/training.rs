//! Character groups and abbreviations for practice away from callsigns.

use crate::rng::Rng;
use crate::run::SpeedMode;
use serde::{Deserialize, Serialize};

/// Everything a practice group may contain. The symbols are those used in high
/// speed telegraphy championships.
pub const CHARACTERS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789/.=,?";
pub const MAX_ITEMS: usize = 999;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    #[default]
    Callsigns,
    List,
    Groups,
    Abbreviations,
}

/// What the user chose on the Training screen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TrainingSpec {
    pub source: Source,
    pub characters: String,
    pub min_len: usize,
    pub max_len: usize,
    /// Never mix letters, figures and symbols in one group.
    pub separate: bool,
    pub count: usize,
    /// Zero for no time limit.
    pub minutes: u32,
    pub slashed_percent: usize,
    pub speed_mode: SpeedMode,
    pub start_wpm: f64,
    /// Zero for normal spacing. Otherwise letters are sent at least this fast,
    /// with longer gaps between them.
    pub letter_wpm: f64,
}

impl Default for TrainingSpec {
    fn default() -> Self {
        Self {
            source: Source::Groups,
            characters: CHARACTERS[..36].to_string(),
            min_len: 5,
            max_len: 5,
            separate: false,
            count: 20,
            minutes: 0,
            slashed_percent: 10,
            speed_mode: SpeedMode::Adaptive,
            start_wpm: 15.0,
            letter_wpm: 0.0,
        }
    }
}

impl TrainingSpec {
    /// Brings every value into range, so a hand-edited file cannot break a run.
    pub fn tidy(mut self) -> Self {
        self.characters = CHARACTERS
            .chars()
            .filter(|c| self.characters.contains(*c))
            .collect();
        self.min_len = self.min_len.clamp(1, 12);
        self.max_len = self.max_len.clamp(self.min_len, 12);
        self.count = self.count.clamp(1, MAX_ITEMS);
        self.minutes = self.minutes.min(59);
        self.slashed_percent = self.slashed_percent.min(100);
        if !self.start_wpm.is_finite() {
            self.start_wpm = 15.0;
        }
        self.start_wpm = self.start_wpm.clamp(8.0, 517.0);
        if !self.letter_wpm.is_finite() || self.letter_wpm <= 0.0 {
            self.letter_wpm = 0.0;
        } else {
            self.letter_wpm = self.letter_wpm.clamp(8.0, 60.0);
        }
        self
    }
}

/// Random groups. Needs at least two different characters, or returns nothing.
pub fn groups(rng: &mut Rng, spec: &TrainingSpec, count: usize) -> Vec<String> {
    let all: Vec<char> = spec.characters.chars().collect();
    if all.len() < 2 {
        return Vec::new();
    }
    let sets: Vec<Vec<char>> = if spec.separate {
        let kind = |c: &char| (c.is_ascii_alphabetic(), c.is_ascii_digit());
        [(true, false), (false, true), (false, false)]
            .iter()
            .map(|k| all.iter().copied().filter(|c| kind(c) == *k).collect())
            .filter(|set: &Vec<char>| !set.is_empty())
            .collect()
    } else {
        vec![all]
    };
    (0..count)
        .map(|_| {
            let set = rng.pick(&sets);
            let len = rng.between(spec.min_len, spec.max_len);
            let mut group: Vec<char> = Vec::with_capacity(len);
            while group.len() < len {
                let c = *rng.pick(set);
                // Championship rule: never the same character three times running.
                let third = group.len() >= 2 && group[group.len() - 2..] == [c, c];
                if !third || set.len() == 1 {
                    group.push(c);
                }
            }
            group.into_iter().collect()
        })
        .collect()
}

/// Everyday abbreviations and Q codes.
#[rustfmt::skip]
const ABBREVIATIONS: &[&str] = &[
    "73", "88", "599", "5NN", "ABT", "ADR", "AGN", "ANT", "BCNU", "BK", "BURO", "BTU", "CFM", "CL",
    "CLG", "CONDX", "CPY", "CQ", "CU", "CUAGN", "CUL", "CW", "DE", "DR", "DX", "EL", "ES", "FB",
    "FER", "FREQ", "GA", "GB", "GE", "GL", "GM", "GN", "GND", "GUD", "HI", "HPE", "HR", "HV", "HW",
    "INFO", "KN", "LID", "LNG", "LP", "LW", "MNI", "MSG", "NAME", "NIL", "NR", "NW", "OB", "OM",
    "OP", "OPR", "PKT", "PSE", "PWR", "QRL", "QRL?", "QRM", "QRN", "QRO", "QRP", "QRQ", "QRS",
    "QRT", "QRU", "QRV", "QRX", "QRZ?", "QSB", "QSK", "QSL", "QSO", "QSY", "QTH", "R", "RCVR",
    "RIG", "RPT", "RST", "RX", "SASE", "SIG", "SK", "SKED", "SN", "SOTA", "SP", "SRI", "SSB",
    "STN", "SUM", "TEMP", "TEST", "TKS", "TMW", "TNX", "TU", "TX", "UFB", "UR", "VERT", "VIA",
    "VY", "WID", "WKD", "WPM", "WX", "XCVR", "XYL", "YAGI", "YL", "YR",
];

pub fn abbreviations(rng: &mut Rng, count: usize) -> Vec<String> {
    let mut pool = ABBREVIATIONS.to_vec();
    let mut out = Vec::with_capacity(count);
    while out.len() < count {
        rng.shuffle(&mut pool);
        let left = count - out.len();
        out.extend(pool.iter().take(left).map(|s| s.to_string()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_follow_the_settings() {
        let spec = TrainingSpec {
            characters: "AB12/?".into(),
            min_len: 3,
            max_len: 6,
            separate: true,
            ..Default::default()
        };
        let made = groups(&mut Rng::new(1), &spec, 2_000);
        assert_eq!(made.len(), 2_000);
        for len in 3..=6 {
            assert!(made.iter().any(|g| g.len() == len));
        }
        for g in &made {
            assert!((3..=6).contains(&g.len()));
            assert!(["AB", "12", "/?"]
                .iter()
                .any(|set| g.chars().all(|c| set.contains(c))));
            let c: Vec<char> = g.chars().collect();
            assert!(c.windows(3).all(|w| w[0] != w[1] || w[1] != w[2]), "{g}");
        }
    }

    #[test]
    fn a_kind_with_one_character_does_not_hang() {
        let spec = TrainingSpec {
            characters: "AB1".into(),
            separate: true,
            ..Default::default()
        };
        let made = groups(&mut Rng::new(1), &spec, 50);
        assert!(made.contains(&"11111".to_string()));
    }

    #[test]
    fn one_character_is_not_practice() {
        let spec = TrainingSpec {
            characters: "A".into(),
            ..Default::default()
        };
        assert!(groups(&mut Rng::new(1), &spec, 5).is_empty());
    }

    #[test]
    fn silly_values_are_brought_into_range() {
        let spec = TrainingSpec {
            characters: "zAA9#".into(),
            min_len: 0,
            max_len: 99,
            count: 0,
            minutes: 500,
            start_wpm: f64::NAN,
            letter_wpm: -3.0,
            ..Default::default()
        }
        .tidy();
        assert_eq!(spec.characters, "A9");
        assert_eq!((spec.min_len, spec.max_len, spec.count), (1, 12, 1));
        assert_eq!(
            (spec.minutes, spec.start_wpm, spec.letter_wpm),
            (59, 15.0, 0.0)
        );
    }

    #[test]
    fn everything_can_be_keyed() {
        let mut texts = abbreviations(&mut Rng::new(1), ABBREVIATIONS.len());
        texts.push(CHARACTERS.to_string());
        for t in texts {
            assert!(crate::keyer::envelope(&t, 25.0, 8_000).is_ok(), "{t}");
        }
    }
}
