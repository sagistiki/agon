//! Benson's test of unconditional life: the chains of one colour that cannot be taken even if
//! their owner never moves again (pass-alive). Such a chain is never proposed dead at the count,
//! and cannot be marked dead.
//!
//! A region is a connected set of points without a stone of the colour. A region is vital to a
//! chain when every empty point in it is a liberty of that chain. Repeatedly: drop the chains
//! with fewer than two vital regions still standing, then drop the regions that border a
//! dropped chain; what is left when nothing changes lives unconditionally.

use std::collections::BTreeSet;

use crate::{Board, Point, Stone};

/// The stones of `colour`'s chains that live unconditionally.
pub fn pass_alive(board: &Board, colour: Stone) -> BTreeSet<Point> {
    let n = board.n();
    let size = usize::from(n) * usize::from(n);
    let slot = |p: Point| usize::from(p.row) * usize::from(n) + usize::from(p.col);
    const NONE: usize = usize::MAX;

    // The chains of the colour.
    let mut chain_of = vec![NONE; size];
    let mut chains: Vec<Vec<Point>> = Vec::new();
    for p in board.points() {
        if board.at(p) == Some(colour) && chain_of[slot(p)] == NONE
            && let Some(chain) = board.chain(p)
        {
            for s in &chain.stones {
                chain_of[slot(*s)] = chains.len();
            }
            chains.push(chain.stones);
        }
    }
    if chains.is_empty() {
        return BTreeSet::new();
    }

    // The regions, the chains along each, and the chains each is vital to.
    let mut region_of = vec![NONE; size];
    let mut bordering: Vec<BTreeSet<usize>> = Vec::new();
    let mut vital: Vec<BTreeSet<usize>> = Vec::new();
    for p in board.points() {
        if board.at(p) == Some(colour) || region_of[slot(p)] != NONE {
            continue;
        }
        let id = bordering.len();
        let mut points = Vec::new();
        let mut stack = vec![p];
        region_of[slot(p)] = id;
        let mut along = BTreeSet::new();
        while let Some(at) = stack.pop() {
            points.push(at);
            for next in at.neighbours(n) {
                if board.at(next) == Some(colour) {
                    along.insert(chain_of[slot(next)]);
                } else if region_of[slot(next)] == NONE {
                    region_of[slot(next)] = id;
                    stack.push(next);
                }
            }
        }
        let empties: Vec<Point> = points.iter().copied().filter(|q| board.at(*q).is_none()).collect();
        let to: BTreeSet<usize> = along
            .iter()
            .copied()
            .filter(|c| empties.iter().all(|e| e.neighbours(n).iter().any(|q| chain_of[slot(*q)] == *c)))
            .collect();
        bordering.push(along);
        vital.push(to);
    }

    let mut living: BTreeSet<usize> = (0..chains.len()).collect();
    let mut standing: BTreeSet<usize> = (0..bordering.len()).collect();
    loop {
        let weak: Vec<usize> = living.iter().copied().filter(|c| standing.iter().filter(|r| vital[**r].contains(c)).count() < 2).collect();
        for c in &weak {
            living.remove(c);
        }
        let fallen: Vec<usize> = standing.iter().copied().filter(|r| bordering[*r].iter().any(|c| !living.contains(c))).collect();
        for r in &fallen {
            standing.remove(r);
        }
        if weak.is_empty() && fallen.is_empty() {
            break;
        }
    }
    living.into_iter().flat_map(|c| chains[c].clone()).collect()
}
