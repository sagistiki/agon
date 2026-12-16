//! The notebook's text: the hands cover the signs models write, and a cut reason knows it is cut.

use agon_bulls::{fonts, ui};
use egui::{Color32, Context, FontFamily, FontId};

/// A context whose fonts are in: the hands are added in one pass and usable from the next.
fn context() -> Context {
    let ctx = Context::default();
    for _ in 0..3 {
        let mut out = ctx.run_ui(Default::default(), |ui| {
            fonts::install(ui.ctx());
            ui.label("warming up");
        });
        out.textures_delta.clear();
    }
    ctx
}

#[test]
fn the_pen_and_chalk_write_ticks_arrows_and_signs() {
    let ctx = context();
    for family in ["pen", "chalk"] {
        let font = FontId::new(16.0, FontFamily::Name(family.into()));
        for c in ['✓', '→', '≠', '≤', '…', '“'] {
            assert!(ctx.fonts_mut(|f| f.has_glyph(&font, c)), "{family} has no '{c}'");
        }
    }
}

#[test]
fn a_reason_cut_to_two_lines_knows_it_is_cut() {
    let ctx = context();
    let font = FontId::new(13.0, FontFamily::Name("pen".into()));
    let long = "Only 3 and 8 fit what is left. This order is the one the answers allow, so it goes first, then the rest by elimination.";
    let cut = ctx.fonts_mut(|f| f.layout_job(ui::reason_job(long, font.clone(), Color32::BLACK, 180.0, 2)));
    assert!(cut.elided);
    let short = ctx.fonts_mut(|f| f.layout_job(ui::reason_job("Wide first.", font, Color32::BLACK, 180.0, 2)));
    assert!(!short.elided);
}
