//! Turns text into Morse sound samples.

use crate::rng::Rng;
use std::fmt;

/// Why a piece of text could not be keyed.
#[derive(Debug, Clone, PartialEq)]
pub enum KeyerError {
    /// The character has no Morse code in this program.
    UnknownCharacter(char),
    /// Speed, pitch or sample rate was zero, negative or not a number.
    InvalidSetting(&'static str),
}

impl fmt::Display for KeyerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownCharacter(c) => write!(f, "no Morse code for {c:?}"),
            Self::InvalidSetting(name) => write!(f, "{name} must be greater than zero"),
        }
    }
}

impl std::error::Error for KeyerError {}

/// Longest fade at the edge of a tone, in seconds.
const MAX_FADE: f64 = 0.005;
/// Longest fade as a share of one dot, so fast Morse stays crisp.
const FADE_PER_DOT: f64 = 0.2;

// Lengths in dots.
const DASH: f64 = 3.0;
const ELEMENT_GAP: f64 = 1.0;
const LETTER_GAP: f64 = 3.0;
const WORD_GAP: f64 = 7.0;

fn code(c: char) -> Option<&'static str> {
    Some(match c.to_ascii_uppercase() {
        'A' => ".-",
        'B' => "-...",
        'C' => "-.-.",
        'D' => "-..",
        'E' => ".",
        'F' => "..-.",
        'G' => "--.",
        'H' => "....",
        'I' => "..",
        'J' => ".---",
        'K' => "-.-",
        'L' => ".-..",
        'M' => "--",
        'N' => "-.",
        'O' => "---",
        'P' => ".--.",
        'Q' => "--.-",
        'R' => ".-.",
        'S' => "...",
        'T' => "-",
        'U' => "..-",
        'V' => "...-",
        'W' => ".--",
        'X' => "-..-",
        'Y' => "-.--",
        'Z' => "--..",
        '0' => "-----",
        '1' => ".----",
        '2' => "..---",
        '3' => "...--",
        '4' => "....-",
        '5' => ".....",
        '6' => "-....",
        '7' => "--...",
        '8' => "---..",
        '9' => "----.",
        '/' => "-..-.",
        '.' => ".-.-.-",
        ',' => "--..--",
        '?' => "..--..",
        '=' => "-...-",
        // The end-of-message signal, AR.
        '+' => ".-.-.",
        _ => return None,
    })
}

/// The Morse for one character, as dots and dashes.
pub fn pattern(c: char) -> Option<&'static str> {
    code(c)
}

/// A person's hand on the key. Lengths wander, and each person has habits, but
/// a dot never comes near a dash.
pub struct Fist {
    rng: Rng,
    /// The furthest a length may wander, as a share of itself.
    wander: f64,
    /// How much longer than usual this person makes dashes.
    drag: f64,
}

impl Fist {
    /// `amount` runs from 0, a machine, to 1, very uneven.
    pub fn new(seed: u64, amount: f64) -> Self {
        let mut rng = Rng::new(seed);
        let amount = amount.clamp(0.0, 1.0);
        Self {
            drag: 1.0 + 0.25 * amount * rng.unit(),
            wander: 0.28 * amount,
            rng,
        }
    }

    fn vary(&mut self, dots: f64) -> f64 {
        // Two draws together make small slips commoner than large ones.
        let slip = self.rng.unit() + self.rng.unit() - 1.0;
        dots * (1.0 + self.wander * slip)
    }
}

/// How fast to send. An ordinary speed converts from a number of WPM.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Speed {
    letters: f64,
    /// How much longer than normal the gaps between letters and words are.
    stretch: f64,
}

impl From<f64> for Speed {
    fn from(wpm: f64) -> Self {
        Self {
            letters: wpm,
            stretch: 1.0,
        }
    }
}

impl Speed {
    /// Sends letters at `letters` WPM but spaces them so the whole message runs
    /// at `overall` WPM (Farnsworth timing). Never slows the letters down.
    pub fn spaced(overall: f64, letters: f64) -> Self {
        if letters <= overall {
            return overall.into();
        }
        // Of the 50 dots in PARIS, 31 are inside letters and 19 are gaps.
        Self {
            letters,
            stretch: (50.0 * letters / overall - 31.0) / 19.0,
        }
    }
}

/// Start and end of every tone in `text`, in dots.
fn tones(
    text: &str,
    stretch: f64,
    mut fist: Option<&mut Fist>,
) -> Result<Vec<(f64, f64)>, KeyerError> {
    let drag = fist.as_ref().map_or(1.0, |f| f.drag);
    let mut sent = |dots: f64| fist.as_mut().map_or(dots, |f| f.vary(dots));
    let mut out: Vec<(f64, f64)> = Vec::new();
    // Silence owed before the next tone.
    let mut gap = 0.0;
    for c in text.chars() {
        if c == ' ' {
            if !out.is_empty() {
                gap = sent(WORD_GAP * stretch);
            }
            continue;
        }
        for element in code(c).ok_or(KeyerError::UnknownCharacter(c))?.chars() {
            let start = out.last().map_or(0.0, |last| last.1) + gap;
            let length = sent(if element == '-' { DASH * drag } else { 1.0 });
            out.push((start, start + length));
            gap = sent(ELEMENT_GAP);
        }
        gap = sent(LETTER_GAP * stretch);
    }
    Ok(out)
}

fn positive(value: f64, name: &'static str) -> Result<f64, KeyerError> {
    if value.is_finite() && value > 0.0 {
        Ok(value)
    } else {
        Err(KeyerError::InvalidSetting(name))
    }
}

/// A smooth rise from 0 to 1 as `x` goes from 0 to 1.
fn rise(x: f64) -> f64 {
    (1.0 - (std::f64::consts::PI * x.clamp(0.0, 1.0)).cos()) / 2.0
}

/// Loudness over time, from 0 to 1, for `text` sent at `speed`.
///
/// Tones are measured at half loudness, so the fades do not shorten them.
///
/// ```
/// let e = dithappens_core::keyer::envelope("E", 12.0, 1000).unwrap();
/// let loud = e.iter().filter(|v| **v > 0.5).count();
/// assert!((99..=101).contains(&loud)); // a dot at 12 WPM is 100 ms
/// ```
pub fn envelope(
    text: &str,
    speed: impl Into<Speed>,
    sample_rate: u32,
) -> Result<Vec<f32>, KeyerError> {
    envelope_by(text, speed, sample_rate, None)
}

/// The same, sent by hand if a [`Fist`] is given.
pub fn envelope_by(
    text: &str,
    speed: impl Into<Speed>,
    sample_rate: u32,
    fist: Option<&mut Fist>,
) -> Result<Vec<f32>, KeyerError> {
    let speed = speed.into();
    let dot = 1.2 / positive(speed.letters, "speed")?;
    let stretch = positive(speed.stretch, "speed")?;
    let rate = positive(f64::from(sample_rate), "sample rate")?;
    let tones = tones(text, stretch, fist)?;
    let Some(&(_, end)) = tones.last() else {
        return Ok(Vec::new());
    };

    let fade = (dot * FADE_PER_DOT).min(MAX_FADE);
    // Each fade is centred on the tone's edge, so half of the first comes before it.
    let lead = fade / 2.0;
    let total = end * dot + 2.0 * lead;
    let mut out = vec![0.0; (total * rate).ceil() as usize + 1];
    for (from, to) in tones {
        // Positions come from the start each time, so rounding never adds up.
        let begins = from * dot;
        let ends = to * dot + fade;
        let first = (begins * rate).floor() as usize;
        let last = ((ends * rate).ceil() as usize).min(out.len() - 1);
        for (i, sample) in out.iter_mut().enumerate().take(last + 1).skip(first) {
            let t = i as f64 / rate;
            let level = rise((t - begins) / fade) * (1.0 - rise((t - (ends - fade)) / fade));
            if level > 0.0 {
                *sample = level as f32;
            }
        }
    }
    Ok(out)
}

/// Sound samples, from -1 to 1, for `text` sent at `speed` with a tone of `pitch_hz`.
pub fn render(
    text: &str,
    speed: impl Into<Speed>,
    pitch_hz: f64,
    sample_rate: u32,
) -> Result<Vec<f32>, KeyerError> {
    let turn = std::f64::consts::TAU * positive(pitch_hz, "pitch")? / f64::from(sample_rate.max(1));
    let mut out = envelope(text, speed, sample_rate)?;
    for (i, sample) in out.iter_mut().enumerate() {
        *sample *= (turn * i as f64).sin() as f32;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    /// Lengths in seconds of alternating tone and silence, split at half loudness.
    fn runs(env: &[f32]) -> Vec<(bool, f64)> {
        let mut out: Vec<(bool, usize)> = Vec::new();
        for on in env.iter().map(|v| *v >= 0.5) {
            match out.last_mut() {
                Some((state, n)) if *state == on => *n += 1,
                _ => out.push((on, 1)),
            }
        }
        out.into_iter()
            .map(|(s, n)| (s, n as f64 / RATE as f64))
            .collect()
    }

    /// Runs with the short lead-in and tail-off silence removed.
    fn inner(env: &[f32]) -> Vec<(bool, f64)> {
        let r = runs(env);
        let first = r.iter().position(|x| x.0).expect("has a tone");
        let last = r.iter().rposition(|x| x.0).expect("has a tone");
        r[first..=last].to_vec()
    }

    #[test]
    fn elements_and_gaps_have_standard_lengths_at_all_speeds() {
        // "AE" is dot dash, letter gap, dot.
        let expected = [
            (true, 1.0),
            (false, 1.0),
            (true, 3.0),
            (false, 3.0),
            (true, 1.0),
        ];
        for wpm in [12.0, 25.0, 60.0, 200.0] {
            let dot = 1.2 / wpm;
            let got = inner(&envelope("AE", wpm, RATE).unwrap());
            assert_eq!(got.len(), expected.len(), "at {wpm} WPM");
            for (g, e) in got.iter().zip(expected) {
                assert_eq!(g.0, e.0);
                let tolerance = (0.01 * dot).max(1.01 / RATE as f64);
                assert!(
                    (g.1 - e.1 * dot).abs() <= tolerance,
                    "{wpm} WPM: {g:?} vs {e:?}"
                );
            }
        }
    }

    #[test]
    fn paris_with_word_gap_is_fifty_dots() {
        let r = inner(&envelope("PARIS PARIS", 25.0, RATE).unwrap());
        let total: f64 = r.iter().map(|x| x.1).sum();
        // First word 43 dots, word gap 7, second word 43.
        assert!((total / (1.2 / 25.0) - 93.0).abs() < 0.05, "{total}");
    }

    #[test]
    fn learner_spacing_stretches_only_the_gaps() {
        let r = inner(&envelope("PARIS PARIS", Speed::spaced(10.0, 20.0), RATE).unwrap());
        assert!((r[0].1 - 0.06).abs() < 0.001, "a 20 WPM dot");
        assert!((r[1].1 - 0.06).abs() < 0.001, "normal gap inside a letter");
        let total: f64 = r.iter().map(|x| x.1).sum();
        // Two words at 10 WPM take 12 s, less the word gap after the second.
        let word_gap = 7.0 * 0.06 * (50.0 * 2.0 - 31.0) / 19.0;
        assert!((total - (12.0 - word_gap)).abs() < 0.01, "{total}");
        assert_eq!(Speed::spaced(30.0, 20.0), 30.0.into());
    }

    #[test]
    fn timing_does_not_drift_over_a_long_message() {
        let r = inner(&envelope(&"E".repeat(500), 200.0, RATE).unwrap());
        let total: f64 = r.iter().map(|x| x.1).sum();
        let dots = 500.0 + 499.0 * 3.0;
        assert!((total - dots * 0.006).abs() < 2.0 / RATE as f64);
    }

    #[test]
    fn edges_fade_so_there_are_no_clicks() {
        for wpm in [12.0, 25.0, 60.0, 200.0] {
            let env = envelope("HB9ABC/P", wpm, RATE).unwrap();
            assert_eq!(env[0], 0.0);
            assert_eq!(*env.last().unwrap(), 0.0);
            let fade = (0.2 * 1.2 / wpm).min(0.005) * RATE as f64;
            let steepest = env
                .windows(2)
                .map(|w| (w[1] - w[0]).abs())
                .fold(0.0, f32::max);
            // The steepest part of a raised-cosine fade is pi/2 times its average slope.
            assert!((steepest as f64) < 1.6 / fade, "{wpm} WPM: step {steepest}");
            assert!(env.iter().any(|v| *v > 0.999), "reaches full loudness");
        }
    }

    #[test]
    fn tone_has_the_requested_pitch() {
        let s = render("T", 5.0, 660.0, RATE).unwrap();
        let mid = &s[s.len() / 4..s.len() * 3 / 4];
        let crossings = mid.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        let hz = crossings as f64 / (mid.len() as f64 / RATE as f64);
        assert!((hz - 660.0).abs() < 5.0, "{hz}");
        assert!(s.iter().all(|v| v.abs() <= 1.0));
    }

    #[test]
    fn lower_case_is_accepted() {
        assert_eq!(envelope("g4abc", 25.0, RATE), envelope("G4ABC", 25.0, RATE));
    }

    #[test]
    fn bad_input_is_reported_not_guessed() {
        assert_eq!(
            envelope("A#", 25.0, RATE),
            Err(KeyerError::UnknownCharacter('#'))
        );
        assert!(matches!(
            envelope("A", 0.0, RATE),
            Err(KeyerError::InvalidSetting(_))
        ));
        assert!(matches!(
            envelope("A", f64::NAN, RATE),
            Err(KeyerError::InvalidSetting(_))
        ));
        assert!(matches!(
            render("A", 25.0, 0.0, RATE),
            Err(KeyerError::InvalidSetting(_))
        ));
        assert!(matches!(
            envelope("A", 25.0, 0),
            Err(KeyerError::InvalidSetting(_))
        ));
    }

    #[test]
    fn a_hand_wanders_but_dots_and_dashes_stay_apart() {
        for seed in 0..60 {
            let mut fist = Fist::new(seed, 1.0);
            let made = tones("5O0S HB9ABC", 1.0, Some(&mut fist)).unwrap();
            let plain = tones("5O0S HB9ABC", 1.0, None).unwrap();
            assert_eq!(made.len(), plain.len());
            assert_ne!(made, plain);
            for (m, p) in made.iter().zip(&plain) {
                assert_eq!(m.1 - m.0 > 1.7, p.1 - p.0 > 1.7, "seed {seed}");
            }
            for (m, p) in made.windows(2).zip(plain.windows(2)) {
                let (gap, usual) = (m[1].0 - m[0].1, p[1].0 - p[0].1);
                assert_eq!(gap > 1.7, usual > 1.7, "seed {seed}: letters ran together");
            }
        }
        let mut steady = Fist::new(1, 0.0);
        let same = tones("HB9ABC", 1.0, Some(&mut steady)).unwrap();
        assert_eq!(same, tones("HB9ABC", 1.0, None).unwrap());
    }

    #[test]
    fn empty_text_is_silent() {
        assert_eq!(envelope("", 25.0, RATE), Ok(Vec::new()));
    }
}
