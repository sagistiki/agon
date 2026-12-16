//! A Flash game's sound, mixed by Ruffle and played through the same output as Agon's own
//! sounds (rodio), so there is one audio library in the app and one mute for the whole window.

use std::num::NonZero;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use rodio::Source;
use ruffle_core::backend::audio::{
    AudioBackend, AudioMixer, AudioMixerProxy, DecodeError, RegisterError, SoundHandle, SoundInstanceHandle,
    SoundStreamInfo, SoundTransform, swf,
};
use ruffle_core::impl_audio_mixer_backend;

/// Ruffle mixes at this rate, in stereo; rodio converts it to the device's.
pub const RATE: u32 = 44_100;
/// Samples mixed at a time (both channels): about 12 ms.
const CHUNK: usize = 1024;

/// Ruffle's audio backend for one movie.
pub struct AgonAudio {
    mixer: AudioMixer,
    /// The movie plays: sound is mixed. Paused: silence, and the sounds wait where they are.
    on: Arc<AtomicBool>,
    /// The movie is open: when it closes, its feed leaves the output.
    alive: Arc<AtomicBool>,
}

impl AgonAudio {
    /// A backend whose sound goes into `output`.
    pub fn new(output: &rodio::mixer::Mixer) -> AgonAudio {
        let mixer = AudioMixer::new(2, RATE);
        let on = Arc::new(AtomicBool::new(true));
        let alive = Arc::new(AtomicBool::new(true));
        output.add(Feed { proxy: mixer.proxy(), on: on.clone(), alive: alive.clone(), buffer: vec![0.0; CHUNK], at: CHUNK });
        AgonAudio { mixer, on, alive }
    }
}

impl Drop for AgonAudio {
    fn drop(&mut self) {
        self.alive.store(false, Ordering::Relaxed);
    }
}

impl AudioBackend for AgonAudio {
    impl_audio_mixer_backend!(mixer);

    fn play(&mut self) {
        self.on.store(true, Ordering::Relaxed);
    }

    fn pause(&mut self) {
        self.on.store(false, Ordering::Relaxed);
    }
}

/// The mixer's samples as a rodio source, pulled by the output's own thread.
struct Feed {
    proxy: AudioMixerProxy,
    on: Arc<AtomicBool>,
    alive: Arc<AtomicBool>,
    buffer: Vec<f32>,
    at: usize,
}

impl Iterator for Feed {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.at >= self.buffer.len() {
            if !self.alive.load(Ordering::Relaxed) {
                return None;
            }
            self.buffer.fill(0.0);
            if self.on.load(Ordering::Relaxed) {
                self.proxy.mix::<f32>(&mut self.buffer);
            }
            self.at = 0;
        }
        let sample = self.buffer[self.at];
        self.at += 1;
        Some(sample)
    }
}

impl Source for Feed {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> rodio::ChannelCount {
        NonZero::new(2).expect("two")
    }

    fn sample_rate(&self) -> rodio::SampleRate {
        NonZero::new(RATE).expect("a rate")
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}
