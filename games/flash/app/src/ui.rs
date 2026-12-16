//! The Flash screen: the person's own .swf files, and the one being played.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use benthic::feedback::{Toast, Toasts};
use benthic::icon::Icon;
use benthic::layout::{Egui, Space, Spacer};
use benthic::navigation::{ToolButton, ToolSeparator, Toolbar};
use benthic::palette::mix;
use benthic::surface::{Role, surface};
use benthic::text::{Text, TextStyle};
use benthic::theme::{Look, Mode};
use benthic::widgets::{Button, ButtonRole, ControlSize, IconButton};
use egui::{Color32, Id, Rect, Sense, Ui, UiBuilder, Vec2, pos2, vec2};

use crate::keys::Input;
use crate::movie::Viewport;
use crate::runner::{Command, Runner};
use crate::session::Session;

const BAR: f32 = 52.0;
const ROW: f32 = 52.0;
/// The line under the game that shows what the model does.
const LINE: f32 = 44.0;

/// Where the person's Flash files are kept: `<Agon's data folder>/flash/games`.
pub fn games_folder() -> PathBuf {
    game_mcp::records::Store::for_game("flash").dir().join("games")
}

/// One file in the folder.
struct Entry {
    path: PathBuf,
    name: String,
    size: String,
}

pub struct FlashUi {
    /// A button back to the home screen is drawn; `go_home` turns true when it is pressed.
    pub has_home: bool,
    pub go_home: bool,
    /// The window's one mute, shared with the other screens.
    pub muted: bool,
    /// Agon's sound level (`MCP_CHESS_VOLUME`); a game plays at half of it, games being loud.
    volume: f32,
    /// The level the game was last given.
    applied: Option<f32>,
    /// The sound output, opened with the first game.
    sink: Option<rodio::MixerDeviceSink>,
    sink_tried: bool,
    saves: PathBuf,
    mode: Mode,
    folder: PathBuf,
    gpu: Option<egui_wgpu::RenderState>,
    /// Flash's own thread, where Ruffle runs.
    runner: Option<Runner>,
    texture: Option<egui::TextureId>,
    /// The texture shown is the runner's of this generation.
    generation: u64,
    /// The size the runner was last told.
    sent: Option<Viewport>,
    input: Input,
    entries: Vec<Entry>,
    read: Option<Instant>,
    /// The movie should take the keyboard on the next frame.
    focus: bool,
    /// A file to open when the screen is first shown.
    later: Option<PathBuf>,
    /// What the model and the window share.
    session: Session,
}

impl Default for FlashUi {
    fn default() -> Self {
        FlashUi::new(Session::new(), games_folder())
    }
}

impl FlashUi {
    /// The screen over the files in `folder`, shared with the model through `session`.
    pub fn new(session: Session, folder: PathBuf) -> FlashUi {
        let saves = folder.parent().map(|p| p.join("saves")).unwrap_or_else(|| folder.join("saves"));
        session.lock().notes_dir = Some(folder.parent().map(|p| p.join("notes")).unwrap_or_else(|| folder.join("notes")));
        FlashUi {
            has_home: false,
            go_home: false,
            muted: std::env::var("MCP_CHESS_MUTE").is_ok_and(|v| v == "1"),
            volume: std::env::var("MCP_CHESS_VOLUME").ok().and_then(|v| v.parse::<f32>().ok()).map_or(0.7, |v| v.clamp(0.0, 1.0)),
            applied: None,
            sink: None,
            sink_tried: false,
            saves,
            mode: Mode::System,
            folder,
            gpu: None,
            runner: None,
            texture: None,
            generation: 0,
            sent: None,
            input: Input::default(),
            entries: Vec::new(),
            read: None,
            focus: false,
            later: None,
            session,
        }
    }

    /// Opens `path` when the screen is next shown.
    pub fn open_later(&mut self, path: PathBuf) {
        self.later = Some(path);
    }

    /// The window's GPU, which Ruffle draws with too, on Flash's own thread; `ctx` is asked to
    /// draw when a new frame is there.
    pub fn set_gpu(&mut self, state: egui_wgpu::RenderState, ctx: egui::Context) {
        let (instance, adapter, device, queue) = (state.instance.clone(), state.adapter.clone(), state.device.clone(), state.queue.clone());
        let gpu = move || crate::movie::descriptors(instance.clone(), adapter.clone(), device.clone(), queue.clone());
        self.runner = Some(Runner::start(gpu, self.session.clone(), move || ctx.request_repaint()));
        self.gpu = Some(state);
    }

    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Opens a file and plays it. Errors are said in a toast.
    pub fn open(&mut self, ctx: &egui::Context, path: &Path) {
        let Some(runner) = &self.runner else {
            Toasts::push(ctx, Toast::bad("Flash needs the GPU").text("This window was opened without one."));
            return;
        };
        if !std::mem::replace(&mut self.sink_tried, true) {
            self.sink = rodio::DeviceSinkBuilder::open_default_sink().ok().map(|mut sink| {
                sink.log_on_drop(false);
                sink
            });
        }
        let viewport = self.sent.unwrap_or(Viewport { width: 550, height: 400, scale: 1.0 });
        runner.send(Command::Open {
            path: path.to_owned(),
            viewport,
            sound: self.sink.as_ref().map(|s| s.mixer().clone()),
            saves: Some(self.saves.clone()),
        });
        // The new game gets the level and the size anew.
        self.applied = None;
        self.sent = None;
        self.focus = true;
    }

    /// The level a game plays at now.
    fn level(&self) -> f32 {
        if self.muted { 0.0 } else { self.volume * 0.5 }
    }

    /// Points the egui texture at the runner's current one (another game, another size).
    fn rebind(&mut self, texture: &wgpu::Texture) {
        let Some(gpu) = &self.gpu else { return };
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut renderer = gpu.renderer.write();
        match self.texture {
            Some(id) => renderer.update_egui_texture_from_wgpu_texture(&gpu.device, &view, wgpu::FilterMode::Linear, id),
            None => self.texture = Some(renderer.register_native_texture(&gpu.device, &view, wgpu::FilterMode::Linear)),
        }
    }

    fn close(&mut self) {
        if let Some(runner) = &self.runner {
            runner.send(Command::Close);
        }
        self.input = Input::default();
    }

    /// What the runner shows now: the game's name and path, its stage, whether it plays.
    fn shown(&self) -> Option<(String, PathBuf, (u32, u32), bool)> {
        let d = self.runner.as_ref()?.display();
        Some((d.name.clone()?, d.path.clone()?, d.stage, d.playing))
    }

    /// The .swf files in the folder, read again every few seconds.
    fn refresh(&mut self) {
        if self.read.is_some_and(|at| at.elapsed() < Duration::from_secs(3)) {
            return;
        }
        self.read = Some(Instant::now());
        let mut entries: Vec<Entry> = std::fs::read_dir(&self.folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| is_swf(&e.path()))
            .map(|e| {
                let path = e.path();
                let bytes = e.metadata().map(|m| m.len()).unwrap_or(0);
                Entry {
                    name: path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
                    size: size(bytes),
                    path,
                }
            })
            .collect();
        entries.sort_by_key(|e| e.name.to_lowercase());
        let names: Vec<String> = entries.iter().map(|e| e.name.clone()).collect();
        let mut state = self.session.lock();
        if state.files != names {
            state.files = names;
        }
        drop(state);
        self.entries = entries;
    }

    pub fn show(&mut self, ui: &mut Ui) {
        let look = benthic::look(ui);
        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0.0, look.tokens.bg);
        self.go_home = false;
        if let Some(path) = self.later.take() {
            self.open(ui.ctx(), &path);
        }
        self.take_drops(ui);
        let problems: Vec<(String, String)> = self.runner.as_ref().map(|r| r.display().problems.drain(..).collect()).unwrap_or_default();
        for (title, words) in problems {
            Toasts::push(ui.ctx(), Toast::bad(title).text(words));
        }

        let bar = Rect::from_min_size(full.min, vec2(full.width(), BAR));
        let body = Rect::from_min_max(pos2(full.left(), bar.bottom()), full.max);
        if let Some((_, _, stage, _)) = self.shown() {
            self.play(ui, &look, body, stage);
        } else {
            self.library(ui, &look, body);
        }
        self.toolbar(ui, bar);
        if ui.input(|i| !i.raw.hovered_files.is_empty()) {
            let t = look.tokens;
            ui.painter().rect_filled(body.shrink(12.0), 20.0, mix(t.bg, t.accent, 0.18).gamma_multiply(0.92));
            let mut over = ui.new_child(UiBuilder::new().max_rect(body).layout(egui::Layout::centered_and_justified(egui::Direction::TopDown)));
            over.add(Text::new("Drop to play").style(TextStyle::Heading));
        }
        Toasts::show(ui.ctx());
    }

    /// Files dropped on the window: kept in the folder, and the first one played.
    fn take_drops(&mut self, ui: &Ui) {
        let dropped: Vec<PathBuf> = ui.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        let mut first = None;
        for path in dropped {
            if !is_swf(&path) {
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                Toasts::push(ui.ctx(), Toast::bad(format!("{name} is not a Flash file")).text("Flash files end in .swf."));
                continue;
            }
            let kept = keep(&self.folder, &path).unwrap_or(path);
            first.get_or_insert(kept);
        }
        if let Some(path) = first {
            self.read = None;
            self.open(ui.ctx(), &path);
        }
    }

    fn toolbar(&mut self, ui: &mut Ui, bar: Rect) {
        let has_home = self.has_home;
        let (mut home, mut pause, mut restart, mut close, mut folder) = (false, false, false, false, false);
        let mut day = match self.mode {
            Mode::Light => true,
            Mode::Dark => false,
            Mode::System => benthic::look(ui).night < 0.5,
        };
        let was_day = day;
        let mut muted = self.muted;
        let shown = self.shown();
        let title = shown.as_ref().map(|s| s.0.clone()).unwrap_or_else(|| "Flash".to_owned());
        let narrow = bar.width() < game_ui::NARROW;
        let seat: Option<String> = {
            let state = self.session.lock();
            state.seated().then(|| state.model_name())
        };
        let playing = shown.as_ref().map(|s| s.3);
        let mut toolbar = Toolbar::new()
            .height(BAR)
            .title_bar(true)
            .add(Egui::new(|ui| {
                if has_home && ui.add(IconButton::new("home", "All games").role(ButtonRole::Quiet).size(ControlSize::Small)).clicked() {
                    home = true;
                }
            }))
            .add(Icon::new("bolt").size(18.0))
            .add(Spacer::fixed(Space::S8))
            .add(Text::new(&title).style(TextStyle::Label))
            .add(Spacer::fixed(if narrow { Space::S8 } else { Space::S16 }))
            .add(Egui::new(|ui| game_ui::seat(ui, "flash", "Flash", seat.as_deref(), narrow)))
            .add(Spacer::grow());
        match playing {
            Some(on) => {
                toolbar = toolbar
                    .add(ToolButton::new(if on { "pause" } else { "play" }, if on { "Pause" } else { "Play" }).clicked(&mut pause))
                    .add(ToolButton::new("refresh", "Start again").clicked(&mut restart))
                    .add(ToolButton::new("close", "Close the game").clicked(&mut close));
            }
            None => {
                toolbar = toolbar.add(ToolButton::new("folder-open", "Open the Flash folder").clicked(&mut folder));
            }
        }
        toolbar
            .add(ToolSeparator)
            .add(Egui::new(|ui| {
                let response = ui.add(
                    IconButton::new("volume", "Mute the sounds")
                        .morph("volume", "Turn the sounds on", muted)
                        .to_variant(benthic::icon::Variant::Slashed)
                        .role(ButtonRole::Quiet)
                        .size(ControlSize::Small),
                );
                if response.clicked() {
                    muted = !muted;
                }
            }))
            .add(Egui::new(|ui| {
                let response = ui.add(IconButton::new("moon", "Switch to day").morph("sun", "Switch to night", day).role(ButtonRole::Quiet).size(ControlSize::Small));
                if response.clicked() {
                    day = !day;
                }
            }))
            .add(Spacer::fixed(Space::S4))
            .show(ui, bar);
        if day != was_day {
            self.mode = if day { Mode::Light } else { Mode::Dark };
        }
        self.muted = muted;
        if home {
            self.close();
            self.go_home = true;
        }
        if pause && let (Some(runner), Some(on)) = (&self.runner, playing) {
            runner.send(Command::Playing(!on));
        }
        if restart && let Some((_, path, _, _)) = shown {
            self.open(ui.ctx(), &path);
        }
        if close {
            self.close();
        }
        if folder {
            self.reveal();
        }
    }

    fn reveal(&self) {
        let _ = std::fs::create_dir_all(&self.folder);
        #[cfg(target_os = "macos")]
        let _ = std::process::Command::new("open").arg(&self.folder).spawn();
    }

    /// The files to choose from, or how to bring some.
    fn library(&mut self, ui: &mut Ui, look: &Look, body: Rect) {
        self.refresh();
        let t = look.tokens;
        let width = (body.width() - 64.0).clamp(280.0, 720.0);
        let left = body.center().x - width / 2.0;
        if self.entries.is_empty() {
            let card = Rect::from_center_size(body.center(), vec2(width.min(460.0), 260.0));
            surface(ui, look, card, 20.0, Role::Surface, 0.4);
            let ink = mix(t.accent, t.text, 0.3);
            Icon::new("bolt").size(44.0).paint(ui, Rect::from_center_size(card.center() - vec2(0.0, 72.0), Vec2::splat(44.0)), ink);
            put_centred(ui, Rect::from_center_size(card.center() - vec2(0.0, 18.0), vec2(card.width() - 40.0, 26.0)), Text::new("Drop a Flash game here").style(TextStyle::Heading));
            put_centred(
                ui,
                Rect::from_center_size(card.center() + vec2(0.0, 16.0), vec2(card.width() - 40.0, 20.0)),
                Text::new("A .swf file of yours. It is kept in the Flash folder.").colour(t.muted),
            );
            let mut buttons = ui.new_child(UiBuilder::new().max_rect(Rect::from_center_size(card.center() + vec2(0.0, 70.0), vec2(card.width() - 40.0, 36.0))).layout(egui::Layout::top_down(egui::Align::Center)));
            if buttons.add(Button::new("Open the folder").icon("folder-open").role(ButtonRole::Secondary)).clicked() {
                self.reveal();
            }
            return;
        }
        let mut y = body.top() + 32.0;
        put(ui, Rect::from_min_size(pos2(left, y), vec2(width, 28.0)), Text::new("Your Flash games").style(TextStyle::Heading));
        y += 28.0 + 16.0;
        let mut chosen = None;
        let list = Rect::from_min_max(pos2(left, y), pos2(left + width, body.bottom() - 24.0));
        let mut child = ui.new_child(UiBuilder::new().max_rect(list));
        egui::ScrollArea::vertical().id_salt("agon-flash-files").auto_shrink([false, false]).show(&mut child, |ui| {
            for (i, entry) in self.entries.iter().enumerate() {
                let (rect, response) = ui.allocate_exact_size(vec2(width, ROW), Sense::click());
                let name = entry.name.clone();
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
                let lit = ui.ctx().animate_bool(response.id, response.hovered() || response.has_focus());
                let row = rect.shrink2(vec2(0.0, 3.0));
                surface(ui, look, row, 14.0, Role::Surface, 0.25 + 0.5 * lit);
                Icon::new("film").size(20.0).paint(ui, Rect::from_center_size(pos2(row.left() + 28.0, row.center().y), Vec2::splat(20.0)), mix(t.accent, t.text, 0.3));
                put(ui, Rect::from_min_max(pos2(row.left() + 52.0, row.top()), pos2(row.right() - 100.0, row.bottom())), Text::new(&entry.name).style(TextStyle::Label));
                let mut size = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(row.right() - 100.0, row.top()), pos2(row.right() - 16.0, row.bottom()))).layout(egui::Layout::right_to_left(egui::Align::Center)));
                size.add(Text::new(&entry.size).style(TextStyle::Caption).colour(t.muted));
                if response.clicked() {
                    chosen = Some(i);
                }
            }
        });
        if let Some(i) = chosen {
            let path = self.entries[i].path.clone();
            self.open(ui.ctx(), &path);
        }
    }

    /// The game, as large as it fits, with the person's keys and pointer going to it.
    fn play(&mut self, ui: &mut Ui, look: &Look, body: Rect, stage: (u32, u32)) {
        let ppp = ui.ctx().pixels_per_point();
        let seated = self.session.lock().seated();
        let area = body.shrink(12.0);
        let (area, line) = if seated {
            let line = Rect::from_min_max(pos2(area.left(), area.bottom() - LINE), area.max);
            (Rect::from_min_max(area.min, pos2(area.right(), line.top() - 8.0)), Some(line))
        } else {
            (area, None)
        };
        let (sw, sh) = (stage.0.max(1) as f32, stage.1.max(1) as f32);
        let fit = (area.width() / sw).min(area.height() / sh).max(0.01);
        // On whole physical pixels, so the picture is sharp.
        let (pw, ph) = ((sw * fit * ppp).floor().max(1.0), (sh * fit * ppp).floor().max(1.0));
        let rect = Rect::from_center_size(area.center(), vec2(pw / ppp, ph / ppp));
        let rect = Rect::from_min_size(pos2((rect.min.x * ppp).round() / ppp, (rect.min.y * ppp).round() / ppp), rect.size());
        let id = Id::unique("agon-flash-movie");
        let response = ui.interact(rect, id, Sense::click());
        if std::mem::take(&mut self.focus) || response.clicked() || response.secondary_clicked() {
            response.request_focus();
        }
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(id, egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true })
        });
        let keyboard = response.has_focus();
        let (events, modifiers) = ui.input(|i| (i.events.clone(), i.modifiers));
        // The game sees its stage at its own size, stretched to fill: a game that draws at a fixed
        // size (no scaling) fills the window too, instead of keeping to a corner.
        let viewport = Viewport { width: pw as u32, height: ph as u32, scale: pw as f64 / sw as f64 };
        let level = self.level();
        let events = self.input.events(&events, modifiers, rect, ppp, keyboard);
        let Some(runner) = &self.runner else { return };
        if self.sent != Some(viewport) {
            runner.send(Command::Viewport(viewport));
            self.sent = Some(viewport);
        }
        if !events.is_empty() {
            runner.send(Command::Events(events));
        }
        if self.applied != Some(level) {
            runner.send(Command::Volume(level));
            self.applied = Some(level);
        }
        let (generation, texture, playing, busy, next) = {
            let d = runner.display();
            (d.generation, d.texture.clone(), d.playing, d.busy, d.next_frame)
        };
        if generation != self.generation || self.texture.is_none() {
            if let Some(texture) = &texture {
                self.rebind(texture);
            }
            self.generation = generation;
        }

        let t = look.tokens;
        ui.painter().rect_filled(rect.expand(1.0), 4.0, mix(t.bg, Color32::BLACK, 0.5));
        // The texture of another size is a frame behind: it is shown once it matches.
        if let (Some(id), Some(texture)) = (self.texture, &texture)
            && (texture.width(), texture.height()) == (pw as u32, ph as u32)
        {
            ui.painter().image(id, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        } else if let Some(id) = self.texture {
            ui.painter().image(id, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            ui.ctx().request_repaint();
        }
        if keyboard {
            ui.painter().rect_stroke(rect.expand(3.0), 6.0, egui::Stroke::new(2.0, t.accent.gamma_multiply(0.6)), egui::StrokeKind::Outside);
        }
        if busy || playing {
            ui.ctx().request_repaint_after(next.min(Duration::from_millis(16)));
        }
        if let Some(line) = line {
            self.model_line(ui, look, line);
        }
    }

    /// What the model is doing, under the game: its move step by step while it plays, else that
    /// the game waits for it.
    fn model_line(&self, ui: &mut Ui, look: &Look, line: Rect) {
        let t = look.tokens;
        let (name, doing, done) = {
            let state = self.session.lock();
            (state.model_name(), state.doing.clone(), state.done.clone())
        };
        surface(ui, look, line, 14.0, Role::Surface, 0.35);
        let mut row = ui.new_child(
            UiBuilder::new().max_rect(line.shrink2(vec2(14.0, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        row.spacing_mut().item_spacing.x = 8.0;
        row.add(benthic::people::Avatar::blob_of(&name).here(true).size(24.0));
        match doing {
            Some(steps) => {
                row.add(Text::new(&name).style(TextStyle::Label));
                for step in &steps {
                    row.add(benthic::widgets::Badge::new(step).tone(benthic::widgets::Tone::Accent).height(24.0));
                }
            }
            None => {
                row.add(benthic::feedback::Loader::new().size(14.0).label("Thinking"));
                let words = format!("{name} is thinking; the game waits");
                row.add(Text::new(&words).colour(t.muted));
                if let Some((steps, _)) = done {
                    let last = format!("Last: {}", steps.join("  ·  "));
                    row.add(Text::new(&last).style(TextStyle::Caption).colour(t.muted));
                }
            }
        }
    }
}

fn put(ui: &mut Ui, rect: Rect, text: Text) {
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
    child.add(text);
}

fn put_centred(ui: &mut Ui, rect: Rect, text: Text) {
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect).layout(egui::Layout::top_down(egui::Align::Center)));
    child.add(text);
}

fn is_swf(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("swf"))
}

/// A copy of `path` in `folder`, unless it is there already. The copy's path.
fn keep(folder: &Path, path: &Path) -> Option<PathBuf> {
    std::fs::create_dir_all(folder).ok()?;
    let name = path.file_name()?;
    let kept = folder.join(name);
    if kept.canonicalize().ok() == path.canonicalize().ok() {
        return Some(kept);
    }
    if kept.exists() {
        // The same name: the same file when the size matches, else the dropped one is played from
        // where it is.
        let same = std::fs::metadata(&kept).ok()?.len() == std::fs::metadata(path).ok()?.len();
        return same.then_some(kept);
    }
    std::fs::copy(path, &kept).ok()?;
    Some(kept)
}

fn size(bytes: u64) -> String {
    if bytes >= 1 << 20 {
        format!("{:.1} MB", bytes as f64 / (1u64 << 20) as f64)
    } else {
        format!("{} KB", (bytes / 1024).max(1))
    }
}
