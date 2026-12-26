//! Makes practice sound like a real radio: static, fading, other stations
//! nearby, sending by hand, and several stations calling at once.
//!
//! The background is made once and repeats. The calls are laid over it.

use crate::calls;
use crate::keyer::{self, Fist, KeyerError, Speed};
use crate::rng::Rng;
use crate::run::Sound;
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

/// Most stations that can call at once.
pub const MAX_CALLERS: usize = 5;
/// Loudness of a call. The rest is room for everything heard with it.
const CALL: f64 = 0.32;
/// The loudest a crackle can be. Any more would hurt in headphones.
const CRACKLE: f64 = 2.0 * CALL;
/// Quiet before each call, in seconds, so that the band is heard first.
const LEAD: f64 = 0.4;
/// Length of the background before it repeats, in seconds.
const BED: f64 = 16.0;
/// Overlap that hides where it repeats, in seconds.
const JOIN: f64 = 0.1;

/// What the user chose. Amounts run from 0 to 100.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Band {
    pub on: bool,
    /// Static and crackles.
    pub noise: u8,
    /// How far signals fade.
    pub fading: u8,
    /// Other stations close by.
    pub nearby: u8,
    /// How unevenly people send.
    pub uneven: u8,
    /// How many stations call at once.
    pub callers: usize,
}

impl Default for Band {
    fn default() -> Self {
        Self {
            on: false,
            noise: 40,
            fading: 35,
            nearby: 30,
            uneven: 30,
            callers: 1,
        }
    }
}

impl Band {
    /// Brings every value into range, so a hand-edited file cannot break a run.
    pub fn tidy(mut self) -> Self {
        for amount in [
            &mut self.noise,
            &mut self.fading,
            &mut self.nearby,
            &mut self.uneven,
        ] {
            *amount = (*amount).min(100);
        }
        self.callers = self.callers.clamp(1, MAX_CALLERS);
        self
    }
}

fn share(amount: u8) -> f64 {
    f64::from(amount.min(100)) / 100.0
}

/// The stations of one call, without the background.
pub fn signals(sound: &Sound, band: &Band, rate: u32, seed: u64) -> Result<Vec<f32>, KeyerError> {
    let mut rng = Rng::new(seed);
    let hz = f64::from(rate.max(1));
    // Several together would be too loud, so all of them step back a little.
    let room = CALL / (sound.stations.len().max(1) as f64).sqrt();
    let mut out: Vec<f32> = Vec::new();
    for station in &sound.stations {
        let speed = match sound.letter_wpm {
            Some(letters) => Speed::spaced(sound.wpm, letters),
            None => sound.wpm.into(),
        };
        let mut fist = Fist::new(rng.seed(), share(band.uneven));
        let sent = keyer::envelope_by(&station.text, speed, rate, Some(&mut fist))?;
        let from = ((LEAD + station.delay) * hz) as usize;
        if out.len() < from + sent.len() {
            out.resize(from + sent.len(), 0.0);
        }
        // Slow enough to take a letter or two with it, as on a real band.
        let (depth, turns) = (0.85 * share(band.fading), rng.within(0.12, 0.45));
        let start = rng.unit();
        for (i, level) in sent.iter().enumerate() {
            let t = i as f64 / hz;
            let fade = 1.0 - depth * (0.5 - 0.5 * (TAU * (turns * t + start)).cos());
            let tone = (TAU * station.pitch * t).sin();
            out[from + i] += (f64::from(*level) * tone * fade * station.level * room) as f32;
        }
    }
    Ok(out)
}

/// The background, made to be repeated without a gap.
pub fn background(band: &Band, pitch: f64, rate: u32, seed: u64) -> Result<Vec<f32>, KeyerError> {
    let mut rng = Rng::new(seed);
    let hz = f64::from(rate.max(1));
    let len = (BED * hz) as usize;
    let mut out = vec![0.0; len];
    if band.noise > 0 {
        add_static(&mut out, share(band.noise), hz, &mut rng);
    }
    if band.nearby > 0 {
        add_nearby(&mut out, share(band.nearby), pitch, rate, &mut rng)?;
    }
    Ok(out)
}

fn add_static(out: &mut [f32], amount: f64, hz: f64, rng: &mut Rng) {
    let join = (JOIN * hz) as usize;
    let mut hiss: Vec<f64> = (0..out.len() + join)
        .map(|_| rng.unit() + rng.unit() - 1.0)
        .collect();
    // Crackles: short bursts that die away.
    for _ in 0..(BED * 3.0 * amount) as usize {
        let (at, length) = (rng.below(hiss.len()), rng.within(0.002, 0.012) * hz);
        let force = rng.within(2.0, 7.0);
        for i in 0..(4.0 * length) as usize {
            if let Some(h) = hiss.get_mut(at + i) {
                *h += force * (rng.unit() * 2.0 - 1.0) * (-(i as f64) / length).exp();
            }
        }
    }
    // A receiver lets through only the part of the sound around the Morse.
    Filter::high_pass(280.0, hz).run(&mut hiss);
    Filter::low_pass(1500.0, hz).run(&mut hiss);
    let power = hiss.iter().map(|h| h * h).sum::<f64>() / hiss.len() as f64;
    // At the most, as strong as the call itself across the whole width.
    let scale = 0.75 * CALL * amount.powf(1.3) / power.sqrt();
    let len = out.len();
    for (i, sample) in out.iter_mut().enumerate() {
        // The start is mixed from what would have followed the end.
        let h = if i < join {
            let part = i as f64 / join as f64;
            hiss[i] * part.sqrt() + hiss[len + i] * (1.0 - part).sqrt()
        } else {
            hiss[i]
        };
        *sample += (CRACKLE * (h * scale / CRACKLE).tanh()) as f32;
    }
}

fn add_nearby(
    out: &mut [f32],
    amount: f64,
    pitch: f64,
    rate: u32,
    rng: &mut Rng,
) -> Result<(), KeyerError> {
    let hz = f64::from(rate.max(1));
    for i in 0..1 + (2.0 * amount).round() as usize {
        let call = calls::generate(rng, 1, 0).remove(0);
        let text = match rng.below(3) {
            0 => format!("CQ DE {call} K"),
            1 => format!("{call} 5NN TU"),
            _ => format!("TEST {call}"),
        };
        // Beside the wanted call, never on top of it.
        let away = rng.within(330.0, 620.0);
        let below = pitch - away;
        let tone = if i % 2 == 1 && below > 250.0 {
            below
        } else {
            pitch + away
        };
        let mut fist = Fist::new(rng.seed(), 0.4);
        let sent = keyer::envelope_by(&text, rng.within(18.0, 32.0), rate, Some(&mut fist))?;
        let level = CALL * amount * rng.within(0.45, 0.9);
        let (from, len) = (rng.below(out.len()), out.len());
        for (i, s) in sent.iter().take(len).enumerate() {
            let wave = (TAU * tone * i as f64 / hz).sin();
            out[(from + i) % len] += (f64::from(*s) * wave * level) as f32;
        }
    }
    Ok(())
}

/// A second-order filter, from Robert Bristow-Johnson's well-known recipes.
struct Filter {
    /// Weights for the input, now and before.
    b: [f64; 3],
    /// Weights for the output before.
    a: [f64; 2],
}

impl Filter {
    fn new(cut: f64, hz: f64, high: bool) -> Self {
        let turn = TAU * (cut / hz).min(0.45);
        let (sin, cos) = turn.sin_cos();
        let width = sin * std::f64::consts::FRAC_1_SQRT_2;
        let (edge, middle) = if high {
            ((1.0 + cos) / 2.0, -(1.0 + cos))
        } else {
            ((1.0 - cos) / 2.0, 1.0 - cos)
        };
        let whole = 1.0 + width;
        Self {
            b: [edge / whole, middle / whole, edge / whole],
            a: [-2.0 * cos / whole, (1.0 - width) / whole],
        }
    }

    fn high_pass(cut: f64, hz: f64) -> Self {
        Self::new(cut, hz, true)
    }

    fn low_pass(cut: f64, hz: f64) -> Self {
        Self::new(cut, hz, false)
    }

    fn run(&self, samples: &mut [f64]) {
        let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
        for s in samples {
            let x = *s;
            let y =
                self.b[0] * x + self.b[1] * x1 + self.b[2] * x2 - self.a[0] * y1 - self.a[1] * y2;
            (x2, x1, y2, y1) = (x1, x, y1, y);
            *s = y;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plenty for the pitches used, and quick to test.
    const RATE: u32 = 16_000;

    fn band(noise: u8, fading: u8, nearby: u8, uneven: u8) -> Band {
        Band {
            on: true,
            noise,
            fading,
            nearby,
            uneven,
            callers: 1,
        }
    }

    fn sound(text: &str) -> Sound {
        Sound::one(text.into(), 25.0, None, 660.0)
    }

    /// Strength of one pitch in `samples`.
    fn at(samples: &[f32], pitch: f64) -> f64 {
        let (mut re, mut im) = (0.0, 0.0);
        for (i, s) in samples.iter().enumerate() {
            let turn = TAU * pitch * i as f64 / f64::from(RATE);
            re += f64::from(*s) * turn.cos();
            im += f64::from(*s) * turn.sin();
        }
        2.0 * re.hypot(im) / samples.len() as f64
    }

    #[test]
    fn with_everything_at_zero_only_the_loudness_changes() {
        let got = signals(&sound("HB9ABC"), &band(0, 0, 0, 0), RATE, 1).unwrap();
        let plain = keyer::render("HB9ABC", 25.0, 660.0, RATE).unwrap();
        let lead = (LEAD * f64::from(RATE)) as usize;
        assert_eq!(got.len(), lead + plain.len());
        assert!(got[..lead].iter().all(|s| *s == 0.0));
        for (g, p) in got[lead..].iter().zip(&plain) {
            assert!((g - p * CALL as f32).abs() < 1e-5);
        }
        let quiet = background(&band(0, 50, 0, 50), 660.0, RATE, 1).unwrap();
        assert!(quiet.iter().all(|s| *s == 0.0));
    }

    #[test]
    fn a_call_stands_out_of_the_worst_static() {
        let bed = background(&band(100, 0, 0, 0), 660.0, RATE, 3).unwrap();
        // One dash at 25 WPM, the length an ear has to go on.
        let dash = RATE as usize * 144 / 1000;
        let mut strongest: Vec<f64> = bed.chunks(dash).map(|c| at(c, 660.0)).collect();
        strongest.sort_by(f64::total_cmp);
        let usual = strongest[strongest.len() / 2];
        assert!(CALL > 4.0 * usual, "{CALL} against {usual}");
        assert!(usual > 0.01, "but the static can be heard: {usual}");
    }

    #[test]
    fn more_of_each_thing_is_more() {
        let power = |b: Band| {
            let made = background(&b, 660.0, RATE, 5).unwrap();
            made.iter().map(|s| f64::from(s * s)).sum::<f64>()
        };
        assert!(power(band(80, 0, 0, 0)) > 2.0 * power(band(30, 0, 0, 0)));
        assert!(power(band(0, 0, 90, 0)) > 2.0 * power(band(0, 0, 20, 0)));
        let loud = |fading| {
            let made = signals(&sound("5555555555"), &band(0, fading, 0, 0), RATE, 2).unwrap();
            made.iter().map(|s| f64::from(s * s)).sum::<f64>()
        };
        assert!(loud(100) < loud(40) && loud(40) < loud(0));
    }

    #[test]
    fn the_background_repeats_without_a_click() {
        for seed in 0..4 {
            let bed = background(&band(60, 0, 60, 0), 660.0, RATE, seed).unwrap();
            let step = |a: f32, b: f32| (a - b).abs();
            let usual = bed.windows(2).map(|w| step(w[0], w[1])).fold(0.0, f32::max);
            assert!(step(bed[bed.len() - 1], bed[0]) <= usual);
        }
    }

    #[test]
    fn nearby_stations_leave_the_wanted_pitch_clear() {
        for pitch in [400.0, 660.0, 1200.0] {
            let bed = background(&band(0, 0, 100, 0), pitch, RATE, 9).unwrap();
            assert!(at(&bed, pitch) < 0.002, "at {pitch}");
        }
    }

    #[test]
    fn a_crackle_is_never_far_louder_than_a_call() {
        for rate in [RATE, 48_000] {
            let bed = background(&band(100, 0, 0, 0), 660.0, rate, 3).unwrap();
            let loudest = bed.iter().fold(0.0, |a: f32, s| a.max(s.abs()));
            assert!(f64::from(loudest) <= CRACKLE + 1e-6, "{loudest}");
            assert!(f64::from(loudest) > CALL, "but it can be heard: {loudest}");
        }
    }

    #[test]
    fn nothing_overloads_the_output() {
        let mut rng = Rng::new(4);
        let texts = calls::generate(&mut rng, MAX_CALLERS, 0);
        let pile = Sound {
            stations: crate::run::pile_up(&mut rng, &texts, 660.0),
            wpm: 25.0,
            letter_wpm: None,
        };
        let worst = band(100, 0, 100, 100);
        let made = signals(&pile, &worst, RATE, 1).unwrap();
        let bed = background(&worst, 660.0, RATE, 1).unwrap();
        let over = made
            .iter()
            .zip(bed.iter().cycle())
            .filter(|(a, b)| (**a + **b).abs() > 1.0)
            .count();
        // The player trims these. A rare crackle is all that may reach it.
        assert!(over * 200 < made.len(), "{over} of {}", made.len());
    }

    #[test]
    fn silly_values_are_brought_into_range() {
        let silly = Band {
            noise: 255,
            callers: 99,
            ..Default::default()
        };
        let tidy = silly.tidy();
        assert_eq!((tidy.noise, tidy.callers), (100, MAX_CALLERS));
    }
}
