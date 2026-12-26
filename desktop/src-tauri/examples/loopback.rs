//! Plays one callsign and records what the sound device really received, then
//! compares it with what the engine produced. Windows only: opening an output
//! device for input records its playback.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use dithappens::audio::{Event, Player};
use dithappens_core::keyer;
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Optional arguments: text, then loudness from 0 to 1.
    let mut args = std::env::args().skip(1);
    let text = args.next().unwrap_or_else(|| "HB9ABC".into());
    let level: f32 = args.next().map_or(Ok(0.2), |a| a.parse())?;
    let (wpm, pitch) = (25.0, 660.0);
    let device = cpal::default_host()
        .default_output_device()
        .ok_or("no output")?;
    let config: cpal::StreamConfig = device.default_output_config()?.into();
    let (rate, channels) = (config.sample_rate, usize::from(config.channels));
    let heard = Arc::new(Mutex::new(Vec::<f32>::new()));
    let sink = Arc::clone(&heard);
    let recorder = device.build_input_stream(
        config,
        move |data: &[f32], _: &cpal::InputCallbackInfo| {
            if let Ok(mut h) = sink.lock() {
                h.extend(data.chunks(channels).map(|f| f[0]));
            }
        },
        |e| eprintln!("record error: {e}"),
        None,
    )?;
    recorder.play()?;

    // Anything else playing would spoil the comparison, so listen first.
    std::thread::sleep(Duration::from_millis(1500));
    let other = heard
        .lock()
        .map_err(|_| "recording failed")?
        .drain(..)
        .fold(0.0f32, |m, v| m.max(v.abs()));
    println!("before our player exists: peak {other:.4}");
    if other > 0.0005 {
        return Err("another program is playing sound; try again when it is quiet".into());
    }

    let (done_tx, done_rx) = mpsc::channel();
    let player = Player::new(move |event| {
        if let Event::Ended { id, .. } = event {
            let _ = done_tx.send((id, Instant::now()));
        }
    });
    player.set_volume(100);
    player.connect(&device.id()?.to_string())?;
    std::thread::sleep(Duration::from_millis(300));
    let sent: Vec<f32> = keyer::render(&text, wpm, pitch, rate)?
        .iter()
        .map(|s| s * level)
        .collect();
    let length = sent.len() as f64 / f64::from(rate);
    let began = Instant::now();
    player.play(1, sent.clone())?;
    let (_, ended) = done_rx.recv_timeout(Duration::from_secs(15))?;
    std::thread::sleep(Duration::from_millis(300));
    drop(recorder);

    let heard = heard.lock().map_err(|_| "recording failed")?.clone();
    let peak = heard.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    println!("rate {rate} Hz, {channels} channels, Morse lasts {length:.3} s");
    println!(
        "'finished' came {:.3} s after play",
        (ended - began).as_secs_f64()
    );
    println!(
        "recorded {:.2} s, peak {peak:.3}",
        heard.len() as f64 / f64::from(rate)
    );

    // Loudness in 1 ms blocks for both, then slide one over the other for the best match.
    let block = rate as usize / 1000;
    let loud = |v: &[f32]| -> Vec<f64> {
        v.chunks(block)
            .map(|c| (c.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>() / c.len() as f64).sqrt())
            .collect()
    };
    let (a, b) = (loud(&sent), loud(&heard));
    let mut best = (0.0, 0);
    for shift in 0..b.len().saturating_sub(a.len()) {
        let window = &b[shift..shift + a.len()];
        let dot: f64 = a.iter().zip(window).map(|(x, y)| x * y).sum();
        let size = |v: &[f64]| v.iter().map(|x| x * x).sum::<f64>().sqrt();
        let score = dot / (size(&a) * size(window)).max(1e-12);
        if score > best.0 {
            best = (score, shift);
        }
    }
    println!(
        "match with the engine's output: {:.4} (1 is identical), at {} ms",
        best.0, best.1
    );
    // The match ignores volume, so check loudness inside and outside the Morse too.
    let from = best.1 * block;
    let to = (from + sent.len()).min(heard.len());
    let top = |v: &[f32]| v.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    println!(
        "peak before {:.4}, during {:.4} (sent {:.4}), after {:.4}",
        top(&heard[..from]),
        top(&heard[from..to]),
        top(&sent),
        top(&heard[to..])
    );
    if let Some(i) = heard.iter().position(|s| s.abs() > 0.25) {
        let loud = heard.iter().filter(|s| s.abs() > 0.25).count();
        println!(
            "first sample over 0.25 at {:.1} ms; {loud} such samples",
            i as f64 * 1000.0 / f64::from(rate)
        );
    }
    Ok(())
}
