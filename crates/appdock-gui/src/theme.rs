//! Minimalist, high-contrast desktop management theme for AppDock.

use appdock_classify::ClassificationTier;
use egui::{Color32, CornerRadius, Stroke, Style, Visuals};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg_sidebar: Color32,
    pub bg_surface: Color32,
    pub bg_card: Color32,
    pub border: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub danger: Color32,
    pub warning: Color32,
    pub success: Color32,
}

impl Palette {
    pub const fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self {
                bg_sidebar: Color32::from_rgb(20, 23, 29),
                bg_surface: Color32::from_rgb(25, 29, 36),
                bg_card: Color32::from_rgb(33, 38, 47),
                border: Color32::from_rgb(52, 59, 72),
                text_primary: Color32::from_rgb(235, 239, 245),
                text_muted: Color32::from_rgb(148, 160, 178),
                accent: Color32::from_rgb(96, 165, 250),
                accent_soft: Color32::from_rgb(30, 48, 76),
                danger: Color32::from_rgb(239, 68, 68),
                warning: Color32::from_rgb(245, 158, 11),
                success: Color32::from_rgb(34, 197, 94),
            },
            ThemeMode::Light => Self {
                bg_sidebar: Color32::from_rgb(241, 244, 249),
                bg_surface: Color32::from_rgb(249, 250, 252),
                bg_card: Color32::from_rgb(255, 255, 255),
                border: Color32::from_rgb(214, 220, 230),
                text_primary: Color32::from_rgb(22, 28, 38),
                text_muted: Color32::from_rgb(100, 112, 130),
                accent: Color32::from_rgb(37, 99, 235),
                accent_soft: Color32::from_rgb(219, 234, 254),
                danger: Color32::from_rgb(220, 38, 38),
                warning: Color32::from_rgb(217, 119, 6),
                success: Color32::from_rgb(22, 163, 74),
            },
        }
    }
}

pub const fn tier_color(tier: ClassificationTier, dark: bool) -> Color32 {
    match (tier, dark) {
        (ClassificationTier::Recommended, true) => Color32::from_rgb(52, 211, 153),
        (ClassificationTier::Recommended, false) => Color32::from_rgb(5, 150, 105),
        (ClassificationTier::Optional, true) => Color32::from_rgb(96, 165, 250),
        (ClassificationTier::Optional, false) => Color32::from_rgb(37, 99, 235),
        (ClassificationTier::Advanced, true) => Color32::from_rgb(251, 191, 36),
        (ClassificationTier::Advanced, false) => Color32::from_rgb(217, 119, 6),
        (ClassificationTier::Expert, true) => Color32::from_rgb(251, 146, 60),
        (ClassificationTier::Expert, false) => Color32::from_rgb(234, 88, 12),
        (ClassificationTier::Unsafe, true) => Color32::from_rgb(248, 113, 113),
        (ClassificationTier::Unsafe, false) => Color32::from_rgb(220, 38, 38),
        (ClassificationTier::Unknown, true) => Color32::from_rgb(148, 163, 184),
        (ClassificationTier::Unknown, false) => Color32::from_rgb(100, 116, 139),
    }
}

pub fn apply_theme(ctx: &egui::Context, mode: ThemeMode) {
    let pal = Palette::for_mode(mode);
    let mut visuals = match mode {
        ThemeMode::Dark => Visuals::dark(),
        ThemeMode::Light => Visuals::light(),
    };
    visuals.panel_fill = pal.bg_surface;
    visuals.window_fill = pal.bg_card;
    visuals.window_stroke = Stroke::new(1.0, pal.border);
    visuals.window_corner_radius = CornerRadius::same(8);
    visuals.selection.bg_fill = pal.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0, pal.accent);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, pal.border);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);

    let mut style = Style {
        visuals,
        ..Style::default()
    };
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    let egui_theme = match mode {
        ThemeMode::Dark => egui::Theme::Dark,
        ThemeMode::Light => egui::Theme::Light,
    };
    ctx.set_theme(egui_theme);
    ctx.set_style_of(egui_theme, style);
}

/// Loads a Unicode-capable system font (Segoe UI on Windows) so Vietnamese diacritics render crisply.
pub fn configure_unicode_fonts(ctx: &egui::Context) {
    let candidates: &[&str] = if cfg!(target_os = "windows") {
        &[
            r"C:\Windows\Fonts\segoeui.ttf",
            r"C:\Windows\Fonts\arial.ttf",
        ]
    } else if cfg!(target_os = "macos") {
        &[
            "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
            "/System/Library/Fonts/SFNS.ttf",
        ]
    } else {
        &[
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        ]
    };

    let mut font_bytes = None;
    #[cfg(target_os = "windows")]
    {
        if let Some(root) = std::env::var_os("SystemRoot").or_else(|| std::env::var_os("WINDIR")) {
            let p = std::path::PathBuf::from(root)
                .join("Fonts")
                .join("segoeui.ttf");
            if let Ok(b) = std::fs::read(&p) {
                font_bytes = Some(b);
            }
        }
    }
    if font_bytes.is_none() {
        for path in candidates {
            if let Ok(b) = std::fs::read(path) {
                font_bytes = Some(b);
                break;
            }
        }
    }

    if let Some(bytes) = font_bytes {
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert(
            "system_unicode".to_owned(),
            std::sync::Arc::new(egui::FontData::from_owned(bytes)),
        );
        if let Some(family) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
            family.insert(0, "system_unicode".to_owned());
        }
        if let Some(family) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
            family.push("system_unicode".to_owned());
        }
        ctx.set_fonts(fonts);
    }
}
