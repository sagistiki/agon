//! The Bulls and Cows screen: a page of squared paper (look A, "Notebook", Sagi's pick 15.12).
//! Two columns of guesses, each side's latest written large at the top; the person's code in red
//! at the bottom, the guess being written on pen lines, and the keypad.

use benthic::feedback::{Toast, Toasts};
use benthic::icon::Icon;
use benthic::layout::{Align, Column, Egui, Space, Spacer};
use benthic::navigation::{ToolButton, ToolSeparator, Toolbar};
use benthic::overlay::{self, Answer as Reply, Dialog, Menu, MenuItem, Popover, dropdown};
use benthic::text::{Text, TextStyle};
use benthic::theme::{Look, Mode};
use benthic::widgets::{Button, ButtonRole, ControlSize, IconButton, Segmented};
use bulls_core::{Answer, Code, Outcome, Side};
use egui::{Color32, FontId, Id, Key, Pos2, Rect, Sense, Shape, Stroke, Ui, UiBuilder, WidgetInfo, pos2, vec2};
use game_sound::{Sound, Sounds};

use crate::fonts;
use crate::motion::{Cue, Shown, marks};
use crate::session::{Event, Session, State};

const BAR: f32 = 52.0;
/// The paper's squares, in points.
const SQUARE: f32 = 14.0;
const FOOT: f32 = 70.0;
/// A guess's row: the latest, large, and the earlier ones.
const BIG: f32 = 30.0;
const SMALL: f32 = 18.0;
const REASON: f32 = 13.0;
/// The gap between keys, on the spacing scale.
const KEY_GAP: f32 = 4.0;

/// The page's colours: by day as the mockup; by night a dark page, so the bar's light icons
/// stand out on it.
#[derive(Clone, Copy)]
struct Ink {
    paper: Color32,
    grid: Color32,
    margin: Color32,
    red: Color32,
    pen: Color32,
    reason: Color32,
    green: Color32,
}

impl Ink {
    fn of(night: bool) -> Ink {
        if night {
            Ink {
                paper: Color32::from_rgb(0x1c, 0x22, 0x30),
                grid: Color32::from_rgb(0x2a, 0x34, 0x47),
                margin: Color32::from_rgb(0xc8, 0x6a, 0x6a),
                red: Color32::from_rgb(0xf0, 0x8f, 0x8f),
                pen: Color32::from_rgb(0xc9, 0xd6, 0xff),
                reason: Color32::from_rgb(0x9d, 0xad, 0xd3),
                green: Color32::from_rgb(0x5f, 0xd3, 0x9a),
            }
        } else {
            Ink {
                paper: Color32::from_rgb(0xfb, 0xfa, 0xf4),
                grid: Color32::from_rgb(0xcf, 0xe0, 0xef),
                margin: Color32::from_rgb(0xe0, 0x7a, 0x7a),
                red: Color32::from_rgb(0x8a, 0x2f, 0x2f),
                pen: Color32::from_rgb(0x22, 0x33, 0x6b),
                reason: Color32::from_rgb(0x5b, 0x6b, 0x9a),
                green: Color32::from_rgb(0x2e, 0x8b, 0x57),
            }
        }
    }
}

/// A key the person pressed, on the keyboard or the keypad.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Press {
    Digit(u8),
    Erase,
    Send,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum First {
    You,
    Model,
    Either,
}

pub struct BullsUi {
    session: Session,
    pub sounds: Sounds,
    pub has_home: bool,
    pub go_home: bool,
    mode: Mode,
    shown: Shown,
    /// The code or guess being written.
    draft: String,
    caught_up: bool,
    next_first: First,
    next_digits: usize,
}

impl BullsUi {
    pub fn new(session: Session, sounds: Sounds) -> BullsUi {
        BullsUi {
            session,
            sounds,
            has_home: false,
            go_home: false,
            mode: Mode::System,
            shown: Shown::default(),
            draft: String::new(),
            caught_up: false,
            next_first: First::Either,
            next_digits: 4,
        }
    }

    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// A key, wherever it came from. Keys count only while the person may write: their code
    /// before the game, their guess on their turn, and no model playing for them. Otherwise they
    /// are dropped, not kept.
    pub fn press(&mut self, state: &mut State, press: Press) -> bool {
        let writing_code = !state.finished() && !state.game.has_code(Side::Person);
        let guessing = state.game.turn() == Some(Side::Person);
        if (!writing_code && !guessing) || state.you.is_some() {
            self.draft.clear();
            return false;
        }
        let n = state.game.n();
        match press {
            Press::Digit(d) => {
                let c = char::from(b'0' + d.min(9));
                if self.draft.len() < n && !self.draft.contains(c) {
                    self.draft.push(c);
                    self.sounds.play(Sound::Pencil);
                    return true;
                }
                false
            }
            Press::Erase => self.draft.pop().is_some(),
            Press::Send => {
                if self.draft.len() != n {
                    return false;
                }
                let done = if writing_code { state.person_code(&self.draft).map(|_| ()) } else { state.person_guess(&self.draft).map(|_| ()) };
                match done {
                    Ok(()) => {
                        self.draft.clear();
                        true
                    }
                    Err(why) => {
                        self.sounds.play(Sound::Illegal);
                        Toasts::push_soon(why);
                        false
                    }
                }
            }
        }
    }

    pub fn show(&mut self, ui: &mut Ui) {
        fonts::install(ui.ctx());
        let look = benthic::look(ui);
        let night = match self.mode {
            Mode::Light => false,
            Mode::Dark => true,
            Mode::System => look.night >= 0.5,
        };
        let ink = Ink::of(night);
        let full = ui.max_rect();
        paper(ui, full, &ink);
        let session = self.session.clone();
        let mut state = session.lock();
        if !std::mem::replace(&mut self.caught_up, true) {
            state.events.clear();
            self.shown.catch_up(&state);
        }
        self.hear(ui, &look, &mut state);
        let now = ui.input(|i| i.time);
        for cue in self.shown.advance(now) {
            self.sounds.play(match cue {
                Cue::Digit => Sound::Pencil,
                Cue::Mark => Sound::Mark,
                Cue::End => Sound::End,
            });
        }
        if !self.shown.is_idle() {
            ui.ctx().request_repaint();
        }
        self.keys(ui, &mut state);

        let bar = Rect::from_min_size(full.min, vec2(full.width(), BAR));
        let body = Rect::from_min_max(pos2(full.left(), bar.bottom() + 2.0), full.max);
        ui.painter().rect_filled(Rect::from_min_size(pos2(full.left(), bar.bottom()), vec2(full.width(), 2.0)), 0.0, ink.margin);
        if !state.finished() && !state.game.has_code(Side::Person) {
            self.code_page(ui, &ink, body, &mut state);
        } else {
            let foot = Rect::from_min_max(pos2(body.left(), body.bottom() - FOOT), body.max);
            // The starter cracked it: a line over the foot says the other has one last guess.
            let last = state.last_guess_words();
            let page_bottom = if last.is_some() { foot.top() - 26.0 } else { foot.top() };
            let page = Rect::from_min_max(body.min, pos2(body.right(), page_bottom));
            self.columns(ui, &ink, page, &state, now);
            if let Some(words) = last {
                ui.painter().text(
                    pos2(body.center().x, foot.top() - 12.0),
                    egui::Align2::CENTER_CENTER,
                    words,
                    fonts::pen(ui.ctx(), 17.0),
                    ink.red,
                );
            }
            self.foot(ui, &ink, foot, &mut state);
        }
        if state.you.is_some() {
            game_ui::playing_for_you(ui, body, &state.you_name());
        }
        self.toolbar(ui, bar, &ink, &mut state);
        self.resign_dialog(ui, &mut state);
        drop(state);
        Toasts::show(ui.ctx());
    }

    fn hear(&mut self, ui: &Ui, look: &Look, state: &mut State) {
        let events: Vec<Event> = state.events.drain(..).collect();
        for event in events {
            match &event {
                Event::Started => {
                    self.draft.clear();
                    self.sounds.play(Sound::Start);
                }
                Event::Refused => self.sounds.play(Sound::Illegal),
                Event::CodeSet(Side::Person) => self.draft.clear(),
                Event::Saved(path) => {
                    Toasts::push(ui.ctx(), Toast::good("Saved").text(path.display().to_string()));
                }
                _ => {}
            }
            self.shown.hear(&event, state, look.reduced_motion);
        }
        if let Some(why) = Toasts::take_soon() {
            Toasts::push(ui.ctx(), Toast::bad("Not that").text(why));
        }
    }

    fn keys(&mut self, ui: &Ui, state: &mut State) {
        let presses: Vec<Press> = ui.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Key { key, pressed: true, modifiers, .. } if modifiers.is_none() || modifiers.shift_only() => match key {
                        Key::Backspace | Key::Delete => Some(Press::Erase),
                        Key::Enter => Some(Press::Send),
                        k => k.name().parse::<u8>().ok().filter(|d| *d < 10).map(Press::Digit),
                    },
                    _ => None,
                })
                .collect()
        });
        if ui.ctx().memory(|m| m.focused().is_some()) && presses.iter().any(|p| *p == Press::Send) {
            // Enter on a focused button is the button's.
            return;
        }
        for press in presses {
            self.press(state, press);
        }
    }

    // ---- the page before the codes ----

    fn code_page(&mut self, ui: &mut Ui, ink: &Ink, body: Rect, state: &mut State) {
        let ctx = ui.ctx().clone();
        let n = state.game.n();
        let c = body.center() - vec2(0.0, 40.0);
        let p = ui.painter();
        p.text(c - vec2(0.0, 92.0), egui::Align2::CENTER_CENTER, "Write your secret code", fonts::chalk(&ctx, 26.0), ink.red);
        let model = state.model_name();
        p.text(
            c - vec2(0.0, 58.0),
            egui::Align2::CENTER_CENTER,
            format!("{n} different digits. {model} never sees it."),
            fonts::chalk(&ctx, 14.0),
            ink.reason,
        );
        let slot = 46.0;
        let left = c.x - slot * n as f32 / 2.0;
        for i in 0..n {
            let x = left + i as f32 * slot;
            p.line_segment([pos2(x + 8.0, c.y + 22.0), pos2(x + slot - 8.0, c.y + 22.0)], Stroke::new(2.0, ink.pen));
            if let Some(ch) = self.draft.chars().nth(i) {
                p.text(pos2(x + slot / 2.0, c.y), egui::Align2::CENTER_CENTER, ch.to_string(), fonts::pen(&ctx, 40.0), ink.red);
            }
        }
        if self.draft.len() == n {
            let at = Rect::from_center_size(pos2(c.x, c.y + 56.0), vec2(150.0, 28.0));
            if pen_link(ui, at, "write it", &fonts::pen(&ctx, 20.0), ink.red, "Write the code") {
                self.press(state, Press::Send);
            }
        }
        let keypad = Rect::from_center_size(pos2(c.x, c.y + 104.0), vec2(Self::keypad_width(28.0), 30.0));
        self.keypad(ui, ink, keypad, state, 28.0);
        if !state.game.has_code(Side::Model) {
            ui.painter().text(
                pos2(c.x, c.y + 150.0),
                egui::Align2::CENTER_CENTER,
                format!("{model} is choosing its code"),
                fonts::pen(&ctx, 15.0),
                ink.reason,
            );
        }
    }

    /// The digits 0 to 9 in small boxes; a digit already in the draft is faded. Each key is a
    /// target of at least 24 points, 4 apart; the box is drawn inside it.
    fn keypad(&mut self, ui: &mut Ui, ink: &Ink, area: Rect, state: &mut State, size: f32) {
        let ctx = ui.ctx().clone();
        let target = vec2((size * 0.86).max(24.0), size.max(24.0));
        let left = area.center().x - (10.0 * target.x + 9.0 * KEY_GAP) / 2.0;
        let may = state.you.is_none() && ((!state.finished() && !state.game.has_code(Side::Person)) || state.game.turn() == Some(Side::Person));
        for d in 0..10u8 {
            let hit = Rect::from_min_size(pos2(left + d as f32 * (target.x + KEY_GAP), area.center().y - target.y / 2.0), target);
            let used = self.draft.contains(char::from(b'0' + d));
            let id = Id::unique(("agon-bulls-key", d));
            let response = ui.interact(hit, id, if may && !used { Sense::click() } else { Sense::hover() });
            let label = format!("Digit {d}");
            response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, may && !used, &label));
            let colour = if used || !may { ink.pen.gamma_multiply(0.25) } else { ink.pen };
            let lit = if response.hovered() && may && !used { 1.6 } else { 1.2 };
            let r = Rect::from_center_size(hit.center(), vec2(size * 0.72, size * 0.86));
            ui.painter().rect_stroke(r, 3.0, Stroke::new(lit, colour), egui::StrokeKind::Inside);
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, d.to_string(), fonts::chalk(&ctx, size * 0.56), colour);
            if response.clicked() {
                self.press(state, Press::Digit(d));
            }
        }
    }

    /// The keypad's width at `size`.
    fn keypad_width(size: f32) -> f32 {
        10.0 * (size * 0.86).max(24.0) + 9.0 * KEY_GAP
    }

    // ---- the columns ----

    fn columns(&mut self, ui: &mut Ui, ink: &Ink, page: Rect, state: &State, now: f64) {
        let margin = 28.0;
        let gap = 28.0;
        let inner = page.shrink2(vec2(margin, 0.0));
        let half = (inner.width() - gap) / 2.0;
        let left = Rect::from_min_size(pos2(inner.left(), page.top() + 16.0), vec2(half, page.height() - 24.0));
        let right = Rect::from_min_size(pos2(inner.left() + half + gap, page.top() + 16.0), vec2(half, page.height() - 24.0));
        let model = state.model_name();
        self.column(ui, ink, left, state, Side::Person, "Your guesses at its code", now, &model);
        self.column(ui, ink, right, state, Side::Model, "Its guesses at your code", now, &model);
    }

    #[allow(clippy::too_many_arguments)]
    fn column(&mut self, ui: &mut Ui, ink: &Ink, area: Rect, state: &State, side: Side, heading: &str, now: f64, model: &str) {
        let ctx = ui.ctx().clone();
        let n = state.game.n();
        ui.painter().text(area.left_top(), egui::Align2::LEFT_TOP, heading, fonts::chalk(&ctx, 14.0), ink.red);
        // The guesses of this side that show, newest first, with their index in the game.
        let mine: Vec<usize> = state
            .game
            .guesses()
            .iter()
            .enumerate()
            .filter(|(_, g)| g.side == side)
            .map(|(i, _)| i)
            .filter(|i| self.shown.written(*i, n, state.game.guesses()[*i].answer, now).is_some())
            .rev()
            .collect();
        let mut y = area.top() + 26.0;
        let Some((&latest, earlier)) = mine.split_first() else {
            let waiting = if side == Side::Model && !state.game.has_code(Side::Model) {
                format!("{model} is choosing its code")
            } else {
                "none yet".to_owned()
            };
            ui.painter().text(pos2(area.left(), y + 6.0), egui::Align2::LEFT_TOP, waiting, fonts::pen(&ctx, 15.0), ink.reason);
            return;
        };
        // The latest, large; its reason in full.
        let guess = &state.game.guesses()[latest];
        let written = self.shown.written(latest, n, guess.answer, now).unwrap_or((n, marks(guess.answer)));
        let number = state.game.guesses()[..=latest].iter().filter(|g| g.side == side).count();
        let row = Rect::from_min_size(pos2(area.left(), y), vec2(area.width(), BIG + 14.0));
        draw_guess(ui, ink, row, number, &guess.code, guess.answer, written, BIG, n);
        let circle = self.shown.circle(now);
        if guess.answer.cracks(n) && circle > 0.0 {
            hand_circle(ui, row.expand2(vec2(4.0, 2.0)), circle, ink.red);
        }
        y = row.bottom() + 2.0;
        if let Some(reason) = state.reasons.get(latest).cloned().flatten() {
            // In full where there is room; the earlier guesses keep room for about two rows.
            let line = REASON * 1.3;
            let keep = if earlier.is_empty() { 0.0 } else { 2.0 * (SMALL + 12.0 + line) };
            let rows = (((area.bottom() - y - keep) / line).floor() as usize).max(1);
            let galley = ui.painter().layout_job(reason_job(&format!("“{reason}”"), fonts::pen(&ctx, REASON), ink.reason, area.width(), rows));
            let at = Rect::from_min_size(pos2(area.left() + 2.0, y), galley.size());
            let cut = galley.elided;
            ui.painter_at(area).galley(at.min, galley, ink.reason);
            if cut {
                let id = Id::unique(("agon-bulls-latest-reason", latest));
                ui.interact(at, id, Sense::hover()).on_hover_text(reason);
            }
            y += at.height() + 6.0;
        }
        y += 6.0;
        if earlier.is_empty() {
            return;
        }
        // The earlier ones, newest first, scrolling.
        let list = Rect::from_min_max(pos2(area.left(), y), area.max);
        let mut child = ui.new_child(UiBuilder::new().max_rect(list));
        child.set_clip_rect(list.intersect(ui.clip_rect()));
        // No fade at the edges: egui fades to a grey that is not the paper's.
        child.spacing_mut().scroll.fade.strength = 0.0;
        let salt = if side == Side::Person { "agon-bulls-mine" } else { "agon-bulls-theirs" };
        egui::ScrollArea::vertical().id_salt(salt).auto_shrink([false, false]).show(&mut child, |ui| {
            let width = ui.available_width() - 6.0;
            for &index in earlier {
                let guess = &state.game.guesses()[index];
                let number = state.game.guesses()[..=index].iter().filter(|g| g.side == side).count();
                let reason = state.reasons.get(index).cloned().flatten();
                let galley = reason
                    .as_ref()
                    .map(|r| ui.painter().layout_job(reason_job(&format!("“{r}”"), fonts::pen(&ctx, REASON), ink.reason, width, 2)));
                let reason_h = galley.as_ref().map_or(0.0, |g| g.size().y + 4.0);
                let (rect, response) = ui.allocate_exact_size(vec2(width, SMALL + 12.0 + reason_h), Sense::hover());
                let row = Rect::from_min_size(rect.min, vec2(width, SMALL + 12.0));
                draw_guess(ui, ink, row, number, &guess.code, guess.answer, (n, marks(guess.answer)), SMALL, n);
                if let Some(galley) = galley {
                    let cut = galley.elided;
                    ui.painter().galley(pos2(rect.left() + 2.0, row.bottom()), galley, ink.reason);
                    if cut && let Some(r) = reason {
                        response.on_hover_text(r);
                    }
                }
            }
        });
    }

    // ---- the foot ----

    fn foot(&mut self, ui: &mut Ui, ink: &Ink, foot: Rect, state: &mut State) {
        let ctx = ui.ctx().clone();
        let n = state.game.n();
        let mid = foot.center().y;
        let mut x = foot.left() + 28.0;
        ui.painter().text(pos2(x, mid), egui::Align2::LEFT_CENTER, "your code", fonts::chalk(&ctx, 14.0), ink.red);
        x += 84.0;
        if let Some(code) = state.game.code(Side::Person) {
            let text = spaced(&code.to_string());
            let r = ui.painter().text(pos2(x, mid - 2.0), egui::Align2::LEFT_CENTER, &text, fonts::pen(&ctx, 24.0), ink.red);
            ui.painter().line_segment([pos2(r.left() - 4.0, r.bottom() + 2.0), pos2(r.right() + 4.0, r.bottom() + 2.0)], Stroke::new(2.0, ink.red));
            x = r.right() + 34.0;
        }
        if state.finished() {
            self.ending(ui, ink, pos2(x, mid), state);
            return;
        }
        if state.game.turn() == Some(Side::Person) && state.you.is_none() {
            let slot = 26.0;
            for i in 0..n {
                let sx = x + i as f32 * slot;
                ui.painter().line_segment([pos2(sx + 3.0, mid + 12.0), pos2(sx + slot - 3.0, mid + 12.0)], Stroke::new(1.6, ink.pen));
                if let Some(ch) = self.draft.chars().nth(i) {
                    ui.painter().text(pos2(sx + slot / 2.0, mid), egui::Align2::CENTER_CENTER, ch.to_string(), fonts::pen(&ctx, 24.0), ink.pen);
                }
            }
            x += slot * n as f32 + 14.0;
            if self.draft.len() == n {
                let at = Rect::from_min_size(pos2(x, mid - 14.0), vec2(80.0, 28.0));
                if pen_link(ui, at, "guess", &fonts::pen(&ctx, 18.0), ink.red, "Send the guess") {
                    self.press(state, Press::Send);
                }
            }
        } else if state.game.turn() == Some(Side::Person) {
            let words = format!("{} is thinking for you", state.you_name());
            ui.painter().text(pos2(x, mid), egui::Align2::LEFT_CENTER, words, fonts::pen(&ctx, 16.0), ink.reason);
        } else {
            let model = state.model_name();
            let words = if !state.game.has_code(Side::Model) { format!("{model} is choosing its code") } else { format!("{model} is thinking") };
            ui.painter().text(pos2(x, mid), egui::Align2::LEFT_CENTER, words, fonts::pen(&ctx, 16.0), ink.reason);
        }
        let width = Self::keypad_width(24.0);
        let keypad = Rect::from_min_max(pos2(foot.right() - 28.0 - width, mid - 12.0), pos2(foot.right() - 28.0, mid + 12.0));
        self.keypad(ui, ink, keypad, state, 24.0);
    }

    /// Who cracked it, both codes, and a new game.
    fn ending(&mut self, ui: &mut Ui, ink: &Ink, at: Pos2, state: &mut State) {
        let ctx = ui.ctx().clone();
        let model = state.model_name();
        let count = |side: Side| state.game.guesses().iter().filter(|g| g.side == side).count();
        let words = match state.game.outcome() {
            Some(Outcome::Won(Side::Person)) => format!("You cracked it in {}", count(Side::Person)),
            Some(Outcome::Won(Side::Model)) => format!("{model} cracked it in {}", count(Side::Model)),
            Some(Outcome::Draw) => "A draw".to_owned(),
            Some(Outcome::Resigned(Side::Model)) => format!("{model} resigned"),
            Some(Outcome::Resigned(Side::Person)) => "You resigned".to_owned(),
            None => "Stopped".to_owned(),
        };
        let r = ui.painter().text(at, egui::Align2::LEFT_CENTER, &words, fonts::pen(&ctx, 20.0), ink.red);
        let mut x = r.right() + 22.0;
        if let Some(code) = state.game.code(Side::Model) {
            let r = ui.painter().text(pos2(x, at.y), egui::Align2::LEFT_CENTER, "its code", fonts::chalk(&ctx, 14.0), ink.red);
            let c = ui.painter().text(pos2(r.right() + 8.0, at.y - 2.0), egui::Align2::LEFT_CENTER, spaced(&code.to_string()), fonts::pen(&ctx, 22.0), ink.pen);
            x = c.right() + 22.0;
        }
        let link = Rect::from_min_size(pos2(x, at.y - 14.0), vec2(100.0, 28.0));
        if pen_link(ui, link, "new game", &fonts::pen(&ctx, 18.0), ink.red, "New game") {
            self.start(state);
        }
    }

    fn start(&mut self, state: &mut State) {
        let first = match self.next_first {
            First::You => Side::Person,
            First::Model => Side::Model,
            First::Either if game_luck::coin() => Side::Person,
            First::Either => Side::Model,
        };
        state.new_game(self.next_digits, first);
    }

    // ---- the bar ----

    fn toolbar(&mut self, ui: &mut Ui, bar: Rect, ink: &Ink, state: &mut State) {
        let ctx = ui.ctx().clone();
        let live = !state.finished();
        let has_home = self.has_home;
        let (mut home, mut start, mut save) = (false, false, false);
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
        let you: Option<String> = state.you.is_some().then(|| state.you_name());
        let model = state.model_name();
        let status = match state.game.outcome() {
            Some(_) => String::new(),
            None if state.stopped => String::new(),
            None if !state.game.has_code(Side::Person) && you.is_some() => format!("{} · writing your code", state.you_name()),
            None if !state.game.has_code(Side::Person) => "write your code".to_owned(),
            None if !state.game.has_code(Side::Model) => format!("{model} · choosing its code"),
            None if state.game.turn() == Some(Side::Person) && you.is_some() => format!("{} · your turn", state.you_name()),
            None if state.game.turn() == Some(Side::Person) => "your turn".to_owned(),
            None => format!("{model} · its turn"),
        };
        let (mut next_first, mut next_digits) = (self.next_first, self.next_digits);
        let has_guesses = !state.game.guesses().is_empty();
        // The bar stands on the paper, as in the mockup: the toolbar's own band (the first two
        // shapes it paints: its ground and its line) is swapped for paper and the red line.
        let marker = ui.painter().add(Shape::Noop);
        Toolbar::new()
            .height(BAR)
            .title_bar(true)
            .add(Egui::new(|ui| {
                if has_home && ui.add(IconButton::new("home", "All games").role(ButtonRole::Quiet).size(ControlSize::Small)).clicked() {
                    home = true;
                }
            }))
            .add(Icon::new("notebook").size(18.0))
            .add(Spacer::fixed(Space::S8))
            .add(Text::new("Bulls and Cows").style(TextStyle::Label))
            .add(Spacer::fixed(if narrow { Space::S8 } else { Space::S16 }))
            .add(Egui::new(|ui| game_ui::seats(ui, "bulls_and_cows", "Bulls and Cows", seat.as_deref(), Some(you.as_deref()), narrow)))
            .add(Spacer::grow())
            .add(Egui::new(|ui| {
                // Handwriting on the page, not a control: painted. The foot says the same in words.
                if !status.is_empty() && !narrow {
                    let galley = ui.painter().layout_no_wrap(status.clone(), fonts::pen(&ctx, 17.0), ink.red);
                    let (_, rect) = ui.allocate_space(galley.size());
                    ui.painter().galley(rect.min, galley, ink.red);
                }
            }))
            .add(Spacer::fixed(Space::S12))
            .add(ToolButton::new("download", "Save the game").enabled(has_guesses).clicked(&mut save))
            .add(Egui::new(|ui| {
                let response = ui.add(ToolButton::new("flag", "End the game").enabled(live));
                let menu = Menu::new()
                    .item(MenuItem::new("End with no result").id("stop").icon("stop"))
                    .separator()
                    .item(MenuItem::new("Resign").id("resign").icon("flag").danger(true));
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
                // A narrow window keeps the plus alone, so both seats fit.
                let response = if narrow {
                    ui.add(IconButton::new("plus", "New game").role(ButtonRole::Secondary).size(ControlSize::Medium))
                } else {
                    ui.add(Button::secondary("New game").icon("plus").size(ControlSize::Medium))
                };
                Popover::new().width(300.0).label("New game").show(&response, |ui| {
                    Column::new()
                        .gap(Space::S12)
                        .padding(Space::S16)
                        .align(Align::Stretch)
                        .add(Text::new("Who guesses first").style(TextStyle::Caption))
                        .add(Segmented::new(&mut next_first).item(First::You, "You").item(First::Model, "The model").icon_item(First::Either, "dice", "Either"))
                        .add(Text::new("Digits in a code").style(TextStyle::Caption))
                        .add(Segmented::new(&mut next_digits).item(3, "3").item(4, "4").item(5, "5"))
                        .add(Spacer::fixed(Space::S4))
                        .add(Egui::new(|ui| {
                            let width = ui.available_width();
                            if ui.add(Button::new("Start").icon("play").min_width(width)).clicked() {
                                start = true;
                            }
                        }))
                        .show(ui);
                });
                if start {
                    overlay::close(ui.ctx(), benthic::overlay::popover_id(&response));
                }
            }))
            .add(Spacer::fixed(Space::S4))
            .show(ui, bar);
        ui.painter().set(egui::layers::ShapeIdx(marker.0 + 1), Shape::rect_filled(bar, 0.0, ink.paper));
        ui.painter().set(egui::layers::ShapeIdx(marker.0 + 2), Shape::Noop);
        self.go_home = home;
        self.sounds.muted = muted;
        self.next_first = next_first;
        self.next_digits = next_digits;
        if day != was_day {
            self.mode = if day { Mode::Light } else { Mode::Dark };
        }
        if save && let Err(why) = state.save_record() {
            Toasts::push(ui.ctx(), Toast::bad("Not saved").text(why));
        }
        if start {
            self.start(state);
        }
        match end.as_deref() {
            Some("stop") => {
                state.stop();
            }
            Some("resign") => overlay::open(ui.ctx(), resign_id()),
            _ => {}
        }
    }

    fn resign_dialog(&mut self, ui: &mut Ui, state: &mut State) {
        let line = format!("{} wins this game.", state.model_name());
        let answer = Dialog::new(resign_id()).icon("flag").title("Resign this game?").text(&line).danger(true).confirm("Resign").cancel("Keep playing").show(ui.ctx());
        game_ui::on_top(ui.ctx(), resign_id());
        if answer == Some(Reply::Confirm) {
            state.resign(Side::Person);
        }
    }
}

fn resign_id() -> Id {
    Id::unique("agon-bulls-resign")
}

/// The paper: its colour and its squares.
fn paper(ui: &Ui, rect: Rect, ink: &Ink) {
    let p = ui.painter();
    p.rect_filled(rect, 0.0, ink.paper);
    let stroke = Stroke::new(0.7, ink.grid);
    let mut x = rect.left() + SQUARE;
    while x < rect.right() {
        p.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], stroke);
        x += SQUARE;
    }
    let mut y = rect.top() + SQUARE;
    while y < rect.bottom() {
        p.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], stroke);
        y += SQUARE;
    }
}

/// "4 7 2 1": a code as written by hand, the digits apart.
fn spaced(text: &str) -> String {
    text.chars().map(String::from).collect::<Vec<_>>().join(" ")
}

/// A guess on its row: its number, its digits as far as written, and its answer's marks as far as
/// drawn (a filled green dot a bull, a ring a cow, a dash for none). A cracking guess is all green.
#[allow(clippy::too_many_arguments)]
fn draw_guess(ui: &Ui, ink: &Ink, row: Rect, number: usize, code: &Code, answer: Answer, written: (usize, usize), size: f32, n: usize) {
    let ctx = ui.ctx();
    let p = ui.painter();
    let cracked = answer.cracks(n) && written.1 > 0;
    let colour = if cracked { ink.green } else { ink.pen };
    let mid = row.center().y;
    // The guess's number, right-aligned in its own margin so two digits never touch the guess.
    let gutter = (size * 1.1).max(26.0);
    p.text(pos2(row.left() + gutter - 6.0, mid), egui::Align2::RIGHT_CENTER, format!("{number}."), fonts::pen(ctx, (size * 0.5).max(11.0)), ink.reason);
    let advance = size * 0.82;
    let x0 = row.left() + gutter;
    for (i, d) in code.digits().iter().take(written.0).enumerate() {
        p.text(pos2(x0 + i as f32 * advance, mid), egui::Align2::LEFT_CENTER, d.to_string(), fonts::pen(ctx, size), colour);
    }
    let r = size * 0.2;
    let mut cx = row.right() - r * 1.4;
    let drawn = written.1;
    let total = marks(answer);
    // Drawn from the left in order: the bulls, then the cows; laid out from the right.
    let shapes: Vec<bool> = if answer.bulls + answer.cows == 0 {
        Vec::new()
    } else {
        std::iter::repeat_n(true, usize::from(answer.bulls)).chain(std::iter::repeat_n(false, usize::from(answer.cows))).collect()
    };
    if shapes.is_empty() {
        if drawn > 0 {
            p.line_segment([pos2(cx - r * 2.2, mid), pos2(cx, mid)], Stroke::new(1.6, ink.pen));
        }
        return;
    }
    let positions: Vec<f32> = (0..total)
        .map(|i| {
            let x = cx;
            if i + 1 < total {
                cx -= r * 2.7;
            }
            x
        })
        .collect();
    for (i, bull) in shapes.iter().enumerate().take(drawn) {
        // The first drawn sits leftmost.
        let x = positions[total - 1 - i];
        if *bull {
            p.circle_filled(pos2(x, mid), r, ink.green);
        } else {
            p.circle_stroke(pos2(x, mid), r * 0.85, Stroke::new((r * 0.32).max(1.2), ink.pen));
        }
    }
}

/// A circle drawn round `rect` by hand, `t` of the way round.
fn hand_circle(ui: &Ui, rect: Rect, t: f32, colour: Color32) {
    let c = rect.center();
    let (rx, ry) = (rect.width() / 2.0, rect.height() / 2.0 + 4.0);
    let steps = 64;
    let last = ((steps as f32) * t.clamp(0.0, 1.0) * 1.06) as usize;
    let points: Vec<Pos2> = (0..=last.min(steps + 4))
        .map(|i| {
            let a = -2.3 + i as f32 / steps as f32 * std::f32::consts::TAU;
            // A hand's wobble, and an end that overshoots its start a little.
            let wobble = 1.0 + 0.02 * (a * 3.0).sin() + 0.01 * i as f32 / steps as f32;
            pos2(c.x + rx * wobble * a.cos(), c.y + ry * wobble * a.sin())
        })
        .collect();
    if points.len() > 1 {
        ui.painter().add(Shape::line(points, Stroke::new(2.0, colour)));
    }
}

/// Words written in pen that act as a button. True when clicked.
fn pen_link(ui: &mut Ui, at: Rect, words: &str, font: &FontId, colour: Color32, label: &str) -> bool {
    let response = ui.interact(at, Id::unique(("agon-bulls-link", label)), Sense::click());
    let label = label.to_owned();
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, &label));
    let r = ui.painter().text(pos2(at.left(), at.center().y), egui::Align2::LEFT_CENTER, words, font.clone(), colour);
    // A tick after the words, as a pen draws it.
    let h = font.size * 0.55;
    let (x, y) = (r.right() + h * 0.8, r.center().y + h * 0.05);
    let tick = vec![pos2(x, y), pos2(x + h * 0.35, y + h * 0.4), pos2(x + h * 1.05, y - h * 0.55)];
    ui.painter().add(Shape::line(tick, Stroke::new((font.size * 0.09).max(1.4), colour)));
    if response.hovered() {
        ui.painter().line_segment([pos2(r.left(), r.bottom()), pos2(x + h * 1.05, r.bottom())], Stroke::new(1.2, colour));
    }
    response.clicked()
}

/// A model's reason laid out `width` wide in at most `rows` lines, cut with "…" (the galley's
/// `elided` then says it was cut).
pub fn reason_job(text: &str, font: FontId, colour: Color32, width: f32, rows: usize) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), font, colour, width);
    job.wrap.max_rows = rows.max(1);
    job.wrap.overflow_character = Some('…');
    job
}

trait Soon {
    fn push_soon(why: String);
    fn take_soon() -> Option<String>;
}

thread_local! {
    static SOON: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// A refusal heard where no context is at hand, shown on the next frame.
impl Soon for Toasts {
    fn push_soon(why: String) {
        SOON.with(|s| *s.borrow_mut() = Some(why));
    }
    fn take_soon() -> Option<String> {
        SOON.with(|s| s.borrow_mut().take())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_wait_for_the_persons_turn() {
        let session = Session::new();
        let mut ui = BullsUi::new(session.clone(), Sounds::silent());
        let mut state = session.lock();
        state.new_game(4, Side::Model);
        for d in [9, 6, 3, 8] {
            ui.press(&mut state, Press::Digit(d));
        }
        assert!(ui.press(&mut state, Press::Send));
        assert!(state.game.has_code(Side::Person));
        // The model is choosing its code: keys are dropped, not kept.
        for d in [1, 2, 3, 4] {
            ui.press(&mut state, Press::Digit(d));
        }
        assert!(!ui.press(&mut state, Press::Send));
        assert!(state.game.guesses().is_empty());
        assert!(ui.draft.is_empty());
        state.model_move("code 4721", None).unwrap();
        // The model guesses first: still dropped.
        ui.press(&mut state, Press::Digit(1));
        assert!(ui.draft.is_empty());
        state.model_move("guess 0123", None).unwrap();
        // A digit twice is refused at the key.
        ui.press(&mut state, Press::Digit(5));
        ui.press(&mut state, Press::Digit(5));
        assert_eq!(ui.draft, "5");
        ui.press(&mut state, Press::Erase);
        for d in [1, 2, 3, 4] {
            ui.press(&mut state, Press::Digit(d));
        }
        assert!(ui.press(&mut state, Press::Send));
        assert_eq!(state.game.guesses().len(), 2);
    }
}
