//! Bulls and Cows: the rules.
//!
//! Each side holds a secret code of n different digits (0 to 9, a leading 0 allowed) and
//! guesses the other's. A guess is answered in bulls (digits in the right place) and cows
//! (digits of the code in another place). Turns alternate once both codes are set. The side
//! that cracks the code first wins, except that when the starter cracks it the other side gets
//! one last guess, so both had as many: cracking it too is a draw. Twenty guesses each with no
//! crack is a draw.

use std::fmt;

/// The most guesses each side may make before the game is a draw.
pub const MOST_GUESSES: usize = 20;

/// A code or a guess: n different digits.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Code(Vec<u8>);

impl Code {
    /// Reads `text` as a code of `n` different digits; spaces are ignored.
    pub fn parse(text: &str, n: usize) -> Result<Code, String> {
        let text: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        if !text.chars().all(|c| c.is_ascii_digit()) {
            return Err(format!("A code is {n} digits, 0 to 9: '{text}' has something else"));
        }
        let digits: Vec<u8> = text.bytes().map(|b| b - b'0').collect();
        if digits.len() != n {
            return Err(format!("A code is {n} digits, not {}", digits.len()));
        }
        for (i, d) in digits.iter().enumerate() {
            if digits[..i].contains(d) {
                return Err(format!("The {n} digits must all be different: {d} is there twice"));
            }
        }
        Ok(Code(digits))
    }

    pub fn digits(&self) -> &[u8] {
        &self.0
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for d in &self.0 {
            write!(f, "{d}")?;
        }
        Ok(())
    }
}

/// The answer to a guess.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Answer {
    pub bulls: u8,
    pub cows: u8,
}

impl Answer {
    /// The answer `code` gives `guess`.
    pub fn of(code: &Code, guess: &Code) -> Answer {
        let mut answer = Answer::default();
        for (i, d) in guess.0.iter().enumerate() {
            if code.0.get(i) == Some(d) {
                answer.bulls += 1;
            } else if code.0.contains(d) {
                answer.cows += 1;
            }
        }
        answer
    }

    /// Every digit in its place.
    pub fn cracks(&self, n: usize) -> bool {
        usize::from(self.bulls) == n
    }
}

impl fmt::Display for Answer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let count = |n: u8, one: &str, many: &str| match n {
            0 => format!("no {many}"),
            1 => format!("1 {one}"),
            n => format!("{n} {many}"),
        };
        write!(f, "{}, {}", count(self.bulls, "bull", "bulls"), count(self.cows, "cow", "cows"))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Person,
    Model,
}

impl Side {
    pub fn other(self) -> Side {
        match self {
            Side::Person => Side::Model,
            Side::Model => Side::Person,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Won(Side),
    Draw,
    /// Who resigned.
    Resigned(Side),
}

/// A guess made, and its answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Guess {
    pub side: Side,
    pub code: Code,
    pub answer: Answer,
}

#[derive(Clone, Debug)]
pub struct Game {
    n: usize,
    first: Side,
    codes: [Option<Code>; 2],
    guesses: Vec<Guess>,
    outcome: Option<Outcome>,
}

fn slot(side: Side) -> usize {
    match side {
        Side::Person => 0,
        Side::Model => 1,
    }
}

impl Game {
    /// A game of codes of `n` digits; `first` guesses first.
    pub fn new(n: usize, first: Side) -> Game {
        Game { n, first, codes: [None, None], guesses: Vec::new(), outcome: None }
    }

    pub fn n(&self) -> usize {
        self.n
    }

    pub fn first(&self) -> Side {
        self.first
    }

    pub fn set_code(&mut self, side: Side, code: Code) -> Result<(), String> {
        if self.outcome.is_some() {
            return Err("The game is over.".into());
        }
        if self.codes[slot(side)].is_some() {
            return Err("The code was already chosen; it cannot change.".into());
        }
        if code.len() != self.n {
            return Err(format!("A code is {} digits, not {}", self.n, code.len()));
        }
        self.codes[slot(side)] = Some(code);
        Ok(())
    }

    pub fn has_code(&self, side: Side) -> bool {
        self.codes[slot(side)].is_some()
    }

    pub fn code(&self, side: Side) -> Option<&Code> {
        self.codes[slot(side)].as_ref()
    }

    fn made(&self, side: Side) -> usize {
        self.guesses.iter().filter(|g| g.side == side).count()
    }

    /// Whose guess it is: none until both codes are set, or once the game is over.
    pub fn turn(&self) -> Option<Side> {
        if self.outcome.is_some() || self.codes.iter().any(Option::is_none) {
            return None;
        }
        Some(if self.guesses.len().is_multiple_of(2) { self.first } else { self.first.other() })
    }

    /// `side` guesses the other's code.
    pub fn guess(&mut self, side: Side, guess: Code) -> Result<Answer, String> {
        if self.outcome.is_some() {
            return Err("The game is over.".into());
        }
        match self.turn() {
            None => return Err("Both codes are chosen first.".into()),
            Some(turn) if turn != side => return Err("It is not your turn.".into()),
            Some(_) => {}
        }
        if guess.len() != self.n {
            return Err(format!("A guess is {} digits, not {}", self.n, guess.len()));
        }
        let code = self.codes[slot(side.other())].as_ref().expect("both codes are set");
        let answer = Answer::of(code, &guess);
        self.guesses.push(Guess { side, code: guess, answer });
        self.judge(side, answer);
        Ok(answer)
    }

    fn judge(&mut self, side: Side, answer: Answer) {
        let cracked = |g: &Game, s: Side| g.guesses.iter().any(|x| x.side == s && x.answer.cracks(g.n));
        let even = self.made(Side::Person) == self.made(Side::Model);
        if answer.cracks(self.n) {
            if side == self.first {
                // The other side still has its last guess, unless it already cracked it.
                if cracked(self, side.other()) {
                    self.outcome = Some(Outcome::Draw);
                }
            } else if cracked(self, self.first) {
                self.outcome = Some(Outcome::Draw);
            } else {
                self.outcome = Some(Outcome::Won(side));
            }
            return;
        }
        if even {
            // A full round: a starter who cracked it, and the other missed its last guess.
            if cracked(self, self.first) {
                self.outcome = Some(Outcome::Won(self.first));
            } else if self.made(side) >= MOST_GUESSES {
                self.outcome = Some(Outcome::Draw);
            }
        }
    }

    /// The side that has one last guess: the starter cracked the code, and the other may still
    /// crack theirs for a draw.
    pub fn last_guess(&self) -> Option<Side> {
        let starter_cracked = self.guesses.iter().any(|g| g.side == self.first && g.answer.cracks(self.n));
        (self.outcome.is_none() && starter_cracked).then(|| self.first.other())
    }

    pub fn guesses(&self) -> &[Guess] {
        &self.guesses
    }

    pub fn outcome(&self) -> Option<Outcome> {
        self.outcome
    }

    /// `side` gives up.
    pub fn resign(&mut self, side: Side) {
        if self.outcome.is_none() {
            self.outcome = Some(Outcome::Resigned(side));
        }
    }
}
