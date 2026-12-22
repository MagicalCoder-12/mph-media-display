//! Font setup: bundled Telugu faces plus the Windows Segoe UI face when found.
//! The original app embeds four Telugu fonts; the port keeps the same faces.

use std::sync::Arc;

use eframe::egui::{self, FontData, FontDefinitions, FontFamily};

const TELUGU_FONTS: [(&str, &[u8]); 4] = [
    (
        "Noto Sans Telugu",
        include_bytes!("../../../assets/fonts/NotoSansTelugu.ttf"),
    ),
    (
        "Noto Serif Telugu",
        include_bytes!("../../../assets/fonts/NotoSerifTelugu.ttf"),
    ),
    (
        "Ramabhadra",
        include_bytes!("../../../assets/fonts/Ramabhadra-Regular.ttf"),
    ),
    (
        "Baloo Tammudu 2",
        include_bytes!("../../../assets/fonts/BalooTammudu2-Variable.ttf"),
    ),
];

pub const SYSTEM_FONTS: [(&str, &str); 10] = [
    ("Segoe UI", "segoeui.ttf"),
    ("Arial", "arial.ttf"),
    ("Calibri", "calibri.ttf"),
    ("Cambria", "cambria.ttc"),
    ("Georgia", "georgia.ttf"),
    ("Verdana", "verdana.ttf"),
    ("Trebuchet MS", "trebuc.ttf"),
    ("Times New Roman", "times.ttf"),
    ("Tahoma", "tahoma.ttf"),
    ("Century Gothic", "gothic.ttf"),
];

pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let proportional = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    // Prefer Segoe UI on Windows for the Latin UI; fall back to egui's default.
    let regular = std::fs::read("C:/Windows/Fonts/segoeui.ttf").ok();
    let bold = std::fs::read("C:/Windows/Fonts/segoeuib.ttf").ok();
    let mut base = proportional.clone();
    if let Some(bytes) = regular {
        fonts
            .font_data
            .insert("Segoe UI".into(), Arc::new(FontData::from_owned(bytes)));
        base.insert(0, "Segoe UI".into());
    }
    if let Some(bytes) = bold {
        fonts.font_data.insert(
            "Segoe UI Bold".into(),
            Arc::new(FontData::from_owned(bytes)),
        );
        fonts.families.insert(FontFamily::Name("UI Bold".into()), {
            let mut names = vec!["Segoe UI Bold".to_string()];
            names.extend(proportional.iter().cloned());
            names
        });
    } else {
        fonts
            .families
            .insert(FontFamily::Name("UI Bold".into()), proportional.clone());
    }
    fonts
        .families
        .insert(FontFamily::Proportional, base.clone());

    for (name, file) in SYSTEM_FONTS {
        let mut names = base.clone();
        if let Ok(bytes) = std::fs::read(std::path::Path::new("C:/Windows/Fonts").join(file)) {
            let key = format!("System/{name}");
            fonts
                .font_data
                .insert(key.clone(), Arc::new(FontData::from_owned(bytes)));
            names.insert(0, key);
        }
        names.push("Telugu/Noto Sans Telugu".into());
        fonts.families.insert(FontFamily::Name(name.into()), names);
    }
    let mut nirmala = base.clone();
    if let Ok(bytes) = std::fs::read("C:/Windows/Fonts/Nirmala.ttc") {
        fonts.font_data.insert(
            "System/Nirmala UI".into(),
            Arc::new(FontData::from_owned(bytes)),
        );
        nirmala.insert(0, "System/Nirmala UI".into());
    }
    nirmala.push("Telugu/Noto Sans Telugu".into());
    fonts
        .families
        .insert(FontFamily::Name("Nirmala UI".into()), nirmala);

    for (name, bytes) in TELUGU_FONTS {
        let key = format!("Telugu/{name}");
        fonts
            .font_data
            .insert(key.clone(), Arc::new(FontData::from_static(bytes)));
        let mut names = vec![key];
        names.extend(proportional.iter().cloned());
        fonts.families.insert(FontFamily::Name(name.into()), names);
    }
    for family in [FontFamily::Proportional, FontFamily::Name("UI Bold".into())] {
        if let Some(names) = fonts.families.get_mut(&family) {
            names.push("Telugu/Noto Sans Telugu".into());
        }
    }
    ctx.set_fonts(fonts);
}
