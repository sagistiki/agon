//! A whole game: the rolls, the turns, passing when nothing can be played, and the end.

use std::fmt;

use crate::board::{Board, Place, Side, Step};

/// Two dice as rolled.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Dice(pub u8, pub u8);

impl Dice {
    /// The numbers to play: four of them on a double.
    pub fn to_play(self) -> Vec<u8> {
        if self.0 == self.1 {
            vec![self.0; 4]
        } else {
            vec![self.0, self.1]
        }
    }
}

/// How much a win is worth.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ending {
    /// The loser had borne off at least one checker.
    Single,
    /// The loser had borne off none.
    Gammon,
    /// The loser had borne off none and still had a checker on the bar or in the winner's home.
    Backgammon,
    Resignation,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Outcome {
    pub winner: Side,
    pub ending: Ending,
}

impl Outcome {
    /// Points won: 1, 2 or 3.
    pub fn points(self) -> u8 {
        match self.ending {
            Ending::Single | Ending::Resignation => 1,
            Ending::Gammon => 2,
            Ending::Backgammon => 3,
        }
    }

    pub fn words(self) -> String {
        match self.ending {
            Ending::Single => format!("{} wins", self.winner.name()),
            Ending::Gammon => format!("{} wins a gammon (double)", self.winner.name()),
            Ending::Backgammon => format!("{} wins a backgammon (triple)", self.winner.name()),
            Ending::Resignation => format!(
                "{} resigned, {} wins",
                self.winner.other().name(),
                self.winner.name()
            ),
        }
    }
}

/// One turn as it was played.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Turn {
    pub side: Side,
    pub dice: Dice,
    pub steps: Vec<Step>,
    /// The board before the turn.
    pub before: Board,
}

impl Turn {
    /// The turn as written: "24/18 13/11", "6/4(2) 13/11(2)" when a step is made more than
    /// once in a row, or "no move".
    pub fn notation(&self) -> String {
        if self.steps.is_empty() {
            return "no move".to_owned();
        }
        let mut written: Vec<(String, usize)> = Vec::new();
        for step in &self.steps {
            let name = step.to_string();
            match written.last_mut() {
                Some((last, times)) if *last == name => *times += 1,
                _ => written.push((name, 1)),
            }
        }
        written
            .into_iter()
            .map(|(name, times)| if times > 1 { format!("{name}({times})") } else { name })
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// Something that happened, for whoever shows or sounds the game.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Happening {
    Rolled(Side, Dice),
    Moved(Side, Step),
    /// The roll allowed nothing: the turn passed.
    NoMove(Side, Dice),
    Ended(Outcome),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum MoveError {
    Unreadable(String),
    /// Readable, but not allowed now.
    Illegal(String),
    GameOver,
}

impl fmt::Display for MoveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MoveError::Unreadable(text) => write!(
                f,
                "'{text}' is not a move I can read (write from/to with your point numbers, like 24/18, bar/20 or 6/off)"
            ),
            MoveError::Illegal(text) => write!(f, "'{text}' is not allowed with this roll"),
            MoveError::GameOver => write!(f, "the game is over"),
        }
    }
}

impl std::error::Error for MoveError {}

/// The dice's luck: a strong generator from the game's seed (see `game_luck`), so a game can be
/// replayed from its seed.
type Rng = game_luck::Luck;

#[derive(Clone, Debug)]
pub struct Game {
    board: Board,
    turn: Side,
    dice: Dice,
    /// The dice of this roll still to be played.
    left: Vec<u8>,
    /// Steps made so far in the turn under way.
    steps: Vec<Step>,
    before: Board,
    turns: Vec<Turn>,
    outcome: Option<Outcome>,
    rng: Rng,
    /// Rolls given in advance (for tests and replays), used before the random ones.
    fixed: Vec<Dice>,
    seed: u64,
    /// What each side rolled to decide who starts (ties rolled again).
    opening: Vec<Dice>,
}

impl Game {
    /// A new game: each side rolls one die, the higher starts and plays those two numbers.
    pub fn new(seed: u64) -> Game {
        let mut rng = Rng::from_seed(seed);
        let mut opening = Vec::new();
        let dice = loop {
            let roll = Dice(rng.die(), rng.die());
            opening.push(roll);
            if roll.0 != roll.1 {
                break roll;
            }
        };
        // The first die is White's, the second Black's.
        let turn = if dice.0 > dice.1 { Side::White } else { Side::Black };
        let mut game = Game::bare(Board::start(), turn, dice, rng, seed);
        game.opening = opening;
        game
    }

    /// A game whose first rolls are given: `first` plays `rolls[0]`, then the rolls follow
    /// in turn. After them the dice are random.
    pub fn with_rolls(first: Side, rolls: &[(u8, u8)]) -> Game {
        Game::from_board(Board::start(), first, rolls)
    }

    /// As `with_rolls`, from any position.
    pub fn from_board(board: Board, first: Side, rolls: &[(u8, u8)]) -> Game {
        let mut fixed: Vec<Dice> = rolls.iter().map(|&(a, b)| Dice(a, b)).collect();
        let dice = if fixed.is_empty() { Dice(3, 1) } else { fixed.remove(0) };
        let mut game = Game::bare(board, first, dice, Rng::from_seed(0x9E37_79B9_7F4A_7C15), 0);
        game.fixed = fixed;
        game.settle(&mut Vec::new());
        game
    }

    fn bare(board: Board, turn: Side, dice: Dice, rng: Rng, seed: u64) -> Game {
        Game {
            before: board.clone(),
            board,
            turn,
            dice,
            left: dice.to_play(),
            steps: Vec::new(),
            turns: Vec::new(),
            outcome: None,
            rng,
            fixed: Vec::new(),
            seed,
            opening: Vec::new(),
        }
    }

    pub fn board(&self) -> &Board {
        &self.board
    }

    pub fn turn(&self) -> Side {
        self.turn
    }

    /// The roll being played.
    pub fn dice(&self) -> Dice {
        self.dice
    }

    /// The numbers of the roll not yet played.
    pub fn dice_left(&self) -> &[u8] {
        &self.left
    }

    /// The turns finished so far.
    pub fn turns(&self) -> &[Turn] {
        &self.turns
    }

    /// The steps made in the turn under way.
    pub fn steps_this_turn(&self) -> &[Step] {
        &self.steps
    }

    pub fn outcome(&self) -> Option<Outcome> {
        self.outcome
    }

    pub fn is_over(&self) -> bool {
        self.outcome.is_some()
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// The rolls that decided who starts.
    pub fn opening_rolls(&self) -> &[Dice] {
        &self.opening
    }

    /// What may be played now.
    pub fn legal_steps(&self) -> Vec<Step> {
        if self.is_over() {
            Vec::new()
        } else {
            self.board.legal_steps(self.turn, &self.left)
        }
    }

    fn roll(&mut self) -> Dice {
        if self.fixed.is_empty() {
            Dice(self.rng.die(), self.rng.die())
        } else {
            self.fixed.remove(0)
        }
    }

    fn judge(&self) -> Option<Outcome> {
        for side in [Side::White, Side::Black] {
            if self.board.off(side) == 15 {
                let loser = side.other();
                let ending = if self.board.off(loser) > 0 {
                    Ending::Single
                } else if self.board.bar(loser) > 0
                    // The winner's home is the loser's points 19 to 24.
                    || (19..=24u8).any(|p| self.board.count(loser, p) > 0)
                {
                    Ending::Backgammon
                } else {
                    Ending::Gammon
                };
                return Some(Outcome {
                    winner: side,
                    ending,
                });
            }
        }
        None
    }

    /// After a step, or at the start: ends the turn when nothing more can be played, rolls
    /// for the next side, and passes for as long as a roll allows nothing.
    fn settle(&mut self, happened: &mut Vec<Happening>) {
        loop {
            if let Some(outcome) = self.judge() {
                self.close_turn();
                self.outcome = Some(outcome);
                happened.push(Happening::Ended(outcome));
                return;
            }
            if !self.board.legal_steps(self.turn, &self.left).is_empty() {
                return;
            }
            if self.steps.is_empty() {
                happened.push(Happening::NoMove(self.turn, self.dice));
            }
            self.close_turn();
            self.turn = self.turn.other();
            self.dice = self.roll();
            self.left = self.dice.to_play();
            self.before = self.board.clone();
            happened.push(Happening::Rolled(self.turn, self.dice));
        }
    }

    fn close_turn(&mut self) {
        self.turns.push(Turn {
            side: self.turn,
            dice: self.dice,
            steps: std::mem::take(&mut self.steps),
            before: self.before.clone(),
        });
        self.left.clear();
    }

    /// Plays one step; it must be one of `legal_steps()`. Returns what happened, the roll of
    /// the next side included when the turn ended.
    pub fn step(&mut self, step: Step) -> Result<Vec<Happening>, MoveError> {
        if self.is_over() {
            return Err(MoveError::GameOver);
        }
        let Some(step) = self.legal_steps().into_iter().find(|s| *s == step) else {
            return Err(MoveError::Illegal(step.to_string()));
        };
        self.board.apply(self.turn, step);
        if let Some(i) = self.left.iter().position(|d| *d == step.die) {
            self.left.remove(i);
        }
        self.steps.push(step);
        let mut happened = vec![Happening::Moved(self.turn, step)];
        self.settle(&mut happened);
        Ok(happened)
    }

    /// Finds the legal step between two places. Bearing off with either die: the exact one.
    pub fn find_step(&self, from: Place, to: Place) -> Option<Step> {
        let mut found: Vec<Step> = self
            .legal_steps()
            .into_iter()
            .filter(|s| s.from == from && s.to == to)
            .collect();
        found.sort_by_key(|s| s.die);
        found.first().copied()
    }

    /// Plays what is written: one step ("24/18") or several ("24/18 13/11", "6/4(2)").
    /// All of it is played or none of it.
    pub fn play_text(&mut self, text: &str) -> Result<Vec<Happening>, MoveError> {
        if self.is_over() {
            return Err(MoveError::GameOver);
        }
        let mut wanted: Vec<(Place, Place)> = Vec::new();
        let cleaned = text.replace([',', ';'], " ");
        for word in cleaned.split_whitespace() {
            let (word, times) = match word.split_once('(') {
                Some((head, tail)) => (
                    head,
                    tail.trim_end_matches(')')
                        .parse::<usize>()
                        .map_err(|_| MoveError::Unreadable(text.trim().to_owned()))?,
                ),
                None => (word, 1),
            };
            // "24/18/14" is one checker going on.
            let places: Vec<Place> = word
                .trim_end_matches('*')
                .split(['/', '-'])
                .map(|p| parse_place(p.trim_end_matches('*')))
                .collect::<Option<_>>()
                .ok_or_else(|| MoveError::Unreadable(text.trim().to_owned()))?;
            if places.len() < 2 || !(1..=4).contains(&times) {
                return Err(MoveError::Unreadable(text.trim().to_owned()));
            }
            for _ in 0..times {
                for pair in places.windows(2) {
                    wanted.push((pair[0], pair[1]));
                }
            }
        }
        if wanted.is_empty() {
            return Err(MoveError::Unreadable(text.trim().to_owned()));
        }
        // Tried on a copy first: a turn half played is not left behind.
        let side = self.turn;
        let mut trial = self.clone();
        let mut happened = Vec::new();
        for (from, to) in wanted {
            if trial.is_over() || trial.turn != side {
                return Err(MoveError::Illegal(text.trim().to_owned()));
            }
            let step = trial
                .find_step(from, to)
                .ok_or_else(|| MoveError::Illegal(format!("{from}/{to}")))?;
            happened.extend(trial.step(step)?);
        }
        *self = trial;
        Ok(happened)
    }

    /// Takes back the last step of the turn under way. False when the turn has none.
    pub fn undo_step(&mut self) -> bool {
        if self.is_over() || self.steps.is_empty() {
            return false;
        }
        let steps = self.steps.clone();
        self.board = self.before.clone();
        self.left = self.dice.to_play();
        self.steps.clear();
        for step in &steps[..steps.len() - 1] {
            self.board.apply(self.turn, *step);
            if let Some(i) = self.left.iter().position(|d| *d == step.die) {
                self.left.remove(i);
            }
            self.steps.push(*step);
        }
        true
    }

    /// The side given gives up a single game.
    pub fn resign(&mut self, side: Side) -> bool {
        if self.is_over() {
            return false;
        }
        if !self.steps.is_empty() {
            self.close_turn();
        }
        self.left.clear();
        self.outcome = Some(Outcome {
            winner: side.other(),
            ending: Ending::Resignation,
        });
        true
    }
}

fn parse_place(text: &str) -> Option<Place> {
    match text.to_ascii_lowercase().as_str() {
        "bar" | "b" => Some(Place::Bar),
        "off" | "o" | "0" => Some(Place::Off),
        "25" => Some(Place::Bar),
        number => number
            .parse::<u8>()
            .ok()
            .filter(|n| (1..=24).contains(n))
            .map(Place::Point),
    }
}
