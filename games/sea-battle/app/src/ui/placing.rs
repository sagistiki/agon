//! Laying out the fleet (look B, Sagi's pick 15.12): your waters large, the ships listed beside
//! them, a die for another layout and Ready under the list.

use egui::{Rect, Vec2, pos2, vec2};

const MARGIN: f32 = 28.0;
/// The list column's width.
pub const LIST: f32 = 232.0;
const GAP: f32 = 24.0;
/// The empty place their waters will take, under the board.
const UNDER: f32 = 64.0;
/// Room over the board for its name.
const LABEL: f32 = 30.0;
/// The die, two lines on what to do, and Ready, under the ships: gaps on the spacing scale.
const CONTROLS: f32 = 46.0 + 12.0 + 36.0 + 12.0 + 46.0;
/// From the last ship to the die.
const AFTER_ROWS: f32 = 24.0;
/// The list's name.
const LIST_LABEL: f32 = 28.0;
/// The controls under the board in a small window: a line, a gap, then the buttons.
const NARROW_CONTROLS: f32 = 18.0 + 8.0 + 40.0;

/// Where everything goes while the fleet is laid out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacingLayout {
    pub board: Rect,
    /// The list column (wide windows): the ships, then the controls at its foot.
    pub list: Option<Rect>,
    /// The ships' list, when it fits: each row's height, the gap, and how many columns (one
    /// with names; two, ships alone, where one would not fit).
    pub row: Option<(f32, f32, usize)>,
    /// The die and Ready.
    pub controls: Rect,
    /// The place their waters will take (wide windows).
    pub under: Option<Rect>,
}

/// The layout in `work` for a fleet of `ships`.
pub fn placing_layout(work: Rect, ships: usize) -> PlacingLayout {
    let wide_size = (work.width() - 2.0 * MARGIN - GAP - LIST)
        .min(work.height() - 2.0 * MARGIN - LABEL - 16.0 - UNDER)
        .min(640.0)
        .floor();
    if wide_size >= 300.0 {
        let size = wide_size;
        let left = (work.center().x - (size + GAP + LIST) / 2.0).max(work.left() + MARGIN).round();
        let top = (work.center().y - (LABEL + size + 16.0 + UNDER) / 2.0).max(work.top() + MARGIN).round();
        let board = Rect::from_min_size(pos2(left, top + LABEL), Vec2::splat(size));
        let list = Rect::from_min_size(pos2(board.right() + GAP, board.top()), vec2(LIST, size));
        let gap = 8.0;
        let room = size - LIST_LABEL - CONTROLS - AFTER_ROWS;
        let fit = |columns: usize| {
            let rows = ships.max(1).div_ceil(columns) as f32;
            (((room - (rows - 1.0) * gap) / rows).min(42.0).floor(), rows)
        };
        let row = [(1, 30.0), (2, 24.0)]
            .into_iter()
            .find_map(|(columns, least)| {
                let (height, _) = fit(columns);
                (height >= least).then_some((height, gap, columns))
            });
        // The controls follow the ships, as in the mockup.
        let controls_top = match row {
            Some((h, g, columns)) => {
                let rows = fit(columns).1;
                list.top() + LIST_LABEL + rows * h + (rows - 1.0) * g + AFTER_ROWS
            }
            None => list.top(),
        };
        let controls = Rect::from_min_size(pos2(list.left(), controls_top), vec2(LIST, CONTROLS));
        let under = Rect::from_min_size(pos2(board.left(), board.bottom() + 16.0), vec2(size, UNDER));
        return PlacingLayout {
            board,
            list: Some(list),
            row,
            controls,
            under: Some(under),
        };
    }
    let size = (work.width() - 2.0 * MARGIN)
        .min(work.height() - 2.0 * MARGIN - LABEL - 12.0 - NARROW_CONTROLS)
        .max(160.0)
        .floor();
    let top = (work.center().y - (LABEL + size + 12.0 + NARROW_CONTROLS) / 2.0).max(work.top() + MARGIN).round();
    let board = Rect::from_min_size(pos2((work.center().x - size / 2.0).round(), top + LABEL), Vec2::splat(size));
    let controls = Rect::from_min_size(pos2(board.left(), board.bottom() + 12.0), vec2(size, NARROW_CONTROLS));
    PlacingLayout { board, list: None, row: None, controls, under: None }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn work(w: f32, h: f32) -> Rect {
        Rect::from_min_size(pos2(0.0, 52.0), vec2(w, h))
    }

    #[test]
    fn the_board_and_the_list_fit_side_by_side() {
        // The window at 1120 x 760 and at 1440 x 900, less the bar and the players' panel.
        for area in [work(792.0, 708.0), work(1112.0, 848.0)] {
            for ships in [5, 10] {
                let l = placing_layout(area, ships);
                let list = l.list.expect("a list beside the board");
                let under = l.under.expect("their place under the board");
                for (name, r) in [("board", l.board), ("list", list), ("under", under), ("controls", l.controls)] {
                    assert!(area.contains_rect(r), "{name} {r:?} outside {area:?} ({ships} ships)");
                }
                assert!(!l.board.intersects(list) && !l.board.intersects(under));
                assert!(list.contains_rect(l.controls));
                let (row, gap, columns) = l.row.expect("the ships listed");
                assert!((24.0..=42.0).contains(&row), "{row} ({ships} ships)");
                let lines = ships.div_ceil(columns) as f32;
                let rows = 28.0 + lines * row + (lines - 1.0) * gap;
                assert!(list.top() + rows <= l.controls.top(), "the rows run into the controls ({ships} ships)");
                assert!(l.board.width() >= 400.0, "a large board: {}", l.board.width());
            }
        }
    }

    #[test]
    fn a_small_window_puts_the_controls_under_the_board() {
        let area = work(432.0, 508.0);
        let l = placing_layout(area, 5);
        assert!(l.list.is_none() && l.under.is_none());
        assert!(area.contains_rect(l.board) && area.contains_rect(l.controls), "{l:?}");
        assert!(l.controls.top() >= l.board.bottom());
        assert!(l.board.width() >= 300.0);
    }

    #[test]
    fn a_short_window_lists_the_ships_in_two_columns() {
        // 760 x 560 with no players' panel: wide enough for the list, too short for five rows.
        let l = placing_layout(work(752.0, 500.0), 5);
        let (row, _, columns) = l.row.expect("the ships still listed");
        assert_eq!(columns, 2);
        assert!(row >= 24.0);
        assert!(l.list.unwrap().contains_rect(l.controls));
    }
}

// ---- the view ----

use benthic::icon::Icon;
use benthic::surface::{Role, floating, surface};
use benthic::text::{Text, TextStyle};
use benthic::theme::Look;
use benthic::widgets::{Button, ButtonRole, ControlSize, IconButton};
use egui::{Color32, Id, Key, Pos2, Sense, Stroke, StrokeKind, Ui, UiBuilder, WidgetInfo};
use game_sound::Sound;
use sea_battle_core::{Ship, Square, Waters};

use super::{Lifted, SeaBattleUi, put};
use crate::picture::{self, FRAME, Hull, OUTER, STEEL};
use crate::session::State;

/// Seconds the board takes to slide to its place once the person is ready.
pub const SLIDE: f64 = 0.45;

const PICKED: Color32 = Color32::from_rgb(127, 196, 255);

fn good(night: f32) -> Color32 {
    if night >= 0.5 { Color32::from_rgb(0x5e, 0xd0, 0x8e) } else { Color32::from_rgb(0x2f, 0x9a, 0x5c) }
}

/// "carrier" as a list shows it: "Carrier".
fn title(name: &str) -> String {
    let mut chars = name.chars();
    chars.next().map(|c| c.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default()
}

fn load(ui: &Ui, pixmap: tiny_skia::Pixmap, name: &str) -> egui::TextureHandle {
    let image = egui::ColorImage::from_rgba_premultiplied([pixmap.width() as usize, pixmap.height() as usize], pixmap.data());
    ui.ctx().load_texture(name, image, egui::TextureOptions::LINEAR)
}

impl SeaBattleUi {
    /// Picks a ship, as a click would (a test hook as well).
    pub fn pick(&mut self, index: Option<usize>) {
        self.picked = index;
    }

    /// Turns ship `index` of the person's fleet, if it can turn.
    fn turn_ship(&mut self, state: &mut State, index: usize) {
        let waters = state.game.waters(state.person).clone();
        if index >= waters.ships.len() {
            return;
        }
        match Self::turned(&waters, index) {
            Some(ship) => {
                state.move_ship(index, ship);
                self.sounds.play(Sound::Move);
            }
            None => self.sounds.play(Sound::Illegal),
        }
    }

    pub(super) fn placing_view(&mut self, ui: &mut Ui, look: &Look, work: Rect, state: &mut State) {
        let t = look.tokens;
        // Hints on the sea's darker ground: a little stronger than muted, to stay readable.
        let hint = benthic::palette::mix(t.muted, t.text, 0.3);
        ui.painter().rect_filled(work, 0.0, super::sea_bg(look));
        // Flat while laying out: the 3D view, if chosen, rises again once the fleet is ready.
        ui.ctx().animate_value_with_time(Id::unique("agon-sea-depth"), 0.0, 0.0);
        let me = state.person;
        let layout = placing_layout(work, state.game.waters(me).ships.len());
        let board = layout.board;
        let unit = board.width() / OUTER;
        let at = |p: Pos2| ((p.x - board.left()) / unit - FRAME, (p.y - board.top()) / unit - FRAME);
        let square_at = |p: Pos2| {
            let (u, v) = at(p);
            ((0.0..10.0).contains(&u) && (0.0..10.0).contains(&v)).then(|| Square::new(u as u8, v as u8))
        };
        let square = |col: f32, row: f32| {
            Rect::from_min_size(board.min + vec2((FRAME + col) * unit, (FRAME + row) * unit), Vec2::splat(unit))
        };
        let ship_rect = |ship: &Ship| {
            let squares = ship.squares();
            let (first, last) = (squares[0], squares[squares.len() - 1]);
            square(f32::from(first.col), f32::from(first.row)).union(square(f32::from(last.col), f32::from(last.row)))
        };

        put(
            ui,
            Rect::from_min_size(board.min - vec2(0.0, 26.0), vec2(board.width(), 20.0)),
            Text::new("Your fleet").style(TextStyle::Label),
        );

        // While a model lays the fleet out for the person, the board only shows it.
        let hands = state.you.is_none();
        if !hands {
            self.picked = None;
            self.lifted = None;
        }

        // Keys: R turns the picked ship, Esc lets it go.
        let (turn_key, escape) = ui.input(|i| (i.key_pressed(Key::R), i.key_pressed(Key::Escape)));
        if escape {
            self.picked = None;
        }
        if turn_key && let Some(index) = self.picked {
            self.turn_ship(state, index);
        }

        let sense = if hands { Sense::click_and_drag() } else { Sense::hover() };
        let response = ui.interact(board, Id::unique("agon-sea-laying-out"), sense);
        response.widget_info(|| {
            WidgetInfo::labeled(egui::Role::Image, true, "Your fleet: click a ship to pick it, drag it to move it")
        });
        let waters = state.game.waters(me).clone();
        if response.drag_started()
            && let Some(p) = response.interact_pointer_pos()
            && let Some(index) = square_at(p).and_then(|sq| waters.ship_at(sq))
        {
            let ship = waters.ships[index];
            let (u, v) = at(p);
            self.lifted = Some(Lifted { index, grip: (u - f32::from(ship.at.col), v - f32::from(ship.at.row)) });
            self.picked = Some(index);
        }

        // The board, without the ship being carried.
        let hidden = self.lifted.map(|l| l.index);
        let px = (board.width() * ui.ctx().pixels_per_point()).round().clamp(64.0, 4096.0) as u32;
        let key = (state.version, px, hidden);
        if self.placing_picture.as_ref().is_none_or(|(k, _)| *k != key) {
            let drawn = picture::draw(
                &waters,
                &picture::Board {
                    owner: true,
                    last: None,
                    hidden: Vec::new(),
                    hidden_ships: hidden.into_iter().collect(),
                    reveal: false,
                },
                px,
            );
            self.placing_picture = Some((key, load(ui, drawn, "agon-sea-laying-out")));
        }
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        if let Some((_, texture)) = &self.placing_picture {
            ui.painter().image(texture.id(), board, uv, Color32::WHITE);
        }

        // The picked ship, framed.
        if let Some(index) = self.picked.filter(|i| Some(*i) != hidden && *i < waters.ships.len()) {
            let r = ship_rect(&waters.ships[index]).shrink(unit * 0.04);
            let round = unit * 0.32;
            ui.painter().rect_filled(r, round, Color32::from_rgba_unmultiplied(127, 196, 255, 40));
            ui.painter().rect_stroke(r, round, Stroke::new((unit * 0.07).max(2.0), PICKED), StrokeKind::Outside);
        }

        // The ship being carried: where it would lie, and the ship itself under the pointer.
        if let Some(lifted) = self.lifted
            && lifted.index < waters.ships.len()
            && let Some(p) = ui.input(|i| i.pointer.interact_pos())
        {
            let (u, v) = at(p);
            let old = waters.ships[lifted.index];
            let (cu, cv) = (u - lifted.grip.0, v - lifted.grip.1);
            let ship = Ship { at: Square::new(cu.round().clamp(0.0, 9.0) as u8, cv.round().clamp(0.0, 9.0) as u8), ..old };
            let others: Vec<Ship> = waters.ships.iter().enumerate().filter(|(j, _)| *j != lifted.index).map(|(_, s)| *s).collect();
            let fits = Waters::allowed_among(waters.fleet, &others, &ship);
            let (fill, edge) = if fits {
                (Color32::from_rgba_unmultiplied(63, 174, 106, 107), Color32::from_rgb(127, 224, 164))
            } else {
                (Color32::from_rgba_unmultiplied(214, 76, 76, 115), Color32::from_rgb(255, 154, 154))
            };
            for i in 0..old.kind.len() {
                let (c, r) = if ship.down { (ship.at.col, ship.at.row + i) } else { (ship.at.col + i, ship.at.row) };
                if c < 10 && r < 10 {
                    let cell = square(f32::from(c), f32::from(r)).shrink(unit * 0.05);
                    ui.painter().rect(cell, unit * 0.1, fill, Stroke::new(1.5, edge), StrokeKind::Inside);
                }
            }
            let layer_key = (lifted.index, px, state.version);
            if self.carried.as_ref().is_none_or(|(k, _)| *k != layer_key) {
                let drawn = picture::ship_layer(&waters, lifted.index, Hull::Afloat, px);
                self.carried = Some((layer_key, load(ui, drawn, "agon-sea-carried")));
            }
            if let Some((_, texture)) = &self.carried {
                let offset = vec2((cu - f32::from(old.at.col)) * unit, (cv - f32::from(old.at.row)) * unit);
                ui.painter().image(texture.id(), board.translate(offset), uv, Color32::from_white_alpha(235));
            }
            if response.drag_stopped() {
                if fits && state.move_ship(lifted.index, ship) {
                    self.sounds.play(Sound::Move);
                } else {
                    self.sounds.play(Sound::Illegal);
                }
                self.lifted = None;
            }
            ui.ctx().request_repaint();
        }
        if !response.dragged() && !response.drag_stopped() {
            self.lifted = None;
        }
        if response.clicked() && let Some(p) = response.interact_pointer_pos() {
            self.picked = square_at(p).and_then(|sq| waters.ship_at(sq));
        }

        // A small button over the picked ship turns it.
        let waters = state.game.waters(me).clone();
        if let Some(index) = self.picked.filter(|i| self.lifted.is_none() && *i < waters.ships.len()) {
            let ship = waters.ships[index];
            let r = ship_rect(&ship);
            let size = vec2(44.0, 32.0);
            let y = if ship.at.row > 0 { r.top() - 6.0 - size.y / 2.0 } else { r.bottom() + 6.0 + size.y / 2.0 };
            let pill = Rect::from_center_size(pos2(r.center().x, y), size);
            floating(ui, look, pill, 16.0, Role::Surface, 0.6);
            let turn = IconButton::new("rotate-cw", "Turn the ship (R)").role(ButtonRole::Quiet).size(ControlSize::Small);
            if put(ui, Rect::from_center_size(pill.center(), vec2(32.0, 28.0)), turn).clicked() {
                self.turn_ship(state, index);
            }
        }

        let (mut roll, mut ready) = (false, false);
        // The ships, listed: click one to pick it.
        if let (Some(list), Some((row, gap, columns))) = (layout.list, layout.row) {
            put(ui, Rect::from_min_size(list.min, vec2(LIST, 20.0)), Text::new("Ships").style(TextStyle::Label));
            let width = (LIST - gap * (columns as f32 - 1.0)) / columns as f32;
            for (i, ship) in waters.ships.iter().enumerate() {
                let (col, line) = ((i % columns) as f32, (i / columns) as f32);
                let r = Rect::from_min_size(
                    pos2(list.left() + col * (width + gap), list.top() + LIST_LABEL + line * (row + gap)),
                    vec2(width, row),
                );
                let name = title(ship.kind.name());
                let response = ui.interact(r, Id::unique(("agon-sea-ship-row", i)), if hands { Sense::click() } else { Sense::hover() });
                let label = format!("{name}, {} squares", ship.kind.len());
                response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, &label));
                let picked = self.picked == Some(i);
                let round = (row * 0.3).min(12.0);
                let fill = surface(ui, look, r, round, Role::Surface, if picked { 0.5 } else { 0.25 }).fill;
                if picked {
                    ui.painter().rect(r, round, benthic::palette::mix(fill, t.accent, 0.14), Stroke::new(1.6, t.accent), StrokeKind::Inside);
                } else if response.hovered() {
                    ui.painter().rect_stroke(r, round, Stroke::new(1.0, t.line), StrokeKind::Inside);
                }
                let block = (row * 0.3).clamp(7.0, 12.0);
                for k in 0..ship.kind.len() {
                    let b = Rect::from_min_size(pos2(r.left() + 12.0 + f32::from(k) * (block + 2.0), r.center().y - block / 2.0), Vec2::splat(block));
                    ui.painter().rect_filled(b, 3.0, Color32::from_rgb(STEEL[0], STEEL[1], STEEL[2]));
                }
                if columns == 1 {
                    let words = Rect::from_min_max(pos2(r.left() + 96.0, r.top()), pos2(r.right() - 30.0, r.bottom()));
                    put(ui, words.shrink2(vec2(0.0, (row - 18.0).max(0.0) / 2.0)), Text::new(&name).style(TextStyle::Label));
                }
                Icon::new("check").size(14.0).paint(ui, Rect::from_center_size(pos2(r.right() - 18.0, r.center().y), Vec2::splat(14.0)), good(look.night));
                if response.clicked() {
                    self.picked = Some(i);
                }
            }
        }

        // The die, what to do, and Ready.
        let c = layout.controls;
        if layout.list.is_some() {
            roll |= put(ui, Rect::from_min_size(c.min, vec2(LIST, 46.0)), Button::secondary("Roll a layout").icon("dice").size(ControlSize::Large).min_width(LIST).enabled(hands)).clicked();
            for (k, line) in ["R turns the picked ship", "Drag a ship to move it"].into_iter().enumerate() {
                let at = Rect::from_min_size(pos2(c.left(), c.top() + 58.0 + k as f32 * 18.0), vec2(LIST, 18.0));
                put(ui, at, Text::new(line).style(TextStyle::Caption).colour(hint));
            }
            ready |= put(ui, Rect::from_min_size(pos2(c.left(), c.top() + 106.0), vec2(LIST, 46.0)), Button::new("Ready").icon("check").size(ControlSize::Large).min_width(LIST).enabled(hands)).clicked();
        } else {
            put(
                ui,
                Rect::from_min_size(c.min, vec2(c.width(), 18.0)),
                Text::new("Click a ship, R turns it, drag to move it").style(TextStyle::Caption).colour(hint),
            );
            let row = Rect::from_min_size(pos2(c.left(), c.top() + 26.0), vec2(c.width(), 40.0));
            roll |= put(ui, Rect::from_min_size(row.min, vec2(140.0, 40.0)), Button::secondary("Roll").icon("dice").size(ControlSize::Medium).enabled(hands)).clicked();
            let width = (c.width() - 152.0).max(96.0);
            ready |= put(ui, Rect::from_min_size(pos2(row.right() - width, row.top()), vec2(width, 40.0)), Button::new("Ready").icon("check").size(ControlSize::Medium).min_width(width).enabled(hands)).clicked();
        }

        // Where their waters will be.
        if let Some(under) = layout.under {
            ui.painter().rect_filled(under, 14.0, t.well);
            let line = Rect::from_center_size(under.center(), vec2(under.width(), 18.0));
            let mut child = ui.new_child(UiBuilder::new().max_rect(line).layout(egui::Layout::top_down(egui::Align::Center)));
            child.add(Text::new("Their waters appear when you are ready").style(TextStyle::Caption).colour(hint));
        }

        if roll && state.shuffle() {
            self.picked = None;
            self.sounds.play(Sound::Move);
        }
        if ready && state.ready() {
            self.picked = None;
            self.slide = Some((ui.input(|i| i.time), board));
        }
    }
}
