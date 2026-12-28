//! Apple macOS (Sonoma / Sequoia) inspired visual design system for AppDock.
//!
//! Loads Segoe UI Regular + Semibold (or SF Pro / Noto Sans) alongside the official
//! Lucide icon font (`MIT AND ISC`) for crisp SF-Symbols-grade vector icons at any DPI.

use appdock_classify::ClassificationTier;
use egui::{Color32, CornerRadius, FontFamily, FontId, Shadow, Stroke, Style, TextStyle, Visuals};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ThemeMode {
    #[default]
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg_sidebar: Color32,
    pub bg_surface: Color32,
    pub bg_card: Color32,
    pub bg_control: Color32,
    pub bg_control_hover: Color32,
    pub bg_row_alt: Color32,
    pub border: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub danger: Color32,
    pub danger_soft: Color32,
    pub warning: Color32,
    pub warning_soft: Color32,
    pub success: Color32,
    pub success_soft: Color32,
}

impl Palette {
    pub const fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Light => Self {
                bg_sidebar: Color32::from_rgb(242, 242, 247),
                bg_surface: Color32::from_rgb(245, 245, 247),
                bg_card: Color32::from_rgb(255, 255, 255),
                bg_control: Color32::from_rgb(233, 233, 238),
                bg_control_hover: Color32::from_rgb(223, 223, 230),
                bg_row_alt: Color32::from_rgb(250, 250, 252),
                border: Color32::from_rgb(224, 224, 230),
                text_primary: Color32::from_rgb(29, 29, 31),
                text_muted: Color32::from_rgb(110, 110, 115),
                accent: Color32::from_rgb(0, 122, 255),
                accent_soft: Color32::from_rgb(227, 240, 255),
                danger: Color32::from_rgb(215, 0, 21),
                danger_soft: Color32::from_rgb(255, 236, 238),
                warning: Color32::from_rgb(178, 80, 0),
                warning_soft: Color32::from_rgb(255, 244, 229),
                success: Color32::from_rgb(36, 138, 61),
                success_soft: Color32::from_rgb(232, 248, 237),
            },
            ThemeMode::Dark => Self {
                bg_sidebar: Color32::from_rgb(28, 28, 30),
                bg_surface: Color32::from_rgb(22, 22, 24),
                bg_card: Color32::from_rgb(36, 36, 38),
                bg_control: Color32::from_rgb(46, 46, 50),
                bg_control_hover: Color32::from_rgb(58, 58, 62),
                bg_row_alt: Color32::from_rgb(31, 31, 34),
                border: Color32::from_rgb(56, 56, 60),
                text_primary: Color32::from_rgb(245, 245, 247),
                text_muted: Color32::from_rgb(152, 152, 157),
                accent: Color32::from_rgb(10, 132, 255),
                accent_soft: Color32::from_rgb(24, 52, 84),
                danger: Color32::from_rgb(255, 69, 58),
                danger_soft: Color32::from_rgb(58, 28, 30),
                warning: Color32::from_rgb(255, 159, 10),
                warning_soft: Color32::from_rgb(56, 42, 20),
                success: Color32::from_rgb(48, 209, 88),
                success_soft: Color32::from_rgb(22, 54, 34),
            },
        }
    }
}

/// Returns `(foreground, soft_pill_background)` tailored to Apple Light/Dark contrast.
pub const fn tier_pill_colors(tier: ClassificationTier, dark: bool) -> (Color32, Color32) {
    match (tier, dark) {
        (ClassificationTier::Recommended, false) => (
            Color32::from_rgb(36, 138, 61),
            Color32::from_rgb(232, 248, 237),
        ),
        (ClassificationTier::Recommended, true) => (
            Color32::from_rgb(48, 209, 88),
            Color32::from_rgb(22, 54, 34),
        ),
        (ClassificationTier::Optional, false) => (
            Color32::from_rgb(0, 113, 227),
            Color32::from_rgb(227, 240, 255),
        ),
        (ClassificationTier::Optional, true) => (
            Color32::from_rgb(64, 156, 255),
            Color32::from_rgb(24, 52, 84),
        ),
        (ClassificationTier::Advanced, false) => (
            Color32::from_rgb(163, 97, 0),
            Color32::from_rgb(255, 244, 224),
        ),
        (ClassificationTier::Advanced, true) => (
            Color32::from_rgb(255, 214, 10),
            Color32::from_rgb(56, 48, 18),
        ),
        (ClassificationTier::Expert, false) => (
            Color32::from_rgb(194, 65, 12),
            Color32::from_rgb(255, 237, 224),
        ),
        (ClassificationTier::Expert, true) => (
            Color32::from_rgb(255, 159, 10),
            Color32::from_rgb(58, 38, 18),
        ),
        (ClassificationTier::Unsafe, false) => (
            Color32::from_rgb(215, 0, 21),
            Color32::from_rgb(255, 236, 238),
        ),
        (ClassificationTier::Unsafe, true) => (
            Color32::from_rgb(255, 69, 58),
            Color32::from_rgb(58, 28, 30),
        ),
        (ClassificationTier::Unknown, false) => (
            Color32::from_rgb(110, 110, 115),
            Color32::from_rgb(238, 238, 242),
        ),
        (ClassificationTier::Unknown, true) => (
            Color32::from_rgb(152, 152, 157),
            Color32::from_rgb(46, 46, 50),
        ),
    }
}

pub const fn tier_color(tier: ClassificationTier, dark: bool) -> Color32 {
    tier_pill_colors(tier, dark).0
}

pub fn semibold_family() -> FontFamily {
    FontFamily::Name("semibold".into())
}

pub fn lucide_family() -> FontFamily {
    FontFamily::Name("lucide".into())
}

pub fn apply_theme(ctx: &egui::Context, mode: ThemeMode) {
    let pal = Palette::for_mode(mode);
    let mut visuals = match mode {
        ThemeMode::Dark => Visuals::dark(),
        ThemeMode::Light => Visuals::light(),
    };

    visuals.panel_fill = pal.bg_surface;
    visuals.window_fill = pal.bg_card;
    visuals.extreme_bg_color = pal.bg_card;
    visuals.faint_bg_color = pal.bg_row_alt;
    visuals.window_stroke = Stroke::new(1.0, pal.border);
    visuals.window_corner_radius = CornerRadius::same(12);
    visuals.window_shadow = Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(if mode == ThemeMode::Light { 28 } else { 90 }),
    };

    visuals.selection.bg_fill = pal.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0, pal.accent);
    visuals.override_text_color = Some(pal.text_primary);

    visuals.widgets.noninteractive.bg_fill = pal.bg_surface;
    visuals.widgets.noninteractive.weak_bg_fill = pal.bg_surface;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, pal.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, pal.text_primary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    visuals.widgets.inactive.bg_fill = pal.bg_card;
    visuals.widgets.inactive.weak_bg_fill = pal.bg_card;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, pal.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, pal.text_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

    visuals.widgets.hovered.bg_fill = pal.bg_control;
    visuals.widgets.hovered.weak_bg_fill = pal.bg_control;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, pal.border);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, pal.text_primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);
    visuals.widgets.hovered.expansion = 0.0;

    visuals.widgets.active.bg_fill = pal.accent_soft;
    visuals.widgets.active.weak_bg_fill = pal.accent_soft;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, pal.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, pal.accent);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);
    visuals.widgets.active.expansion = 0.0;

    visuals.widgets.open.bg_fill = pal.bg_control;
    visuals.widgets.open.weak_bg_fill = pal.bg_control;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, pal.accent);
    visuals.widgets.open.corner_radius = CornerRadius::same(8);

    let mut style = Style {
        visuals,
        ..Style::default()
    };

    // Apple HIG readable typography scale
    style
        .text_styles
        .insert(TextStyle::Heading, FontId::new(22.0, semibold_family()));
    style
        .text_styles
        .insert(TextStyle::Body, FontId::new(14.0, FontFamily::Proportional));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::new(13.5, semibold_family()));
    style.text_styles.insert(
        TextStyle::Small,
        FontId::new(12.5, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Monospace,
        FontId::new(12.5, FontFamily::Monospace),
    );

    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 5.0);
    // Keep default interact_size.y compact (20px) so non-interactive pill badges NEVER inflate!
    // Interactive toolbar controls explicitly set `CONTROL_H` (34px) in `ui_kit.rs`.
    style.spacing.interact_size.y = 20.0;
    style.spacing.scroll.bar_width = 7.0;
    style.spacing.scroll.bar_inner_margin = 4.0;
    style.spacing.scroll.bar_outer_margin = 2.0;

    let egui_theme = match mode {
        ThemeMode::Dark => egui::Theme::Dark,
        ThemeMode::Light => egui::Theme::Light,
    };
    ctx.set_theme(egui_theme);
    ctx.set_style_of(egui_theme, style);
}

/// Loads Regular + Semibold Unicode system fonts AND embeds the official Lucide vector icon font.
pub fn configure_unicode_fonts(ctx: &egui::Context) {
    let regular = read_first_existing_font(&[
        #[cfg(target_os = "windows")]
        r"C:\Windows\Fonts\segoeui.ttf",
        #[cfg(target_os = "windows")]
        r"C:\Windows\Fonts\arial.ttf",
        #[cfg(target_os = "macos")]
        "/System/Library/Fonts/SFNS.ttf",
        #[cfg(target_os = "macos")]
        "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ]);

    let semibold = read_first_existing_font(&[
        #[cfg(target_os = "windows")]
        r"C:\Windows\Fonts\seguisb.ttf",
        #[cfg(target_os = "windows")]
        r"C:\Windows\Fonts\segoeuib.ttf",
        #[cfg(target_os = "macos")]
        "/System/Library/Fonts/SFNS.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-SemiBold.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
    ]);

    let mut fonts = egui::FontDefinitions::default();

    if let Some(bytes) = regular {
        fonts.font_data.insert(
            "system_regular".to_owned(),
            std::sync::Arc::new(egui::FontData::from_owned(bytes)),
        );
        if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
            family.insert(0, "system_regular".to_owned());
        }
        if let Some(family) = fonts.families.get_mut(&FontFamily::Monospace) {
            family.push("system_regular".to_owned());
        }
    }

    let mut sb_chain = Vec::new();
    if let Some(bytes) = semibold {
        fonts.font_data.insert(
            "system_semibold".to_owned(),
            std::sync::Arc::new(egui::FontData::from_owned(bytes)),
        );
        sb_chain.push("system_semibold".to_owned());
    }
    if let Some(prop) = fonts.families.get(&FontFamily::Proportional) {
        sb_chain.extend(prop.iter().cloned());
    }
    fonts.families.insert(semibold_family(), sb_chain);

    // Official Lucide vector icon font (`MIT AND ISC`, zero runtime files required)
    fonts.font_data.insert(
        "lucide_icons".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(lucide_icons::LUCIDE_FONT_BYTES)),
    );
    fonts
        .families
        .insert(lucide_family(), vec!["lucide_icons".to_owned()]);

    ctx.set_fonts(fonts);
}

fn read_first_existing_font(candidates: &[&str]) -> Option<Vec<u8>> {
    #[cfg(target_os = "windows")]
    if let Some(root) = std::env::var_os("SystemRoot").or_else(|| std::env::var_os("WINDIR")) {
        for cand in candidates {
            if let Some(file_name) = std::path::Path::new(cand).file_name() {
                let p = std::path::PathBuf::from(&root)
                    .join("Fonts")
                    .join(file_name);
                if let Ok(bytes) = std::fs::read(&p) {
                    return Some(bytes);
                }
            }
        }
    }
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            return Some(bytes);
        }
    }
    None
}
