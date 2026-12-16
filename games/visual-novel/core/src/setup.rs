//! What a story starts from: a world, an energy, a direction, a length, and a line about the
//! person's character. The person picks them on the screen (or the model names them when it
//! opens the game). Names come in Hebrew and English: the screen's labels are Hebrew when the
//! story is in Hebrew, English otherwise.

use crate::art::Colour;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum World {
    Neon,
    Fog,
    Station,
    Haunted,
    Isles,
    Dungeon,
    Village,
    Free,
}

impl World {
    pub const ALL: [World; 8] = [
        World::Neon,
        World::Fog,
        World::Station,
        World::Haunted,
        World::Isles,
        World::Dungeon,
        World::Village,
        World::Free,
    ];

    pub fn id(self) -> &'static str {
        match self {
            World::Neon => "neon",
            World::Fog => "fog",
            World::Station => "station",
            World::Haunted => "haunted",
            World::Isles => "isles",
            World::Dungeon => "dungeon",
            World::Village => "village",
            World::Free => "free",
        }
    }

    pub fn from_id(id: &str) -> Option<World> {
        World::ALL.into_iter().find(|w| w.id().eq_ignore_ascii_case(id.trim()))
    }

    pub fn name(self, hebrew: bool) -> &'static str {
        match (self, hebrew) {
            (World::Neon, true) => "עיר הניאון",
            (World::Neon, false) => "Neon City",
            (World::Fog, true) => "ממלכת הערפל",
            (World::Fog, false) => "Kingdom of Fog",
            (World::Station, true) => "התחנה האחרונה",
            (World::Station, false) => "The Last Station",
            (World::Haunted, true) => "העיירה הרדופה",
            (World::Haunted, false) => "The Haunted Town",
            (World::Isles, true) => "איי הפיראטים",
            (World::Isles, false) => "Pirate Isles",
            (World::Dungeon, true) => "התהום החיה",
            (World::Dungeon, false) => "The Living Deep",
            (World::Village, true) => "כפר החיות",
            (World::Village, false) => "Animal Village",
            (World::Free, true) => "עולם משלך",
            (World::Free, false) => "Your own world",
        }
    }

    /// One line under the name on its button.
    pub fn line(self, hebrew: bool) -> &'static str {
        match (self, hebrew) {
            (World::Neon, true) => "גשם, ניאון, תאגידים והאקרים",
            (World::Neon, false) => "Rain, neon, corporations and hackers",
            (World::Fog, true) => "טירות, דרקונים וקסם ישן",
            (World::Fog, false) => "Castles, dragons and old magic",
            (World::Station, true) => "תחנת חלל בקצה המפה",
            (World::Station, false) => "A space station at the map's edge",
            (World::Haunted, true) => "ערפל, פעמונים וסודות",
            (World::Haunted, false) => "Fog, bells and secrets",
            (World::Isles, true) => "מפות, ספינות ומכשפת ים",
            (World::Isles, false) => "Maps, ships and a sea witch",
            (World::Dungeon, true) => "חדרים משוגעים, חוקים זרים ואימה חיה",
            (World::Dungeon, false) => "Weird rooms, odd rules, real dread",
            (World::Village, true) => "שכנים חמודים וחיים שקטים",
            (World::Village, false) => "Sweet neighbours, quiet life",
            (World::Free, true) => "תארו את העולם במשפט",
            (World::Free, false) => "Describe the world in a line",
        }
    }

    /// The setting as the model reads it.
    pub fn brief(self) -> &'static str {
        match self {
            World::Neon => "Neon City: a rain-soaked cyberpunk megacity of concrete towers, flickering street stalls, ruthless corporations, desperate hackers, worn-out implants and rogue AIs. Gritty, lived-in and concrete.",
            World::Fog => "The Kingdom of Fog: grounded dark-edged fantasy. Damp stone keeps, ancient woods with strange local customs, rare dragons, mud-stained travellers and magic that always leaves a physical mark.",
            World::Station => "The Last Station: an isolated, creaking space station at the edge of the charted map. Tight corridors, buzzing fluorescents, hydroponics, a frayed crew, black void outside and a signal that shouldn't exist.",
            World::Haunted => "The Haunted Town: a grounded gothic mystery. A small fog-bound town of crooked houses, damp basements, a church bell, old grudges and the dead who still keep habits. Uncanny, quiet and believable.",
            World::Isles => "The Pirate Isles: salt-bitten maritime adventure across wild archipelagos. Creaking hulls, scheming crews, half-burnt charts, port taverns, sudden squalls and a sea witch who collects strange debts.",
            World::Dungeon => "The Living Deep: a wild, unpredictable subterranean world in the spirit of dark tabletop Dungeons & Dragons. Shifting stone chambers, bizarre bargains, eccentric survivors, sudden twists of luck and grounded, physical horror — strange rules that actually kill if broken.",
            World::Village => "Animal Village: a cosy village of talking animal neighbours, gardens, a little shop, seasons and festivals. Warm, gentle and funny; small stakes that genuinely matter.",
            World::Free => "A world the person describes in their own words (below).",
        }
    }

    /// The ink of untagged letters in this world's pictures.
    pub fn ink(self) -> Colour {
        match self {
            World::Neon => Colour::Cyan,
            World::Fog => Colour::Amber,
            World::Station => Colour::Blue,
            World::Haunted => Colour::Grey,
            World::Isles => Colour::Lime,
            World::Dungeon => Colour::Orange,
            World::Village => Colour::Pink,
            World::Free => Colour::White,
        }
    }

    /// Colours that suit the world, as a hint to the model.
    pub fn colours(self) -> &'static str {
        match self {
            World::Neon => "cyan, pink, violet, blue, yellow for neon; navy and dark grey for the night",
            World::Fog => "amber, brown, green, grey; yellow for fire and magic",
            World::Station => "blue, white, cyan, grey; red and orange for alarms",
            World::Haunted => "grey, dark grey, navy; red sparingly; pale yellow for candles",
            World::Isles => "lime, cyan, blue, yellow, brown; orange for sunsets",
            World::Dungeon => "orange, amber, dark grey, grey; red for blood or danger; cyan for eerie magic",
            World::Village => "pink, green, yellow, brown, skin; soft and bright",
            World::Free => "whatever fits the world",
        }
    }

    /// The voice's pitch in this world (1 is the narrator's usual).
    pub fn pitch(self) -> f32 {
        match self {
            World::Neon => 1.0,
            World::Fog => 0.95,
            World::Station => 1.0,
            World::Haunted => 0.88,
            World::Isles => 1.05,
            World::Dungeon => 0.9,
            World::Village => 1.18,
            World::Free => 1.0,
        }
    }

    /// The three directions a story may start from.
    pub fn directions(self, hebrew: bool) -> [&'static str; 3] {
        match (self, hebrew) {
            (World::Neon, true) => ["שוד שהשתבש", "זיכרון שאינו שלך", "בינה מלאכותית מבקשת עזרה"],
            (World::Neon, false) => ["A heist gone wrong", "A memory that isn't yours", "An AI asks for help"],
            (World::Fog, true) => ["הביצה האחרונה של הדרקון", "כתר שאף אחד לא רוצה", "היער זז"],
            (World::Fog, false) => ["The dragon's last egg", "A crown no one wants", "The forest is moving"],
            (World::Station, true) => ["האות מכדור הארץ נפסק", "נוסע סמוי", "התחנה מתעוררת"],
            (World::Station, false) => ["The signal from Earth stopped", "A stowaway", "The station is waking up"],
            (World::Haunted, true) => ["מכתב מהמתים", "הפעמונים מצלצלים בלילה", "בית שזוכר"],
            (World::Haunted, false) => ["A letter from the dead", "The bells ring at night", "A house that remembers"],
            (World::Isles, true) => ["חצי מפה", "מרד עם שחר", "העסקה של מכשפת הים"],
            (World::Isles, false) => ["Half a map", "A mutiny at dawn", "The sea witch's bargain"],
            (World::Dungeon, true) => ["דלת שלא הייתה כאן אתמול", "המפה מציירת את עצמה מחדש", "משהו עוקב אחרי הלפיד"],
            (World::Dungeon, false) => ["A door that wasn't here yesterday", "The map redraws itself", "Something follows the torch"],
            (World::Village, true) => ["שכן חדש", "הפסטיבל בסכנה", "הסוד של העץ הזקן"],
            (World::Village, false) => ["A new neighbour", "The festival is in danger", "The old tree's secret"],
            (World::Free, true) => ["", "", ""],
            (World::Free, false) => ["", "", ""],
        }
    }

    /// The small emblem on its button, written as the model writes its art: the art, and its
    /// colours by letter.
    pub fn emblem(self) -> (&'static str, &'static str) {
        match self {
            World::Neon => (" _||_   |=|\n|[##]| _|=|_\n|[##]||:::::|\n~~~~~~~~~~~~~", "_|= m ; # C ; : Y ; [] p ; ~ b"),
            World::Fog => ("   /\\    ^^\n  /..\\  ^^^^\n  |[]|   ||\n~~~~~~~~~~~~", "/\\ a ; . Y ; |[] t ; ^ g ; ~ k"),
            World::Station => (" .  *    .\n  [==o==]\n-=[####]=-\n .   .  *", ". w ; * C ; []= b ; o W ; # C ; - b"),
            World::Haunted => ("  _|_   )\n /   \\\n|_[]__|\n~~~~~~~~", "_|/\\ k ; ) Y ; [] r ; ~ n"),
            World::Isles => ("   |\\     *\n   | \\\n  ____|_\n  \\____/\n~~~~~~~~~~", "|\\ w ; _/ t ; * Y ; ~ c"),
            World::Dungeon => ("  .=====.\n /  * *  \\\n|  [===]  |\n|  |:::|  |\n===========", ".= k ; /\\| d ; * O ; [] t ; : R"),
            World::Village => (" ^^  (\\_/)\n^^^^ (o.o)\n ||  (> <)\n,,,,,,,,,,,", "^ g ; | t ; ()\\_/<> m ; o w ; . m ; , l"),
            World::Free => ("  .--.\n / ?? \\\n \\    /\n  '--'", ".-'/\\ w ; ? Y"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Energy {
    Light,
    Adventure,
    Mystery,
    Horror,
    Dark,
    Romantic,
}

impl Energy {
    pub const ALL: [Energy; 6] = [
        Energy::Light,
        Energy::Adventure,
        Energy::Mystery,
        Energy::Horror,
        Energy::Dark,
        Energy::Romantic,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Energy::Light => "light",
            Energy::Adventure => "adventure",
            Energy::Mystery => "mystery",
            Energy::Horror => "horror",
            Energy::Dark => "dark",
            Energy::Romantic => "romantic",
        }
    }

    pub fn from_id(id: &str) -> Option<Energy> {
        Energy::ALL.into_iter().find(|e| e.id().eq_ignore_ascii_case(id.trim()))
    }

    pub fn name(self, hebrew: bool) -> &'static str {
        match (self, hebrew) {
            (Energy::Light, true) => "קליל ומצחיק",
            (Energy::Light, false) => "Light and funny",
            (Energy::Adventure, true) => "הרפתקה סוחפת",
            (Energy::Adventure, false) => "Sweeping adventure",
            (Energy::Mystery, true) => "מסתורי ומותח",
            (Energy::Mystery, false) => "Mysterious and tense",
            (Energy::Horror, true) => "אימה ריאליסטית",
            (Energy::Horror, false) => "Grounded horror",
            (Energy::Dark, true) => "אפל ורגשי",
            (Energy::Dark, false) => "Dark and emotional",
            (Energy::Romantic, true) => "רומנטי",
            (Energy::Romantic, false) => "Romantic",
        }
    }

    /// The tone as the model reads it.
    pub fn brief(self) -> &'static str {
        match self {
            Energy::Light => "light and funny: playful, sharp timing, oddball surprises, nothing too heavy",
            Energy::Adventure => "a sweeping adventure: clear momentum, bold gambles, strange discoveries and real danger",
            Energy::Mystery => "mysterious and tense: concrete clues, uneasy silences, sharp suspicions and earned reveals",
            Energy::Horror => "grounded horror: eerie, physical and believable dread. Fear comes from sensory detail, silence, strange rules and hard survival — never camp, never cartoon gore",
            Energy::Dark => "dark and emotional: real loss, moral weight, quiet tension and hard choices (never melodramatic or gratuitous)",
            Energy::Romantic => "romantic: chemistry, longing, sharp banter and a slow-burning bond",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Length {
    Short,
    Medium,
    Open,
}

impl Length {
    pub const ALL: [Length; 3] = [Length::Short, Length::Medium, Length::Open];

    pub fn id(self) -> &'static str {
        match self {
            Length::Short => "short",
            Length::Medium => "medium",
            Length::Open => "open",
        }
    }

    pub fn from_id(id: &str) -> Option<Length> {
        Length::ALL.into_iter().find(|l| l.id().eq_ignore_ascii_case(id.trim()))
    }

    /// How many chapters the story aims for, if any.
    pub fn chapters(self) -> Option<u32> {
        match self {
            Length::Short => Some(6),
            Length::Medium => Some(12),
            Length::Open => None,
        }
    }

    pub fn name(self, hebrew: bool) -> &'static str {
        match (self, hebrew) {
            (Length::Short, true) => "קצר · 6",
            (Length::Short, false) => "Short · 6",
            (Length::Medium, true) => "בינוני · 12",
            (Length::Medium, false) => "Medium · 12",
            (Length::Open, true) => "פתוח",
            (Length::Open, false) => "Open",
        }
    }
}

/// What the story starts from.
#[derive(Clone, PartialEq, Debug)]
pub struct Setup {
    pub world: World,
    /// What the person wrote about their own world (the free world), if anything.
    pub world_words: String,
    pub energy: Energy,
    /// The direction picked: 0 to 2, or `None` to leave it to the model.
    pub direction: Option<usize>,
    pub length: Length,
    /// A line about the person's character, if they wrote one.
    pub about_me: String,
}

impl Default for Setup {
    fn default() -> Setup {
        Setup {
            world: World::Neon,
            world_words: String::new(),
            energy: Energy::Adventure,
            direction: None,
            length: Length::Medium,
            about_me: String::new(),
        }
    }
}

impl Setup {
    /// The direction as words, in the language of the labels.
    pub fn direction_words(&self, hebrew: bool) -> Option<&'static str> {
        self.direction.and_then(|i| self.world.directions(hebrew).get(i).copied()).filter(|d| !d.is_empty())
    }

    /// Reads a setup the model gave, as `language he; world neon; energy mystery; direction 2;
    /// length short`. Returns the language (if named) and the setup (if a world was named).
    pub fn parse(text: &str) -> Result<(Option<String>, Option<Setup>), String> {
        let mut language = None;
        let mut setup = Setup::default();
        let mut named = false;
        for part in text.split([';', ',', '\n']).map(str::trim).filter(|p| !p.is_empty()) {
            let (key, value) = part.split_once([' ', ':', '=']).map(|(k, v)| (k.trim(), v.trim())).unwrap_or((part, ""));
            match key.to_ascii_lowercase().as_str() {
                "language" | "lang" => {
                    let tag: String = value.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(16).collect();
                    if tag.is_empty() {
                        return Err("language needs a tag, as 'language he' or 'language en'".into());
                    }
                    language = Some(tag.to_ascii_lowercase());
                }
                "world" => {
                    setup.world = World::from_id(value).ok_or_else(|| {
                        format!("no world called '{value}' (the worlds: {})", World::ALL.map(World::id).join(", "))
                    })?;
                    named = true;
                }
                "energy" => {
                    setup.energy = Energy::from_id(value).ok_or_else(|| {
                        format!("no energy called '{value}' (the energies: {})", Energy::ALL.map(Energy::id).join(", "))
                    })?;
                }
                "direction" => {
                    setup.direction = match value {
                        "" | "any" | "surprise" => None,
                        n => Some(n.parse::<usize>().ok().filter(|n| (1..=3).contains(n)).ok_or("direction is 1, 2 or 3, or 'any'")? - 1),
                    };
                }
                "length" => {
                    setup.length = Length::from_id(value).ok_or("length is short, medium or open")?;
                }
                "about" => setup.about_me = value.chars().take(300).collect(),
                // A bare language tag: "he".
                bare if value.is_empty() && bare.len() <= 3 && bare.chars().all(|c| c.is_ascii_alphabetic()) => {
                    language = Some(bare.to_ascii_lowercase());
                }
                other => {
                    return Err(format!(
                        "the setup takes language, world, energy, direction, length and about, not '{other}'"
                    ));
                }
            }
        }
        Ok((language, named.then_some(setup)))
    }
}
