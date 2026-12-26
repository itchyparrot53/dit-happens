//! Morse callsign training engine.
//!
//! Nothing here touches the screen, disk, clock or sound card. Times and random
//! seeds are passed in, so every rule can be tested exactly.

pub mod band;
pub mod calls;
pub mod compare;
pub mod course;
pub mod daily;
pub mod insights;
pub mod keyer;
pub mod ladder;
pub mod record;
pub mod rng;
pub mod run;
pub mod scoring;
pub mod training;
