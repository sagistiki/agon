//! The Agon deck, embedded here as PNG: the vintage Art Nouveau deck (52 faces with gilded
//! frames and double-headed court cards, the red back), made from one sheet by Nano Banana 3
//! and finished in code (`scripts/cards_cut.py`, `cards_numbers.py`, `cards_install.py`);
//! clay chips of 5, 25, 100 and 500 and the felt table in its wooden rail (`scripts/cards.py`).

pub mod set3d;

use std::collections::HashMap;
use std::sync::OnceLock;

use tiny_skia::Pixmap;

/// A card's width over its height: the sheet's own proportion, a little taller than a poker card.
pub const ASPECT: f32 = 672.0 / 984.0;
/// The table picture's width over its height.
pub const TABLE_ASPECT: f32 = 1.6;

/// The chip values, smallest first.
pub const CHIPS: [u32; 4] = [5, 25, 100, 500];

/// A face's PNG, by its name: rank `2`..`9`, `T`, `J`, `Q`, `K`, `A` and suit `s h d c`.
pub fn face_png(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "2s" => include_bytes!("../assets/2s.png"),
        "3s" => include_bytes!("../assets/3s.png"),
        "4s" => include_bytes!("../assets/4s.png"),
        "5s" => include_bytes!("../assets/5s.png"),
        "6s" => include_bytes!("../assets/6s.png"),
        "7s" => include_bytes!("../assets/7s.png"),
        "8s" => include_bytes!("../assets/8s.png"),
        "9s" => include_bytes!("../assets/9s.png"),
        "Ts" => include_bytes!("../assets/Ts.png"),
        "Js" => include_bytes!("../assets/Js.png"),
        "Qs" => include_bytes!("../assets/Qs.png"),
        "Ks" => include_bytes!("../assets/Ks.png"),
        "As" => include_bytes!("../assets/As.png"),
        "2h" => include_bytes!("../assets/2h.png"),
        "3h" => include_bytes!("../assets/3h.png"),
        "4h" => include_bytes!("../assets/4h.png"),
        "5h" => include_bytes!("../assets/5h.png"),
        "6h" => include_bytes!("../assets/6h.png"),
        "7h" => include_bytes!("../assets/7h.png"),
        "8h" => include_bytes!("../assets/8h.png"),
        "9h" => include_bytes!("../assets/9h.png"),
        "Th" => include_bytes!("../assets/Th.png"),
        "Jh" => include_bytes!("../assets/Jh.png"),
        "Qh" => include_bytes!("../assets/Qh.png"),
        "Kh" => include_bytes!("../assets/Kh.png"),
        "Ah" => include_bytes!("../assets/Ah.png"),
        "2d" => include_bytes!("../assets/2d.png"),
        "3d" => include_bytes!("../assets/3d.png"),
        "4d" => include_bytes!("../assets/4d.png"),
        "5d" => include_bytes!("../assets/5d.png"),
        "6d" => include_bytes!("../assets/6d.png"),
        "7d" => include_bytes!("../assets/7d.png"),
        "8d" => include_bytes!("../assets/8d.png"),
        "9d" => include_bytes!("../assets/9d.png"),
        "Td" => include_bytes!("../assets/Td.png"),
        "Jd" => include_bytes!("../assets/Jd.png"),
        "Qd" => include_bytes!("../assets/Qd.png"),
        "Kd" => include_bytes!("../assets/Kd.png"),
        "Ad" => include_bytes!("../assets/Ad.png"),
        "2c" => include_bytes!("../assets/2c.png"),
        "3c" => include_bytes!("../assets/3c.png"),
        "4c" => include_bytes!("../assets/4c.png"),
        "5c" => include_bytes!("../assets/5c.png"),
        "6c" => include_bytes!("../assets/6c.png"),
        "7c" => include_bytes!("../assets/7c.png"),
        "8c" => include_bytes!("../assets/8c.png"),
        "9c" => include_bytes!("../assets/9c.png"),
        "Tc" => include_bytes!("../assets/Tc.png"),
        "Jc" => include_bytes!("../assets/Jc.png"),
        "Qc" => include_bytes!("../assets/Qc.png"),
        "Kc" => include_bytes!("../assets/Kc.png"),
        "Ac" => include_bytes!("../assets/Ac.png"),
        _ => return None,
    })
}

/// A card's tag: its rank and suit large on a paper plate, for pictures a model reads.
pub fn tag_png(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "2s" => include_bytes!("../assets/tag-2s.png"),
        "3s" => include_bytes!("../assets/tag-3s.png"),
        "4s" => include_bytes!("../assets/tag-4s.png"),
        "5s" => include_bytes!("../assets/tag-5s.png"),
        "6s" => include_bytes!("../assets/tag-6s.png"),
        "7s" => include_bytes!("../assets/tag-7s.png"),
        "8s" => include_bytes!("../assets/tag-8s.png"),
        "9s" => include_bytes!("../assets/tag-9s.png"),
        "Ts" => include_bytes!("../assets/tag-Ts.png"),
        "Js" => include_bytes!("../assets/tag-Js.png"),
        "Qs" => include_bytes!("../assets/tag-Qs.png"),
        "Ks" => include_bytes!("../assets/tag-Ks.png"),
        "As" => include_bytes!("../assets/tag-As.png"),
        "2h" => include_bytes!("../assets/tag-2h.png"),
        "3h" => include_bytes!("../assets/tag-3h.png"),
        "4h" => include_bytes!("../assets/tag-4h.png"),
        "5h" => include_bytes!("../assets/tag-5h.png"),
        "6h" => include_bytes!("../assets/tag-6h.png"),
        "7h" => include_bytes!("../assets/tag-7h.png"),
        "8h" => include_bytes!("../assets/tag-8h.png"),
        "9h" => include_bytes!("../assets/tag-9h.png"),
        "Th" => include_bytes!("../assets/tag-Th.png"),
        "Jh" => include_bytes!("../assets/tag-Jh.png"),
        "Qh" => include_bytes!("../assets/tag-Qh.png"),
        "Kh" => include_bytes!("../assets/tag-Kh.png"),
        "Ah" => include_bytes!("../assets/tag-Ah.png"),
        "2d" => include_bytes!("../assets/tag-2d.png"),
        "3d" => include_bytes!("../assets/tag-3d.png"),
        "4d" => include_bytes!("../assets/tag-4d.png"),
        "5d" => include_bytes!("../assets/tag-5d.png"),
        "6d" => include_bytes!("../assets/tag-6d.png"),
        "7d" => include_bytes!("../assets/tag-7d.png"),
        "8d" => include_bytes!("../assets/tag-8d.png"),
        "9d" => include_bytes!("../assets/tag-9d.png"),
        "Td" => include_bytes!("../assets/tag-Td.png"),
        "Jd" => include_bytes!("../assets/tag-Jd.png"),
        "Qd" => include_bytes!("../assets/tag-Qd.png"),
        "Kd" => include_bytes!("../assets/tag-Kd.png"),
        "Ad" => include_bytes!("../assets/tag-Ad.png"),
        "2c" => include_bytes!("../assets/tag-2c.png"),
        "3c" => include_bytes!("../assets/tag-3c.png"),
        "4c" => include_bytes!("../assets/tag-4c.png"),
        "5c" => include_bytes!("../assets/tag-5c.png"),
        "6c" => include_bytes!("../assets/tag-6c.png"),
        "7c" => include_bytes!("../assets/tag-7c.png"),
        "8c" => include_bytes!("../assets/tag-8c.png"),
        "9c" => include_bytes!("../assets/tag-9c.png"),
        "Tc" => include_bytes!("../assets/tag-Tc.png"),
        "Jc" => include_bytes!("../assets/tag-Jc.png"),
        "Qc" => include_bytes!("../assets/tag-Qc.png"),
        "Kc" => include_bytes!("../assets/tag-Kc.png"),
        "Ac" => include_bytes!("../assets/tag-Ac.png"),
        _ => return None,
    })
}

/// A suit as a white mark on transparency, to be tinted: `s h d c`.
pub fn mark_png(suit: char) -> Option<&'static [u8]> {
    Some(match suit {
        's' => include_bytes!("../assets/mark-s.png"),
        'h' => include_bytes!("../assets/mark-h.png"),
        'd' => include_bytes!("../assets/mark-d.png"),
        'c' => include_bytes!("../assets/mark-c.png"),
        _ => return None,
    })
}

pub fn back_png() -> &'static [u8] {
    include_bytes!("../assets/back.png")
}

pub fn chip_png(value: u32) -> Option<&'static [u8]> {
    Some(match value {
        5 => include_bytes!("../assets/chip-5.png"),
        25 => include_bytes!("../assets/chip-25.png"),
        100 => include_bytes!("../assets/chip-100.png"),
        500 => include_bytes!("../assets/chip-500.png"),
        _ => return None,
    })
}

pub fn table_png() -> &'static [u8] {
    include_bytes!("../assets/table.png")
}

/// A face, decoded once.
pub fn face(name: &str) -> Option<&'static Pixmap> {
    static FACES: OnceLock<HashMap<String, Pixmap>> = OnceLock::new();
    FACES
        .get_or_init(|| {
            let mut all = HashMap::new();
            for s in ['s', 'h', 'd', 'c'] {
                for r in "23456789TJQKA".chars() {
                    let name = format!("{r}{s}");
                    if let Some(p) = face_png(&name).and_then(|b| Pixmap::decode_png(b).ok()) {
                        all.insert(name, p);
                    }
                }
            }
            all
        })
        .get(name)
}

/// A card's tag, decoded once.
pub fn tag(name: &str) -> Option<&'static Pixmap> {
    static TAGS: OnceLock<HashMap<String, Pixmap>> = OnceLock::new();
    TAGS.get_or_init(|| {
        let mut all = HashMap::new();
        for s in ['s', 'h', 'd', 'c'] {
            for r in "23456789TJQKA".chars() {
                let name = format!("{r}{s}");
                if let Some(p) = tag_png(&name).and_then(|b| Pixmap::decode_png(b).ok()) {
                    all.insert(name, p);
                }
            }
        }
        all
    })
    .get(name)
}

/// A suit's mark, decoded once.
pub fn mark(suit: char) -> Option<&'static Pixmap> {
    static MARKS: OnceLock<Vec<(char, Pixmap)>> = OnceLock::new();
    MARKS
        .get_or_init(|| {
            ['s', 'h', 'd', 'c']
                .into_iter()
                .filter_map(|s| mark_png(s).and_then(|b| Pixmap::decode_png(b).ok()).map(|p| (s, p)))
                .collect()
        })
        .iter()
        .find(|(s, _)| *s == suit)
        .map(|(_, p)| p)
}

pub fn back() -> &'static Pixmap {
    static BACK: OnceLock<Pixmap> = OnceLock::new();
    BACK.get_or_init(|| Pixmap::decode_png(back_png()).expect("the back decodes"))
}

pub fn chip(value: u32) -> Option<&'static Pixmap> {
    static CHIP: OnceLock<Vec<(u32, Pixmap)>> = OnceLock::new();
    CHIP.get_or_init(|| {
        CHIPS
            .iter()
            .filter_map(|&v| chip_png(v).and_then(|b| Pixmap::decode_png(b).ok()).map(|p| (v, p)))
            .collect()
    })
    .iter()
    .find(|(v, _)| *v == value)
    .map(|(_, p)| p)
}

pub fn table() -> &'static Pixmap {
    static TABLE: OnceLock<Pixmap> = OnceLock::new();
    TABLE.get_or_init(|| Pixmap::decode_png(table_png()).expect("the table decodes"))
}

/// An amount as chips, the largest first: (value, how many).
pub fn chips_for(mut amount: u32) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    for &value in CHIPS.iter().rev() {
        let n = amount / value;
        if n > 0 {
            out.push((value, n));
            amount -= n * value;
        }
    }
    if amount > 0 {
        // Below the smallest chip: one more of it.
        match out.last_mut() {
            Some((5, n)) => *n += 1,
            _ => out.push((5, 1)),
        }
    }
    out
}

/// An amount as piles of chips, side by side: at most ten chips a pile, at most `most` piles.
pub fn piles(amount: u32, most: usize) -> Vec<(u32, u32)> {
    chips_for(amount)
        .into_iter()
        .flat_map(|(v, n)| std::iter::repeat_n((v, 10), (n / 10) as usize).chain((n % 10 > 0).then_some((v, n % 10))))
        .take(most)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_whole_deck_decodes() {
        for s in ['s', 'h', 'd', 'c'] {
            for r in "23456789TJQKA".chars() {
                let face = face(&format!("{r}{s}")).expect("a face");
                assert!((face.width() as f32 / face.height() as f32 - ASPECT).abs() < 0.01);
                assert!(tag(&format!("{r}{s}")).is_some());
            }
        }
        assert!(back().width() > 100);
        assert!(['s', 'h', 'd', 'c'].iter().all(|s| mark(*s).is_some()));
        for v in CHIPS {
            assert!(chip(v).is_some());
        }
        assert!(table().width() >= 1600);
        assert_eq!(chips_for(1135), vec![(500, 2), (100, 1), (25, 1), (5, 2)]);
        assert_eq!(chips_for(20), vec![(5, 4)]);
    }
}
