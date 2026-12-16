//! The typewriter's pace and its voice: when each letter appears, and the syllable it says.
//!
//! The voice is Animalese, as Animal Crossing's people talk: each spoken letter plays a tiny
//! syllable (a consonant kind and a vowel, from `game_sound`'s bank made with Tymbal), sped up so
//! the pitch rises and the words blur into a babble. Every second letter of a word speaks. The
//! narrator is lower; words inside quotation marks are a character speaking, higher.

/// Letters a second while typing.
pub const PACE: f64 = 46.0;

/// The consonant kinds of the bank, in its order.
const NONE: usize = 0;
const VOICED: usize = 1;
const STOP: usize = 2;
const NASAL: usize = 3;
const HISS: usize = 4;
const GLIDE: usize = 5;

const A: usize = 0;
const E: usize = 1;
const I: usize = 2;
const O: usize = 3;
const U: usize = 4;

/// When each letter of `text` appears, in seconds from the start: a steady pace with a breath
/// after a sentence, a shorter one after a comma, and a pause at a new paragraph.
pub fn schedule(text: &str) -> Vec<f64> {
    let mut times = Vec::with_capacity(text.len());
    let mut t = 0.0;
    let mut previous = ' ';
    for c in text.chars() {
        t += match previous {
            '.' | '!' | '?' | '…' => 0.30,
            ',' | ';' | ':' | '—' | '–' => 0.12,
            '\n' => 0.25,
            _ => 0.0,
        } * if c == ' ' || c == '\n' || c == '"' { 1.0 } else { 0.4 };
        times.push(t);
        t += 1.0 / PACE;
        previous = c;
    }
    times
}

/// How many letters of `times` show at `elapsed` seconds.
pub fn shown(times: &[f64], elapsed: f64) -> usize {
    times.partition_point(|t| *t <= elapsed)
}

/// The syllable a letter says, from the letter and the one after it; `None` for a letter that
/// stays silent (spaces, signs, digits).
pub fn syllable(c: char, next: Option<char>) -> Option<usize> {
    let (onset, vowel) = match c {
        // Hebrew: each letter its consonant, the vowel from the next letter where it tells.
        'א' => (NONE, A),
        'ב' => (VOICED, A),
        'ג' => (VOICED, I),
        'ד' => (VOICED, O),
        'ה' => (HISS, E),
        'ו' => (GLIDE, O),
        'ז' => (HISS, E),
        'ח' => (HISS, A),
        'ט' => (STOP, E),
        'י' => (GLIDE, I),
        'כ' | 'ך' => (STOP, A),
        'ל' => (GLIDE, E),
        'מ' | 'ם' => (NASAL, A),
        'נ' | 'ן' => (NASAL, E),
        'ס' => (HISS, A),
        'ע' => (NONE, E),
        'פ' | 'ף' => (STOP, O),
        'צ' | 'ץ' => (HISS, I),
        'ק' => (STOP, U),
        'ר' => (GLIDE, A),
        'ש' => (HISS, I),
        'ת' => (STOP, A),
        // Latin.
        _ if c.is_alphabetic() && c.is_ascii() => {
            let l = c.to_ascii_lowercase();
            let vowel_of = |v: char| match v {
                'a' => Some(A),
                'e' => Some(E),
                'i' | 'y' => Some(I),
                'o' => Some(O),
                'u' => Some(U),
                _ => None,
            };
            if let Some(v) = vowel_of(l) {
                (NONE, v)
            } else {
                let onset = match l {
                    'b' | 'd' | 'g' | 'j' => VOICED,
                    'p' | 't' | 'k' | 'c' | 'q' | 'x' => STOP,
                    'm' | 'n' => NASAL,
                    's' | 'z' | 'f' | 'h' => HISS,
                    _ => GLIDE,
                };
                let v = next.map(|n| n.to_ascii_lowercase()).and_then(vowel_of).unwrap_or((l as usize) % 5);
                (onset, v)
            }
        }
        // Any other letter of any script: a syllable from its code.
        _ if c.is_alphabetic() => ((c as usize) % 6, (c as usize / 6) % 5),
        _ => return None,
    };
    let vowel = match next {
        Some('ו') if onset != NONE => if (c as usize).is_multiple_of(2) { O } else { U },
        Some('י') if onset != NONE => I,
        _ => vowel,
    };
    Some(onset * 5 + vowel)
}

/// Which letters of `text` speak, with their syllable and how fast (its pitch): every second
/// letter of a word, the narrator at `base`, inside quotation marks a third higher, a little
/// lift on the last words of a question.
pub fn voice(text: &str, base: f32) -> Vec<Option<(usize, f32)>> {
    let letters: Vec<char> = text.chars().collect();
    let mut out = Vec::with_capacity(letters.len());
    let mut quoted = false;
    let mut in_word = 0usize;
    for (i, &c) in letters.iter().enumerate() {
        if matches!(c, '"' | '“' | '”' | '״' | '„' | '«' | '»') {
            quoted = !quoted;
        }
        if !c.is_alphabetic() {
            in_word = 0;
            out.push(None);
            continue;
        }
        in_word += 1;
        let speaks = in_word % 2 == 1;
        let next = letters.get(i + 1).copied();
        let question = letters[i..].iter().take(14).take_while(|c| !matches!(c, '.' | '!')).any(|c| *c == '?');
        let jitter = 1.0 + ((c as u32 * 7 + i as u32 * 3) % 9) as f32 * 0.006 - 0.024;
        let speed = base * if quoted { 1.3 } else { 1.0 } * if question { 1.08 } else { 1.0 } * jitter;
        out.push(speaks.then(|| syllable(c, next).map(|s| (s, speed))).flatten());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_appear_in_order_with_breaths() {
        let times = schedule("Hi. Yes");
        assert!(times.windows(2).all(|w| w[1] > w[0]));
        let plain = times[2] - times[1];
        let after_stop = times[3] - times[2];
        assert!(after_stop > plain * 3.0, "a breath after a sentence");
        assert_eq!(shown(&times, -1.0), 0);
        assert_eq!(shown(&times, 99.0), 7);
    }

    #[test]
    fn every_hebrew_letter_speaks_a_syllable_of_the_bank() {
        for c in 'א'..='ת' {
            let s = syllable(c, None).unwrap_or_else(|| panic!("{c} speaks"));
            assert!(s < game_sound::SYLLABLES);
        }
        assert_eq!(syllable(' ', None), None);
        assert_eq!(syllable('7', None), None);
    }

    #[test]
    fn a_character_speaking_is_higher_than_the_narrator() {
        let spoken = voice("אמר \"שלום\"", 1.0);
        let narrator = spoken[0].expect("the first letter speaks").1;
        let character = spoken[5].expect("the first letter in quotes speaks").1;
        assert!(character > narrator * 1.2);
        assert!(spoken[1].is_none(), "every second letter speaks");
    }
}
