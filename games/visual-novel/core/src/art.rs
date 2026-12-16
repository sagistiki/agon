//! A chapter's picture: ASCII art the model writes, and its colours.
//!
//! The art is written plain, exactly as it shows. Colour comes beside it, so it can never move
//! a letter: `colors:` gives letters their colour wherever they stand (`~ b`: every `~` blue),
//! and an optional `mask:` gives single places theirs, a grid of the art's shape with one colour
//! letter per place (`.` or a space for none). Sixteen colours by letter; upper case is the same
//! colour glowing brighter. A letter with neither takes the world's ink. Every letter takes one
//! column: the grid is at most `MAX_COLUMNS` wide and `MAX_ROWS` high.

use std::fmt;

pub const MAX_COLUMNS: usize = 64;
pub const MAX_ROWS: usize = 18;

/// The sixteen colours, by the letter that names them.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Colour {
    White,
    Grey,
    DarkGrey,
    Red,
    Orange,
    Yellow,
    Amber,
    Green,
    Lime,
    Cyan,
    Blue,
    Navy,
    Violet,
    Pink,
    Brown,
    Skin,
}

impl Colour {
    pub const ALL: [Colour; 16] = [
        Colour::White,
        Colour::Grey,
        Colour::DarkGrey,
        Colour::Red,
        Colour::Orange,
        Colour::Yellow,
        Colour::Amber,
        Colour::Green,
        Colour::Lime,
        Colour::Cyan,
        Colour::Blue,
        Colour::Navy,
        Colour::Violet,
        Colour::Pink,
        Colour::Brown,
        Colour::Skin,
    ];

    pub fn letter(self) -> char {
        match self {
            Colour::White => 'w',
            Colour::Grey => 'k',
            Colour::DarkGrey => 'd',
            Colour::Red => 'r',
            Colour::Orange => 'o',
            Colour::Yellow => 'y',
            Colour::Amber => 'a',
            Colour::Green => 'g',
            Colour::Lime => 'l',
            Colour::Cyan => 'c',
            Colour::Blue => 'b',
            Colour::Navy => 'n',
            Colour::Violet => 'p',
            Colour::Pink => 'm',
            Colour::Brown => 't',
            Colour::Skin => 's',
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Colour::White => "white",
            Colour::Grey => "grey",
            Colour::DarkGrey => "dark grey",
            Colour::Red => "red",
            Colour::Orange => "orange",
            Colour::Yellow => "yellow",
            Colour::Amber => "amber",
            Colour::Green => "green",
            Colour::Lime => "lime",
            Colour::Cyan => "cyan",
            Colour::Blue => "blue",
            Colour::Navy => "navy",
            Colour::Violet => "violet",
            Colour::Pink => "pink",
            Colour::Brown => "brown",
            Colour::Skin => "skin",
        }
    }

    /// The colour a letter names, and whether it glows (upper case).
    pub fn from_letter(c: char) -> Option<Ink> {
        let colour = Colour::ALL.into_iter().find(|k| k.letter() == c.to_ascii_lowercase())?;
        Some(Ink { colour, bright: c.is_ascii_uppercase() })
    }

    /// "w white, k grey, ...": the colours as a line, for the model.
    pub fn legend() -> String {
        Colour::ALL.iter().map(|c| format!("{} {}", c.letter(), c.name())).collect::<Vec<_>>().join(", ")
    }
}

/// A colour as painted: the colour, and whether it glows.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Ink {
    pub colour: Colour,
    pub bright: bool,
}

/// One place of the grid: its letter and its ink (`None`: the world's).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cell {
    pub ch: char,
    pub ink: Option<Ink>,
}

/// A picture: rows of cells, every row as wide as it was written (trailing spaces cut).
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Art {
    /// The art as the model wrote it (dedented, fences and blank ends cut).
    pub source: String,
    /// Its `colors:` and `mask:` as written (empty when none).
    pub colors: String,
    pub mask: String,
    pub rows: Vec<Vec<Cell>>,
}

impl Art {
    pub fn width(&self) -> usize {
        self.rows.iter().map(Vec::len).max().unwrap_or(0)
    }

    pub fn height(&self) -> usize {
        self.rows.len()
    }

    /// The letters without colour, row by row.
    pub fn plain(&self) -> String {
        self.rows.iter().map(|r| r.iter().map(|c| c.ch).collect::<String>()).collect::<Vec<_>>().join("\n")
    }

    /// Reads art with no colour of its own.
    pub fn parse(text: &str) -> Result<Art, String> {
        Art::coloured(text, "", "")
    }

    /// Reads the art, its colours by letter and its mask. Errors say which lines are at fault.
    pub fn coloured(text: &str, colors: &str, mask: &str) -> Result<Art, String> {
        let lines = block(text, false);
        if lines.is_empty() {
            return Err("The art is empty: draw the moment in ASCII under 'art:'.".into());
        }
        let mut faults: Vec<String> = Vec::new();
        let mut strange: Vec<char> = Vec::new();
        let mut rows: Vec<Vec<Cell>> = Vec::with_capacity(lines.len());
        for (n, line) in lines.iter().enumerate() {
            let row: Vec<Cell> = line.chars().map(|ch| Cell { ch, ink: None }).collect();
            for cell in &row {
                if !allowed(cell.ch) && !strange.contains(&cell.ch) {
                    strange.push(cell.ch);
                }
            }
            if row.len() > MAX_COLUMNS {
                faults.push(format!("line {} is {} columns wide (at most {MAX_COLUMNS})", n + 1, row.len()));
            }
            rows.push(row);
        }
        if rows.len() > MAX_ROWS {
            faults.push(format!("the art has {} rows (at most {MAX_ROWS})", rows.len()));
        }
        if !strange.is_empty() {
            let list: String = strange.iter().map(|c| format!("'{c}'")).collect::<Vec<_>>().join(" ");
            faults.push(format!(
                "letters that do not fit the grid: {list} (use ASCII, box drawing, block elements and simple shapes; no emoji and no words in other scripts)"
            ));
        }
        if !faults.is_empty() {
            return Err(format!("The art does not fit: {}.", faults.join("; ")));
        }
        // Colours by letter, then the mask over them.
        let by_letter = letter_colours(colors)?;
        for row in &mut rows {
            for cell in row.iter_mut() {
                if let Some((_, ink)) = by_letter.iter().find(|(c, _)| *c == cell.ch) {
                    cell.ink = Some(*ink);
                }
            }
        }
        let mask_lines = block(mask, true);
        if mask_lines.len() > rows.len() {
            return Err(format!("The mask has {} rows but the art {}: it has the art's shape.", mask_lines.len(), rows.len()));
        }
        for (n, line) in mask_lines.iter().enumerate() {
            for (i, m) in line.chars().enumerate() {
                if m == ' ' || m == '.' {
                    continue;
                }
                let Some(ink) = Colour::from_letter(m) else {
                    return Err(format!("mask line {}: '{m}' names no colour (the colours: {}; '.' for none)", n + 1, Colour::legend()));
                };
                if let Some(cell) = rows[n].get_mut(i) {
                    cell.ink = Some(ink);
                }
            }
        }
        Ok(Art { source: lines.join("\n"), colors: colors.trim().to_owned(), mask: mask_lines.join("\n"), rows })
    }
}

impl fmt::Display for Art {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.source)
    }
}

/// The lines of a block as drawn: fences, blank ends and the indent they all share cut, tabs as
/// four columns, trailing spaces cut. In a mask (`dots`), '.' counts as blank at the ends.
fn block(text: &str, dots: bool) -> Vec<String> {
    let blank = |l: &str| l.chars().all(|c| c == ' ' || (dots && c == '.'));
    let mut lines: Vec<String> = text
        .replace("\r\n", "\n")
        .split('\n')
        .filter(|l| !l.trim_start().starts_with("```"))
        .map(expand_tabs)
        .map(|l| l.trim_end().to_owned())
        .collect();
    while lines.first().is_some_and(|l| l.trim().is_empty()) {
        lines.remove(0);
    }
    while lines.last().is_some_and(|l| blank(l)) {
        lines.pop();
    }
    let indent = lines.iter().filter(|l| !l.trim().is_empty()).map(|l| l.chars().take_while(|c| *c == ' ').count()).min().unwrap_or(0);
    lines.iter().map(|l| l.chars().skip(indent).collect()).collect()
}

/// `colors:` as (letter, ink) pairs: each line some letters, a space and a colour letter
/// (`~ b`, `*+ Y`). A line may hold several pairs split by ';'.
fn letter_colours(text: &str) -> Result<Vec<(char, Ink)>, String> {
    let mut out: Vec<(char, Ink)> = Vec::new();
    for pair in text.lines().flat_map(|l| l.split(" ; ")).map(str::trim).filter(|p| !p.is_empty()) {
        let (letters, colour) = pair
            .rsplit_once(char::is_whitespace)
            .ok_or_else(|| format!("colors: '{pair}' is letters, a space and a colour letter, as '~ b'"))?;
        let colour = colour.trim().trim_start_matches(['=', ':', '→']).trim();
        let mut cs = colour.chars();
        let ink = match (cs.next(), cs.next()) {
            (Some(c), None) => Colour::from_letter(c),
            _ => None,
        }
        .ok_or_else(|| format!("colors: '{colour}' names no colour (the colours: {})", Colour::legend()))?;
        for c in letters.trim().trim_end_matches(['=', ':', '→']).chars().filter(|c| *c != ' ') {
            out.retain(|(k, _)| *k != c);
            out.push((c, ink));
        }
    }
    Ok(out)
}

fn expand_tabs(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut column = 0;
    for c in line.chars() {
        if c == '\t' {
            let to = (column / 4 + 1) * 4;
            out.extend(std::iter::repeat_n(' ', to - column));
            column = to;
        } else {
            out.push(c);
            column += 1;
        }
    }
    out
}

/// Whether a letter takes exactly one column in the terminal's face: printable ASCII, a few
/// signs of Latin-1, box drawing, block elements, geometric shapes, arrows and some symbols.
pub fn allowed(c: char) -> bool {
    matches!(c, ' '..='~')
        || matches!(c, '\u{2500}'..='\u{259F}')
        || matches!(c, '\u{25A0}'..='\u{25FF}')
        || matches!(c, '\u{2190}'..='\u{2195}')
        || "·•°×÷±¦§¶«»¬¯´¸¹²³¼½¾¿¡£¥¢©®…‰′″‹›€™∙∞≈≡≤≥√∩⌐⌠⌡♪".contains(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_by_letter_and_by_mask() {
        let art = Art::coloured("~~*~\n#..#", "~ b\n* Y ; # r", "....\n.gg").expect("reads");
        assert_eq!(art.plain(), "~~*~\n#..#");
        assert_eq!(art.rows[0][0].ink, Some(Ink { colour: Colour::Blue, bright: false }));
        assert_eq!(art.rows[0][2].ink, Some(Ink { colour: Colour::Yellow, bright: true }));
        assert_eq!(art.rows[1][0].ink, Some(Ink { colour: Colour::Red, bright: false }));
        assert_eq!(art.rows[1][1].ink, Some(Ink { colour: Colour::Green, bright: false }), "the mask wins");
        assert_eq!(art.rows[1][3].ink, Some(Ink { colour: Colour::Red, bright: false }));
    }

    #[test]
    fn a_mask_too_tall_or_a_strange_colour_is_refused() {
        assert!(Art::coloured("x", "", "a\nb").unwrap_err().contains("mask has 2 rows"));
        assert!(Art::coloured("x", "x q", "").unwrap_err().contains("names no colour"));
        assert!(Art::coloured("x", "", "z").unwrap_err().contains("names no colour"));
    }
}
