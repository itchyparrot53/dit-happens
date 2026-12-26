//! Plays rendered Morse on the sound output the user chose, and no other.
//!
//! Many operators have a radio connected as a sound output. So the player opens
//! a device by its exact id, and reports a failure instead of moving elsewhere.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::ErrorKind;
use serde::Serialize;
use std::any::Any;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

/// Samples over which a stopped sound fades out, to avoid a click.
const STOP_FADE: usize = 256;
/// Share of the way to a new volume moved on each sample.
const VOLUME_GLIDE: f32 = 0.002;
/// Share of the way the background moves towards on or off on each sample.
const BED_GLIDE: f32 = 0.0004;
/// An output that plays to nobody, so that tests can run without a sound card.
pub const SILENT: &str = "silent";

#[derive(Debug, Clone, Serialize)]
pub struct Output {
    pub id: String,
    pub name: String,
    /// Whether it is the one the computer uses for ordinary sounds.
    pub default: bool,
    /// The name looks like a transceiver, or an interface wired to one.
    pub maybe_radio: bool,
}

/// Every sound output connected now.
pub fn outputs() -> Result<Vec<Output>, String> {
    let host = cpal::default_host();
    let default = host.default_output_device().and_then(|d| d.id().ok());
    let mut found = Vec::new();
    for device in host.output_devices().map_err(|e| e.to_string())? {
        // A device can vanish while we look. Leave it out.
        let (Ok(id), Ok(about)) = (device.id(), device.description()) else {
            continue;
        };
        let (id_text, is_default) = (id.to_string(), default.as_ref() == Some(&id));
        if !is_default && !worth_listing(&id_text) {
            continue;
        }
        let name = match about.driver().or(about.manufacturer()) {
            // On Linux the "driver" is a file name or an internal id.
            Some(maker) if !cfg!(target_os = "linux") && !about.name().contains(maker) => {
                format!("{} ({maker})", about.name())
            }
            _ => about.name().to_string(),
        };
        found.push(Output {
            default: is_default,
            maybe_radio: looks_like_a_radio(&name),
            id: id_text,
            name,
        });
    }
    found.sort_by_key(|o| !o.default);
    Ok(found)
}

/// The silent output, for tests.
pub fn silent_output(default: bool) -> Output {
    Output {
        id: SILENT.into(),
        name: "Silent test output".into(),
        default,
        maybe_radio: false,
    }
}

/// Linux without a sound server lists each card a dozen times over. "plughw" is
/// the plain way to reach a card that also converts sound to suit it.
fn worth_listing(id: &str) -> bool {
    match id.strip_prefix("alsa:") {
        Some(name) => name.starts_with("plughw:"),
        None => true,
    }
}

/// Only a hint, used to show a warning. "USB Audio CODEC" is how the sound chip
/// inside most modern transceivers names itself. Linux calls it a PCM290x.
fn looks_like_a_radio(name: &str) -> bool {
    let name: String = name
        .to_uppercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    let model = |maker: &str| {
        name.match_indices(maker).any(|(i, _)| {
            let digits = name[i + maker.len()..].chars();
            digits.take_while(char::is_ascii_digit).count() >= 3
        })
    };
    [
        "USBAUDIOCODEC",
        "PCM290",
        "SIGNALINK",
        "TRANSCEIVER",
        "DIGIRIG",
    ]
    .iter()
    .any(|word| name.contains(word))
        || ["FT", "FTDX", "FTX", "IC", "TS", "K3", "KX"]
            .iter()
            .any(|maker| model(maker))
}

pub enum Event {
    /// The last sample of a sound was heard at this moment.
    Ended { id: u32, at: Instant },
    /// The output stopped working.
    Failed(String),
}

/// Sound that repeats behind the calls, such as static.
#[derive(Clone)]
pub struct Bed {
    pub samples: Arc<Vec<f32>>,
    /// Carry on after the call ends, until told to stop.
    pub hold: bool,
}

enum Command {
    Play {
        id: u32,
        samples: Vec<f32>,
        bed: Option<Bed>,
    },
    Stop,
}

/// The background, fading in or out.
struct Backing {
    bed: Bed,
    position: usize,
    level: f32,
    wanted: f32,
}

impl Backing {
    fn next(&mut self) -> f32 {
        self.level += (self.wanted - self.level) * BED_GLIDE;
        let sample = self.bed.samples[self.position];
        self.position = (self.position + 1) % self.bed.samples.len();
        sample * self.level
    }
}

/// Starts `bed`, carries on with it if it is the same one, or fades out the old.
fn change_bed(backing: &mut Option<Backing>, bed: Option<Bed>) {
    match (backing.as_mut(), bed.filter(|b| !b.samples.is_empty())) {
        (Some(b), Some(bed)) if Arc::ptr_eq(&b.bed.samples, &bed.samples) => {
            b.bed = bed;
            b.wanted = 1.0;
        }
        (_, Some(bed)) => {
            *backing = Some(Backing {
                bed,
                position: 0,
                level: 0.0,
                wanted: 1.0,
            });
        }
        (Some(b), None) => b.wanted = 0.0,
        (None, None) => {}
    }
}

/// What the sound callback is playing now.
struct Playing {
    id: u32,
    samples: Vec<f32>,
    position: usize,
    /// Samples left in the fade-out, once stopped.
    fade_left: Option<usize>,
}

/// An open output.
struct Link {
    output: String,
    commands: Sender<Command>,
    rate: u32,
    working: Arc<AtomicBool>,
}

/// Asks the sound thread to open an output, closing the last one.
struct Open {
    output: String,
    reply: Sender<Result<Link, String>>,
}

pub struct Player {
    openings: Sender<Open>,
    link: Mutex<Option<Link>>,
    /// Loudness from 0 to 1, as the bits of an `f32`.
    gain: Arc<AtomicU32>,
}

impl Player {
    /// Opens nothing yet. `on_event` is called from a separate thread.
    pub fn new(on_event: impl Fn(Event) + Send + 'static) -> Self {
        let (openings, opening_rx) = mpsc::channel::<Open>();
        let (events, event_rx) = mpsc::channel::<Event>();
        let gain = Arc::new(AtomicU32::new(0f32.to_bits()));

        // Streams live on their own thread because some systems do not allow
        // them to move between threads.
        let stream_gain = Arc::clone(&gain);
        thread::spawn(move || {
            let mut _open = None;
            for request in opening_rx {
                // Close the old one first, in case the device allows only one.
                _open = None;
                let result = open(&request.output, &events, &stream_gain).map(|(stream, link)| {
                    _open = Some(stream);
                    link
                });
                let _ = request.reply.send(result);
            }
        });
        thread::spawn(move || {
            for event in event_rx {
                if let Event::Ended { at, .. } = &event {
                    thread::sleep(at.saturating_duration_since(Instant::now()));
                }
                on_event(event);
            }
        });
        Self {
            openings,
            link: Mutex::new(None),
            gain,
        }
    }

    /// Makes sure `output` is open. Returns its sample rate.
    pub fn connect(&self, output: &str) -> Result<u32, String> {
        let mut link = self.link.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(l) = link.as_ref() {
            if l.output == output && l.working.load(Ordering::Relaxed) && still_there(output) {
                return Ok(l.rate);
            }
        }
        *link = None;
        let (reply, answer) = mpsc::channel();
        let gone = || "The sound system stopped. Please restart the app.".to_string();
        self.openings
            .send(Open {
                output: output.to_string(),
                reply,
            })
            .map_err(|_| gone())?;
        let opened = answer.recv().map_err(|_| gone())??;
        let rate = opened.rate;
        *link = Some(opened);
        Ok(rate)
    }

    /// Plays on the connected output, replacing anything playing.
    pub fn play(&self, id: u32, samples: Vec<f32>) -> Result<(), String> {
        self.play_over(id, samples, None)
    }

    /// The same, over a background if one is given.
    pub fn play_over(&self, id: u32, samples: Vec<f32>, bed: Option<Bed>) -> Result<(), String> {
        self.send(Command::Play { id, samples, bed })
    }

    /// Fades out anything playing.
    pub fn stop(&self) {
        // With no output connected, nothing is playing.
        let _ = self.send(Command::Stop);
    }

    /// Sets the volume from 0 to 100. Squared, so each step sounds similar.
    pub fn set_volume(&self, percent: u8) {
        let level = (f32::from(percent.min(100)) / 100.0).powi(2);
        self.gain.store(level.to_bits(), Ordering::Relaxed);
    }

    fn send(&self, command: Command) -> Result<(), String> {
        let link = self.link.lock().unwrap_or_else(PoisonError::into_inner);
        link.as_ref()
            .and_then(|l| l.commands.send(command).ok())
            .ok_or_else(|| "The sound output has closed.".to_string())
    }
}

/// Linux sound servers can move a sound to another output when its own is
/// unplugged, and don't report it. So look before every call. Elsewhere the
/// system reports an error instead.
fn still_there(output: &str) -> bool {
    if !cfg!(target_os = "linux") || output == SILENT {
        return true;
    }
    output
        .parse()
        .is_ok_and(|id| cpal::default_host().device_by_id(&id).is_some())
}

/// The output's usual settings, but as 32-bit float, which is what we make.
fn float_config(device: &cpal::Device) -> Result<cpal::StreamConfig, String> {
    let usual = device.default_output_config().map_err(friendly)?;
    if usual.sample_format() == cpal::SampleFormat::F32 {
        return Ok(usual.into());
    }
    // Linux names the format of the card itself, but converts from others.
    let same_shape = device
        .supported_output_configs()
        .map_err(friendly)?
        .filter(|c| c.sample_format() == cpal::SampleFormat::F32)
        .filter(|c| c.channels() == usual.channels())
        .find_map(|c| c.try_with_sample_rate(usual.sample_rate()));
    same_shape.map(Into::into).ok_or_else(|| {
        format!(
            "This output uses a sound format the app can't play ({:?}). Pick another.",
            usual.sample_format()
        )
    })
}

/// Keeps the output open. It closes when this is dropped.
type Stream = Box<dyn Any>;

struct SilentStream(Arc<AtomicBool>);

impl Drop for SilentStream {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Relaxed);
    }
}

/// Takes sound at the usual pace, as a sound card would, and throws it away.
fn open_silent(events: &Sender<Event>, gain: &Arc<AtomicU32>) -> (Stream, Link) {
    const RATE: u32 = 48_000;
    const BLOCK: Duration = Duration::from_millis(10);
    let (commands, command_rx) = mpsc::channel();
    let running = Arc::new(AtomicBool::new(true));
    let mut fill = filler(command_rx, events.clone(), Arc::clone(gain), RATE, 1);
    let still_running = Arc::clone(&running);
    thread::spawn(move || {
        let mut block = [0.0; 480];
        let mut due = Instant::now();
        while still_running.load(Ordering::Relaxed) {
            fill(&mut block, Duration::ZERO);
            due += BLOCK;
            thread::sleep(due.saturating_duration_since(Instant::now()));
        }
    });
    let link = Link {
        output: SILENT.into(),
        commands,
        rate: RATE,
        working: Arc::new(AtomicBool::new(true)),
    };
    (Box::new(SilentStream(running)), link)
}

fn open(
    output: &str,
    events: &Sender<Event>,
    gain: &Arc<AtomicU32>,
) -> Result<(Stream, Link), String> {
    if output == SILENT {
        return Ok(open_silent(events, gain));
    }
    let id: cpal::DeviceId = output.parse().map_err(|_| missing())?;
    let device = cpal::default_host().device_by_id(&id).ok_or_else(missing)?;
    let config = float_config(&device)?;
    let (rate, channels) = (config.sample_rate, usize::from(config.channels));
    let (commands, command_rx) = mpsc::channel();
    let working = Arc::new(AtomicBool::new(true));

    let mut fill = filler(command_rx, events.clone(), Arc::clone(gain), rate, channels);
    let (still_working, failures) = (Arc::clone(&working), events.clone());
    let stream = device
        .build_output_stream(
            config,
            move |out: &mut [f32], info: &cpal::OutputCallbackInfo| {
                let stamp = info.timestamp();
                fill(out, stamp.playback.duration_since(stamp.callback));
            },
            move |e| {
                // These are short glitches. The sound carries on.
                if matches!(e.kind(), ErrorKind::Xrun | ErrorKind::RealtimeDenied) {
                    return;
                }
                if still_working.swap(false, Ordering::Relaxed) {
                    let _ = failures.send(Event::Failed(friendly(e)));
                }
            },
            None,
        )
        .map_err(friendly)?;
    stream.play().map_err(friendly)?;
    let link = Link {
        output: output.to_string(),
        commands,
        rate,
        working,
    };
    Ok((Box::new(stream), link))
}

fn missing() -> String {
    "Your chosen sound output isn't connected. Connect it, or pick another in Settings.".into()
}

fn friendly(error: cpal::Error) -> String {
    match error.kind() {
        ErrorKind::DeviceNotAvailable => missing(),
        ErrorKind::DeviceBusy => {
            "Another program is using your sound output. Close it, then try again.".into()
        }
        _ => format!("The sound output stopped working ({error})."),
    }
}

/// Makes the function that fills each block of sound. It is given the time until
/// the block will be heard.
fn filler(
    commands: Receiver<Command>,
    events: Sender<Event>,
    gain: Arc<AtomicU32>,
    rate: u32,
    channels: usize,
) -> impl FnMut(&mut [f32], Duration) + Send + 'static {
    let mut playing: Option<Playing> = None;
    let mut backing: Option<Backing> = None;
    let mut level = 0.0;
    move |out, delay| {
        while let Ok(command) = commands.try_recv() {
            match command {
                Command::Play { id, samples, bed } => {
                    change_bed(&mut backing, bed);
                    playing = Some(Playing {
                        id,
                        samples,
                        position: 0,
                        fade_left: None,
                    });
                }
                Command::Stop => {
                    if let Some(p) = playing.as_mut() {
                        p.fade_left.get_or_insert(STOP_FADE);
                    }
                    change_bed(&mut backing, None);
                }
            }
        }
        let wanted = f32::from_bits(gain.load(Ordering::Relaxed));
        if backing.is_none() && playing.as_ref().is_none_or(|p| p.position == 0) {
            level = wanted;
        }
        for (i, frame) in out.chunks_mut(channels).enumerate() {
            level += (wanted - level) * VOLUME_GLIDE;
            let mut ended = false;
            let mut sample = next_sample(&mut playing, |id| {
                ended = true;
                let offset = Duration::from_secs_f64(i as f64 / f64::from(rate));
                let at = Instant::now() + delay + offset;
                let _ = events.send(Event::Ended { id, at });
            });
            if let Some(b) = backing.as_mut() {
                if ended && !b.bed.hold {
                    b.wanted = 0.0;
                }
                // The two together can go a little over the top.
                sample = (sample + b.next()).clamp(-1.0, 1.0);
            }
            frame.fill(sample * level);
        }
        if backing
            .as_ref()
            .is_some_and(|b| b.wanted == 0.0 && b.level < 0.001)
        {
            backing = None;
        }
    }
}

/// The next sample to play, or silence. Reports when a sound plays to its end,
/// but not when it was stopped early.
fn next_sample(playing: &mut Option<Playing>, ended: impl FnOnce(u32)) -> f32 {
    let Some(p) = playing.as_mut() else {
        return 0.0;
    };
    let Some(&sample) = p.samples.get(p.position) else {
        if p.fade_left.is_none() {
            ended(p.id);
        }
        *playing = None;
        return 0.0;
    };
    p.position += 1;
    match p.fade_left.as_mut() {
        None => sample,
        Some(0) => {
            *playing = None;
            0.0
        }
        Some(left) => {
            *left -= 1;
            sample * *left as f32 / STOP_FADE as f32
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sound(n: usize) -> Option<Playing> {
        Some(Playing {
            id: 7,
            samples: vec![1.0; n],
            position: 0,
            fade_left: None,
        })
    }

    #[test]
    fn reports_the_end_once_after_the_last_sample() {
        let mut p = sound(3);
        let mut ends = Vec::new();
        let out: Vec<f32> = (0..6)
            .map(|_| next_sample(&mut p, |id| ends.push(id)))
            .collect();
        assert_eq!(out, [1.0, 1.0, 1.0, 0.0, 0.0, 0.0]);
        assert_eq!(ends, [7]);
    }

    #[test]
    fn a_stopped_sound_fades_and_never_reports_an_end() {
        let mut p = sound(10_000);
        p.as_mut().unwrap().fade_left = Some(STOP_FADE);
        let mut ended = false;
        let out: Vec<f32> = (0..STOP_FADE + 5)
            .map(|_| next_sample(&mut p, |_| ended = true))
            .collect();
        assert!(out.windows(2).all(|w| w[1] <= w[0]));
        assert_eq!(*out.last().unwrap(), 0.0);
        assert!(p.is_none() && !ended);
    }

    #[test]
    fn what_reaches_the_speakers_is_what_the_engine_made() {
        let (commands, command_rx) = mpsc::channel();
        let (events, event_rx) = mpsc::channel();
        let gain = Arc::new(AtomicU32::new(0.25f32.to_bits()));
        let mut fill = filler(command_rx, events, Arc::clone(&gain), 48_000, 2);
        let made = dithappens_core::keyer::render("HB9ABC", 25.0, 660.0, 48_000).unwrap();
        commands
            .send(Command::Play {
                id: 3,
                samples: made.clone(),
                bed: None,
            })
            .unwrap();
        let mut heard = Vec::new();
        while heard.len() < made.len() + 2_000 {
            // Blocks of an awkward size, as some sound drivers use.
            let mut block = [9.0; 2 * 441];
            fill(&mut block, Duration::ZERO);
            for frame in block.chunks(2) {
                assert_eq!(frame[0], frame[1], "both ears get the same");
                heard.push(frame[0]);
            }
        }
        for (i, sample) in heard.iter().enumerate() {
            let expected = made.get(i).map_or(0.0, |s| s * 0.25);
            assert!((sample - expected).abs() < 1e-6, "sample {i}");
        }
        assert!(matches!(
            event_rx.try_recv(),
            Ok(Event::Ended { id: 3, .. })
        ));
        assert!(event_rx.try_recv().is_err(), "only one end");

        // Turning the volume up in mid-sound must glide, not click.
        let steady = vec![1.0; 48_000];
        commands
            .send(Command::Play {
                id: 4,
                samples: steady,
                bed: None,
            })
            .unwrap();
        let mut block = [0.0; 2 * 4_800];
        fill(&mut block, Duration::ZERO);
        gain.store(1.0f32.to_bits(), Ordering::Relaxed);
        let mut last = block[block.len() - 1];
        fill(&mut block, Duration::ZERO);
        for frame in block.chunks(2) {
            assert!((frame[0] - last).abs() < 0.002);
            last = frame[0];
        }
        assert!(last > 0.99);
    }

    #[test]
    fn a_background_carries_on_between_calls_and_stops_when_told() {
        let (commands, command_rx) = mpsc::channel();
        let (events, event_rx) = mpsc::channel();
        let gain = Arc::new(AtomicU32::new(1f32.to_bits()));
        let mut fill = filler(command_rx, events, gain, 48_000, 1);
        let samples = Arc::new(vec![0.5; 1_000]);
        let mut play = |id, hold, blocks: usize| {
            let bed = Some(Bed {
                samples: Arc::clone(&samples),
                hold,
            });
            let samples = vec![0.0; 4_800];
            commands.send(Command::Play { id, samples, bed }).unwrap();
            let mut heard = vec![0.0; 4_800 * blocks];
            heard
                .chunks_mut(480)
                .for_each(|block| fill(block, Duration::ZERO));
            heard
        };
        let first = play(1, true, 8);
        assert!(first[0] < 0.01, "it fades in");
        assert!((first[first.len() - 1] - 0.5).abs() < 0.01);
        assert!(matches!(
            event_rx.try_recv(),
            Ok(Event::Ended { id: 1, .. })
        ));
        // The next call joins it without a gap.
        let second = play(2, true, 2);
        assert!(second.iter().all(|s| (s - 0.5).abs() < 0.01));
        // A sample takes the background away with it.
        let third = play(3, false, 8);
        assert_eq!(third[third.len() - 1], 0.0);
        let mut steps = third.windows(2).map(|w| (w[1] - w[0]).abs());
        assert!(steps.all(|s| s < 0.001), "no click");
    }

    #[test]
    fn radios_are_recognised_and_speakers_are_not() {
        for name in [
            "FT991a Speakers (USB Audio CODEC)",
            "Speakers (USB Audio CODEC )",
            "IC-7300",
            "SignaLink USB",
            "PCM2902 Audio Codec Analog Stereo",
        ] {
            assert!(looks_like_a_radio(name), "{name}");
        }
        for name in [
            "Speakers (High Definition Audio Device)",
            "Headset (USB Audio)",
            "Realtek Digital Output",
            "LG ULTRAGEAR (NVIDIA High Definition Audio)",
            "Headphones (Microsoft Surface 2)",
        ] {
            assert!(!looks_like_a_radio(name), "{name}");
        }
    }

    #[test]
    fn linux_lists_each_card_once() {
        assert!(worth_listing("pulseaudio:alsa_output.pci-0000_00_1f.3"));
        assert!(worth_listing("alsa:plughw:CARD=0,DEV=0"));
        for id in [
            "alsa:hw:CARD=0,DEV=0",
            "alsa:null",
            "alsa:surround51:CARD=PCH",
        ] {
            assert!(!worth_listing(id), "{id}");
        }
    }

    #[test]
    fn the_silent_output_ends_sounds_at_the_usual_pace() {
        let (tx, rx) = mpsc::channel();
        let player = Player::new(move |event| {
            let _ = tx.send(event);
        });
        let rate = player.connect(SILENT).unwrap();
        let began = Instant::now();
        player.play(5, vec![0.5; rate as usize / 5]).unwrap();
        let event = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(matches!(event, Event::Ended { id: 5, .. }));
        assert!(began.elapsed() > Duration::from_millis(150));
    }

    #[test]
    fn an_unknown_output_is_refused_not_replaced() {
        let player = Player::new(|_| {});
        assert!(player.connect("nonsense").is_err());
        assert!(player.play(1, vec![0.0]).is_err());
    }
}
