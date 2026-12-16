//! The Flash screen, drawn without a window by benthic-check: its report must be clean, and its
//! pictures (target/check/flash-<name>/ltr.png) are there to look at.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use agon_flash::ui::FlashUi;
use benthic::theme::Mode;
use benthic_check::{Options, Report, check};

#[derive(Clone)]
struct Screen {
    folder: PathBuf,
    mode: Mode,
    ui: Rc<RefCell<Option<FlashUi>>>,
}

fn run(name: &str, folder: PathBuf, mode: Mode) -> Report {
    let screen = Screen { folder, mode, ui: Rc::new(RefCell::new(None)) };
    let report = check(
        Options {
            size: egui::vec2(1120.0, 760.0),
            theme: benthic::theme::Theme::new(benthic::palette::Scheme::BLUE).mode(mode),
            ..Default::default()
        },
        move |ui| {
            let mut slot = screen.ui.borrow_mut();
            let flash = slot.get_or_insert_with(|| {
                let mut f = FlashUi::new(agon_flash::session::Session::new(), screen.folder.clone());
                f.set_mode(screen.mode);
                f.has_home = true;
                f
            });
            flash.show(ui);
        },
    )
    .expect("the screen draws");
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../target/check").join(format!("flash-{name}"));
    report.write(&dir).expect("the pictures are written");
    report
}

fn folder(name: &str, files: &[(&str, usize)]) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../target/check/flash-folders").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (file, bytes) in files {
        std::fs::write(dir.join(file), vec![0u8; *bytes]).unwrap();
    }
    dir
}

#[test]
fn an_empty_folder_says_how_to_bring_a_game() {
    let report = run("empty", folder("empty", &[]), Mode::Light);
    assert!(report.is_clean(), "{}", report.json());
}

#[test]
fn the_games_in_the_folder_are_listed() {
    let files = [("Tower Garden.swf", 3_400_000), ("cube-run.swf", 180_000), ("notes.txt", 10), ("Paper Hero.SWF", 2_100_000)];
    let report = run("list", folder("list", &files), Mode::Dark);
    assert!(report.is_clean(), "{}", report.json());
}
