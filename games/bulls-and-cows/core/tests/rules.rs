//! The rules of Bulls and Cows: answers, what a code may be, turns, the end.

use bulls_core::{Answer, Code, Game, Outcome, Side};

fn code(text: &str) -> Code {
    Code::parse(text, text.len()).unwrap()
}

#[test]
fn answers() {
    for (secret, guess, bulls, cows) in [
        ("4721", "4721", 4, 0),
        ("4721", "1274", 0, 4),
        ("4721", "4712", 2, 2),
        ("4721", "5630", 0, 0),
        ("4721", "4730", 2, 0),
        ("012", "210", 1, 2),
    ] {
        assert_eq!(Answer::of(&code(secret), &code(guess)), Answer { bulls, cows }, "{secret} {guess}");
    }
    assert_eq!(Answer { bulls: 1, cows: 2 }.to_string(), "1 bull, 2 cows");
    assert_eq!(Answer { bulls: 2, cows: 1 }.to_string(), "2 bulls, 1 cow");
    assert_eq!(Answer { bulls: 0, cows: 0 }.to_string(), "no bulls, no cows");
}

#[test]
fn bad_guesses_are_refused() {
    assert!(Code::parse("1123", 4).unwrap_err().contains("different"));
    assert!(Code::parse("123", 4).unwrap_err().contains("4 digits"));
    assert!(Code::parse("12a4", 4).unwrap_err().contains("digits"));
    assert_eq!(Code::parse(" 4 7 2 1 ", 4).unwrap().to_string(), "4721");
    assert_eq!(Code::parse("0123", 4).unwrap().digits(), &[0, 1, 2, 3]);
}

#[test]
fn codes_first_then_turns_alternate() {
    let mut g = Game::new(4, Side::Person);
    assert_eq!(g.turn(), None);
    g.set_code(Side::Person, code("9638")).unwrap();
    assert_eq!(g.turn(), None, "both codes first");
    assert!(g.set_code(Side::Model, code("123")).unwrap_err().contains("4 digits"));
    g.set_code(Side::Model, code("4721")).unwrap();
    assert!(g.set_code(Side::Model, code("1234")).unwrap_err().contains("already"));
    assert_eq!(g.turn(), Some(Side::Person));
    assert!(g.guess(Side::Model, code("1234")).unwrap_err().contains("turn"));
    let a = g.guess(Side::Person, code("4730")).unwrap();
    assert_eq!(a, Answer { bulls: 2, cows: 0 });
    assert_eq!(g.turn(), Some(Side::Model));
    g.guess(Side::Model, code("9630")).unwrap();
    assert_eq!(g.turn(), Some(Side::Person));
    assert_eq!(g.guesses().len(), 2);
    assert_eq!(g.guesses()[1].side, Side::Model);
}

fn started(first: Side) -> Game {
    let mut g = Game::new(4, first);
    g.set_code(Side::Person, code("9638")).unwrap();
    g.set_code(Side::Model, code("4721")).unwrap();
    g
}

#[test]
fn the_last_guess_after_the_starter_cracks_it() {
    // The starter cracks it: the other side gets one last guess; it misses: the starter wins.
    let mut g = started(Side::Person);
    g.guess(Side::Person, code("1234")).unwrap();
    g.guess(Side::Model, code("1234")).unwrap();
    g.guess(Side::Person, code("4721")).unwrap();
    assert_eq!(g.outcome(), None);
    assert_eq!(g.turn(), Some(Side::Model));
    g.guess(Side::Model, code("5678")).unwrap();
    assert_eq!(g.outcome(), Some(Outcome::Won(Side::Person)));
    assert_eq!(g.turn(), None);

    // The last guess cracks it too: a draw.
    let mut g = started(Side::Person);
    g.guess(Side::Person, code("4721")).unwrap();
    g.guess(Side::Model, code("9638")).unwrap();
    assert_eq!(g.outcome(), Some(Outcome::Draw));

    // The second side cracks it first, after as many guesses: it wins at once.
    let mut g = started(Side::Person);
    g.guess(Side::Person, code("1234")).unwrap();
    g.guess(Side::Model, code("9638")).unwrap();
    assert_eq!(g.outcome(), Some(Outcome::Won(Side::Model)));
    assert!(g.guess(Side::Person, code("4721")).unwrap_err().contains("over"));
}

#[test]
fn twenty_each_is_a_draw() {
    let mut g = started(Side::Model);
    for _ in 0..20 {
        g.guess(Side::Model, code("1234")).unwrap();
        assert_eq!(g.outcome(), None);
        g.guess(Side::Person, code("5678")).unwrap();
    }
    assert_eq!(g.outcome(), Some(Outcome::Draw));
}

#[test]
fn resigning_ends_it() {
    let mut g = started(Side::Person);
    g.resign(Side::Model);
    assert_eq!(g.outcome(), Some(Outcome::Resigned(Side::Model)));
    assert_eq!(g.turn(), None);
    assert!(g.guess(Side::Person, code("1234")).unwrap_err().contains("over"));
    assert_eq!(g.n(), 4);
    assert_eq!(g.first(), Side::Person);
    assert_eq!(g.code(Side::Model).unwrap().to_string(), "4721");
    assert!(g.has_code(Side::Person));
}

#[test]
fn the_other_side_is_told_of_its_last_guess() {
    let mut game = Game::new(4, Side::Person);
    game.set_code(Side::Person, Code::parse("9638", 4).unwrap()).unwrap();
    game.set_code(Side::Model, Code::parse("4721", 4).unwrap()).unwrap();
    assert_eq!(game.last_guess(), None);
    game.guess(Side::Person, Code::parse("4721", 4).unwrap()).unwrap();
    assert_eq!(game.last_guess(), Some(Side::Model), "the starter cracked it: the model has one last guess");
    game.guess(Side::Model, Code::parse("0123", 4).unwrap()).unwrap();
    assert_eq!(game.last_guess(), None);
    assert!(game.outcome().is_some());
}
