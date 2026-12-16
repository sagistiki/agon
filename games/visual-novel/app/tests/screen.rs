//! The visual novel's screens, drawn without a window by benthic-check: each report must be
//! clean, and the pictures (target/check/novel-<name>/ltr.png) are there to look at.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use agon_novel::picture::{LIGHTHOUSE, LIGHTHOUSE_MASK};
use agon_novel::session::Session;
use agon_novel::ui::NovelUi;
use benthic::theme::Mode;
use benthic_check::{Options, Report, check};
use game_sound::Sounds;
use novel_core::{Energy, Setup, World};

fn run(name: &str, size: [f32; 2], session: Session) -> Report {
    let slot: Rc<RefCell<Option<NovelUi>>> = Rc::new(RefCell::new(None));
    let report = check(
        Options {
            size: egui::vec2(size[0], size[1]),
            theme: benthic::theme::Theme::new(benthic::palette::Scheme::BLUE).mode(Mode::Dark),
            ..Default::default()
        },
        move |ui| {
            let mut slot = slot.borrow_mut();
            let novel = slot.get_or_insert_with(|| {
                let mut n = NovelUi::new(session.clone(), Sounds::silent());
                n.set_mode(Mode::Dark);
                n.has_home = true;
                n
            });
            novel.show(ui);
        },
    )
    .expect("the screen draws");
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../target/check").join(format!("novel-{name}"));
    report.write(&dir).expect("the pictures are written");
    report
}

const CHARACTER: &str = "character
name: נועה בן־דוד
look: נמוכה, שיער מתולתל בצבע נחושת, מעיל גשם צהוב ומפתח נחושת ישן על חוט סביב הצוואר.
personality: סקרנית עד כדי סכנה, עקשנית, טובה לזרים ולא סומכת על מבוגרים.
backstory: גדלה אצל סבתה, שומרת המגדלור האחרונה בחוף. מאז שסבתה נעלמה בסערה של החורף שעבר, המפתח מתחמם בכל פעם שמשהו לא בסדר.
art:
     .-\"\"\"-.
    / .===. \\
    \\/ 6 6 \\/
    ( \\_-_/ )
   __\\ '-' /__
  /  `-----'  \\
 /  |  [==]  |  \\
colors:
.-\"'` a ; /\\()| w ; = Y ; 6 c ; _ s ; [] Y
options:
1. שתהיה קצת יותר מבוגרת
2. תן לה חתול שחור
3. שהיא תבוא מהעיר הגדולה";

fn chapter(title: &str, text: &str) -> String {
    format!("chapter\ntitle: {title}\ntext: {text}\nart:\n{LIGHTHOUSE}\nmask:\n{LIGHTHOUSE_MASK}\noptions:\n1. לעלות במדרגות בשקט\n2. לקרוא לצל מלמטה\n3. לבדוק למה המפתח מתחמם")
}

fn dungeon_chapter() -> String {
    format!(
        "chapter\ntitle: הדלת בקומה מינוס שתיים\nplace: מסדרון השירות · 02:15\ngoal: לצאת מהמסדרון לפני שהפנס כבה\nnotes:\n- פנס נפט (רבע מיכל)\n- מפתח ברזל קר\n- אסור לענות לדפיקה השלישית\ntext: הריצוף רטוב ממים קרים, למרות שאין כאן צינור אחד שלם.\nבקצה המסדרון עומדת דלת אבן שלא הייתה שם לפני חמש דקות.\nקול מאחורי הדלת: \"פתחת כבר פעמיים. הפעם תספור לפני שאתה נוגע בידית.\"\nהלהבה בפנס מתכווצת פתאום לנקודה כתומה קטנה.\nart:\n{LIGHTHOUSE}\nmask:\n{LIGHTHOUSE_MASK}\noptions:\n1. לפתוח את הדלת בלי לחכות\n2. לכבות את הפנס ולהיצמד לקיר\n3. לדפוק פעמיים ולשאול מי שם"
    )
}

const TEXT: &str = "הסירה של נועה נגעה בחול רגע לפני שהגאות התהפכה. למעלה, באור המגדלור, משהו זז: צל שלא היה שם אתמול. הדלת התחתונה עמדה פתוחה, והמפתח שסבתא שלה הורישה לה התחמם פתאום בכיס. \"מישהו כאן?\" קראה, והקול שלה נבלע ברוח.";

fn opened(language: &str) -> Session {
    let session = Session::new();
    session.lock().new_story(language, None);
    session.client_seen(Some(("claude-code", "2.1")));
    session
}

#[test]
fn the_seat_empty_is_clean() {
    let report = run("connect", [1120.0, 760.0], Session::new());
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn choosing_in_hebrew_is_clean() {
    let report = run("setup-he", [1120.0, 760.0], opened("he"));
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn choosing_in_english_in_a_small_window_is_clean() {
    let report = run("setup-en-small", [780.0, 580.0], opened("en"));
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn the_character_card_is_clean() {
    let session = opened("he");
    session.lock().choose(Setup { world: World::Isles, ..Setup::default() }).unwrap();
    session.lock().model_move(CHARACTER, None).unwrap();
    let report = run("character", [1120.0, 760.0], session);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_chapter_is_clean() {
    let session = opened("he");
    session.lock().choose(Setup { world: World::Station, ..Setup::default() }).unwrap();
    session.lock().model_move(CHARACTER, None).unwrap();
    session.lock().person_answer("", None, true).unwrap();
    session.lock().model_move(&chapter("המגדלור", TEXT), None).unwrap();
    let report = run("chapter", [1120.0, 760.0], session.clone());
    assert!(report.is_clean(), "{}", report.json());
    // The person answered: the model writes, the picture dims.
    session.lock().person_answer("אני עולה במדרגות בשקט, צעד אחרי צעד", None, false).unwrap();
    let report = run("writing", [1120.0, 760.0], session);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn a_dungeon_chapter_with_compass_and_dialogue_is_clean() {
    let session = opened("he");
    session.lock().choose(Setup { world: World::Dungeon, energy: Energy::Horror, ..Setup::default() }).unwrap();
    session.lock().model_move(CHARACTER, None).unwrap();
    session.lock().person_answer("", None, true).unwrap();
    session.lock().model_move(&dungeon_chapter(), None).unwrap();
    let report = run("dungeon-he", [1120.0, 760.0], session.clone());
    assert!(report.is_clean(), "{}", report.json());
    let small = run("dungeon-he-small", [780.0, 580.0], session);
    assert!(small.is_clean(), "{}", small.json());
}

#[test]
fn a_chapter_in_a_small_window_is_clean() {
    let session = opened("en");
    session.lock().choose(Setup::default()).unwrap();
    session.lock().model_move(&CHARACTER.replace("נועה בן־דוד", "Noa"), None).unwrap();
    session.lock().person_answer("", None, true).unwrap();
    let english = "Noa's boat touched the sand a moment before the tide turned. High above, in the lighthouse's light, something moved: a shadow that had not been there yesterday. The door at the bottom stood open, and the key her grandmother left her was suddenly warm in her pocket.";
    session.lock().model_move(&chapter("The lighthouse", english), None).unwrap();
    let report = run("chapter-en-small", [780.0, 580.0], session);
    assert!(report.is_clean(), "{}", report.json());
}
