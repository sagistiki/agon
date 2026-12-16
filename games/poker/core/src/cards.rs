//! Cards, the deck, and the ranking of hands.

use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub enum Suit {
    Clubs,
    Diamonds,
    Hearts,
    Spades,
}

impl Suit {
    pub const ALL: [Suit; 4] = [Suit::Clubs, Suit::Diamonds, Suit::Hearts, Suit::Spades];

    pub fn letter(self) -> char {
        match self {
            Suit::Clubs => 'c',
            Suit::Diamonds => 'd',
            Suit::Hearts => 'h',
            Suit::Spades => 's',
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Suit::Clubs => "clubs",
            Suit::Diamonds => "diamonds",
            Suit::Hearts => "hearts",
            Suit::Spades => "spades",
        }
    }
}

/// A card: rank 2 to 14 (jack 11, queen 12, king 13, ace 14) and suit.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub struct Card {
    pub rank: u8,
    pub suit: Suit,
}

pub fn rank_char(rank: u8) -> char {
    match rank {
        14 => 'A',
        13 => 'K',
        12 => 'Q',
        11 => 'J',
        10 => 'T',
        n => (b'0' + n) as char,
    }
}

pub fn rank_name(rank: u8, plural: bool) -> &'static str {
    let names = [
        ("two", "twos"),
        ("three", "threes"),
        ("four", "fours"),
        ("five", "fives"),
        ("six", "sixes"),
        ("seven", "sevens"),
        ("eight", "eights"),
        ("nine", "nines"),
        ("ten", "tens"),
        ("jack", "jacks"),
        ("queen", "queens"),
        ("king", "kings"),
        ("ace", "aces"),
    ];
    let (one, many) = names[(rank - 2) as usize];
    if plural { many } else { one }
}

impl Card {
    /// Reads `Ah`, `td`, `10h`, `7S`.
    pub fn parse(text: &str) -> Option<Card> {
        let t = text.trim();
        let (rank_part, suit_part) = t.split_at(t.len().checked_sub(1)?);
        let rank = match rank_part.to_ascii_uppercase().as_str() {
            "A" => 14,
            "K" => 13,
            "Q" => 12,
            "J" => 11,
            "T" | "10" => 10,
            n => n.parse::<u8>().ok().filter(|r| (2..=9).contains(r))?,
        };
        let suit = match suit_part.to_ascii_lowercase().as_str() {
            "c" => Suit::Clubs,
            "d" => Suit::Diamonds,
            "h" => Suit::Hearts,
            "s" => Suit::Spades,
            _ => return None,
        };
        Some(Card { rank, suit })
    }
}

impl fmt::Display for Card {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", rank_char(self.rank), self.suit.letter())
    }
}

/// The 52 cards shuffled from a seed: Fisher and Yates, every order as likely, drawn by a strong
/// generator (see `game_luck`). The same seed gives the same deck.
pub fn shuffled(seed: u64) -> Vec<Card> {
    let mut deck: Vec<Card> = Suit::ALL
        .iter()
        .flat_map(|&suit| (2..=14).map(move |rank| Card { rank, suit }))
        .collect();
    game_luck::Luck::from_seed(seed).shuffle(&mut deck);
    deck
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub enum Category {
    HighCard,
    Pair,
    TwoPair,
    Trips,
    Straight,
    Flush,
    FullHouse,
    Quads,
    StraightFlush,
}

/// What five cards are worth: their category, then the ranks that break ties, highest first.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub struct Value {
    pub category: Category,
    pub ranks: [u8; 5],
}

impl Value {
    /// In words: "a pair of kings", "a full house, sevens over twos".
    pub fn words(&self) -> String {
        let r = self.ranks;
        match self.category {
            Category::HighCard => format!("{} high", rank_name(r[0], false)),
            Category::Pair => format!("a pair of {}", rank_name(r[0], true)),
            Category::TwoPair => format!("two pair, {} and {}", rank_name(r[0], true), rank_name(r[1], true)),
            Category::Trips => format!("three {}", rank_name(r[0], true)),
            Category::Straight => format!("a straight to the {}", rank_name(r[0], false)),
            Category::Flush => format!("a flush, {} high", rank_name(r[0], false)),
            Category::FullHouse => format!("a full house, {} over {}", rank_name(r[0], true), rank_name(r[1], true)),
            Category::Quads => format!("four {}", rank_name(r[0], true)),
            Category::StraightFlush if r[0] == 14 => "a royal flush".to_owned(),
            Category::StraightFlush => format!("a straight flush to the {}", rank_name(r[0], false)),
        }
    }
}

/// The value of exactly five cards.
pub fn value_of_five(cards: &[Card; 5]) -> Value {
    let mut ranks: Vec<u8> = cards.iter().map(|c| c.rank).collect();
    ranks.sort_unstable_by(|a, b| b.cmp(a));
    let flush = cards.iter().all(|c| c.suit == cards[0].suit);
    let mut distinct = ranks.clone();
    distinct.dedup();
    let straight_top = if distinct.len() == 5 && ranks[0] - ranks[4] == 4 {
        Some(ranks[0])
    } else if distinct == [14, 5, 4, 3, 2] {
        Some(5)
    } else {
        None
    };
    // Ranks grouped by how many, the larger groups first, then the higher rank.
    let mut groups: Vec<(u8, u8)> = distinct
        .iter()
        .map(|&r| (ranks.iter().filter(|&&x| x == r).count() as u8, r))
        .collect();
    groups.sort_unstable_by(|a, b| b.cmp(a));
    let mut by_group = [0u8; 5];
    for (i, r) in groups.iter().map(|g| g.1).enumerate() {
        by_group[i] = r;
    }
    let category = match (straight_top, flush, groups[0].0, groups.get(1).map_or(0, |g| g.0)) {
        (Some(_), true, _, _) => Category::StraightFlush,
        (_, _, 4, _) => Category::Quads,
        (_, _, 3, 2) => Category::FullHouse,
        (_, true, _, _) => Category::Flush,
        (Some(_), false, _, _) => Category::Straight,
        (_, _, 3, _) => Category::Trips,
        (_, _, 2, 2) => Category::TwoPair,
        (_, _, 2, _) => Category::Pair,
        _ => Category::HighCard,
    };
    let ranks = match category {
        Category::Straight | Category::StraightFlush => [straight_top.expect("a straight"), 0, 0, 0, 0],
        Category::Flush | Category::HighCard => [ranks[0], ranks[1], ranks[2], ranks[3], ranks[4]],
        _ => by_group,
    };
    Value { category, ranks }
}

/// The best five of any five to seven cards, and which five.
pub fn best(cards: &[Card]) -> (Value, [Card; 5]) {
    assert!((5..=7).contains(&cards.len()));
    let n = cards.len();
    let mut best: Option<(Value, [Card; 5])> = None;
    for a in 0..n {
        for b in a + 1..n {
            // Leave out a and b (when there are seven), or just a (six), or nothing (five).
            let left_out = match n {
                7 => vec![a, b],
                6 if b == a + 1 && a == 0 => vec![b - 1],
                6 => continue,
                _ => vec![],
            };
            let five: Vec<Card> = (0..n).filter(|i| !left_out.contains(i)).map(|i| cards[i]).collect();
            if five.len() != 5 {
                continue;
            }
            let five: [Card; 5] = five.try_into().expect("five");
            let value = value_of_five(&five);
            if best.as_ref().is_none_or(|b| value > b.0) {
                best = Some((value, five));
            }
            if n == 5 {
                return best.expect("one");
            }
        }
    }
    if n == 6 {
        for skip in 0..6 {
            let five: [Card; 5] = (0..6).filter(|&i| i != skip).map(|i| cards[i]).collect::<Vec<_>>().try_into().expect("five");
            let value = value_of_five(&five);
            if best.as_ref().is_none_or(|b| value > b.0) {
                best = Some((value, five));
            }
        }
    }
    best.expect("some five")
}
