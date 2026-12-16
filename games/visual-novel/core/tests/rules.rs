use novel_core::art::allowed;
use novel_core::{Art, Colour, Energy, Kind, Move, Setup, Story, Turn, World, parse};

const CHARACTER: &str = "character
name: Noa
look: Short, a yellow raincoat, a brass key on a string.
personality: Curious, stubborn, kind to strangers.
backstory: Raised by her grandmother at the lighthouse.
art:
   .--.
  ( o o )
   \\_-_/
colors:
.-\\/_ Y
o s
mask:
...
....s
....r
options:
1. Perfect
2. Make her older
3. Give her a dog";

fn chapter(title: &str) -> String {
    format!(
        "chapter
title: {title}
text: The boat touched the sand.
art:
  ~~~~   _/\\_
  ~~~~  [**]
colors:
~ b ; []* Y
options:
- Climb
- Call out
- Wait"
    )
}

#[test]
fn a_story_goes_setup_character_begin_chapters_ending() {
    let mut story = Story::new("he");
    assert!(story.hebrew());
    assert_eq!(story.turn(), Some(Turn::Person), "the person chooses first");
    assert!(story.write(parse(CHARACTER).unwrap()).is_err(), "not before the setup");
    story.choose(Setup::default()).unwrap();
    assert_eq!(story.expects(), Some(Kind::Character));
    assert!(story.write(parse(&chapter("Too soon")).unwrap()).unwrap_err().contains("character"));
    let page = story.write(parse(CHARACTER).unwrap()).unwrap();
    assert_eq!(page.title, "Noa");
    assert_eq!(story.turn(), Some(Turn::Person));
    assert!(story.write(parse(CHARACTER).unwrap()).is_err(), "the person answers first");
    story.answer("", Some(1), false).unwrap();
    assert_eq!(story.pages[0].answer.as_ref().unwrap().text, "Make her older");
    assert_eq!(story.expects(), Some(Kind::Character), "a change asked for: another card");
    story.write(parse(CHARACTER).unwrap()).unwrap();
    story.answer("", None, true).unwrap();
    assert!(story.begun());
    assert_eq!(story.expects(), Some(Kind::Chapter));
    assert!(story.write(parse(CHARACTER).unwrap()).is_err(), "no more cards once begun");
    let page = story.write(parse(&chapter("The lighthouse")).unwrap()).unwrap();
    assert_eq!((page.number, page.options.len()), (1, 3));
    assert_eq!(page.options[2], "Wait");
    assert!(story.answer("", None, true).is_err(), "begin only answers a card");
    story.answer("  I run up the stairs  ", None, false).unwrap();
    let page = story.write(parse(&chapter("Upstairs")).unwrap()).unwrap();
    assert_eq!(page.number, 2);
    story.answer("", Some(0), false).unwrap();
    story.write(parse("ending\ntitle: Home\ntext: And the light stayed on.\nart:\n  *").unwrap()).unwrap();
    assert!(story.over());
    assert_eq!(story.turn(), None);
    assert_eq!(story.chapters(), 3);
}

#[test]
fn a_move_says_what_is_missing() {
    assert!(parse("hello").unwrap_err().contains("starts with a line"));
    assert!(parse("chapter\ntitle: A\ntext: B\noptions:\n1. a\n2. b\n3. c").unwrap_err().contains("art"));
    assert!(parse("chapter\ntitle: A\ntext: B\nart:\n x\noptions:\n1. a\n2. b").unwrap_err().contains("exactly 3"));
    let long = "x".repeat(1300);
    assert!(parse(&format!("chapter\ntitle: A\ntext: {long}\nart:\n x\noptions:\na\nb\nc")).unwrap_err().contains("at most 1200"));
    assert!(parse("chapter\ntitle: A\ntitle: B").unwrap_err().contains("twice"));
}

#[test]
fn place_goal_and_notes_parse_and_carry_forward() {
    let mut story = Story::new("he");
    story.choose(Setup { world: World::Dungeon, energy: Energy::Horror, ..Setup::default() }).unwrap();
    story.write(parse(CHARACTER).unwrap()).unwrap();
    story.answer("", None, true).unwrap();

    let ch1 = "chapter
title: המרתף
place: קומה 2- · 02:15
goal: למצוא איך לפתוח את שער הברזל
notes:
- פנס נפט (רבע מיכל)
- המפתח החלוד בכיס
- אסור לענות לדפיקה השלישית
text: הדלת נטרקת מאחוריך.
שומר: \"אל תכבה את האור.\"
art:
  +---+
  | o |
  +---+
colors:
+-| d ; o O
options:
1. להקשיב לדלת
2. להדליק גפרור
3. לצעוק לחושך";
    let p1 = story.write(parse(ch1).unwrap()).unwrap();
    assert_eq!(p1.place.as_deref(), Some("קומה 2- · 02:15"));
    assert_eq!(p1.goal.as_deref(), Some("למצוא איך לפתוח את שער הברזל"));
    assert_eq!(p1.notes.len(), 3);
    assert_eq!(story.current_notes()[0], "פנס נפט (רבע מיכל)");

    story.answer("", Some(0), false).unwrap();
    // Chapter 2 omits place/goal/notes: they carry forward automatically.
    let p2 = story.write(parse(&chapter("המסדרון")).unwrap()).unwrap();
    assert_eq!(p2.place.as_deref(), Some("קומה 2- · 02:15"));
    assert_eq!(p2.goal.as_deref(), Some("למצוא איך לפתוח את שער הברזל"));
    assert_eq!(p2.notes.len(), 3);

    // More than 4 notes is refused clearly.
    let too_many = "chapter\ntitle: A\nnotes:\n- 1\n- 2\n- 3\n- 4\n- 5\ntext: B\nart:\n x\noptions:\na\nb\nc";
    assert!(parse(too_many).unwrap_err().contains("at most 4"));
}

#[test]
fn inside_the_art_only_a_section_at_the_first_column_ends_it() {
    let mv = parse("**Chapter**\n**Title:** Night\ntext: Dark.\nart:\n  title: the sign on the wall\n  ###\nColours:\n# r\nmask:\n  y\noptions:\n1) a\n2) b\n3) 3 dragons").unwrap();
    let Move::Chapter { title, art, options, .. } = mv else { panic!("a chapter") };
    assert_eq!(title, "Night");
    assert_eq!(art.plain(), "title: the sign on the wall\n###");
    assert_eq!(art.rows[1][0].ink.map(|i| i.colour), Some(Colour::Red));
    assert_eq!(art.rows[0][0].ink.map(|i| i.colour), Some(Colour::Yellow));
    assert_eq!(options[2], "3 dragons", "a number that is not a list mark stays");
}

#[test]
fn the_art_keeps_to_the_grid() {
    let wide = "x".repeat(65);
    assert!(Art::parse(&wide).unwrap_err().contains("65 columns"));
    let tall = vec!["x"; 19].join("\n");
    assert!(Art::parse(&tall).unwrap_err().contains("19 rows"));
    assert!(Art::parse("a 🐉 b").unwrap_err().contains("🐉"));
    assert!(Art::parse("שלום").is_err(), "no words in the story's script inside the art");
    // Fences, a shared indent and blank ends go; a tab is four columns.
    let art = Art::parse("```\n\n    ab\n      cd\n\tx\n```").unwrap();
    assert_eq!(art.plain(), "ab\n  cd\nx");
    assert_eq!(art.width(), 4);
    assert!(allowed('█') && allowed('╔') && allowed('·') && !allowed('Ж'));
}

#[test]
fn every_world_emblem_reads_and_fits() {
    for world in World::ALL {
        let (drawn, colours) = world.emblem();
        let art = Art::coloured(drawn, colours, "").unwrap_or_else(|e| panic!("{world:?}: {e}"));
        assert!(art.width() <= 14 && art.height() <= 5, "{world:?} is small");
        assert!(art.rows.iter().flatten().any(|c| c.ink.is_some()), "{world:?} is coloured");
        assert_eq!(world.directions(true).iter().filter(|d| d.is_empty()).count(), if world == World::Free { 3 } else { 0 });
    }
    assert_eq!(Colour::from_letter('Y').map(|i| i.bright), Some(true));
}

#[test]
fn the_model_may_name_the_setup() {
    let (language, setup) = Setup::parse("language he; world dungeon; energy horror; direction 2; length short").unwrap();
    assert_eq!(language.as_deref(), Some("he"));
    let setup = setup.unwrap();
    assert_eq!((setup.world, setup.energy, setup.direction, setup.length.chapters()), (World::Dungeon, Energy::Horror, Some(1), Some(6)));
    let (language, setup) = Setup::parse("he").unwrap();
    assert_eq!((language.as_deref(), setup), (Some("he"), None));
    assert!(Setup::parse("world moon").unwrap_err().contains("no world"));
}

#[test]
fn the_story_follows_the_language_the_person_writes_in() {
    let mut story = Story::new("en");
    story.choose(Setup { about_me: "a quiet engineer".into(), ..Setup::default() }).unwrap();
    assert_eq!(story.language, "en", "English words keep it English");
    story.write(parse(CHARACTER).unwrap()).unwrap();
    story.answer("", Some(0), false).unwrap();
    assert_eq!(story.language, "en", "a suggestion picked is not the person's own words");
    story.write(parse(CHARACTER).unwrap()).unwrap();
    story.answer("תעשה אותה מבוגרת יותר", None, false).unwrap();
    assert!(story.hebrew(), "Hebrew words turn the story to Hebrew");
    story.write(parse(CHARACTER).unwrap()).unwrap();
    story.answer("Actually, let's go on in English", None, false).unwrap();
    assert_eq!(story.language, "en");
}
