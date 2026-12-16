//! The notebook's hands: Bradley Hand for the pen, Chalkboard SE for the headings, read from the
//! Mac at run time (not bundled). Where a file is missing, egui's own font stands in.

use egui::epaint::text::{FontInsert, InsertFontFamily};
use egui::{Context, FontData, FontFamily, FontId, FontPriority, Id};

const PEN: &str = "/System/Library/Fonts/Supplemental/Bradley Hand Bold.ttf";
const CHALK: &str = "/System/Library/Fonts/Supplemental/ChalkboardSE.ttc";
/// For the signs neither hand has (✓, arrows): last in both families.
const SIGNS: &str = "/System/Library/Fonts/SFCompactRounded.ttf";

fn installed_id() -> Id {
    Id::unique("agon-bulls-fonts")
}

/// Which of the two hands can be used now: (pen, chalk). A font added in a pass is there from
/// the next one, so until then neither is.
fn installed(ctx: &Context) -> Option<(bool, bool)> {
    let (pen, chalk, pass) = ctx.data(|d| d.get_temp::<(bool, bool, u64)>(installed_id()))?;
    let ready = ctx.cumulative_frame_nr() > pass;
    Some((pen && ready, chalk && ready))
}

/// Adds the two hands once.
pub fn install(ctx: &Context) {
    if ctx.data(|d| d.get_temp::<(bool, bool, u64)>(installed_id())).is_some() {
        return;
    }
    let add = |name: &str, path: &str| {
        let Ok(bytes) = std::fs::read(path) else { return false };
        let mut data = FontData::from_owned(bytes);
        data.index = 0;
        ctx.add_font(FontInsert {
            name: name.to_owned(),
            data,
            families: vec![InsertFontFamily { family: FontFamily::Name(name.into()), priority: FontPriority::Highest }],
        });
        true
    };
    let pen = add("pen", PEN);
    let chalk = add("chalk", CHALK);
    if let Ok(bytes) = std::fs::read(SIGNS) {
        let lowest = |name: &str| InsertFontFamily { family: FontFamily::Name(name.into()), priority: FontPriority::Lowest };
        ctx.add_font(FontInsert {
            name: "pen-signs".to_owned(),
            data: FontData::from_owned(bytes),
            families: [(pen, "pen"), (chalk, "chalk")].into_iter().filter(|(ok, _)| *ok).map(|(_, n)| lowest(n)).collect(),
        });
    }
    let pass = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| d.insert_temp(installed_id(), (pen, chalk, pass)));
}

/// The pen at `size`, or egui's font where the pen could not be read.
pub fn pen(ctx: &Context, size: f32) -> FontId {
    match installed(ctx) {
        Some((true, _)) => FontId::new(size, FontFamily::Name("pen".into())),
        _ => FontId::proportional(size),
    }
}

/// Chalkboard SE at `size`, or egui's font.
pub fn chalk(ctx: &Context, size: f32) -> FontId {
    match installed(ctx) {
        Some((_, true)) => FontId::new(size, FontFamily::Name("chalk".into())),
        _ => FontId::proportional(size),
    }
}
