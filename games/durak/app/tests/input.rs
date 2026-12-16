//! Passing the attack by hand at a table of four, through egui's own input: a card that can
//! only pass is laid beside the attack at once; a card that could beat or pass is picked, then
//! the attacking card beats and the marked place passes; a pass the next player could not hold
//! is not offered.

use agon_durak::layout::{Felt, Seat};
use agon_durak::session::{PERSON, Session};
use agon_durak::ui::{DurakUi, pass_offered, table_rect, work_rect};
use durak_core::{Card, Move, Table, Variant};
use egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};
use game_sound::Sounds;

const SIZE: [f32; 2] = [1120.0, 760.0];

fn c(text: &str) -> Card {
    Card::parse(text).unwrap()
}

struct Window {
    ctx: Context,
    durak: DurakUi,
    session: Session,
    time: f64,
}

impl Window {
    /// A table of four where the model on the person's right has led the 7 of clubs at them;
    /// `next` is the hand of the player on the person's left, who a pass would go to.
    fn new(next: &[&str]) -> Window {
        let session = Session::new();
        {
            let mut state = session.lock();
            state.new_game(4, Variant::Transfer, 1);
            let mut table = Table::set_up(Variant::Transfer, "6s", &[&["7h", "7s", "9c"], next, &["8s", "Jc"], &["7c", "Kd"]], &["6d", "6h", "8c"]);
            table.leader = 3;
            table.defender = PERSON;
            table.thrower = 3;
            table.play(3, Move::Attack(c("7c"))).unwrap();
            state.game = table;
            for k in 0..3 {
                state.seat_seen(k, Some(("test-client", "1")));
            }
        }
        let mut w = Window { ctx: Context::default(), durak: DurakUi::new(session.clone(), Sounds::silent()), session, time: 0.0 };
        w.settle();
        w
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 1.0 / 60.0;
        let raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(SIZE[0], SIZE[1]))), time: Some(self.time), events, ..Default::default() };
        let durak = &mut self.durak;
        let mut out = self.ctx.run_ui(raw, |ui| {
            benthic::install(ui.ctx(), benthic::theme::Theme::new(benthic::palette::Scheme::BLUE));
            durak.show(ui);
        });
        out.textures_delta.clear();
    }

    fn settle(&mut self) {
        for _ in 0..150 {
            self.frame(Vec::new());
        }
    }

    fn click(&mut self, at: Pos2) {
        self.frame(vec![Event::PointerMoved(at)]);
        for pressed in [true, false] {
            self.frame(vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
        }
        self.settle();
    }

    /// A point on the table, from table units.
    fn at(&self, (x, y): (f32, f32)) -> Pos2 {
        let (table, unit) = table_rect(work_rect(vec2(SIZE[0], SIZE[1])));
        table.min + vec2(x * unit, y * unit)
    }

    /// The person's card on the screen.
    fn card(&self, card: &str) -> Pos2 {
        let hand = self.session.lock().game.hands[PERSON].clone();
        let i = hand.iter().position(|h| *h == c(card)).expect("in the person's hand");
        let place = Felt::AROUND.hand(Seat::Bottom, i, hand.len());
        self.at((place.x, place.y + 0.4))
    }

    /// The attacking card and the place beside it, the bout laid out with room for the pass.
    fn bout(&self) -> (Pos2, Pos2) {
        let n = self.session.lock().game.table.len();
        let (attack, beside) = (Felt::AROUND.bout(0, n + 1, false), Felt::AROUND.pass_place(n));
        (self.at((attack.x, attack.y - 0.6)), self.at((beside.x, beside.y)))
    }

    fn defender(&self) -> usize {
        self.session.lock().game.defender
    }
}

#[test]
fn a_card_that_can_only_pass_is_laid_beside_at_once() {
    let mut w = Window::new(&["8d", "9d", "Td"]);
    assert!(pass_offered(&w.session.lock()));
    w.click(w.card("7h"));
    assert_eq!(w.defender(), 1, "the attack passed to the player on the person's left");
    assert_eq!(w.session.lock().game.table.len(), 2);
}

#[test]
fn a_card_that_could_beat_or_pass_is_picked_then_the_place_passes() {
    let mut w = Window::new(&["8d", "9d", "Td"]);
    w.click(w.card("7s"));
    assert_eq!(w.durak.picked(), Some(c("7s")), "the trump seven could beat or pass: it is picked");
    assert_eq!(w.defender(), PERSON, "nothing played yet");
    let (_, beside) = w.bout();
    w.click(beside);
    assert_eq!(w.defender(), 1, "the marked place passes the attack");
    let moves = w.session.lock().game.moves.clone();
    assert!(moves.iter().any(|(seat, mv, _)| *seat == PERSON && *mv == Move::Transfer(c("7s"))), "{moves:?}");
}

#[test]
fn a_card_that_could_beat_or_pass_beats_on_the_attack() {
    let mut w = Window::new(&["8d", "9d", "Td"]);
    w.click(w.card("7s"));
    let (attack, _) = w.bout();
    w.click(attack);
    let moves = w.session.lock().game.moves.clone();
    assert!(moves.iter().any(|(seat, mv, _)| *seat == PERSON && *mv == Move::Beat { attack: c("7c"), with: c("7s") }), "{moves:?}");
    // No one has a seven to throw in: the bout is beaten and goes to the discard pile.
    assert_eq!(w.session.lock().game.discard, vec![c("7c"), c("7s")]);
}

#[test]
fn a_pass_the_next_player_could_not_hold_is_not_offered() {
    // The player on the person's left holds one card: two sevens would be too many.
    let mut w = Window::new(&["8d"]);
    assert!(!pass_offered(&w.session.lock()), "no place is marked");
    let (_, beside) = w.bout();
    w.click(beside);
    w.click(w.card("7h"));
    assert_eq!(w.defender(), PERSON, "nothing passes");
    assert_eq!(w.session.lock().game.table, vec![(c("7c"), None)]);
}
