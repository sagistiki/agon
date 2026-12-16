//! The visual novel's screen, look A "Terminal" (Sagi's pick, 16.12): a dark ground with no
//! frame; the chapter's picture on top glowing like a CRT; a crisp Story Compass strip showing
//! the current goal and live notes; the chapter's beats and dialogue under it, typed out with a
//! voice; three suggestions floating over the field with keyboard shortcuts and an up-arrow
//! send button. Before the story, the setup in the same look: worlds with their emblems,
//! energies, directions, length and story language.

use std::collections::HashMap;

use benthic::feedback::{Toast, Toasts};
use benthic::icon::Icon;
use benthic::layout::{Egui, Space, Spacer};
use benthic::navigation::{ToolButton, ToolSeparator, Toolbar};
use benthic::overlay::{Menu, MenuItem, dropdown};
use benthic::text::{Text, TextField, TextStyle, set_line, visual_map, wrap};
use benthic::theme::Mode;
use benthic::widgets::{Button, ButtonRole, ControlSize, IconButton};
use egui::{Align2, Color32, FontId, Id, Key, Mesh, Pos2, Rect, Sense, Stroke, StrokeKind, TextureHandle, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2};
use game_sound::{Sound, Sounds};
use novel_core::{Art, Colour, Energy, Ink, Kind, Length, Page, Setup, Story, Turn, World};

use crate::session::{Event, Session, State};
use crate::{crt, picture, voice};

const BAR: f32 = 52.0;
const TEXT_SIZE: f32 = 17.5;
const LINE: f32 = 1.56;
const BEAT_GAP: f32 = 7.0;

/// The terminal's colours around the picture.
const GROUND: Color32 = Color32::from_rgb(7, 9, 16);
const SCREEN: Color32 = Color32::from_rgb(13, 18, 32);
const PANEL: Color32 = Color32::from_rgb(13, 17, 29);
const TEXT: Color32 = Color32::from_rgb(220, 218, 210);
const DIALOGUE: Color32 = Color32::from_rgb(248, 246, 238);
const MUTED: Color32 = Color32::from_rgb(139, 145, 166);
const EDGE: Color32 = Color32::from_rgb(36, 43, 62);

fn accent(world: World) -> Color32 {
    let [r, g, b] = crt::rgb(Ink { colour: world.ink(), bright: false });
    Color32::from_rgb(r, g, b)
}

fn faded(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a.clamp(0.0, 1.0) * 255.0) as u8)
}

/// The page being typed out.
struct Typing {
    index: usize,
    start: f64,
    text: String,
    times: Vec<f64>,
    voice: Vec<Option<(usize, f32)>>,
    spoken: usize,
    done: bool,
}

pub struct NovelUi {
    session: Session,
    pub sounds: Sounds,
    pub has_home: bool,
    pub go_home: bool,
    mode: Mode,
    draft: String,
    pick: Setup,
    caught_up: bool,
    /// A page looked back at; `None` follows the story.
    view: Option<usize>,
    typing: Option<Typing>,
    /// Each story's pictures by page, drawn once.
    pictures: HashMap<(u64, usize), TextureHandle>,
    emblems: HashMap<World, TextureHandle>,
    title_art: Option<TextureHandle>,
    /// The story's count, to key its pictures.
    story_id: u64,
    /// The picture that was on the screen before the one drawing in, and when that began.
    swap: Option<(Option<usize>, f64)>,
    shown: Option<usize>,
}

impl NovelUi {
    pub fn new(session: Session, sounds: Sounds) -> NovelUi {
        NovelUi {
            session,
            sounds,
            has_home: false,
            go_home: false,
            mode: Mode::System,
            draft: String::new(),
            pick: Setup::default(),
            caught_up: false,
            view: None,
            typing: None,
            pictures: HashMap::new(),
            emblems: HashMap::new(),
            title_art: None,
            story_id: 0,
            swap: None,
            shown: None,
        }
    }

    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn show(&mut self, ui: &mut Ui) {
        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0.0, GROUND);
        let session = self.session.clone();
        let mut state = session.lock();
        let now = ui.input(|i| i.time);
        if !std::mem::replace(&mut self.caught_up, true) {
            state.events.clear();
        }
        self.hear(ui, &mut state, now);

        let bar = Rect::from_min_size(full.min, vec2(full.width(), BAR));
        let body = Rect::from_min_max(pos2(full.left(), bar.bottom()), full.max);
        if !state.opened {
            self.connect_page(ui, body);
        } else if state.story.setup.is_none() {
            self.setup_page(ui, body, &mut state);
        } else {
            self.story_page(ui, body, &mut state, now);
        }
        self.toolbar(ui, bar, &mut state);
        drop(state);
        Toasts::show(ui.ctx());
    }

    fn hear(&mut self, ui: &Ui, state: &mut State, now: f64) {
        let events: Vec<Event> = state.events.drain(..).collect();
        let reduced = benthic::look(ui).reduced_motion;
        for event in events {
            match event {
                Event::Started => {
                    self.story_id += 1;
                    self.pictures.clear();
                    self.view = None;
                    self.typing = None;
                    self.swap = None;
                    self.shown = None;
                    self.draft.clear();
                    self.pick = Setup::default();
                    self.sounds.play(Sound::Start);
                }
                Event::Chosen | Event::Answered => self.sounds.play(Sound::Send),
                Event::Wrote { index } => {
                    self.view = None;
                    let Some(page) = state.story.pages.get(index) else { continue };
                    let text = page_text(page);
                    let pitch = state.story.setup.as_ref().map_or(1.0, |s| s.world.pitch()) * 1.9;
                    // The picture draws in first; the words follow it.
                    let start = now + if reduced { 0.0 } else { 0.75 };
                    self.typing = Some(Typing {
                        index,
                        start,
                        times: voice::schedule(&text),
                        voice: voice::voice(&text, pitch),
                        text,
                        spoken: 0,
                        done: false,
                    });
                    self.sounds.play(Sound::Chapter);
                }
                Event::Ended => self.sounds.play(Sound::End),
                Event::Refused => {}
                Event::Saved(path) => {
                    Toasts::push(ui.ctx(), Toast::good("Saved").text(path.display().to_string()));
                }
            }
        }
    }

    // ---- before a model sits ----

    fn connect_page(&mut self, ui: &mut Ui, body: Rect) {
        let tex = self.title_art(ui).clone();
        let size = tex.resolution_vec2();
        let room = vec2(body.width() * 0.8, body.height() * 0.55);
        let scale = (room.x / size.x).min(room.y / size.y);
        let art = Rect::from_center_size(pos2(body.center().x, body.top() + 24.0 + room.y / 2.0), size * scale);
        screen_glow(ui, art.expand(30.0));
        ui.painter().image(tex.id(), art, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
        scanlines(ui, art);
        let mut y = art.bottom() + 28.0;
        let p = ui.painter();
        benthic::text::paint_text(p, pos2(body.center().x, y), Align2::CENTER_TOP, "Visual Novel", TextStyle::Title, TEXT);
        y += 38.0;
        benthic::text::paint_text(
            p,
            pos2(body.center().x, y),
            Align2::CENTER_TOP,
            "A story a model tells with you: it writes every chapter and draws its picture.\nConnect one and it opens the story in your language.",
            TextStyle::Body,
            MUTED,
        );
        y += 52.0;
        let at = Rect::from_center_size(pos2(body.center().x, y + 20.0), vec2(220.0, 40.0));
        let response = ui.put(at, Button::new("Connect a model").icon("plug"));
        game_ui::connect_popover(&response, "visual_novel", "Visual Novel");
    }

    fn title_art(&mut self, ui: &Ui) -> &TextureHandle {
        self.title_art.get_or_insert_with(|| {
            let pixmap = picture::tile();
            let image = egui::ColorImage::from_rgba_premultiplied([pixmap.width() as usize, pixmap.height() as usize], pixmap.data());
            ui.ctx().load_texture("agon-novel-title", image, egui::TextureOptions::LINEAR)
        })
    }

    // ---- the setup ----

    fn setup_page(&mut self, ui: &mut Ui, body: Rect, state: &mut State) {
        // The screen's own words are English, laid out from the left; only the story is in its language.
        let he = false;
        let rtl = false;
        let width = (body.width() - 64.0).min(960.0);
        let world = self.pick.world;
        let tint = accent(world);
        let directions = world.directions(he);
        let free = world == World::Free;
        let columns = if width > 760.0 { 4 } else { 3 };
        let tile_h = 124.0;
        let tile_rows = World::ALL.len().div_ceil(columns);
        let extra_wrap = if width < 820.0 { 88.0 } else { 0.0 };
        let height = 60.0 + 30.0 + tile_rows as f32 * (tile_h + 12.0) + 4.0 * (30.0 + 48.0) + 30.0 + 50.0 + 90.0 + extra_wrap;
        let mut begin = false;
        let mut picked_lang: Option<&'static str> = None;
        let story_he = state.story.hebrew();
        let content = Rect::from_min_size(pos2(body.center().x - width / 2.0, body.top()), vec2(width, body.height()));
        ui.scope_builder(UiBuilder::new().max_rect(content), |ui| {
            egui::ScrollArea::vertical().id_salt("novel-setup").show(ui, |ui| {
                let (area, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
                let mut y = area.top() + 22.0;
                let start = |w: f32| if rtl { area.right() - w } else { area.left() };
                let p = ui.painter().clone();
                benthic::text::paint_text(&p, pos2(if rtl { area.right() } else { area.left() }, y), if rtl { Align2::RIGHT_TOP } else { Align2::LEFT_TOP }, "A new story", TextStyle::Title, TEXT);
                y += 46.0;

                section(&p, area, y, rtl, "World");
                y += 28.0;
                let gap = 12.0;
                let tile_w = (width - gap * (columns as f32 - 1.0)) / columns as f32;
                for (i, w) in World::ALL.into_iter().enumerate() {
                    let (row, col) = (i / columns, i % columns);
                    let x = col as f32 * (tile_w + gap);
                    let left = if rtl { area.right() - x - tile_w } else { area.left() + x };
                    let rect = Rect::from_min_size(pos2(left, y + row as f32 * (tile_h + gap)), vec2(tile_w, tile_h));
                    let tex = self.emblem(ui, w).clone();
                    if world_tile(ui, rect, w, he, w == world, &tex) {
                        self.pick.world = w;
                        self.pick.direction = None;
                    }
                }
                y += tile_rows as f32 * (tile_h + gap) + 10.0;

                section(&p, area, y, rtl, "Energy");
                y += 28.0;
                let labels: Vec<&str> = Energy::ALL.iter().map(|e| e.name(he)).collect();
                let current = Energy::ALL.iter().position(|e| *e == self.pick.energy);
                if let Some(i) = chips(ui, area, &mut y, rtl, &labels, current, tint, "energy") {
                    self.pick.energy = Energy::ALL[i];
                }
                y += 18.0;

                if free {
                    section(&p, area, y, rtl, "Your world");
                    y += 28.0;
                    let field = Rect::from_min_size(pos2(area.left(), y), vec2(width, 44.0));
                    ui.put(field, TextField::singleline(&mut self.pick.world_words).hint_text("Describe the world in a line or two…").id_salt("novel-world").label("Your world").desired_width(width));
                    y += 44.0 + 18.0;
                } else {
                    section(&p, area, y, rtl, "Direction");
                    y += 28.0;
                    let mut labels: Vec<&str> = directions.to_vec();
                    labels.push("Surprise me");
                    let current = Some(self.pick.direction.unwrap_or(3));
                    if let Some(i) = chips(ui, area, &mut y, rtl, &labels, current, tint, "direction") {
                        self.pick.direction = (i < 3).then_some(i);
                    }
                    y += 18.0;
                }

                section(&p, area, y, rtl, "Length");
                y += 28.0;
                let labels: Vec<&str> = Length::ALL.iter().map(|l| l.name(he)).collect();
                let current = Length::ALL.iter().position(|l| *l == self.pick.length);
                if let Some(i) = chips(ui, area, &mut y, rtl, &labels, current, tint, "length") {
                    self.pick.length = Length::ALL[i];
                }
                y += 18.0;

                section(&p, area, y, rtl, "Story language");
                y += 28.0;
                let lang_labels = ["English", "עברית"];
                let lang_current = Some(usize::from(story_he));
                if let Some(i) = chips(ui, area, &mut y, rtl, &lang_labels, lang_current, tint, "language") {
                    picked_lang = Some(if i == 1 { "he" } else { "en" });
                }
                y += 18.0;

                section(&p, area, y, rtl, "Something about your character (optional)");
                y += 28.0;
                let field = Rect::from_min_size(pos2(area.left(), y), vec2(width, 44.0));
                ui.put(field, TextField::singleline(&mut self.pick.about_me).hint_text("e.g. a young carpenter afraid of heights").id_salt("novel-about").label("Something about your character").desired_width(width));
                y += 44.0 + 22.0;

                let at = Rect::from_min_size(pos2(start(200.0), y), vec2(200.0, 44.0));
                let ready = !free || !self.pick.world_words.trim().is_empty();
                if ui.put(at, Button::new("Begin").icon("play").size(ControlSize::Large).enabled(ready)).clicked() {
                    begin = true;
                }
                let model = state.model_name();
                let note = if self.pick.direction.is_none() && !free {
                    format!("{model} {}", "chooses the direction")
                } else {
                    format!("{model} {}", "writes the story")
                };
                let x = if rtl { at.left() - 16.0 } else { at.right() + 16.0 };
                benthic::text::paint_text(&p, pos2(x, at.center().y), if rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER }, &note, TextStyle::Body, MUTED);
            });
        });
        if let Some(lang) = picked_lang {
            state.set_language(lang);
        }
        if begin {
            let mut setup = self.pick.clone();
            setup.world_words = setup.world_words.trim().chars().take(300).collect();
            setup.about_me = setup.about_me.trim().chars().take(300).collect();
            if let Err(why) = state.choose(setup) {
                Toasts::push(ui.ctx(), Toast::bad("Not yet").text(why));
            }
        }
    }

    fn emblem(&mut self, ui: &Ui, world: World) -> &TextureHandle {
        self.emblems.entry(world).or_insert_with(|| {
            let (drawn, colours) = world.emblem();
            let art = Art::coloured(drawn, colours, "").unwrap_or_default();
            let pixmap = crt::render(&art, world.ink(), 14, 5, crt::FONT_PX);
            let image = egui::ColorImage::from_rgba_premultiplied([pixmap.width() as usize, pixmap.height() as usize], pixmap.data());
            ui.ctx().load_texture(format!("agon-novel-emblem-{}", world.id()), image, egui::TextureOptions::LINEAR)
        })
    }

    // ---- the story ----

    fn picture(&mut self, ui: &Ui, story: &Story, index: usize) -> Option<TextureHandle> {
        let page = story.pages.get(index)?;
        let ink = story.setup.as_ref().map_or(Colour::White, |s| s.world.ink());
        let key = (self.story_id, index);
        Some(
            self.pictures
                .entry(key)
                .or_insert_with(|| {
                    let pixmap = crt::render(&page.art, ink, page.art.width().max(40), page.art.height().max(10), crt::FONT_PX);
                    let image = egui::ColorImage::from_rgba_premultiplied([pixmap.width() as usize, pixmap.height() as usize], pixmap.data());
                    ui.ctx().load_texture(format!("agon-novel-page-{}-{index}", key.0), image, egui::TextureOptions::LINEAR)
                })
                .clone(),
        )
    }

    fn story_page(&mut self, ui: &mut Ui, body: Rect, state: &mut State, now: f64) {
        let story = state.story.clone();
        // The story's own words run in its direction; the screen around them is English.
        let rtl = story.hebrew();
        let world = story.setup.as_ref().map_or(World::Free, |s| s.world);
        let tint = accent(world);
        let look = benthic::look(ui);
        let reduced = look.reduced_motion;
        let last = story.pages.len().checked_sub(1);
        if self.view.is_some_and(|v| Some(v) == last || v >= story.pages.len()) {
            self.view = None;
        }
        let index = self.view.or(last);
        let model = state.model_name();
        let turn = story.turn();

        // Keys: Space shows the words whole; Escape goes back to the story's last page.
        let typing_on = self.typing.as_ref().is_some_and(|t| !t.done);
        let nothing_focused = ui.ctx().memory(|m| m.focused().is_none());
        if nothing_focused
            && typing_on
            && ui.input(|i| i.key_pressed(Key::Space))
            && let Some(t) = self.typing.as_mut()
        {
            t.done = true;
        }
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            self.view = None;
        }

        let area = body.shrink2(vec2(28.0, 12.0));
        let column = area.width().min(820.0);
        let text_rect_x = Rect::from_min_size(pos2(area.center().x - column / 2.0, 0.0), vec2(column, 0.0));
        let font = {
            let mut f = TextStyle::Body.font_id();
            f.size = TEXT_SIZE;
            f
        };
        let line_h = TEXT_SIZE * LINE;

        // The words of the page shown, whole, laid out once.
        let page = index.and_then(|i| story.pages.get(i));
        let is_card = page.is_some_and(|pg| pg.kind == Kind::Character);
        let full_text = page.map(page_text).map(|t| printable(ui, &font, &t)).unwrap_or_default();
        let laid = lay_out(ui, &full_text, &font, column - 14.0, is_card);
        let content_h = laid.last().map_or(line_h * 2.0, |r| r.y + line_h).max(line_h * 2.0);
        let has_answer = page.and_then(|pg| pg.answer.as_ref()).is_some();
        let answer_h = if has_answer { line_h + 4.0 } else { 0.0 };

        // Measure the Story Compass (goal + live notes) height when present.
        let compass = page.filter(|pg| pg.kind != Kind::Character && (pg.goal.is_some() || !pg.notes.is_empty()));
        let compass_h = compass.map_or(0.0, |pg| {
            let mut h = 14.0;
            if pg.goal.is_some() {
                h += 22.0;
            }
            if !pg.notes.is_empty() {
                h += 20.0;
            }
            if pg.goal.is_some() && !pg.notes.is_empty() {
                h += 4.0;
            }
            h
        });
        let compass_gap = if compass_h > 0.0 { 10.0 } else { 0.0 };

        // Measure the bottom choices height dynamically so wrapped options never collide with text.
        let persons_turn = turn == Some(Turn::Person) && self.view.is_none();
        let mut choice_labels: Vec<String> = Vec::new();
        if persons_turn && let Some(pg) = page {
            choice_labels = pg.options.iter().map(|o| printable(ui, &TextStyle::Body.font_id(), o)).collect();
            if pg.kind == Kind::Character {
                choice_labels.push("This is me, begin".to_owned());
            }
        }
        let choice_refs: Vec<&str> = choice_labels.iter().map(String::as_str).collect();
        let input_h = 46.0;
        let chips_h = if persons_turn && !choice_refs.is_empty() {
            measure_chips_height(ui, column, &choice_refs) + 6.0
        } else {
            34.0
        };
        let header_h = 30.0;
        let gaps = 10.0 + 12.0 + 10.0 + 10.0 + compass_gap;
        let reserved = header_h + compass_h + chips_h + input_h + gaps;
        let desired_text_h = content_h + answer_h;
        let min_art_h = 145.0f32.min((area.height() - reserved - line_h * 3.0).max(110.0));
        let art_h = (area.height() - reserved - desired_text_h).clamp(min_art_h, 430.0);
        let avail_text_h = (area.height() - reserved - art_h).max(line_h * 2.5);

        // The header: chapter progress, title & place at the left; page history dots on the right.
        let header = Rect::from_min_size(area.min, vec2(area.width(), header_h));
        let p = ui.painter().clone();
        let total_chapters = story.setup.as_ref().and_then(|s| s.length.chapters());
        let name = match page {
            None => "The story begins".to_owned(),
            Some(pg) => match pg.kind {
                Kind::Character => format!("Your character · {}", pg.title),
                Kind::Chapter => match total_chapters {
                    Some(t) => format!("Chapter {:02}/{:02} · {}", pg.number, t, pg.title),
                    None => format!("Chapter {:02} · {}", pg.number, pg.title),
                },
                Kind::Ending => format!("The end · {}", pg.title),
            },
        };
        let place_text = page.and_then(|pg| pg.place.as_deref());
        let dots_w = if story.pages.len() > 1 { (story.pages.len() as f32) * 28.0 + 12.0 } else { 0.0 };
        let header_clip = Rect::from_min_max(header.min, pos2((header.right() - dots_w).max(header.left() + 80.0), header.bottom()));
        let mut label_font = TextStyle::Label.font_id();
        label_font.size = 15.0;
        let name = printable(ui, &label_font, &name);
        let set = set_line(ui.ctx(), &name, &label_font, tint, Some(false));
        let x = header.left();
        let clip_p = p.with_clip_rect(header_clip);
        for (dx, galley) in set.runs.iter().filter(|(_, g)| g.num_vertices > 0) {
            clip_p.galley(pos2(x + dx, header.center().y - set.height / 2.0), galley.clone(), tint);
        }
        if let Some(place) = place_text {
            let mut place_font = TextStyle::Caption.font_id();
            place_font.size = 13.5;
            let place_clean = printable(ui, &place_font, &format!("·  {place}"));
            let pset = set_line(ui.ctx(), &place_clean, &place_font, MUTED, None);
            let px = x + set.width + 12.0;
            if px + 40.0 < header_clip.right() {
                for (dx, galley) in pset.runs.iter().filter(|(_, g)| g.num_vertices > 0) {
                    clip_p.galley(pos2(px + dx, header.center().y - pset.height / 2.0), galley.clone(), MUTED);
                }
            }
        }
        if story.pages.len() > 1 {
            let n = story.pages.len();
            let step = 28.0;
            for (i, dot) in story.pages.iter().enumerate() {
                let k = (n - 1 - i) as f32;
                let c = pos2(header.right() - 12.0 - k * step, header.center().y);
                let hit = Rect::from_center_size(c, vec2(24.0, 24.0));
                let response = ui.interact(hit, Id::unique(("novel-dot", i)), Sense::click());
                let label = match dot.kind {
                    Kind::Character => "The character".to_owned(),
                    Kind::Ending => format!("The end · {}", dot.title),
                    Kind::Chapter => format!("Chapter {} · {}", dot.number, dot.title),
                };
                response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, label.clone()));
                let current = Some(i) == index;
                let r = if current { 5.0 } else if response.hovered() { 4.5 } else { 3.5 };
                if current {
                    p.circle_filled(c, r + 3.0, faded(tint, 0.18));
                }
                p.circle_filled(c, r, if current { tint } else { faded(tint, 0.45) });
                if response.clicked() {
                    self.view = if Some(i) == last { None } else { Some(i) };
                    if let Some(t) = self.typing.as_mut() {
                        t.done = true;
                    }
                }
                response.on_hover_text(label);
            }
        }

        // The picture.
        let art_rect = Rect::from_min_size(pos2(area.left(), header.bottom() + 8.0), vec2(area.width(), art_h));
        screen_glow(ui, art_rect);
        if index != self.shown {
            self.swap = Some((self.shown, now));
            self.shown = index;
        }
        let fresh = self.view.is_none() && self.typing.as_ref().is_some_and(|t| Some(t.index) == index);
        let reveal = match self.swap {
            Some((_, at)) if fresh && !reduced => ((now - at) / 0.7).clamp(0.0, 1.0) as f32,
            _ => 1.0,
        };
        let flicker = if reduced { 1.0 } else { 0.965 + 0.035 * ((now * 61.0).sin() * (now * 17.3).cos()) as f32 };
        let writing = turn == Some(Turn::Model) && self.view.is_none();
        if reveal < 1.0
            && let Some((Some(old), _)) = self.swap
            && let Some(tex) = self.picture(ui, &story, old)
        {
            let r = fit(tex.resolution_vec2(), art_rect);
            p.image(tex.id(), r, unit(), Color32::from_white_alpha(((1.0 - reveal) * 200.0) as u8));
        }
        match index.and_then(|i| self.picture(ui, &story, i)) {
            Some(tex) => {
                let r = fit(tex.resolution_vec2(), art_rect);
                let dim = if writing { 0.55 } else { 1.0 };
                let v = (255.0 * flicker * dim) as u8;
                let shade = Color32::from_rgba_premultiplied(v, v, v, v);
                if reveal < 1.0 {
                    let cut = r.top() + r.height() * reveal;
                    let part = Rect::from_min_max(r.min, pos2(r.right(), cut));
                    p.image(tex.id(), part, Rect::from_min_max(Pos2::ZERO, pos2(1.0, reveal)), shade);
                    p.line_segment([pos2(r.left() + 20.0, cut), pos2(r.right() - 20.0, cut)], Stroke::new(2.0, faded(tint, 0.8)));
                    p.rect_filled(Rect::from_min_max(pos2(r.left() + 20.0, cut - 10.0), pos2(r.right() - 20.0, cut + 2.0)), 0.0, faded(tint, 0.06));
                    ui.ctx().request_repaint();
                } else {
                    p.image(tex.id(), r, unit(), shade);
                }
            }
            None => {
                let tex = self.title_art(ui).clone();
                let r = fit(tex.resolution_vec2(), art_rect);
                p.image(tex.id(), r, unit(), Color32::from_white_alpha(90));
            }
        }
        scanlines(ui, art_rect);
        if !reduced {
            let period = 7.0;
            let y = art_rect.top() + ((now % period) / period) as f32 * (art_rect.height() + 60.0) - 30.0;
            rolling_band(ui, art_rect, y);
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
        }

        // Story Compass: active goal + live ledger notes.
        let mut next_y = art_rect.bottom() + 10.0;
        if let Some(pg) = compass {
            let compass_rect = Rect::from_min_size(pos2(text_rect_x.left(), next_y), vec2(column, compass_h));
            paint_compass(ui, compass_rect, pg, rtl, tint);
            next_y = compass_rect.bottom() + compass_gap;
        }

        // The words.
        let text_area = Rect::from_min_size(pos2(text_rect_x.left(), next_y), vec2(column, avail_text_h));
        let shown_letters = match self.typing.as_mut() {
            Some(t) if Some(t.index) == index && self.view.is_none() && !t.done => {
                let n = voice::shown(&t.times, now - t.start);
                // The voice: the letters newly shown say their syllables (a few a frame at most).
                let mut said = 0;
                while t.spoken < n {
                    if let Some(Some((syllable, speed))) = t.voice.get(t.spoken)
                        && said < 2
                    {
                        self.sounds.speak(*syllable, *speed, 0.55);
                        said += 1;
                    }
                    t.spoken += 1;
                }
                if n >= t.text.chars().count() {
                    t.done = true;
                }
                ui.ctx().request_repaint();
                n
            }
            _ => usize::MAX,
        };
        let typed_out = shown_letters == usize::MAX;
        let answer_opt = page.and_then(|pg| pg.answer.as_ref()).filter(|_| typed_out);
        let mut clicked_text = false;
        if desired_text_h > avail_text_h + 2.0 {
            ui.scope_builder(UiBuilder::new().max_rect(text_area), |ui| {
                egui::ScrollArea::vertical().id_salt(("novel-story-text", index)).show(ui, |ui| {
                    let (inner, response) = ui.allocate_exact_size(vec2(column - 10.0, desired_text_h), Sense::click());
                    if response.clicked() {
                        clicked_text = true;
                    }
                    paint_laid(ui, &laid, inner, &font, line_h, shown_letters, now, reduced, tint);
                    if let Some(answer) = answer_opt {
                        paint_answer(ui, answer, inner, content_h + 4.0, &font, tint, rtl);
                    }
                });
            });
        } else {
            let text_response = ui.interact(text_area, Id::unique("novel-text"), Sense::click());
            if text_response.clicked() {
                clicked_text = true;
            }
            paint_laid(ui, &laid, text_area, &font, line_h, shown_letters, now, reduced, tint);
            if let Some(answer) = answer_opt {
                paint_answer(ui, answer, text_area, content_h + 4.0, &font, tint, rtl);
            }
        }
        if clicked_text
            && let Some(t) = self.typing.as_mut()
        {
            t.done = true;
        }

        // The bottom: the suggestions over the field, or who is writing.
        let input = Rect::from_min_max(pos2(text_rect_x.left(), area.bottom() - input_h), pos2(text_rect_x.right(), area.bottom()));
        if writing {
            let what = if story.begun() {
                format!("{model} {} {}…", "is writing chapter", story.chapters() + 1)
            } else if story.character().is_some() {
                format!("{model} {}", "is changing your character…")
            } else {
                format!("{model} {}", "is creating your character…")
            };
            let blink = if reduced { 1.0 } else { 0.55 + 0.45 * (now * 3.0).sin().abs() as f32 };
            benthic::text::paint_text(&p, pos2(input.center().x, input.top() - 22.0), Align2::CENTER_CENTER, &what, TextStyle::Body, faded(tint, blink));
        }
        if persons_turn && typed_out && let Some(pg) = page {
            let card = pg.kind == Kind::Character;
            let mut y = input.top() - chips_h;
            let band = Rect::from_min_max(pos2(input.left(), y), pos2(input.right(), input.top() - 4.0));
            let primary = card.then_some(choice_refs.len().saturating_sub(1));
            let mut picked = floating_chips(ui, band, &mut y, rtl, &choice_refs, tint, primary);
            if picked.is_none() && nothing_focused {
                let key_pick = ui.input(|i| {
                    if i.key_pressed(Key::Num1) {
                        Some(0)
                    } else if i.key_pressed(Key::Num2) {
                        Some(1)
                    } else if i.key_pressed(Key::Num3) {
                        Some(2)
                    } else {
                        None
                    }
                });
                if let Some(k) = key_pick
                    && k < pg.options.len()
                {
                    picked = Some(k);
                }
            }
            if let Some(i) = picked {
                let done = if card && i == choice_refs.len() - 1 { state.person_answer("", None, true) } else { state.person_answer("", Some(i), false) };
                if let Err(why) = done {
                    Toasts::push(ui.ctx(), Toast::bad("Not that").text(why));
                }
            }
        }
        let may_write = persons_turn && !story.over();
        let hint = if story.over() {
            "The story is over"
        } else if may_write {
            "or write what you do next… (keys 1-3 pick an option)"
        } else {
            "A moment, the story is being written…"
        };
        let field = Rect::from_min_max(input.min, pos2(input.right() - 54.0, input.bottom()));
        let response = ui.add_enabled_ui(may_write, |ui| ui.put(field, TextField::singleline(&mut self.draft).hint_text(hint).id_salt("novel-input").label("What happens now").desired_width(field.width()))).inner;
        let send_at = pos2(input.right() - 22.0, input.center().y);
        let ready = may_write && !self.draft.trim().is_empty();
        let sent_by_key = response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        if send_button(ui, send_at, ready, tint) || (sent_by_key && ready) {
            match state.person_answer(&self.draft, None, false) {
                Ok(()) => self.draft.clear(),
                Err(why) => {
                    Toasts::push(ui.ctx(), Toast::bad("Not that").text(why));
                }
            }
        }
    }

    // ---- the bar ----

    fn toolbar(&mut self, ui: &mut Ui, bar: Rect, state: &mut State) {
        let live = state.opened && !state.finished() && state.story.setup.is_some();
        let has_home = self.has_home;
        let (mut home, mut again, mut save) = (false, false, false);
        let mut end: Option<String> = None;
        let mut muted = self.sounds.muted;
        let mut day = match self.mode {
            Mode::Light => true,
            Mode::Dark => false,
            Mode::System => benthic::look(ui).night < 0.5,
        };
        let was_day = day;
        let narrow = bar.width() < game_ui::NARROW;
        let seat: Option<String> = state.client.is_some().then(|| state.model_name());
        let model = state.model_name();
        let story = &state.story;
        let status = if !state.opened {
            String::new()
        } else if story.over() {
            "the story is over".to_owned()
        } else {
            match story.turn() {
                Some(Turn::Person) if story.setup.is_none() => "choose the world".to_owned(),
                Some(Turn::Person) => "your turn".to_owned(),
                Some(Turn::Model) if !story.begun() => format!("{model} · creating your character"),
                Some(Turn::Model) => format!("{model} · writing chapter {}", story.chapters() + 1),
                None => String::new(),
            }
        };
        let has_pages = !story.pages.is_empty();
        let opened = state.opened;
        Toolbar::new()
            .height(BAR)
            .title_bar(true)
            .add(Egui::new(|ui| {
                if has_home && ui.add(IconButton::new("home", "All games").role(ButtonRole::Quiet).size(ControlSize::Small)).clicked() {
                    home = true;
                }
            }))
            .add(Icon::new("book").size(18.0))
            .add(Spacer::fixed(Space::S8))
            .add(Text::new("Visual Novel").style(TextStyle::Label))
            .add(Spacer::fixed(if narrow { Space::S8 } else { Space::S16 }))
            .add(Egui::new(|ui| game_ui::seat(ui, "visual_novel", "Visual Novel", seat.as_deref(), narrow)))
            .add(Spacer::grow())
            .add(Egui::new(|ui| {
                if !status.is_empty() && !narrow {
                    ui.add(Text::new(&status).style(TextStyle::Caption));
                }
            }))
            .add(Spacer::fixed(Space::S12))
            .add(ToolButton::new("download", "Save the story").enabled(has_pages).clicked(&mut save))
            .add(Egui::new(|ui| {
                let response = ui.add(ToolButton::new("flag", "End the story").enabled(live));
                let menu = Menu::new().item(MenuItem::new("End the story here").id("stop").icon("stop"));
                if live {
                    end = dropdown(&response, menu);
                }
            }))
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
            .add(Spacer::fixed(Space::S8))
            .add(Egui::new(|ui| {
                // Only a story a model opened can start again: before that, the seat's Connect.
                if !opened {
                    return;
                }
                let response = if narrow {
                    ui.add(IconButton::new("plus", "New story").role(ButtonRole::Secondary).size(ControlSize::Medium))
                } else {
                    ui.add(Button::secondary("New story").icon("plus").size(ControlSize::Medium))
                };
                if response.clicked() {
                    again = true;
                }
            }))
            .add(Spacer::fixed(Space::S4))
            .show(ui, bar);
        self.go_home = home;
        self.sounds.muted = muted;
        if day != was_day {
            self.mode = if day { Mode::Light } else { Mode::Dark };
        }
        if save
            && let Err(why) = state.save_record()
        {
            Toasts::push(ui.ctx(), Toast::bad("Not saved").text(why));
        }
        if end.as_deref() == Some("stop") {
            state.stop();
        }
        if again {
            state.again();
        }
    }
}

/// The page's words as the screen types them: a chapter's text; a character card as its fields
/// (their names are the screen's, in English; what follows each is the story's).
pub fn page_text(page: &Page) -> String {
    match (&page.character, page.kind) {
        (Some(c), Kind::Character) => format!("{}\nLook: {}\nPersonality: {}\nBackstory: {}", c.name, c.look, c.personality, c.backstory),
        _ => page.text.clone(),
    }
}

/// `text` without the letters the face cannot draw (an emoji, a sign it lacks): egui would stop
/// on them, and the story's words come from a model.
fn printable(ui: &Ui, font: &FontId, text: &str) -> String {
    ui.ctx().fonts_mut(|f| text.chars().filter(|c| *c == '\n' || f.has_glyph(font, *c)).collect())
}

/// Draws the Story Compass strip: current active goal + live ledger notes.
fn paint_compass(ui: &Ui, rect: Rect, page: &Page, rtl: bool, tint: Color32) {
    let p = ui.painter();
    p.rect_filled(rect, 8.0, PANEL);
    p.rect_stroke(rect, 8.0, Stroke::new(1.0, EDGE), StrokeKind::Inside);
    let bar = if rtl {
        Rect::from_min_max(pos2(rect.right() - 3.5, rect.top() + 5.0), pos2(rect.right() - 1.0, rect.bottom() - 5.0))
    } else {
        Rect::from_min_max(pos2(rect.left() + 1.0, rect.top() + 5.0), pos2(rect.left() + 3.5, rect.bottom() - 5.0))
    };
    p.rect_filled(bar, 2.0, faded(tint, 0.85));

    let inner = rect.shrink2(vec2(14.0, 6.0));
    let clip = p.with_clip_rect(inner);
    let mut y = inner.top();

    if let Some(goal) = &page.goal {
        let mut gfont = TextStyle::Label.font_id();
        gfont.size = 14.0;
        let line = printable(ui, &gfont, &format!("◆  {goal}"));
        let set = set_line(ui.ctx(), &line, &gfont, tint, Some(rtl));
        let x = if rtl { inner.right() - set.width } else { inner.left() };
        for (dx, galley) in set.runs.iter().filter(|(_, g)| g.num_vertices > 0) {
            clip.galley(pos2(x + dx, y + (22.0 - set.height) / 2.0), galley.clone(), tint);
        }
        y += 24.0;
    }

    if !page.notes.is_empty() {
        let mut nfont = TextStyle::Caption.font_id();
        nfont.size = 13.0;
        let joined = printable(ui, &nfont, &page.notes.join("   ·   "));
        let set = set_line(ui.ctx(), &joined, &nfont, MUTED, Some(rtl));
        let x = if rtl { inner.right() - set.width } else { inner.left() };
        for (dx, galley) in set.runs.iter().filter(|(_, g)| g.num_vertices > 0) {
            clip.galley(pos2(x + dx, y + (18.0 - set.height) / 2.0), galley.clone(), MUTED);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RowKind {
    Narration,
    Dialogue,
    Heading,
}

/// Whether a paragraph is spoken dialogue (e.g. `Name: "..."`, `Name: ...`, `"..."`, or `— ...`).
fn is_dialogue_paragraph(paragraph: &str, is_card: bool) -> bool {
    if is_card {
        return false;
    }
    let trimmed = paragraph.trim();
    if trimmed.is_empty() {
        return false;
    }
    if trimmed.starts_with('"') || trimmed.starts_with('“') || trimmed.starts_with('—') || trimmed.starts_with('–') {
        return true;
    }
    if let Some((speaker, rest)) = trimmed.split_once(':') {
        let s = speaker.trim();
        let r = rest.trim();
        let len = s.chars().count();
        if (1..=22).contains(&len) && !r.is_empty() && !s.contains(['.', '!', '?', ',', '"']) {
            return true;
        }
    }
    false
}

/// A row of the text: where it starts in the whole text, its y offset, its kind, and its direction.
struct Row {
    start: usize,
    y: f32,
    text: String,
    right: bool,
    kind: RowKind,
}

/// The text broken into rows `width` wide, once, so typing never moves a word.
fn lay_out(ui: &Ui, text: &str, font: &FontId, width: f32, is_card: bool) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut offset = 0;
    let mut y = 0.0;
    let line_h = font.size * LINE;
    let mut saw_content = false;
    for (p_idx, paragraph) in text.split('\n').enumerate() {
        let letters: Vec<char> = paragraph.chars().collect();
        if paragraph.trim().is_empty() {
            offset += letters.len() + 1;
            continue;
        }
        if saw_content {
            y += BEAT_GAP;
        }
        saw_content = true;
        let kind = if is_card && p_idx == 0 {
            RowKind::Heading
        } else if is_dialogue_paragraph(paragraph, is_card) {
            RowKind::Dialogue
        } else {
            RowKind::Narration
        };
        let indent = if kind == RowKind::Dialogue { 12.0 } else { 0.0 };
        let right = visual_map(paragraph, None).from_right;
        let widths: Vec<f32> = ui.ctx().fonts_mut(|f| letters.iter().map(|c| f.glyph_width(font, *c)).collect());
        for (start, len) in wrap(&widths, &letters, (width - indent).max(60.0)) {
            let text: String = letters[start..start + len].iter().collect();
            rows.push(Row { start: offset + start, y, text: text.trim_end().to_owned(), right, kind });
            y += line_h;
        }
        offset += letters.len() + 1;
    }
    rows
}

/// Paints the rows, the first `shown` letters of the text, with a cursor where typing is.
#[allow(clippy::too_many_arguments)]
fn paint_laid(ui: &Ui, rows: &[Row], area: Rect, font: &FontId, line_h: f32, shown: usize, now: f64, reduced: bool, tint: Color32) {
    let p = ui.painter();
    for row in rows {
        if row.start >= shown {
            break;
        }
        let n = (shown - row.start).min(row.text.chars().count());
        let part: String = row.text.chars().take(n).collect();
        let colour = match row.kind {
            RowKind::Heading => tint,
            RowKind::Dialogue => DIALOGUE,
            RowKind::Narration => TEXT,
        };
        let indent = if row.kind == RowKind::Dialogue { 12.0 } else { 0.0 };
        let set = set_line(ui.ctx(), &part, font, colour, Some(row.right));
        let y = area.top() + row.y + (line_h - set.height) / 2.0;
        let x = if row.right { area.right() - indent - set.width } else { area.left() + indent };
        if row.kind == RowKind::Dialogue {
            let bx = if row.right { area.right() - 2.5 } else { area.left() + 1.0 };
            p.rect_filled(Rect::from_min_size(pos2(bx, area.top() + row.y + 3.0), vec2(2.5, line_h - 6.0)), 1.5, faded(tint, 0.72));
        }
        for (dx, galley) in set.runs.iter().filter(|(_, g)| g.num_vertices > 0) {
            p.galley(pos2(x + dx, y), galley.clone(), colour);
        }
        let typing_here = shown != usize::MAX && row.start + row.text.chars().count() >= shown;
        if typing_here && (reduced || (now * 2.0).fract() < 0.6) {
            let cx = if row.right { x - 3.0 } else { x + set.width + 2.0 };
            p.rect_filled(Rect::from_min_size(pos2(cx, y + 3.0), vec2(2.0, set.height - 6.0)), 0.0, faded(colour, 0.8));
        }
    }
}

/// Paints the person's submitted answer below the page's text.
fn paint_answer(ui: &Ui, answer: &novel_core::Answer, area: Rect, y_offset: f32, font: &FontId, tint: Color32, rtl: bool) {
    let p = ui.painter();
    let said = if answer.begin {
        "› This is me. Begin.".to_owned()
    } else if rtl {
        printable(ui, font, &format!("‹ {}", answer.text))
    } else {
        printable(ui, font, &format!("› {}", answer.text))
    };
    let set = set_line(ui.ctx(), &said, font, tint, Some(rtl && !answer.begin));
    let x = if set.map.from_right { area.right() - set.width } else { area.left() };
    for (dx, galley) in set.runs.iter().filter(|(_, g)| g.num_vertices > 0) {
        p.galley(pos2(x + dx, area.top() + y_offset), galley.clone(), tint);
    }
}

fn unit() -> Rect {
    Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0))
}

/// The largest rect of `size`'s shape inside `room`, in its middle.
fn fit(size: Vec2, room: Rect) -> Rect {
    let scale = (room.width() / size.x).min(room.height() / size.y);
    Rect::from_center_size(room.center(), size * scale)
}

/// The faint light of the tube behind the picture: lighter in the middle, dark at the edges.
fn screen_glow(ui: &Ui, rect: Rect) {
    let mut mesh = Mesh::default();
    let inner = rect.shrink2(vec2(rect.width() * 0.3, rect.height() * 0.3));
    for (i, (r, c)) in [(rect, GROUND), (inner, SCREEN)].into_iter().enumerate() {
        let _ = i;
        for corner in [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()] {
            mesh.colored_vertex(corner, c);
        }
    }
    for k in 0..4u32 {
        let (o0, o1, i0, i1) = (k, (k + 1) % 4, k + 4, (k + 1) % 4 + 4);
        mesh.add_triangle(o0, o1, i1);
        mesh.add_triangle(o0, i1, i0);
    }
    mesh.add_triangle(4, 5, 6);
    mesh.add_triangle(4, 6, 7);
    ui.painter().add(mesh);
}

/// The slow band of light that rolls down an old tube: soft at every edge, so it never reads
/// as a frame.
fn rolling_band(ui: &Ui, rect: Rect, y: f32) {
    let (half, peak) = (34.0, Color32::from_white_alpha(7));
    let clear = Color32::TRANSPARENT;
    let xs = [rect.left(), rect.center().x, rect.right()];
    let ys = [y - half, y, y + half];
    let mut mesh = Mesh::default();
    for (r, yy) in ys.iter().enumerate() {
        for (c, xx) in xs.iter().enumerate() {
            let lit = r == 1 && c == 1;
            mesh.colored_vertex(pos2(*xx, yy.clamp(rect.top(), rect.bottom())), if lit { peak } else { clear });
        }
    }
    for r in 0..2u32 {
        for c in 0..2u32 {
            let i = r * 3 + c;
            mesh.add_triangle(i, i + 1, i + 4);
            mesh.add_triangle(i, i + 4, i + 3);
        }
    }
    ui.painter().add(mesh);
}

/// Fine dark lines every third pixel of the screen.
fn scanlines(ui: &Ui, rect: Rect) {
    let ppp = ui.ctx().pixels_per_point();
    let step = 3.0 / ppp;
    let p = ui.painter();
    let mut y = rect.top();
    while y < rect.bottom() {
        p.rect_filled(Rect::from_min_size(pos2(rect.left(), y), vec2(rect.width(), 1.0 / ppp)), 0.0, Color32::from_black_alpha(70));
        y += step;
    }
}

fn section(p: &egui::Painter, area: Rect, y: f32, rtl: bool, words: &str) {
    benthic::text::paint_text(p, pos2(if rtl { area.right() } else { area.left() }, y), if rtl { Align2::RIGHT_TOP } else { Align2::LEFT_TOP }, words, TextStyle::Label, MUTED);
}

/// A world's tile: its glowing emblem, its name and its line; lit in its ink when chosen.
fn world_tile(ui: &mut Ui, rect: Rect, world: World, he: bool, chosen: bool, emblem: &TextureHandle) -> bool {
    let response = ui.interact(rect, Id::unique(("novel-world", world.id())), Sense::click());
    response.widget_info(|| WidgetInfo::selected(egui::Role::RadioButton, true, chosen, world.name(he)));
    let p = ui.painter();
    let ink = accent(world);
    let fill = if chosen { faded(ink, 0.08) } else if response.hovered() { Color32::from_rgb(16, 20, 32) } else { Color32::from_rgb(11, 14, 23) };
    p.rect_filled(rect, 10.0, fill);
    if chosen {
        for k in 1..=3 {
            p.rect_stroke(rect.expand(k as f32 * 2.0), 10.0 + k as f32 * 2.0, Stroke::new(1.5, faded(ink, 0.18 / k as f32)), StrokeKind::Outside);
        }
    }
    p.rect_stroke(rect, 10.0, Stroke::new(if chosen { 1.5 } else { 1.0 }, if chosen { ink } else { EDGE }), StrokeKind::Inside);
    // The emblem's letters stand 58 high; its glow spills past them into the tile.
    let g = crt::grid(crt::FONT_PX);
    let scale = 58.0 / (5.0 * g.cell.1);
    let size = emblem.resolution_vec2() * scale;
    let at = Rect::from_center_size(pos2(rect.center().x, rect.top() + 38.0), size);
    // (Kept above the name, so the glow never dims its words.)
    let room = Rect::from_min_max(rect.min + vec2(1.0, 1.0), pos2(rect.right() - 1.0, rect.top() + 70.0));
    p.with_clip_rect(room).image(emblem.id(), at, unit(), Color32::WHITE);
    benthic::text::paint_text(p, pos2(rect.center().x, rect.top() + 74.0), Align2::CENTER_TOP, world.name(he), TextStyle::Label, if chosen { ink } else { TEXT });
    benthic::text::paint_text(p, pos2(rect.center().x, rect.top() + 96.0), Align2::CENTER_TOP, world.line(he), TextStyle::Caption, MUTED);
    response.clicked()
}

/// A row of choices that flows on to the next line; returns the one clicked.
#[allow(clippy::too_many_arguments)]
fn chips(ui: &mut Ui, area: Rect, y: &mut f32, rtl: bool, labels: &[&str], current: Option<usize>, tint: Color32, salt: &str) -> Option<usize> {
    let font = TextStyle::Body.font_id();
    let (h, gap) = (36.0, 8.0);
    let mut x = 0.0;
    let mut clicked = None;
    for (i, label) in labels.iter().enumerate() {
        let set = set_line(ui.ctx(), label, &font, TEXT, None);
        let w = set.width + 32.0;
        if x > 0.0 && x + w > area.width() {
            x = 0.0;
            *y += h + gap;
        }
        let left = if rtl { area.right() - x - w } else { area.left() + x };
        let rect = Rect::from_min_size(pos2(left, *y), vec2(w, h));
        let response = ui.interact(rect, Id::unique(("novel-chip", salt, i)), Sense::click());
        let on = current == Some(i);
        response.widget_info(|| WidgetInfo::selected(egui::Role::RadioButton, true, on, *label));
        let p = ui.painter();
        p.rect_filled(rect, 8.0, if on { faded(tint, 0.14) } else if response.hovered() { Color32::from_rgb(18, 22, 34) } else { Color32::from_rgb(11, 14, 23) });
        p.rect_stroke(rect, 8.0, Stroke::new(1.0, if on { tint } else { EDGE }), StrokeKind::Inside);
        let colour = if on { tint } else { TEXT };
        let tx = rect.center().x - set.width / 2.0;
        for (dx, galley) in set.runs.iter().filter(|(_, g)| g.num_vertices > 0) {
            p.galley(pos2(tx + dx, rect.center().y - set.height / 2.0), galley.clone(), colour);
        }
        if response.clicked() {
            clicked = Some(i);
        }
        x += w + gap;
    }
    *y += h;
    clicked
}

fn chip_display(index: usize, label: &str, is_primary: bool, rtl: bool) -> String {
    if is_primary {
        format!("› {label}")
    } else if rtl {
        format!("{} · {label}", index + 1)
    } else {
        format!("{} · {label}", index + 1)
    }
}

/// Measures the exact wrapped height of `floating_chips` so text and chips never collide.
fn measure_chips_height(ui: &Ui, width: f32, labels: &[&str]) -> f32 {
    let font = TextStyle::Body.font_id();
    let (h, gap) = (34.0, 8.0);
    let mut rows = 1usize;
    let mut x = 0.0;
    for (i, label) in labels.iter().enumerate() {
        let shown = chip_display(i, label, false, false);
        let set = set_line(ui.ctx(), &shown, &font, TEXT, None);
        let w = (set.width + 28.0).min(width);
        if x > 0.0 && x + w > width {
            rows += 1;
            x = 0.0;
        }
        x += w + gap;
    }
    rows as f32 * (h + gap)
}

/// The suggestions floating over the field: pills with a soft shadow, flowing from the reading
/// start; `primary` lit in the world's ink.
fn floating_chips(ui: &mut Ui, band: Rect, y: &mut f32, rtl: bool, labels: &[&str], tint: Color32, primary: Option<usize>) -> Option<usize> {
    let font = TextStyle::Body.font_id();
    let (h, gap) = (34.0, 8.0);
    // Laid out in rows first, so the rows can sit on the field.
    let mut rows: Vec<Vec<(usize, f32)>> = vec![Vec::new()];
    let mut x = 0.0;
    let sets: Vec<_> = labels
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let lit = primary == Some(i);
            let shown = chip_display(i, l, lit, rtl);
            set_line(ui.ctx(), &shown, &font, TEXT, Some(rtl && !lit))
        })
        .collect();
    for (i, set) in sets.iter().enumerate() {
        let w = (set.width + 28.0).min(band.width());
        if x > 0.0 && x + w > band.width() {
            rows.push(Vec::new());
            x = 0.0;
        }
        rows.last_mut().expect("a row").push((i, w));
        x += w + gap;
    }
    let mut clicked = None;
    let top = band.bottom() - rows.len() as f32 * (h + gap);
    *y = top;
    for (r, row) in rows.iter().enumerate() {
        let mut x = 0.0;
        for &(i, w) in row {
            let left = if rtl { band.right() - x - w } else { band.left() + x };
            let rect = Rect::from_min_size(pos2(left, top + r as f32 * (h + gap)), vec2(w, h));
            let response = ui.interact(rect, Id::unique(("novel-suggestion", i)), Sense::click());
            response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, labels[i]));
            let p = ui.painter();
            let lit = primary == Some(i);
            p.rect_filled(rect.translate(vec2(0.0, 4.0)).expand(2.0), 18.0, Color32::from_black_alpha(90));
            let fill = if lit { faded(tint, if response.hovered() { 0.32 } else { 0.22 }) } else if response.hovered() { faded(tint, 0.14) } else { Color32::from_rgba_unmultiplied(20, 26, 44, 235) };
            p.rect_filled(rect, h / 2.0, fill);
            p.rect_stroke(rect, h / 2.0, Stroke::new(1.0, faded(tint, if lit || response.hovered() { 0.9 } else { 0.45 })), StrokeKind::Inside);
            let set = &sets[i];
            let colour = if lit { tint } else { TEXT };
            let tx = rect.center().x - set.width / 2.0;
            let clip = ui.painter().with_clip_rect(rect.shrink(4.0));
            for (dx, galley) in set.runs.iter().filter(|(_, g)| g.num_vertices > 0) {
                clip.galley(pos2(tx + dx, rect.center().y - set.height / 2.0), galley.clone(), colour);
            }
            if response.clicked() {
                clicked = Some(i);
            }
            response.on_hover_text(labels[i]);
            x += w + gap;
        }
    }
    clicked
}

/// The round send button with its up arrow.
fn send_button(ui: &mut Ui, centre: Pos2, ready: bool, tint: Color32) -> bool {
    let rect = Rect::from_center_size(centre, vec2(40.0, 40.0));
    let response = ui.interact(rect, Id::unique("novel-send"), if ready { Sense::click() } else { Sense::hover() });
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, ready, "Send"));
    let p = ui.painter();
    let fill = if ready { if response.hovered() { tint } else { faded(tint, 0.85) } } else { Color32::from_rgb(28, 33, 48) };
    if ready {
        p.circle_filled(centre, 23.0, faded(tint, 0.15));
    }
    p.circle_filled(centre, 20.0, fill);
    let ink = if ready { GROUND } else { MUTED };
    p.line_segment([pos2(centre.x, centre.y + 8.0), pos2(centre.x, centre.y - 8.0)], Stroke::new(2.4, ink));
    p.line_segment([pos2(centre.x - 6.5, centre.y - 1.5), pos2(centre.x, centre.y - 8.0)], Stroke::new(2.4, ink));
    p.line_segment([pos2(centre.x + 6.5, centre.y - 1.5), pos2(centre.x, centre.y - 8.0)], Stroke::new(2.4, ink));
    response.on_hover_text("Send").clicked()
}
