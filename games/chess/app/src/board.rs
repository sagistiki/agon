//! The board: its squares, the pieces on them, what is lit (the last move, the chosen piece
//! and where it may go, a king in check), moving pieces by click or by drag, the choice of
//! a promotion, and the glide of a piece that was moved.

use std::collections::HashMap;

use benthic::palette::mix;
use benthic::surface::{Role, floating};
use benthic::text::TextStyle;
use benthic::theme::Look;
use chess_core::{Move, Piece, PieceKind, Square};
use egui::{
    Align2, Color32, ColorImage, CornerRadius, Id, Pos2, Rect, Sense, Stroke, TextureHandle,
    TextureOptions, Ui, Vec2, WidgetInfo, pos2, vec2,
};

use crate::pieces;
use crate::session::{MoveFacts, State};

/// The piece pictures, rasterised once per size.
#[derive(Default)]
pub struct PieceTextures {
    size: u32,
    made: HashMap<Piece, TextureHandle>,
    /// Small pictures for the panel, by piece and whether they stand on a dark ground.
    small: HashMap<(Piece, bool), TextureHandle>,
}

impl PieceTextures {
    /// The picture of a piece for squares `points` wide.
    pub fn get(&mut self, ui: &Ui, piece: Piece, points: f32) -> &TextureHandle {
        // In steps of 8 pixels, so a window being resized does not redraw every piece at
        // every width.
        let pixels = (points * ui.ctx().pixels_per_point()).max(16.0);
        let size = ((pixels / 8.0).ceil() as u32 * 8).min(512);
        if size != self.size {
            self.made.clear();
            self.size = size;
        }
        self.made.entry(piece).or_insert_with(|| {
            let pixmap = pieces::render(piece, size);
            let image = ColorImage::from_rgba_premultiplied(
                [size as usize, size as usize],
                pixmap.data(),
            );
            ui.ctx().load_texture(
                format!("piece-{}-{size}", piece.fen_char()),
                image,
                TextureOptions::LINEAR,
            )
        })
    }
}

impl PieceTextures {
    fn small(&mut self, ui: &Ui, piece: Piece, on_dark: bool) -> &TextureHandle {
        self.small.entry((piece, on_dark)).or_insert_with(|| {
            let material = if on_dark && piece.color == chess_core::Color::Black {
                pieces::INK_ON_DARK
            } else {
                pieces::material(piece.color)
            };
            let pixmap = pieces::render_in(piece.kind, material, 72);
            let image = ColorImage::from_rgba_premultiplied([72, 72], pixmap.data());
            ui.ctx().load_texture(
                format!("small-{}-{on_dark}", piece.fen_char()),
                image,
                TextureOptions::LINEAR,
            )
        })
    }
}

/// How long a piece takes to cross the board, in seconds: quick and crisp.
pub mod pace {
    /// A move made by a click: the person already knows where it goes.
    pub const OWN: f32 = 0.14;
    /// A move made by the other side: a touch longer, to be followed.
    pub const THEIRS: f32 = 0.22;
    pub const BACK: f32 = 0.14;
}

/// A piece on its way to a square.
struct Glide {
    to: Square,
    /// Where it came from, in files and ranks.
    from: (f32, f32),
    started: f64,
    seconds: f32,
}

impl Glide {
    /// How far along, 0 to 1 (not eased).
    fn t(&self, now: f64) -> f32 {
        if self.seconds <= 0.0 {
            1.0
        } else {
            ((now - self.started) / f64::from(self.seconds)).clamp(0.0, 1.0) as f32
        }
    }
}

/// A piece leaving the board (taken) or coming back onto it (a take-back).
struct Fade {
    piece: Piece,
    at: Square,
    started: f64,
    /// It waits this long first (a taken piece stays until the taker is on it).
    delay: f32,
    seconds: f32,
    coming: bool,
}

impl Fade {
    /// How much of it shows, 0 to 1.
    fn shown(&self, now: f64) -> f32 {
        let k = if self.seconds <= 0.0 {
            1.0
        } else {
            ((now - self.started - f64::from(self.delay)) / f64::from(self.seconds)).clamp(0.0, 1.0)
                as f32
        };
        if self.coming { k } else { 1.0 - k }
    }

    fn over(&self, now: f64) -> bool {
        now - self.started >= f64::from(self.delay + self.seconds)
    }
}

/// What the person did on the board this frame.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum BoardAction {
    /// A move to try.
    Move {
        from: Square,
        to: Square,
        promotion: Option<PieceKind>,
    },
    /// A piece put where it cannot go.
    Refused,
}

#[derive(Default)]
pub struct BoardView {
    textures: PieceTextures,
    pub selected: Option<Square>,
    dragging: Option<Square>,
    /// A pawn waiting for the choice of what it becomes.
    pub promotion: Option<(Square, Square)>,
    glides: Vec<Glide>,
    fades: Vec<Fade>,
    /// The last move was dropped by hand: the piece is already there, nothing glides.
    dropped: bool,
}

const UV: Rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));

/// The colours of the squares: light, dark. The same maple and walnut as the 3D board.
pub fn square_colours(look: &Look) -> (Color32, Color32) {
    let wood = crate::set3d::Palette::WOOD;
    let colour = |c: [f32; 3]| {
        Color32::from_rgb(
            (c[0] * 255.0).round() as u8,
            (c[1] * 255.0).round() as u8,
            (c[2] * 255.0).round() as u8,
        )
    };
    // A touch dimmer by night, so the board does not glare beside a dark page.
    let dim = 0.08 * look.night;
    (
        mix(colour(wood.light_square), Color32::BLACK, dim),
        mix(colour(wood.dark_square), Color32::BLACK, dim),
    )
}

fn with_alpha(colour: Color32, alpha: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(colour.r(), colour.g(), colour.b(), (alpha * 255.0) as u8)
}

impl BoardView {
    /// Lets go of a chosen piece (the game ended under it).
    pub fn reset_choice(&mut self) {
        self.selected = None;
        self.dragging = None;
        self.promotion = None;
    }

    /// Forgets what was chosen (a new game, a move taken back).
    pub fn reset(&mut self) {
        self.selected = None;
        self.dragging = None;
        self.promotion = None;
        self.glides.clear();
        self.fades.clear();
    }

    /// Something is still moving.
    pub fn is_moving(&self, now: f64) -> bool {
        self.glides.iter().any(|g| g.t(now) < 1.0) || self.fades.iter().any(|f| !f.over(now))
    }

    fn glide(&mut self, from: Square, to: Square, now: f64, seconds: f32) {
        self.glides.retain(|g| g.to != to);
        self.glides.push(Glide {
            to,
            from: (f32::from(from.file()), f32::from(from.rank())),
            started: now,
            seconds,
        });
    }

    /// Moves taken back, the last first: each piece glides back, a taken piece comes back.
    pub fn took_back(&mut self, undone: &[MoveFacts], now: f64, seconds: f32) {
        self.reset_choice();
        self.glides.clear();
        self.fades.clear();
        for facts in undone {
            self.glide(facts.mv.to, facts.mv.from, now, seconds);
            if facts.castle {
                let rank = facts.mv.to.rank();
                let (rook_from, rook_to) = if facts.mv.to.file() == 6 { (7, 5) } else { (0, 3) };
                self.glide(Square::new(rook_to, rank), Square::new(rook_from, rank), now, seconds);
            }
            if let Some((piece, at)) = facts.captured {
                self.fades.push(Fade {
                    piece,
                    at,
                    started: now,
                    delay: seconds * 0.35,
                    seconds: seconds * 0.65,
                    coming: true,
                });
            }
        }
    }

    /// A move was made: its piece (and a castling rook) glide to their squares and a taken
    /// piece fades as the taker comes down on it. `seconds` is the glide's length.
    pub fn moved(&mut self, facts: &MoveFacts, now: f64, seconds: f32) {
        self.selected = None;
        self.promotion = None;
        // Dropped by hand: the piece is already there; only what it took leaves.
        let dropped = std::mem::take(&mut self.dropped) && !facts.by_model;
        if !dropped {
            self.glide(facts.mv.from, facts.mv.to, now, seconds);
            if facts.castle {
                let rank = facts.mv.to.rank();
                let (rook_from, rook_to) = if facts.mv.to.file() == 6 { (7, 5) } else { (0, 3) };
                self.glide(Square::new(rook_from, rank), Square::new(rook_to, rank), now, seconds);
            }
        }
        if let Some((piece, at)) = facts.captured {
            self.fades.retain(|f| f.at != at);
            let delay = if dropped { 0.0 } else { seconds * 0.55 };
            self.fades.push(Fade {
                piece,
                at,
                started: now,
                delay,
                seconds: (seconds * 0.6).max(if seconds > 0.0 { 0.08 } else { 0.0 }),
                coming: false,
            });
        }
    }

    /// Draws the board in `rect` (a square) and returns what the person did.
    /// `white_below` puts White's side at the bottom.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        look: &Look,
        rect: Rect,
        state: &State,
        white_below: bool,
        covered: Option<Rect>,
    ) -> Option<BoardAction> {
        let position = state.game.position();
        let side = rect.width() / 8.0;
        let now = ui.input(|i| i.time);
        let may_move = state.board_may_move() && self.promotion.is_none();
        let turn = position.turn;
        let mut action = None;

        let cell = |sq: Square| -> Rect {
            let (col, row) = if white_below {
                (sq.file(), 7 - sq.rank())
            } else {
                (7 - sq.file(), sq.rank())
            };
            Rect::from_min_size(
                pos2(rect.left() + col as f32 * side, rect.top() + row as f32 * side),
                Vec2::splat(side),
            )
        };
        let square_at = |pos: Pos2| -> Option<Square> {
            if !rect.contains(pos) {
                return None;
            }
            let col = (((pos.x - rect.left()) / side) as i8).clamp(0, 7);
            let row = (((pos.y - rect.top()) / side) as i8).clamp(0, 7);
            if white_below {
                Square::at(col, 7 - row)
            } else {
                Square::at(7 - col, row)
            }
        };

        // ---- the squares ----
        let (light, dark) = square_colours(look);
        let radius = (side * 0.16).clamp(4.0, 14.0) as u8;
        let painter = ui.painter().clone();
        for sq in Square::all() {
            let r = cell(sq);
            let corner = |x: bool, y: bool| if x && y { radius } else { 0 };
            let (left, right) = (r.left() <= rect.left() + 0.5, r.right() >= rect.right() - 0.5);
            let (top, bottom) = (r.top() <= rect.top() + 0.5, r.bottom() >= rect.bottom() - 0.5);
            let corners = CornerRadius {
                nw: corner(left, top),
                ne: corner(right, top),
                sw: corner(left, bottom),
                se: corner(right, bottom),
            };
            painter.rect_filled(r, corners, if sq.is_light() { light } else { dark });
        }

        // The last move, in a warm wash on both its squares.
        let warm = benthic::palette::Scheme::YELLOW.colour();
        if let Some(last) = state.game.last_move() {
            for sq in [last.mv.from, last.mv.to] {
                painter.rect_filled(cell(sq), 0.0, with_alpha(warm, 0.42));
            }
        }
        // A king in check, in a soft red glow.
        if !state.finished() || state.game.outcome().is_some_and(|o| o.winner().is_some()) {
            if position.in_check(turn)
                && let Some(king) = position.king_square(turn)
            {
                let centre = cell(king).center();
                let red = Color32::from_rgb(0xee, 0x60, 0x55);
                for (scale, alpha) in [(0.52, 0.20), (0.44, 0.24), (0.36, 0.30), (0.27, 0.34)] {
                    painter.circle_filled(centre, side * scale, with_alpha(red, alpha));
                }
            }
        }

        // ---- the chosen piece and where it may go ----
        let targets: Vec<Move> = match self.selected {
            Some(from) if may_move => state.game.legal_moves_from(from),
            _ => Vec::new(),
        };
        let ink = Color32::from_rgb(0x1e, 0x22, 0x2c);
        if let Some(from) = self.selected.filter(|_| may_move) {
            painter.rect_filled(cell(from), 0.0, with_alpha(look.tokens.accent, 0.45));
        }
        let hover = ui.input(|i| i.pointer.interact_pos()).and_then(square_at);
        let mut seen = [false; 64];
        for mv in &targets {
            if std::mem::replace(&mut seen[mv.to.index()], true) {
                continue;
            }
            let r = cell(mv.to);
            let strong = if hover == Some(mv.to) { 1.6 } else { 1.0 };
            if position.piece_at(mv.to).is_some() || mv.is_capture() {
                painter.circle_stroke(
                    r.center(),
                    side * 0.43,
                    Stroke::new(side * 0.075, with_alpha(ink, 0.22 * strong)),
                );
            } else {
                painter.circle_filled(r.center(), side * 0.155, with_alpha(ink, 0.20 * strong));
            }
        }

        // ---- coordinates, inside the edge squares ----
        let font = egui::FontId::new(
            (side * 0.17).clamp(9.0, 13.0),
            TextStyle::Label.font_id().family,
        );
        for i in 0..8u8 {
            // Files along the bottom row, ranks down the left column, as they stand now.
            let file_sq = Square::new(if white_below { i } else { 7 - i }, if white_below { 0 } else { 7 });
            let rank_sq = Square::new(if white_below { 0 } else { 7 }, i);
            // In the other squares' colour: deeper on a light square, paler on a dark one.
            let tint = |sq: Square| {
                if sq.is_light() {
                    mix(dark, ink, 0.3)
                } else {
                    mix(light, Color32::WHITE, 0.35)
                }
            };
            painter.text(
                cell(file_sq).right_bottom() - vec2(side * 0.07, side * 0.04),
                Align2::RIGHT_BOTTOM,
                file_sq.file_char(),
                font.clone(),
                tint(file_sq),
            );
            painter.text(
                cell(rank_sq).left_top() + vec2(side * 0.07, side * 0.05),
                Align2::LEFT_TOP,
                rank_sq.rank_char(),
                font.clone(),
                tint(rank_sq),
            );
        }

        // ---- the squares as controls: click to choose and to move, or drag ----
        let board_id = Id::unique("mcp-chess-board");
        for sq in Square::all() {
            let r = cell(sq);
            // Under a card that lies over the board there is nothing to press.
            if covered.is_some_and(|card| card.intersects(r)) {
                continue;
            }
            let piece = position.piece_at(sq);
            let response = ui.interact(r, board_id.with(sq.0), Sense::click_and_drag());
            let name = match piece {
                Some(p) => format!("{sq}, {} {}", p.color.name(), p.kind.name()),
                None => format!("{sq}"),
            };
            let chosen = self.selected == Some(sq);
            response.widget_info(|| WidgetInfo::selected(egui::Role::Button, true, chosen, &name));
            if !may_move {
                continue;
            }
            let own = piece.is_some_and(|p| p.color == turn);
            if response.drag_started() && own {
                self.selected = Some(sq);
                self.dragging = Some(sq);
            }
            if response.clicked() {
                match self.selected {
                    Some(from) if from != sq && targets.iter().any(|mv| mv.to == sq) => {
                        action = self.aim(&targets, from, sq, false);
                    }
                    Some(from) if from == sq => self.selected = None,
                    _ if own => self.selected = Some(sq),
                    Some(_) => {
                        self.selected = None;
                        action = Some(BoardAction::Refused);
                    }
                    None => {}
                }
            }
        }
        // A drag ends where the pointer is let go.
        if let Some(from) = self.dragging {
            let released = ui.input(|i| i.pointer.any_released() || !i.pointer.any_down());
            if released {
                self.dragging = None;
                let drop = ui
                    .input(|i| i.pointer.interact_pos())
                    .and_then(square_at);
                match drop {
                    Some(to) if to == from => {}
                    Some(to) if may_move && targets.iter().any(|mv| mv.to == to) => {
                        action = self.aim(&targets, from, to, true);
                    }
                    _ => {
                        self.selected = None;
                        action = Some(BoardAction::Refused);
                    }
                }
            }
        }

        // ---- the pieces ----
        self.glides.retain(|g| g.t(now) < 1.0);
        self.fades.retain(|f| !f.over(now));
        let mut lifted: Option<(Piece, Pos2)> = None;
        let mut gliding: Vec<(Piece, Rect)> = Vec::new();
        // Pieces leaving the board, under everything (the taker comes down on them).
        for fade in self.fades.iter().filter(|f| !f.coming) {
            let shown = fade.shown(now);
            let r = Rect::from_center_size(cell(fade.at).center(), Vec2::splat(side * (0.7 + 0.3 * shown)));
            let texture = self.textures.get(ui, fade.piece, side);
            painter.image(texture.id(), r, UV, Color32::from_white_alpha((shown * 255.0) as u8));
            ui.ctx().request_repaint();
        }
        for (sq, piece) in position.pieces() {
            // A pawn being promoted is shown on its new square by the picker.
            if self.promotion.is_some_and(|(from, _)| from == sq) {
                continue;
            }
            if self.dragging == Some(sq)
                && let Some(pointer) = ui.input(|i| i.pointer.interact_pos())
            {
                lifted = Some((piece, pointer));
                continue;
            }
            let mut r = cell(sq);
            let mut tint = Color32::WHITE;
            if let Some(fade) = self.fades.iter().find(|f| f.coming && f.at == sq) {
                // Coming back onto the board after a take-back.
                let shown = fade.shown(now);
                r = Rect::from_center_size(r.center(), Vec2::splat(side * (0.7 + 0.3 * shown)));
                tint = Color32::from_white_alpha((shown * 255.0) as u8);
                ui.ctx().request_repaint();
            }
            if let Some(glide) = self.glides.iter().find(|g| g.to == sq) {
                let s = game_motion::carry(glide.t(now));
                let file = glide.from.0 + (sq.file() as f32 - glide.from.0) * s;
                let rank = glide.from.1 + (sq.rank() as f32 - glide.from.1) * s;
                let (col, row) = if white_below {
                    (file, 7.0 - rank)
                } else {
                    (7.0 - file, rank)
                };
                // Lifted a little over the way: larger, with its shadow on the board.
                let up = game_motion::hop(s);
                let place = Rect::from_min_size(
                    pos2(rect.left() + col * side, rect.top() + row * side),
                    Vec2::splat(side),
                );
                painter.add(egui::Shape::ellipse_filled(
                    pos2(place.center().x, place.center().y + side * (0.36 + 0.06 * up)),
                    vec2(side * 0.3, side * 0.09),
                    with_alpha(Color32::BLACK, 0.10 + 0.06 * up),
                ));
                r = Rect::from_center_size(
                    place.center() - vec2(0.0, side * 0.08 * up),
                    Vec2::splat(side * (1.0 + 0.1 * up)),
                );
                // Drawn after the others: a moving piece passes over those standing.
                gliding.push((piece, r));
                ui.ctx().request_repaint();
                continue;
            }
            let texture = self.textures.get(ui, piece, side);
            painter.image(texture.id(), r, UV, tint);
        }
        for (piece, r) in gliding {
            let texture = self.textures.get(ui, piece, side);
            painter.image(texture.id(), r, UV, Color32::WHITE);
        }
        if let Some((piece, pointer)) = lifted {
            // In the hand: a little larger, with its shadow on the board.
            let r = Rect::from_center_size(pointer, Vec2::splat(side * 1.12));
            let shadow = pos2(pointer.x, pointer.y + side * 0.42);
            for (grow, alpha) in [(0.34, 0.10), (0.27, 0.12), (0.2, 0.14)] {
                painter.add(egui::Shape::ellipse_filled(
                    shadow,
                    vec2(side * grow, side * grow * 0.32),
                    with_alpha(Color32::BLACK, alpha),
                ));
            }
            let texture = self.textures.get(ui, piece, side * 1.12);
            painter.image(texture.id(), r, UV, Color32::WHITE);
            ui.ctx().request_repaint();
        }

        // ---- the choice of a promotion ----
        if let Some((from, to)) = self.promotion {
            if let Some(choice) = self.promotion_picker(ui, look, rect, cell(to), side, state) {
                self.promotion = None;
                match choice {
                    Some(kind) => {
                        action = Some(BoardAction::Move {
                            from,
                            to,
                            promotion: Some(kind),
                        });
                    }
                    None => self.selected = None,
                }
            }
        }
        action
    }

    /// A move between two squares: played at once, or held for the promotion's choice.
    fn aim(&mut self, targets: &[Move], from: Square, to: Square, dropped: bool) -> Option<BoardAction> {
        self.dropped = dropped;
        self.selected = None;
        if targets
            .iter()
            .any(|mv| mv.to == to && mv.promotion.is_some())
        {
            // Nothing happens on the board until the piece is chosen.
            self.promotion = Some((from, to));
            return None;
        }
        Some(BoardAction::Move {
            from,
            to,
            promotion: None,
        })
    }

    /// Four pieces in a column from the promotion square toward the middle of the board.
    /// `Some(Some(kind))` is a choice, `Some(None)` a cancel, `None` still open.
    fn promotion_picker(
        &mut self,
        ui: &mut Ui,
        look: &Look,
        board: Rect,
        at: Rect,
        side: f32,
        state: &State,
    ) -> Option<Option<PieceKind>> {
        let color = state.game.turn();
        // The page behind it steps back.
        ui.painter().rect_filled(
            board,
            (side * 0.16).clamp(4.0, 14.0),
            with_alpha(Color32::BLACK, 0.28),
        );
        let down = at.center().y < board.center().y;
        let height = side * 4.0;
        let card = if down {
            Rect::from_min_size(at.left_top(), vec2(side, height))
        } else {
            Rect::from_min_size(pos2(at.left(), at.bottom() - height), vec2(side, height))
        };
        let card = card.expand(4.0);
        floating(ui, look, card, 16.0, Role::Surface, 0.9);
        let mut chosen = None;
        for (i, kind) in PieceKind::PROMOTIONS.into_iter().enumerate() {
            let slot = if down {
                at.translate(vec2(0.0, side * i as f32))
            } else {
                at.translate(vec2(0.0, -side * i as f32))
            };
            let id = Id::unique("mcp-chess-promote").with(i);
            let response = ui.interact(slot, id, Sense::click());
            let name = format!("Promote to {}", kind.name());
            response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, &name));
            if response.hovered() || response.has_focus() {
                ui.painter().rect_filled(
                    slot.shrink(3.0),
                    12.0,
                    with_alpha(look.tokens.accent, 0.22),
                );
            }
            let texture = self.textures.get(ui, Piece::new(color, kind), side);
            ui.painter()
                .image(texture.id(), slot, UV, Color32::WHITE);
            if response.clicked() {
                chosen = Some(Some(kind));
            }
        }
        let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
        let outside = ui.input(|i| {
            i.pointer.any_click() && i.pointer.interact_pos().is_some_and(|p| !card.contains(p))
        });
        if chosen.is_none() && (escape || outside) {
            chosen = Some(None);
        }
        chosen
    }

    /// A press on a square, however it was found (the 3D view finds it under the pointer):
    /// choose a piece, move the chosen one, or let go of it.
    pub fn press(&mut self, state: &State, sq: Square) -> Option<BoardAction> {
        if !state.board_may_move() || self.promotion.is_some() {
            return None;
        }
        let position = state.game.position();
        let own = position
            .piece_at(sq)
            .is_some_and(|p| p.color == position.turn);
        let targets: Vec<Move> = match self.selected {
            Some(from) => state.game.legal_moves_from(from),
            None => Vec::new(),
        };
        match self.selected {
            Some(from) if from != sq && targets.iter().any(|mv| mv.to == sq) => {
                self.aim(&targets, from, sq, false)
            }
            Some(from) if from == sq => {
                self.selected = None;
                None
            }
            _ if own => {
                self.selected = Some(sq);
                None
            }
            Some(_) => {
                self.selected = None;
                Some(BoardAction::Refused)
            }
            None => None,
        }
    }

    /// Where every piece stands now: its file and rank (between squares while it glides),
    /// how far along its hop it is (0 at rest, up to 1 at the top of the hop), and how much
    /// of it shows (below 1 while a taken piece leaves or a returned one comes back).
    pub fn standing(&mut self, ui: &Ui, state: &State) -> Vec<(Piece, f32, f32, f32, f32)> {
        let now = ui.input(|i| i.time);
        self.glides.retain(|g| g.t(now) < 1.0);
        self.fades.retain(|f| !f.over(now));
        if self.is_moving(now) {
            ui.ctx().request_repaint();
        }
        let mut out: Vec<(Piece, f32, f32, f32, f32)> = self
            .fades
            .iter()
            .filter(|f| !f.coming)
            .map(|f| (f.piece, f32::from(f.at.file()), f32::from(f.at.rank()), 0.0, f.shown(now)))
            .collect();
        out.extend(
            state
                .game
                .position()
                .pieces()
                .filter(|(sq, _)| !self.promotion.is_some_and(|(from, _)| from == *sq))
                .map(|(sq, piece)| {
                    let (mut file, mut rank, mut hop) =
                        (f32::from(sq.file()), f32::from(sq.rank()), 0.0);
                    if let Some(glide) = self.glides.iter().find(|g| g.to == sq) {
                        let s = game_motion::carry(glide.t(now));
                        file = glide.from.0 + (file - glide.from.0) * s;
                        rank = glide.from.1 + (rank - glide.from.1) * s;
                        hop = game_motion::hop(s);
                    }
                    let shown = self
                        .fades
                        .iter()
                        .find(|f| f.coming && f.at == sq)
                        .map_or(1.0, |f| f.shown(now));
                    (piece, file, rank, hop, shown)
                }),
        );
        out
    }

    /// The promotion's choice over another view of the board: `area` is dimmed, the four
    /// pieces stand in a column from `at`, each `side` wide.
    pub fn promotion_over(
        &mut self,
        ui: &mut Ui,
        look: &Look,
        area: Rect,
        at: Rect,
        state: &State,
    ) -> Option<BoardAction> {
        let (from, to) = self.promotion?;
        let choice = self.promotion_picker(ui, look, area, at, at.width(), state)?;
        self.promotion = None;
        match choice {
            Some(kind) => Some(BoardAction::Move {
                from,
                to,
                promotion: Some(kind),
            }),
            None => {
                self.selected = None;
                None
            }
        }
    }

    /// A piece's flat picture in a rect, as strong as `alpha`.
    pub fn paint_piece(&mut self, ui: &Ui, piece: Piece, rect: Rect, alpha: f32) {
        let texture = self.textures.get(ui, piece, rect.width());
        ui.painter().image(
            texture.id(),
            rect,
            UV,
            Color32::WHITE.gamma_multiply(alpha.clamp(0.0, 1.0)),
        );
    }

    /// A small picture of a piece, for the captured rows and the move list's heads.
    /// `on_dark` gives a black piece a pale line, so it reads on a dark card.
    pub fn paint_small(&mut self, ui: &Ui, piece: Piece, rect: Rect, on_dark: bool) {
        let texture = self.textures.small(ui, piece, on_dark);
        ui.painter().image(texture.id(), rect, UV, Color32::WHITE);
    }
}
