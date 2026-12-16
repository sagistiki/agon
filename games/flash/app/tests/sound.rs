//! A movie's sound reaches the output, stops while paused, and leaves when the movie closes.
//! The output is an offline mixer read by the test: nothing is played out loud.

use std::num::NonZero;
use std::time::Duration;

use agon_flash::movie::{Movie, Setup, Viewport};
use agon_flash::saves::Saves;
use ruffle_core::backend::storage::StorageBackend;

mod common;
use common::{device, ruffle_test};

/// Reads `n` samples from the output; the loudest.
fn loudest(output: &mut rodio::mixer::MixerSource, n: usize) -> f32 {
    output.by_ref().take(n).fold(0.0f32, |m, s| m.max(s.abs()))
}

#[test]
fn a_movies_sound_reaches_the_output_and_stops_with_it() {
    let Some(dir) = ruffle_test("audio/stream_incomplete_loop") else { return };
    let Some(gpu) = device() else { return };
    let (mixer, mut output) = rodio::mixer::mixer(NonZero::new(2).unwrap(), NonZero::new(agon_flash::audio::RATE).unwrap());
    let mut movie = Movie::open_with(
        &gpu,
        &dir.join("test.swf"),
        Viewport { width: 200, height: 200, scale: 1.0 },
        Setup { sound: Some(mixer.clone()), ..Setup::default() },
    )
    .unwrap();
    let per_frame = (agon_flash::audio::RATE as f64 / movie.frame_rate().max(1.0)) as usize * 2;
    let mut heard = 0.0f32;
    for _ in 0..60 {
        movie.run_frames(1);
        heard = heard.max(loudest(&mut output, per_frame));
    }
    eprintln!("loudest sample while playing: {heard}");
    assert!(heard > 0.01, "the movie's sound reaches the output");

    movie.set_playing(false);
    movie.tick(Duration::from_millis(100));
    let _ = loudest(&mut output, 4096); // what was mixed before the pause
    assert_eq!(loudest(&mut output, 8192), 0.0, "silent while paused");

    movie.set_playing(true);
    movie.set_volume(0.0);
    for _ in 0..5 {
        movie.run_frames(1);
        let _ = loudest(&mut output, per_frame);
    }
    let _ = loudest(&mut output, 4096);
    movie.run_frames(1);
    assert_eq!(loudest(&mut output, per_frame), 0.0, "silent at volume 0");

    drop(movie);
    let _ = loudest(&mut output, 4096);
    assert_eq!(loudest(&mut output, 8192), 0.0, "gone with the movie");
}

#[test]
fn saves_are_kept_on_disk_and_stay_in_their_folder() {
    let dir = std::env::temp_dir().join(format!("agon-flash-saves-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut saves = Saves::new(dir.clone());
    assert!(saves.put("localhost/games/hero.swf/progress", b"level 3"));
    assert!(dir.join("localhost/games/hero.swf/progress.sol").exists());
    // A new player reads what the last one wrote.
    let again = Saves::new(dir.clone());
    assert_eq!(again.get("localhost/games/hero.swf/progress").as_deref(), Some(&b"level 3"[..]));
    assert!(!saves.put("../outside", b"no"), "no way out of the folder");
    assert!(saves.get("../outside").is_none());
    saves.remove_key("localhost/games/hero.swf/progress");
    assert!(saves.get("localhost/games/hero.swf/progress").is_none());
    let _ = std::fs::remove_dir_all(&dir);
}
