//! The speed steps a run climbs and falls through, each about 3% apart.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Unit {
    #[default]
    Wpm,
    /// Characters per minute, five to a word.
    Cpm,
}

impl Unit {
    pub fn to_wpm(self, speed: u32) -> f64 {
        match self {
            Self::Wpm => f64::from(speed),
            Self::Cpm => f64::from(speed) / 5.0,
        }
    }
}

pub struct Ladder {
    pub unit: Unit,
    pub speeds: Vec<u32>,
}

impl Ladder {
    /// The same steps RufzXP uses. It works outwards from a middle speed.
    pub fn new(unit: Unit) -> Self {
        let (middle, lowest, highest) = match unit {
            Unit::Wpm => (200, 8, 517),
            Unit::Cpm => (1000, 40, 4018),
        };
        let round = |v: f64| v.round() as u32;
        let mut speeds = Vec::new();
        let mut v: u32 = middle;
        while v >= lowest {
            speeds.push(v);
            v = (v - 1).min(round(f64::from(v) / 1.03));
        }
        speeds.reverse();
        v = (middle + 1).max(round(f64::from(middle) * 1.03));
        while v <= highest {
            speeds.push(v);
            v = (v + 1).max(round(f64::from(v) * 1.03));
        }
        Self { unit, speeds }
    }

    /// The step closest to `wpm`.
    pub fn nearest(&self, wpm: f64) -> usize {
        let gap = |i: usize| (self.wpm(i) - wpm).abs();
        (0..self.speeds.len())
            .min_by(|a, b| gap(*a).total_cmp(&gap(*b)))
            .unwrap_or(0)
    }

    pub fn wpm(&self, step: usize) -> f64 {
        self.unit.to_wpm(self.speeds[step])
    }

    pub fn last_step(&self) -> usize {
        self.speeds.len() - 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_match_rufzxp() {
        for (unit, count, low, high) in [(Unit::Wpm, 121, 8, 517), (Unit::Cpm, 159, 40, 4018)] {
            let s = Ladder::new(unit).speeds;
            assert_eq!((s.len(), s[0], s[s.len() - 1]), (count, low, high));
            assert!(s.windows(2).all(|w| w[1] > w[0]));
        }
        let wpm = Ladder::new(Unit::Wpm).speeds;
        assert!([45, 46, 47, 48, 49, 50, 52, 54]
            .iter()
            .all(|v| wpm.contains(v)));
    }

    #[test]
    fn nearest_finds_the_closest_step() {
        let wpm = Ladder::new(Unit::Wpm);
        assert_eq!(wpm.speeds[wpm.nearest(25.0)], 25);
        assert_eq!(wpm.nearest(1.0), 0);
        assert_eq!(wpm.nearest(9999.0), wpm.last_step());
        let cpm = Ladder::new(Unit::Cpm);
        assert!((cpm.wpm(cpm.nearest(25.0)) - 25.0).abs() < 0.5);
    }
}
