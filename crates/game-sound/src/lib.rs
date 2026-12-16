//! The games' sounds: made with Tymbal (`scripts/chess_sounds.py`, `scripts/backgammon_sounds.py`,
//! `scripts/story_sounds.py` and the rest), embedded here as WAV and played through the default
//! output.

use std::num::NonZero;
use std::time::Duration;

use rodio::buffer::SamplesBuffer;
use rodio::mixer::Mixer;
use rodio::{DeviceSinkBuilder, MixerDeviceSink, Source};

/// The talking voice's syllables (`Sounds::speak`): six onsets by five vowels, index
/// `onset * 5 + vowel`. Onsets: none, b/d, p/t, m/n, s/sh into h, y/l; vowels: a, e, i, o, u.
pub const SYLLABLES: usize = 30;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sound {
    Move,
    Capture,
    Castle,
    Check,
    Promotion,
    Start,
    End,
    Illegal,
    /// Two dice thrown on wood.
    Dice,
    /// A card sliding over felt.
    CardSlide,
    /// A card set down.
    CardPlace,
    /// A deck riffled and squared up.
    Shuffle,
    /// Chips set on a pile.
    Chips,
    /// A pot pulled in.
    Pot,
    /// A pen writing a digit on paper (three takes, in turn).
    Pencil,
    /// A mark dabbed beside a guess.
    Mark,
    /// A painted stick laid on a wooden board (two takes, in turn).
    Stick,
    /// A wooden tile dropped into a box.
    Tile,
    /// A ceramic tile taking its glaze.
    Glaze,
    /// The same, a fourth lower (the model's).
    GlazeLow,
    /// A winning chain of tiles, rung one by one.
    Chain,
    /// A Go stone set on a kaya board (two takes, in turn).
    Stone,
    /// Go stones taken off the board.
    StonesTaken,
    /// A new chapter coming up on an old CRT screen: a soft thump, a faint rising whine.
    Chapter,
    /// A line sent: one muted mechanical key.
    Send,
}

/// One sound, decoded: interleaved samples.
struct Clip {
    channels: u16,
    rate: u32,
    samples: Vec<f32>,
}

/// Reads 16-bit PCM WAV, which is all the script writes.
fn decode(wav: &[u8]) -> Option<Clip> {
    if wav.len() < 12 || &wav[0..4] != b"RIFF" || &wav[8..12] != b"WAVE" {
        return None;
    }
    let mut at = 12;
    let (mut channels, mut rate, mut bits) = (0u16, 0u32, 0u16);
    while at + 8 <= wav.len() {
        let id = &wav[at..at + 4];
        let size = u32::from_le_bytes(wav[at + 4..at + 8].try_into().ok()?) as usize;
        let body = wav.get(at + 8..(at + 8 + size).min(wav.len()))?;
        match id {
            b"fmt " if body.len() >= 16 => {
                channels = u16::from_le_bytes([body[2], body[3]]);
                rate = u32::from_le_bytes([body[4], body[5], body[6], body[7]]);
                bits = u16::from_le_bytes([body[14], body[15]]);
            }
            b"data" => {
                if bits != 16 || channels == 0 || rate == 0 {
                    return None;
                }
                let samples = body
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|&b| i16::from_le_bytes(b) as f32 / 32768.0)
                    .collect();
                return Some(Clip {
                    channels,
                    rate,
                    samples,
                });
            }
            _ => {}
        }
        at += 8 + size + (size & 1);
    }
    None
}

macro_rules! wav {
    ($name:literal) => {
        include_bytes!(concat!("../assets/sounds/", $name, ".wav")).as_slice()
    };
}

/// The voice's syllables, `syl_{onset}_{vowel}`, one row per onset.
const VOICE: [&[u8]; SYLLABLES] = [
    wav!("syl_0_0"), wav!("syl_0_1"), wav!("syl_0_2"), wav!("syl_0_3"), wav!("syl_0_4"),
    wav!("syl_1_0"), wav!("syl_1_1"), wav!("syl_1_2"), wav!("syl_1_3"), wav!("syl_1_4"),
    wav!("syl_2_0"), wav!("syl_2_1"), wav!("syl_2_2"), wav!("syl_2_3"), wav!("syl_2_4"),
    wav!("syl_3_0"), wav!("syl_3_1"), wav!("syl_3_2"), wav!("syl_3_3"), wav!("syl_3_4"),
    wav!("syl_4_0"), wav!("syl_4_1"), wav!("syl_4_2"), wav!("syl_4_3"), wav!("syl_4_4"),
    wav!("syl_5_0"), wav!("syl_5_1"), wav!("syl_5_2"), wav!("syl_5_3"), wav!("syl_5_4"),
];

pub struct Sounds {
    /// The output, opened at the first sound; `None` when the machine has none.
    sink: Option<MixerDeviceSink>,
    tried: bool,
    pub muted: bool,
    pub volume: f32,
    moves: Vec<Clip>,
    next_move: usize,
    capture: Option<Clip>,
    castle: Option<Clip>,
    check: Option<Clip>,
    promotion: Option<Clip>,
    start: Option<Clip>,
    end: Option<Clip>,
    illegal: Option<Clip>,
    dice: Vec<Clip>,
    next_dice: usize,
    /// The card table's: slides, places, chips (each in turn), the shuffle and the pot.
    slides: Vec<Clip>,
    places: Vec<Clip>,
    chips: Vec<Clip>,
    shuffle: Option<Clip>,
    pot: Option<Clip>,
    next_card: usize,
    pencils: Vec<Clip>,
    mark: Option<Clip>,
    next_pencil: usize,
    sticks: Vec<Clip>,
    next_stick: usize,
    tile: Option<Clip>,
    glaze: Option<Clip>,
    glaze_low: Option<Clip>,
    chain: Option<Clip>,
    stones: Vec<Clip>,
    next_stone: usize,
    stones_taken: Option<Clip>,
    chapter: Option<Clip>,
    send: Option<Clip>,
    /// The syllables, ready to play: cloning one shares its samples, so speaking copies nothing.
    voice: Vec<SamplesBuffer>,
}

impl Default for Sounds {
    fn default() -> Self {
        Sounds::new()
    }
}

impl Sounds {
    /// `MCP_CHESS_VOLUME` (0 to 1) sets the level, `MCP_CHESS_MUTE=1` starts silent.
    pub fn new() -> Sounds {
        let volume = std::env::var("MCP_CHESS_VOLUME")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .map_or(0.7, |v| v.clamp(0.0, 1.0));
        Sounds {
            sink: None,
            tried: false,
            muted: std::env::var("MCP_CHESS_MUTE").is_ok_and(|v| v == "1"),
            volume,
            moves: [wav!("move_1"), wav!("move_2"), wav!("move_3")]
                .into_iter()
                .filter_map(decode)
                .collect(),
            next_move: 0,
            capture: decode(wav!("capture")),
            castle: decode(wav!("castle")),
            check: decode(wav!("check")),
            promotion: decode(wav!("promotion")),
            start: decode(wav!("game_start")),
            end: decode(wav!("game_end")),
            illegal: decode(wav!("illegal")),
            dice: [wav!("dice_1"), wav!("dice_2")]
                .into_iter()
                .filter_map(decode)
                .collect(),
            next_dice: 0,
            slides: [wav!("card_slide_1"), wav!("card_slide_2")].into_iter().filter_map(decode).collect(),
            places: [wav!("card_place_1"), wav!("card_place_2")].into_iter().filter_map(decode).collect(),
            chips: [wav!("chips_1"), wav!("chips_2"), wav!("chips_3")].into_iter().filter_map(decode).collect(),
            shuffle: decode(wav!("shuffle")),
            pot: decode(wav!("pot")),
            next_card: 0,
            pencils: [wav!("pencil_1"), wav!("pencil_2"), wav!("pencil_3")].into_iter().filter_map(decode).collect(),
            mark: decode(wav!("mark")),
            next_pencil: 0,
            sticks: [wav!("stick_1"), wav!("stick_2")].into_iter().filter_map(decode).collect(),
            next_stick: 0,
            tile: decode(wav!("tile")),
            glaze: decode(wav!("glaze")),
            glaze_low: decode(wav!("glaze_low")),
            chain: decode(wav!("chain")),
            stones: [wav!("stone_1"), wav!("stone_2")].into_iter().filter_map(decode).collect(),
            next_stone: 0,
            stones_taken: decode(wav!("stones_taken")),
            chapter: decode(wav!("chapter")),
            send: decode(wav!("send")),
            voice: VOICE
                .into_iter()
                .filter_map(decode)
                .filter_map(|clip| {
                    let channels = NonZero::new(clip.channels)?;
                    let rate = NonZero::new(clip.rate)?;
                    Some(SamplesBuffer::new(channels, rate, clip.samples))
                })
                .collect(),
        }
    }

    /// A silent player, for tests and checks.
    pub fn silent() -> Sounds {
        Sounds {
            muted: true,
            tried: true,
            ..Sounds::new()
        }
    }

    pub fn play(&mut self, sound: Sound) {
        self.play_after(sound, Duration::ZERO);
    }

    /// Where sounds go: the default output's mixer, the output opened at the first sound.
    /// `None` when muted, at no volume, or when the machine has no output.
    fn mixer(&mut self) -> Option<Mixer> {
        if self.muted || self.volume <= 0.0 {
            return None;
        }
        if !self.tried {
            self.tried = true;
            self.sink = DeviceSinkBuilder::open_default_sink().ok().map(|mut sink| {
                sink.log_on_drop(false);
                sink
            });
        }
        self.sink.as_ref().map(|sink| sink.mixer().clone())
    }

    /// Says one syllable of the talking voice: `syllable % SYLLABLES` (`onset * 5 + vowel`),
    /// played `speed` times faster, which raises its pitch and shortens it together (1.5 to 2.5
    /// makes the quick, high babble; small changes in it make the tune), at `gain` of the volume.
    /// Cheap enough to call for every letter as a line types out.
    pub fn speak(&mut self, syllable: usize, speed: f32, gain: f32) {
        let Some(mixer) = self.mixer() else {
            return;
        };
        let Some(clip) = self.voice.get(syllable % SYLLABLES) else {
            return;
        };
        let speed = if speed.is_finite() { speed.clamp(0.25, 4.0) } else { 1.0 };
        let gain = if gain.is_finite() { gain.max(0.0) } else { 0.0 };
        mixer.add(clip.clone().speed(speed).amplify(gain * self.volume));
    }

    /// Plays a sound after a pause (the last chord after the move that ended the game).
    pub fn play_after(&mut self, sound: Sound, after: Duration) {
        let Some(mixer) = self.mixer() else {
            return;
        };
        let clip = match sound {
            Sound::Move => {
                // Three takes of the same knock, in turn: no two moves in a row sound alike.
                self.next_move = (self.next_move + 1) % self.moves.len().max(1);
                self.moves.get(self.next_move)
            }
            Sound::Capture => self.capture.as_ref(),
            Sound::Castle => self.castle.as_ref(),
            Sound::Check => self.check.as_ref(),
            Sound::Promotion => self.promotion.as_ref(),
            Sound::Start => self.start.as_ref(),
            Sound::End => self.end.as_ref(),
            Sound::Illegal => self.illegal.as_ref(),
            Sound::Dice => {
                self.next_dice = (self.next_dice + 1) % self.dice.len().max(1);
                self.dice.get(self.next_dice)
            }
            Sound::CardSlide | Sound::CardPlace | Sound::Chips => {
                self.next_card = self.next_card.wrapping_add(1);
                let set = match sound {
                    Sound::CardSlide => &self.slides,
                    Sound::CardPlace => &self.places,
                    _ => &self.chips,
                };
                set.get(self.next_card % set.len().max(1))
            }
            Sound::Shuffle => self.shuffle.as_ref(),
            Sound::Pot => self.pot.as_ref(),
            Sound::Pencil => {
                self.next_pencil = (self.next_pencil + 1) % self.pencils.len().max(1);
                self.pencils.get(self.next_pencil)
            }
            Sound::Mark => self.mark.as_ref(),
            Sound::Stick => {
                self.next_stick = (self.next_stick + 1) % self.sticks.len().max(1);
                self.sticks.get(self.next_stick)
            }
            Sound::Tile => self.tile.as_ref(),
            Sound::Glaze => self.glaze.as_ref(),
            Sound::GlazeLow => self.glaze_low.as_ref(),
            Sound::Chain => self.chain.as_ref(),
            Sound::Stone => {
                self.next_stone = (self.next_stone + 1) % self.stones.len().max(1);
                self.stones.get(self.next_stone)
            }
            Sound::StonesTaken => self.stones_taken.as_ref(),
            Sound::Chapter => self.chapter.as_ref(),
            Sound::Send => self.send.as_ref(),
        };
        let Some(clip) = clip else {
            return;
        };
        let (Some(channels), Some(rate)) = (NonZero::new(clip.channels), NonZero::new(clip.rate))
        else {
            return;
        };
        let source = SamplesBuffer::new(channels, rate, clip.samples.clone())
            .amplify(self.volume)
            .delay(after);
        mixer.add(source);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_is_embedded_and_reads() {
        let sounds = Sounds::silent();
        assert_eq!(sounds.moves.len(), 3);
        assert_eq!(sounds.dice.len(), 2);
        assert_eq!((sounds.slides.len(), sounds.places.len(), sounds.chips.len()), (2, 2, 3));
        assert!(sounds.shuffle.is_some() && sounds.pot.is_some());
        assert_eq!(sounds.pencils.len(), 3, "three takes of the pencil");
        assert_eq!(sounds.sticks.len(), 2, "two takes of a stick laid on wood");
        for (name, clip) in [("tile", &sounds.tile), ("glaze", &sounds.glaze), ("glaze_low", &sounds.glaze_low), ("chain", &sounds.chain)] {
            let clip = clip.as_ref().unwrap_or_else(|| panic!("{name} reads"));
            assert!(clip.samples.iter().all(|s| s.abs() < 0.5), "{name} is soft");
        }
        assert_eq!(sounds.stones.len(), 2, "two takes of a Go stone set down");
        for clip in sounds.stones.iter().chain(sounds.stones_taken.as_ref()) {
            assert_eq!((clip.channels, clip.rate), (2, 48_000));
            assert!(clip.samples.iter().all(|s| s.abs() < 0.5), "Go's stones are soft");
        }
        assert!(sounds.stones_taken.is_some(), "stones taken reads");
        let mark = sounds.mark.as_ref().expect("the mark reads");
        assert_eq!((mark.channels, mark.rate), (2, 48_000));
        assert!(sounds.pencils.iter().chain([mark]).all(|c| c.samples.iter().all(|s| s.abs() < 0.5)), "soft");
        assert_eq!(sounds.voice.len(), SYLLABLES, "every syllable of the voice reads");
        for (i, syllable) in sounds.voice.iter().enumerate() {
            let (onset, vowel) = (i / 5, i % 5);
            assert_eq!((syllable.channels().get(), syllable.sample_rate().get()), (1, 48_000), "syl_{onset}_{vowel}");
            let samples: Vec<f32> = syllable.clone().collect();
            let ms = samples.len() * 1000 / 48_000;
            assert!((40..=120).contains(&ms), "syl_{onset}_{vowel} is {ms} ms");
            assert!(samples.iter().all(|s| s.abs() < 0.5), "syl_{onset}_{vowel} is soft");
        }
        for (name, clip) in [("chapter", &sounds.chapter), ("send", &sounds.send)] {
            let clip = clip.as_ref().unwrap_or_else(|| panic!("{name} reads"));
            assert_eq!((clip.channels, clip.rate), (2, 48_000), "{name}");
            assert!(clip.samples.iter().all(|s| s.abs() < 0.5), "{name} is soft");
        }
        for clip in [
            &sounds.capture,
            &sounds.castle,
            &sounds.check,
            &sounds.promotion,
            &sounds.start,
            &sounds.end,
            &sounds.illegal,
        ] {
            let clip = clip.as_ref().expect("a sound that reads");
            assert_eq!((clip.channels, clip.rate), (2, 48_000));
            assert!(clip.samples.len() > 4_800);
            // Soft: nothing near full scale.
            assert!(clip.samples.iter().all(|s| s.abs() < 0.5));
        }
    }
}
