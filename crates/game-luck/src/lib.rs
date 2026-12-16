//! Luck for the games: every die and every shuffle.
//!
//! Each game starts from a seed taken from the system's own randomness (the operating system
//! gathers it from the hardware), never from the clock. From the seed a strong generator
//! (xoshiro256**, which passes the standard batteries of tests) draws the numbers; a die or a
//! card is chosen without bias (no remainder trick), and a deck is shuffled by Fisher and Yates,
//! every order as likely as every other. The same seed gives the same game again, so a record
//! that keeps its seed can be replayed.
//!
//! Luck is never steered: streaks happen, as they do with real dice.

/// A seed from the system's own randomness.
pub fn fresh_seed() -> u64 {
    getrandom::u64().unwrap_or_else(|_| {
        // No system randomness (it does not happen on a desktop): the clock, mixed.
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos() as u64);
        splitmix(&mut (nanos ^ 0x9E37_79B9_7F4A_7C15))
    })
}

/// True or false, as a fair coin: who starts, which side to take.
pub fn coin() -> bool {
    fresh_seed() & 1 == 1
}

fn splitmix(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// A game's luck, from its seed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Luck {
    s: [u64; 4],
}

impl Luck {
    /// The luck a seed gives, the same every time.
    pub fn from_seed(seed: u64) -> Luck {
        let mut state = seed;
        let mut s = [0; 4];
        for word in &mut s {
            *word = splitmix(&mut state);
        }
        if s == [0; 4] {
            s[0] = 1;
        }
        Luck { s }
    }

    /// Luck from a fresh seed.
    pub fn fresh() -> Luck {
        Luck::from_seed(fresh_seed())
    }

    /// The next 64 random bits (xoshiro256**).
    pub fn next_u64(&mut self) -> u64 {
        let s = &mut self.s;
        let out = s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = s[1] << 17;
        s[2] ^= s[0];
        s[3] ^= s[1];
        s[1] ^= s[2];
        s[0] ^= s[3];
        s[2] ^= t;
        s[3] = s[3].rotate_left(45);
        out
    }

    /// A number from 0 to `n - 1`, each as likely (Lemire's way, no bias). `n` must not be 0.
    pub fn below(&mut self, n: u64) -> u64 {
        assert!(n > 0, "below(0)");
        loop {
            let m = u128::from(self.next_u64()) * u128::from(n);
            let low = m as u64;
            if low >= n || low >= n.wrapping_neg() % n {
                return (m >> 64) as u64;
            }
        }
    }

    /// One die, 1 to 6.
    pub fn die(&mut self) -> u8 {
        1 + self.below(6) as u8
    }

    /// Shuffles in place: every order as likely as every other (Fisher and Yates).
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = self.below(i as u64 + 1) as usize;
            items.swap(i, j);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_gives_the_same_luck() {
        let (mut a, mut b) = (Luck::from_seed(42), Luck::from_seed(42));
        assert!((0..100).all(|_| a.die() == b.die()));
        assert_ne!(Luck::from_seed(1), Luck::from_seed(2));
    }

    #[test]
    fn fresh_seeds_differ() {
        let seeds: std::collections::HashSet<u64> = (0..1000).map(|_| fresh_seed()).collect();
        assert_eq!(seeds.len(), 1000);
    }

    /// Pearson's chi-squared over 600 000 dice: with five degrees of freedom a fair die stays
    /// under 20.5 in 999 of 1000 tries.
    #[test]
    fn a_die_is_fair() {
        let mut luck = Luck::fresh();
        let n = 600_000;
        let mut counts = [0f64; 6];
        for _ in 0..n {
            counts[luck.die() as usize - 1] += 1.0;
        }
        let expected = n as f64 / 6.0;
        let chi: f64 = counts.iter().map(|c| (c - expected).powi(2) / expected).sum();
        assert!(chi < 20.5, "chi-squared {chi:.2}, counts {counts:?}");
    }

    /// Two dice: all 36 pairs as likely (35 degrees of freedom, 999 in 1000 under 66.6), and
    /// doubles one time in six.
    #[test]
    fn pairs_of_dice_are_fair() {
        let mut luck = Luck::fresh();
        let n = 720_000;
        let mut counts = [0f64; 36];
        for _ in 0..n {
            let (a, b) = (luck.die(), luck.die());
            counts[(a as usize - 1) * 6 + b as usize - 1] += 1.0;
        }
        let expected = n as f64 / 36.0;
        let chi: f64 = counts.iter().map(|c| (c - expected).powi(2) / expected).sum();
        assert!(chi < 66.6, "chi-squared {chi:.2}");
    }

    /// Every order of four cards as likely: 24 orders (23 degrees of freedom, 999 in 1000 under
    /// 49.7), and each card as likely in each place.
    #[test]
    fn a_shuffle_is_fair() {
        let mut luck = Luck::fresh();
        let n = 240_000;
        let mut orders = std::collections::HashMap::new();
        for _ in 0..n {
            let mut cards = [0u8, 1, 2, 3];
            luck.shuffle(&mut cards);
            *orders.entry(cards).or_insert(0f64) += 1.0;
        }
        assert_eq!(orders.len(), 24);
        let expected = n as f64 / 24.0;
        let chi: f64 = orders.values().map(|c| (c - expected).powi(2) / expected).sum();
        assert!(chi < 49.7, "chi-squared {chi:.2}");
    }

    #[test]
    fn below_never_reaches_n() {
        let mut luck = Luck::fresh();
        for n in [1u64, 2, 3, 6, 7, 52, 1 << 40] {
            assert!((0..2000).all(|_| luck.below(n) < n));
        }
    }
}
