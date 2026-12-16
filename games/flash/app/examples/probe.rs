//! Tries Flash files offscreen, the way step 1 of the plan asks: does each open, which
//! ActionScript, how long a frame takes, and pictures along the way (before and after a click and
//! a few keys). Silent; saves stay in memory.
//!
//! cargo run -p agon-flash --example probe -- <out dir> <file.swf>...

use std::path::{Path, PathBuf};
use std::time::Instant;

use agon_flash::movie::{Movie, Setup, Viewport, descriptors};
use egui::Key;
use ruffle_core::PlayerEvent;
use ruffle_core::events::MouseButton;

fn main() {
    let mut args = std::env::args().skip(1);
    let out = PathBuf::from(args.next().expect("an out folder"));
    std::fs::create_dir_all(&out).unwrap();
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).expect("a GPU");
    let (device, queue) = pollster::block_on(adapter.request_device(&agon_flash::movie::device_descriptor(&adapter))).unwrap();
    let gpu = descriptors(instance, adapter, device, queue);
    for file in args {
        let path = PathBuf::from(&file);
        let name = path.file_stem().unwrap().to_string_lossy().replace(' ', "_");
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| probe(&gpu, &path, &out, &name)));
        match result {
            Ok(Ok(line)) => println!("{line}"),
            Ok(Err(e)) => println!("{name}: did not open: {e}"),
            Err(_) => println!("{name}: Ruffle stopped with a panic"),
        }
    }
}

fn probe(gpu: &std::sync::Arc<ruffle_render_wgpu::descriptors::Descriptors>, path: &Path, out: &Path, name: &str) -> Result<String, String> {
    let opened = Instant::now();
    let probe = Movie::open(gpu, path, Viewport { width: 4, height: 4, scale: 1.0 })?;
    let (w, h) = probe.stage;
    drop(probe);
    let scale = (900.0 / w.max(h) as f64).clamp(0.5, 2.0);
    let (vw, vh) = ((w as f64 * scale) as u32, (h as f64 * scale) as u32);
    let mut movie = Movie::open_with(gpu, path, Viewport { width: vw, height: vh, scale }, Setup::default())?;
    let open_ms = opened.elapsed().as_millis();
    let fps = movie.frame_rate();
    let shot = |movie: &Movie, tag: &str| {
        if let Some(image) = movie.capture() {
            let _ = image.save(out.join(format!("{name}-{tag}.png")));
        }
    };
    let mut worst = 0.0f64;
    let mut total = 0.0f64;
    let mut frames = 0u32;
    let mut run = |movie: &mut Movie, n: u32| {
        for _ in 0..n {
            let t = Instant::now();
            movie.run_frames(1);
            movie.render();
            let ms = t.elapsed().as_secs_f64() * 1000.0;
            worst = worst.max(ms);
            total += ms;
            frames += 1;
        }
    };
    run(&mut movie, (fps * 3.0) as u32);
    shot(&movie, "1-after-3s");
    // A click in the middle, as a player starts most games.
    let (cx, cy) = (vw as f64 / 2.0, vh as f64 / 2.0);
    movie.event(PlayerEvent::MouseMove { x: cx, y: cy });
    movie.event(PlayerEvent::MouseDown { x: cx, y: cy, button: MouseButton::Left, index: None });
    movie.event(PlayerEvent::MouseUp { x: cx, y: cy, button: MouseButton::Left });
    run(&mut movie, (fps * 3.0) as u32);
    shot(&movie, "2-after-click");
    // Space, Enter and the arrows, held for a moment each.
    for key in [Key::Space, Key::Enter, Key::ArrowRight, Key::ArrowLeft, Key::ArrowUp, Key::ArrowDown] {
        let descriptor = agon_flash::keys::descriptor(key, false).unwrap();
        movie.event(PlayerEvent::KeyDown { key: descriptor });
        run(&mut movie, (fps * 0.3) as u32);
        movie.event(PlayerEvent::KeyUp { key: descriptor });
        run(&mut movie, (fps * 0.3) as u32);
    }
    shot(&movie, "3-after-keys");
    Ok(format!(
        "{name}: AS{} (Flash {}), stage {w}x{h}, {fps:.0} fps, opened in {open_ms} ms, frame avg {:.1} ms, worst {:.1} ms over {frames} frames",
        if movie.as3 { 3 } else { 2 },
        movie.version,
        total / frames.max(1) as f64,
        worst
    ))
}
