//! Who owns what: an estimate from random playouts. From the position, both sides play random
//! legal moves until both pass, and each finished board is counted by area. A point's
//! ownership is how often Black ended up owning it less how often White did, over all the
//! playouts: +1 is surely Black's, −1 surely White's. Seeded, so the same position and seed
//! give the same estimate, and stopped early when its time runs out.
//!
//! The moves are random but not foolish: a side never fills one of its own true eyes, never
//! retakes a ko at once, never puts a chain of two stones or more into atari without capturing,
//! takes a chain left in atari beside the last move, saves its own chain there when it can,
//! and mostly answers next to the last move, as a fight is played. Nor does it play inside an
//! empty area only the other side surrounds when the playouts begin: that is the other side's
//! territory, settled when both passed, so the playouts fight only where the two sides meet.
//! Stones standing inside the other side's area make it an area both border, so they are
//! fought over.
//!
//! The count's proposal reads it: a chain the playouts mostly give to the other side is dead,
//! unless it lives unconditionally (Benson), which no estimate overrules.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use game_luck::Luck;

use crate::{Board, Point, Stone, life};

/// Each point's owner over the playouts, from +1 (Black's) to −1 (White's).
#[derive(Clone, Debug, PartialEq)]
pub struct Ownership {
    pub n: u8,
    /// Row by row from the bottom, left to right.
    pub values: Vec<f32>,
    /// How many playouts it rests on.
    pub playouts: u32,
}

impl Ownership {
    /// The ownership of `p`, +1 Black's to −1 White's.
    pub fn at(&self, p: Point) -> f32 {
        self.values.get(usize::from(p.row) * usize::from(self.n) + usize::from(p.col)).copied().unwrap_or(0.0)
    }
}

/// A chain is proposed dead when, on average over its stones, the other side owns it at least
/// this much.
pub const DEAD: f32 = 0.35;

const EMPTY: u8 = 0;
const BLACK: u8 = 1;
const WHITE: u8 = 2;
const EDGE: u8 = 3;
const NOWHERE: u16 = u16::MAX;
/// How often, in a hundred, a playout move answers next to the last one.
const LOCAL: usize = 60;

/// The playouts' luck: Agon's own (xoshiro256**), seeded by the caller, so the same position
/// and seed play the same games.
struct Rng(Luck);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0.below(n as u64) as usize
    }
}

/// A board for playouts: a frame of edge cells round it, and the empty points kept in a list.
#[derive(Clone)]
struct Fast {
    n: usize,
    w: usize,
    cells: Vec<u8>,
    empties: Vec<u16>,
    /// Where each cell stands in `empties`.
    slot: Vec<u16>,
    ko: Option<usize>,
    /// The last stone placed, which the reply looks around.
    last: Option<usize>,
    /// Who may not play on each cell: bit 1 Black, bit 2 White (the other side's territory
    /// when the playouts began).
    banned: Vec<u8>,
}

/// Flood-fill scratch, shared by every playout.
struct Scratch {
    mark: Vec<u32>,
    stamp: u32,
    stack: Vec<usize>,
}

fn other(c: u8) -> u8 {
    if c == BLACK { WHITE } else { BLACK }
}

impl Scratch {
    /// A new mark for a flood fill.
    fn fresh(&mut self) -> u32 {
        self.stamp = self.stamp.wrapping_add(1);
        if self.stamp == 0 {
            self.mark.iter_mut().for_each(|m| *m = 0);
            self.stamp = 1;
        }
        self.stamp
    }
}

/// Up to two distinct liberties, as they are found.
#[derive(Default)]
struct Two {
    found: [usize; 2],
    len: usize,
}

impl Two {
    /// Adds a liberty; true once there are two.
    fn add(&mut self, at: usize) -> bool {
        if !self.found[..self.len].contains(&at) && self.len < 2 {
            self.found[self.len] = at;
            self.len += 1;
        }
        self.len >= 2
    }
}

impl Fast {
    fn new(board: &Board, ko: Option<Point>) -> Fast {
        let n = usize::from(board.n());
        let w = n + 2;
        let mut cells = vec![EDGE; w * w];
        let mut empties = Vec::new();
        let mut slot = vec![NOWHERE; w * w];
        for p in board.points() {
            let pos = (usize::from(p.row) + 1) * w + usize::from(p.col) + 1;
            cells[pos] = match board.at(p) {
                Some(Stone::Black) => BLACK,
                Some(Stone::White) => WHITE,
                None => {
                    slot[pos] = empties.len() as u16;
                    empties.push(pos as u16);
                    EMPTY
                }
            };
        }
        let ko = ko.map(|p| (usize::from(p.row) + 1) * w + usize::from(p.col) + 1);
        let mut fast = Fast { n, w, cells, empties, slot, ko, last: None, banned: Vec::new() };
        fast.banned = fast.territories();
        fast
    }

    /// For each empty area only one side surrounds, the other side may not play there.
    fn territories(&self) -> Vec<u8> {
        let mut banned = vec![0u8; self.cells.len()];
        let mut seen = vec![false; self.cells.len()];
        let mut region = Vec::new();
        let mut stack = Vec::new();
        for start in self.empties.iter().map(|e| usize::from(*e)) {
            if seen[start] {
                continue;
            }
            region.clear();
            stack.push(start);
            seen[start] = true;
            let mut border = 0u8;
            while let Some(at) = stack.pop() {
                region.push(at);
                for next in self.around(at) {
                    match self.cells[next] {
                        EMPTY if !seen[next] => {
                            seen[next] = true;
                            stack.push(next);
                        }
                        BLACK => border |= BLACK,
                        WHITE => border |= WHITE,
                        _ => {}
                    }
                }
            }
            let ban = match border {
                BLACK => WHITE,
                WHITE => BLACK,
                _ => 0,
            };
            for at in &region {
                banned[*at] = ban;
            }
        }
        banned
    }

    /// Whether `colour` may consider `pos` at all: empty and not the other side's territory.
    fn open(&self, pos: usize, colour: u8) -> bool {
        self.cells[pos] == EMPTY && self.banned[pos] & colour == 0
    }

    fn around(&self, pos: usize) -> [usize; 4] {
        [pos - 1, pos + 1, pos - self.w, pos + self.w]
    }

    fn diagonals(&self, pos: usize) -> [usize; 4] {
        [pos - self.w - 1, pos - self.w + 1, pos + self.w - 1, pos + self.w + 1]
    }

    /// Whether the chain on `start` has a liberty other than `besides`.
    fn breathes(&self, start: usize, besides: usize, s: &mut Scratch) -> bool {
        let stamp = s.fresh();
        let colour = self.cells[start];
        s.stack.clear();
        s.stack.push(start);
        s.mark[start] = stamp;
        while let Some(at) = s.stack.pop() {
            for next in self.around(at) {
                let c = self.cells[next];
                if c == EMPTY && next != besides {
                    return true;
                }
                if c == colour && s.mark[next] != stamp {
                    s.mark[next] = stamp;
                    s.stack.push(next);
                }
            }
        }
        false
    }

    /// The liberties of the chain on `start`, up to two.
    fn liberties(&self, start: usize, s: &mut Scratch) -> Two {
        let stamp = s.fresh();
        let colour = self.cells[start];
        let mut two = Two::default();
        s.stack.clear();
        s.stack.push(start);
        s.mark[start] = stamp;
        while let Some(at) = s.stack.pop() {
            for next in self.around(at) {
                let c = self.cells[next];
                if c == EMPTY && two.add(next) {
                    return two;
                }
                if c == colour && s.mark[next] != stamp {
                    s.mark[next] = stamp;
                    s.stack.push(next);
                }
            }
        }
        two
    }

    /// Whether `colour` on `pos` would leave a chain of two stones or more with one liberty,
    /// capturing nothing.
    fn self_atari(&self, pos: usize, colour: u8, s: &mut Scratch) -> bool {
        let near = self.around(pos);
        let mut two = Two::default();
        for q in near {
            if self.cells[q] == EMPTY && two.add(q) {
                return false;
            }
        }
        if near.iter().all(|q| self.cells[*q] != colour) {
            return false;
        }
        if near.iter().any(|q| self.cells[*q] == other(colour) && !self.breathes(*q, pos, s)) {
            return false;
        }
        let stamp = s.fresh();
        for q in near {
            if self.cells[q] != colour || s.mark[q] == stamp {
                continue;
            }
            s.stack.clear();
            s.stack.push(q);
            s.mark[q] = stamp;
            while let Some(at) = s.stack.pop() {
                for next in self.around(at) {
                    let c = self.cells[next];
                    if c == EMPTY && next != pos && two.add(next) {
                        return false;
                    }
                    if c == colour && s.mark[next] != stamp {
                        s.mark[next] = stamp;
                        s.stack.push(next);
                    }
                }
            }
        }
        true
    }

    /// A reply the last move calls for: taking a chain it left in atari, else saving one of
    /// `colour`'s chains it put in atari by extending to its last liberty.
    fn urgent(&self, last: usize, colour: u8, s: &mut Scratch) -> Option<usize> {
        let mut chains = vec![last];
        chains.extend(self.around(last));
        let mut save = None;
        for q in chains {
            let c = self.cells[q];
            if c != BLACK && c != WHITE {
                continue;
            }
            let two = self.liberties(q, s);
            if two.len != 1 {
                continue;
            }
            let at = two.found[0];
            if !self.open(at, colour) {
                continue;
            }
            if c == other(colour) && self.legal(at, colour, s) {
                return Some(at);
            }
            if c == colour && save.is_none() && self.legal(at, colour, s) && !self.self_atari(at, colour, s) {
                save = Some(at);
            }
        }
        save
    }

    /// A true eye of `colour`: every neighbour its own or the edge, and few enemy diagonals
    /// (none on the edge, at most one in the open).
    fn eye(&self, pos: usize, colour: u8) -> bool {
        if self.around(pos).iter().any(|q| self.cells[*q] != colour && self.cells[*q] != EDGE) {
            return false;
        }
        let (mut edge, mut enemy) = (0, 0);
        for d in self.diagonals(pos) {
            match self.cells[d] {
                EDGE => edge += 1,
                c if c == other(colour) => enemy += 1,
                _ => {}
            }
        }
        if edge > 0 { enemy == 0 } else { enemy <= 1 }
    }

    fn legal(&self, pos: usize, colour: u8, s: &mut Scratch) -> bool {
        if self.ko == Some(pos) {
            return false;
        }
        let near = self.around(pos);
        if near.iter().any(|q| self.cells[*q] == EMPTY) {
            return true;
        }
        near.iter().any(|q| {
            let c = self.cells[*q];
            (c == colour && self.breathes(*q, pos, s)) || (c == other(colour) && !self.breathes(*q, pos, s))
        })
    }

    fn take_out(&mut self, pos: usize) {
        let i = self.slot[pos] as usize;
        let last = *self.empties.last().expect("an empty point");
        self.empties.swap_remove(i);
        if usize::from(last) != pos {
            self.slot[usize::from(last)] = i as u16;
        }
        self.slot[pos] = NOWHERE;
    }

    fn put_back(&mut self, pos: usize) {
        self.slot[pos] = self.empties.len() as u16;
        self.empties.push(pos as u16);
    }

    /// Takes off the chain on `start`; how many stones.
    fn remove(&mut self, start: usize, s: &mut Scratch) -> usize {
        let colour = self.cells[start];
        s.stack.clear();
        s.stack.push(start);
        self.cells[start] = EMPTY;
        self.put_back(start);
        let mut taken = 1;
        while let Some(at) = s.stack.pop() {
            for next in self.around(at) {
                if self.cells[next] == colour {
                    self.cells[next] = EMPTY;
                    self.put_back(next);
                    s.stack.push(next);
                    taken += 1;
                }
            }
        }
        taken
    }

    fn play(&mut self, pos: usize, colour: u8, s: &mut Scratch) {
        self.cells[pos] = colour;
        self.take_out(pos);
        let (mut taken, mut last) = (0, 0);
        for q in self.around(pos) {
            if self.cells[q] == other(colour) && !self.breathes(q, usize::MAX, s) {
                taken += self.remove(q, s);
                last = q;
            }
        }
        let lone = self.around(pos).iter().all(|q| self.cells[*q] != colour);
        let free = self.around(pos).iter().filter(|q| self.cells[**q] == EMPTY).count();
        self.ko = (taken == 1 && lone && free == 1).then_some(last);
        self.last = Some(pos);
    }

    /// A move for `colour`: what the last move calls for, else, from a random start, the first
    /// empty point that is legal, not its own eye and not a needless self-atari.
    fn pick(&self, colour: u8, rng: &mut Rng, s: &mut Scratch) -> Option<usize> {
        if let Some(last) = self.last {
            if let Some(at) = self.urgent(last, colour, s) {
                return Some(at);
            }
            // Most moves answer near the last one, as a fight is played.
            if rng.below(100) < LOCAL {
                let near = [last - self.w - 1, last - self.w, last - self.w + 1, last - 1, last + 1, last + self.w - 1, last + self.w, last + self.w + 1];
                let start = rng.below(8);
                if let Some(at) = (0..8).map(|i| near[(start + i) % 8]).find(|pos| self.open(*pos, colour) && !self.eye(*pos, colour) && self.legal(*pos, colour, s) && !self.self_atari(*pos, colour, s)) {
                    return Some(at);
                }
            }
        }
        let len = self.empties.len();
        if len == 0 {
            return None;
        }
        let start = rng.below(len);
        (0..len)
            .map(|i| usize::from(self.empties[(start + i) % len]))
            .find(|pos| self.open(*pos, colour) && !self.eye(*pos, colour) && self.legal(*pos, colour, s) && !self.self_atari(*pos, colour, s))
    }

    fn playout(&mut self, mut colour: u8, rng: &mut Rng, s: &mut Scratch) {
        let mut passes = 0;
        for _ in 0..self.n * self.n * 3 {
            match self.pick(colour, rng, s) {
                Some(pos) => {
                    self.play(pos, colour, s);
                    passes = 0;
                }
                None => {
                    self.ko = None;
                    self.last = None;
                    passes += 1;
                    if passes >= 2 {
                        break;
                    }
                }
            }
            colour = other(colour);
        }
    }

    /// Counts the finished board by area into `totals` (+1 Black's, −1 White's).
    fn count_into(&self, totals: &mut [i32], s: &mut Scratch) {
        let stamp = s.fresh();
        let mut region = Vec::new();
        for row in 0..self.n {
            for col in 0..self.n {
                let pos = (row + 1) * self.w + col + 1;
                let i = row * self.n + col;
                match self.cells[pos] {
                    BLACK => totals[i] += 1,
                    WHITE => totals[i] -= 1,
                    _ if s.mark[pos] == stamp => {}
                    _ => {
                        region.clear();
                        s.stack.clear();
                        s.stack.push(pos);
                        s.mark[pos] = stamp;
                        let mut seen = 0u8;
                        while let Some(at) = s.stack.pop() {
                            region.push(at);
                            for next in self.around(at) {
                                match self.cells[next] {
                                    EMPTY if s.mark[next] != stamp => {
                                        s.mark[next] = stamp;
                                        s.stack.push(next);
                                    }
                                    BLACK => seen |= 1,
                                    WHITE => seen |= 2,
                                    _ => {}
                                }
                            }
                        }
                        let to = match seen {
                            1 => 1,
                            2 => -1,
                            _ => 0,
                        };
                        if to != 0 {
                            for at in &region {
                                let (r, c) = (at / self.w - 1, at % self.w - 1);
                                totals[r * self.n + c] += to;
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The ownership of every point of `board` from up to `playouts` random games, `to_move`
/// first, `ko` the point it may not take at once; stops early when `budget` runs out.
pub fn estimate(board: &Board, to_move: Stone, ko: Option<Point>, playouts: u32, seed: u64, budget: Duration) -> Ownership {
    let started = Instant::now();
    let base = Fast::new(board, ko);
    let mut scratch = Scratch { mark: vec![0; base.cells.len()], stamp: 0, stack: Vec::new() };
    let mut totals = vec![0i32; base.n * base.n];
    let mut rng = Rng(Luck::from_seed(seed));
    let mut work = base.clone();
    let first = if to_move == Stone::Black { BLACK } else { WHITE };
    let mut done = 0u32;
    while done < playouts {
        if done > 0 && started.elapsed() > budget {
            break;
        }
        work.clone_from(&base);
        work.playout(first, &mut rng, &mut scratch);
        work.count_into(&mut totals, &mut scratch);
        done += 1;
    }
    let values = totals.iter().map(|t| *t as f32 / done.max(1) as f32).collect();
    Ownership { n: board.n(), values, playouts: done }
}

/// The stones the count proposes dead: every chain the estimate mostly gives to the other side,
/// except a chain that lives unconditionally.
pub fn propose(board: &Board, own: &Ownership) -> BTreeSet<Point> {
    let mut alive = life::pass_alive(board, Stone::Black);
    alive.extend(life::pass_alive(board, Stone::White));
    let mut dead = BTreeSet::new();
    for chain in board.chains() {
        if chain.stones.iter().any(|s| alive.contains(s)) {
            continue;
        }
        let sign = if chain.colour == Stone::Black { 1.0 } else { -1.0 };
        let mine = chain.stones.iter().map(|s| own.at(*s) * sign).sum::<f32>() / chain.stones.len() as f32;
        if mine <= -DEAD {
            dead.extend(chain.stones);
        }
    }
    dead
}
