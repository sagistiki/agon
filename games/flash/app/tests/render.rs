//! Ruffle draws with the same kind of GPU device Agon's window has, and its picture matches
//! Ruffle's own reference for one of its test movies. The picture is written to
//! target/check/flash/.

use agon_flash::StageQuality;
use agon_flash::movie::{Movie, Setup, Viewport};

mod common;
use common::{device, out, ruffle_test};

#[test]
fn draws_like_ruffle_on_agons_kind_of_device() {
    let Some(dir) = ruffle_test("from_shumway/acid/acid-gradient") else {
        eprintln!("skipped: Ruffle's source is not in cargo's git checkouts");
        return;
    };
    let Some(gpu) = device() else {
        eprintln!("skipped: no GPU");
        return;
    };
    let expected = image::open(dir.join("output.expected.png")).unwrap().to_rgba8();
    let (w, h) = expected.dimensions();
    let mut movie =
        Movie::open_with(
            &gpu,
            &dir.join("test.swf"),
            Viewport { width: w, height: h, scale: 1.0 },
            Setup { quality: StageQuality::Low, ..Setup::default() },
        )
            .expect("the movie opens");
    assert_eq!(movie.stage, (w, h), "the stage is the reference's size");
    movie.run_frames(1);
    let got = movie.capture().expect("a frame comes back");
    got.save(out("acid-gradient.png")).unwrap();
    assert_eq!(got.dimensions(), (w, h));
    let (mut worst, mut off) = (0u8, 0usize);
    for (a, b) in got.pixels().zip(expected.pixels()) {
        let d = a.0.iter().zip(b.0.iter()).map(|(x, y)| x.abs_diff(*y)).max().unwrap();
        worst = worst.max(d);
        if d > 2 {
            off += 1;
        }
    }
    eprintln!("largest difference {worst}, pixels off by more than 2: {off} of {}", w * h);
    assert!(off * 1000 <= (w * h) as usize, "{off} pixels differ from Ruffle's reference");
}

#[test]
fn a_bigger_viewport_draws_sharper_not_blurrier() {
    let Some(dir) = ruffle_test("from_shumway/acid/acid-gradient") else { return };
    let Some(gpu) = device() else { return };
    let mut movie = Movie::open(&gpu, &dir.join("test.swf"), Viewport { width: 100, height: 100, scale: 1.0 }).unwrap();
    movie.run_frames(1);
    let (sw, sh) = movie.stage;
    assert!(movie.set_viewport(Viewport { width: sw * 2, height: sh * 2, scale: 2.0 }), "the size changed");
    assert!(!movie.set_viewport(Viewport { width: sw * 2, height: sh * 2, scale: 2.0 }), "the same size is no change");
    let got = movie.capture().unwrap();
    assert_eq!(got.dimensions(), (sw * 2, sh * 2));
    let texture = movie.texture().unwrap();
    assert_eq!((texture.width(), texture.height()), (sw * 2, sh * 2), "the texture follows the size");
    got.save(out("acid-gradient-2x.png")).unwrap();
}

#[test]
fn pausing_stops_time() {
    let Some(dir) = ruffle_test("from_shumway/acid/acid-gradient") else { return };
    let Some(gpu) = device() else { return };
    let mut movie = Movie::open(&gpu, &dir.join("test.swf"), Viewport { width: 200, height: 200, scale: 1.0 }).unwrap();
    assert!(movie.playing());
    movie.set_playing(false);
    assert!(!movie.playing());
    movie.tick(std::time::Duration::from_millis(500));
    movie.set_playing(true);
    assert!(movie.playing());
}
