//! One Flash movie, run by Ruffle and drawn with a GPU device it shares with the window.

use std::any::Any;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use ruffle_core::backend::navigator::{NullExecutor, NullNavigatorBackend};
use ruffle_core::config::Letterbox;
use ruffle_core::limits::ExecutionLimit;
use ruffle_core::tag_utils::movie_from_path;
use ruffle_core::{FloatDuration, Player, PlayerBuilder, PlayerEvent, ViewportDimensions};
use ruffle_render::quality::StageQuality;
use ruffle_render_wgpu::backend::WgpuRenderBackend;
use ruffle_render_wgpu::descriptors::Descriptors;
use ruffle_render_wgpu::target::TextureTarget;

/// The device Ruffle draws with: the window's own, so a frame stays on the GPU on its way out.
pub fn descriptors(
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
) -> Arc<Descriptors> {
    Arc::new(Descriptors::new(instance, adapter, device, queue))
}

/// The GPU device the window asks for: what egui asks for, plus what Ruffle draws with where
/// the GPU has it. Without these, a game asking for smooth edges (2x anti-aliasing) stops Ruffle.
pub fn device_descriptor(adapter: &wgpu::Adapter) -> wgpu::DeviceDescriptor<'static> {
    let base = if adapter.get_info().backend == wgpu::Backend::Gl {
        wgpu::Limits::downlevel_webgl2_defaults()
    } else {
        wgpu::Limits::default()
    };
    let has = adapter.limits();
    let limits = wgpu::Limits {
        max_texture_dimension_2d: 8192.min(has.max_texture_dimension_2d).max(base.max_texture_dimension_2d),
        max_uniform_buffer_binding_size: has.max_uniform_buffer_binding_size.max(base.max_uniform_buffer_binding_size),
        max_inter_stage_shader_variables: has.max_inter_stage_shader_variables.max(base.max_inter_stage_shader_variables),
        ..base
    };
    let wanted = wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES
        | wgpu::Features::TEXTURE_COMPRESSION_BC
        | wgpu::Features::FLOAT32_FILTERABLE;
    wgpu::DeviceDescriptor {
        label: Some("agon device"),
        required_features: wanted & adapter.features(),
        required_limits: limits,
        ..Default::default()
    }
}

/// What a movie is opened with besides its picture.
pub struct Setup {
    pub quality: StageQuality,
    /// Where its sound goes; none plays it silently.
    pub sound: Option<rodio::mixer::Mixer>,
    /// Where its saves are kept; none keeps them in memory until it closes.
    pub saves: Option<PathBuf>,
}

impl Default for Setup {
    fn default() -> Self {
        Setup { quality: StageQuality::High, sound: None, saves: None }
    }
}

/// How a movie is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    /// In physical pixels.
    pub width: u32,
    pub height: u32,
    /// Physical pixels per logical one.
    pub scale: f64,
}

pub struct Movie {
    player: Arc<Mutex<Player>>,
    /// Polls what the movie loads beside itself (other .swf files in its folder).
    executor: NullExecutor,
    pub path: PathBuf,
    /// The stage's own size in pixels, as the file gives it.
    pub stage: (u32, u32),
    /// ActionScript 3 (Flash 9 and later) rather than 1 or 2.
    pub as3: bool,
    /// The Flash version the file was made for.
    pub version: u8,
    viewport: Viewport,
}

impl Movie {
    /// Opens `path`, drawn at `viewport`, silent, its saves in memory. The movie plays at once.
    pub fn open(gpu: &Arc<Descriptors>, path: &Path, viewport: Viewport) -> Result<Movie, String> {
        Self::open_with(gpu, path, viewport, Setup::default())
    }

    pub fn open_with(gpu: &Arc<Descriptors>, path: &Path, viewport: Viewport, setup: Setup) -> Result<Movie, String> {
        let movie = movie_from_path(path, None).map_err(|e| format!("Could not read the file: {e}"))?;
        let stage = (
            movie.width().to_pixels().round().max(1.0) as u32,
            movie.height().to_pixels().round().max(1.0) as u32,
        );
        let (as3, version) = (movie.is_action_script_3(), movie.version());
        let viewport = Viewport { width: viewport.width.max(1), height: viewport.height.max(1), ..viewport };
        let target = TextureTarget::new(&gpu.device, (viewport.width, viewport.height)).map_err(|e| e.to_string())?;
        let renderer = WgpuRenderBackend::new(gpu.clone(), target).map_err(|e| e.to_string())?;
        let executor = NullExecutor::new();
        let folder = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let navigator = NullNavigatorBackend::with_base_path(folder, &executor).map_err(|e| e.to_string())?;
        let mut builder = PlayerBuilder::new()
            .with_renderer(renderer)
            .with_navigator(navigator)
            .with_movie(movie)
            .with_viewport_dimensions(viewport.width, viewport.height, viewport.scale)
            .with_letterbox(Letterbox::On)
            .with_quality(setup.quality)
            .with_autoplay(true);
        if let Some(output) = &setup.sound {
            builder = builder.with_audio(crate::audio::AgonAudio::new(output));
        }
        if let Some(dir) = setup.saves {
            builder = builder.with_storage(Box::new(crate::saves::Saves::new(dir)));
        }
        let player = builder.build();
        Ok(Movie { player, executor, path: path.to_owned(), stage, as3, version, viewport })
    }

    fn player(&self) -> MutexGuard<'_, Player> {
        self.player.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The file's name without its folder or extension.
    pub fn name(&self) -> String {
        self.path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
    }

    /// Lets `dt` of time pass in the movie.
    pub fn tick(&mut self, dt: Duration) {
        self.player().tick(FloatDuration::from_std(dt));
        self.executor.run();
    }

    /// Runs `frames` whole frames, as fast as they compute (tests and stepping).
    pub fn run_frames(&mut self, frames: u32) {
        let frame = Duration::from_secs_f64(1.0 / self.frame_rate().max(1.0));
        let mut done = 0;
        let mut tries = 0;
        while done < frames && tries < frames + 600 {
            tries += 1;
            if !self.player().preload(&mut ExecutionLimit::exhausted()) {
                self.executor.run();
                continue;
            }
            self.tick(frame);
            done += 1;
        }
    }

    pub fn frame_rate(&self) -> f64 {
        self.player().frame_rate()
    }

    /// How long until the movie wants its next frame.
    pub fn next_frame_in(&self) -> Duration {
        self.player().time_til_next_frame()
    }

    pub fn playing(&self) -> bool {
        self.player().is_playing()
    }

    /// 1 is the movie's own level, 0 silence.
    pub fn set_volume(&mut self, volume: f32) {
        self.player().set_volume(volume);
    }

    pub fn set_playing(&mut self, on: bool) {
        self.player().set_is_playing(on);
    }

    /// Draws the frame if it changed since the last one. True when it did.
    pub fn render(&mut self) -> bool {
        let mut player = self.player();
        if player.needs_render() {
            player.render();
            true
        } else {
            false
        }
    }

    pub fn viewport(&self) -> Viewport {
        self.viewport
    }

    /// Draws at a new size from the next frame on. True when the size changed, and with it the
    /// texture: show the new one.
    pub fn set_viewport(&mut self, viewport: Viewport) -> bool {
        let viewport = Viewport { width: viewport.width.max(1), height: viewport.height.max(1), ..viewport };
        if viewport == self.viewport {
            return false;
        }
        self.viewport = viewport;
        self.player().set_viewport_dimensions(ViewportDimensions {
            width: viewport.width,
            height: viewport.height,
            scale_factor: viewport.scale,
        });
        true
    }

    /// The texture the movie draws into: premultiplied RGBA8, sRGB bytes, as egui wants it.
    pub fn texture(&self) -> Option<wgpu::Texture> {
        let mut player = self.player();
        let renderer = <dyn Any>::downcast_mut::<WgpuRenderBackend<TextureTarget>>(player.renderer_mut())?;
        Some(renderer.target().texture.clone())
    }

    /// The frame as it is now, read back from the GPU (straight alpha).
    pub fn capture(&self) -> Option<image::RgbaImage> {
        let mut player = self.player();
        player.render();
        let renderer = <dyn Any>::downcast_mut::<WgpuRenderBackend<TextureTarget>>(player.renderer_mut())?;
        renderer.capture_frame()
    }

    /// Hands the movie a key, a click or a move of the pointer. True when the movie used it.
    pub fn event(&mut self, event: PlayerEvent) -> bool {
        self.player().handle_event(event)
    }
}
