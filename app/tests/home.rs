//! The home screen, drawn without a window: its report must be clean, and its pictures
//! (target/check/home/) are there to look at.

use std::cell::RefCell;
use std::rc::Rc;

use agon::home::Home;
use benthic_check::{Options, check};

#[test]
fn the_home_screen_is_clean() {
    let hub = agon::hub(&agon::Sessions::new(), false);
    // A fresh home for each direction: its pictures belong to the context that made them.
    struct Screen(agon_hub::Hub, Rc<RefCell<Option<Home>>>);
    impl Clone for Screen {
        fn clone(&self) -> Self {
            Screen(self.0.clone(), Rc::new(RefCell::new(None)))
        }
    }
    let screen = Screen(hub, Rc::new(RefCell::new(None)));
    let report = check(
        Options {
            size: egui::vec2(1120.0, 760.0),
            ..Default::default()
        },
        move |ui| {
            let mut slot = screen.1.borrow_mut();
            slot.get_or_insert_with(Home::default).show(ui, &screen.0, false);
        },
    )
    .expect("the screen draws");
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/check/home");
    report.write(&dir).unwrap();
    assert!(report.is_clean(), "{}", report.json());
}

mod agon_hub {
    pub use game_mcp::hub::Hub;
}
