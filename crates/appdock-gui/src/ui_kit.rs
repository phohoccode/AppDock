//! Reusable Apple-style UI primitives with uniform `CONTROL_H` (34px) sizing,
//! sleek 22px pill tags, and crisp official Lucide vector icons (`MIT AND ISC`).

use crate::i18n::Language;
use crate::theme::{Palette, lucide_family, semibold_family};
use appdock_classify::ClassificationTier;
use egui::{
    Align, Color32, CornerRadius, FontId, Layout, Margin, RichText, Stroke, TextFormat, Ui, Vec2,
    text::LayoutJob,
};
use lucide_icons::Icon;

/// Single source of truth for inline toolbar control height (buttons, search, segmented, inputs).
pub const CONTROL_H: f32 = 34.0;

/// Semibold `RichText` using the system semibold font family.
pub fn semibold(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text)
        .font(FontId::new(size, semibold_family()))
        .color(color)
}

/// Crisp official Lucide vector icon glyph rendered via the embedded icon font.
pub fn icon_text(icon: Icon, size: f32, color: Color32) -> RichText {
    RichText::new(char::from(icon).to_string())
        .font(FontId::new(size, lucide_family()))
        .color(color)
}

/// Builds a combined `LayoutJob` with an optional leading Lucide icon + crisp Semibold label.
pub fn icon_label_job(
    icon: Option<Icon>,
    label: &str,
    text_size: f32,
    icon_color: Color32,
    text_color: Color32,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    if let Some(ic) = icon {
        job.append(
            &char::from(ic).to_string(),
            0.0,
            TextFormat {
                font_id: FontId::new(text_size + 0.5, lucide_family()),
                color: icon_color,
                valign: Align::Center,
                ..Default::default()
            },
        );
        if !label.is_empty() {
            job.append(
                "  ",
                0.0,
                TextFormat {
                    font_id: FontId::new(text_size * 0.65, semibold_family()),
                    color: text_color,
                    valign: Align::Center,
                    ..Default::default()
                },
            );
        }
    }
    if !label.is_empty() {
        job.append(
            label,
            0.0,
            TextFormat {
                font_id: FontId::new(text_size, semibold_family()),
                color: text_color,
                valign: Align::Center,
                ..Default::default()
            },
        );
    }
    job
}

/// Clean Apple-style rounded card with hairline border and generous padding.
pub fn card<R>(ui: &mut Ui, pal: Palette, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(pal.bg_card)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui)
        })
        .inner
}

/// Sleek Apple-style compact pill badge (exact 22px tall everywhere, even inside TableBuilder!).
pub fn pill_badge(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) -> egui::Response {
    let font_id = FontId::new(11.5, semibold_family());
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font_id, fg);
    let size = Vec2::new((galley.size().x + 16.0).ceil(), 22.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().rect_filled(rect, CornerRadius::same(6), bg);
        let text_pos = egui::pos2(
            rect.center().x - galley.size().x * 0.5,
            rect.center().y - galley.size().y * 0.5,
        );
        ui.painter().galley(text_pos, galley, fg);
    }
    resp
}

/// Sleek official Lucide lock icon inside a compact soft-tinted 24x24 rounded badge.
pub fn lock_badge(ui: &mut Ui, fg: Color32, bg: Color32) -> egui::Response {
    let font_id = FontId::new(13.5, lucide_family());
    let galley = ui
        .painter()
        .layout_no_wrap(char::from(Icon::Lock).to_string(), font_id, fg);
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(24.0), egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().rect_filled(rect, CornerRadius::same(6), bg);
        let text_pos = egui::pos2(
            rect.center().x - galley.size().x * 0.5,
            rect.center().y - galley.size().y * 0.5,
        );
        ui.painter().galley(text_pos, galley, fg);
    }
    resp
}

/// Solid Apple Blue primary button (exact `CONTROL_H` = 34px).
pub fn primary_button(ui: &mut Ui, pal: Palette, label: &str) -> egui::Response {
    primary_icon_button(ui, pal, None, label)
}

pub fn primary_icon_button(
    ui: &mut Ui,
    pal: Palette,
    icon: Option<Icon>,
    label: &str,
) -> egui::Response {
    let job = icon_label_job(icon, label, 13.5, Color32::WHITE, Color32::WHITE);
    let btn = egui::Button::new(job)
        .fill(pal.accent)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(8))
        .min_size(Vec2::new(0.0, CONTROL_H));
    ui.add(btn)
}

/// Calm neutral secondary button (exact `CONTROL_H` = 34px).
pub fn secondary_button(ui: &mut Ui, pal: Palette, label: &str) -> egui::Response {
    secondary_icon_button(ui, pal, None, label)
}

pub fn secondary_icon_button(
    ui: &mut Ui,
    pal: Palette,
    icon: Option<Icon>,
    label: &str,
) -> egui::Response {
    let job = icon_label_job(icon, label, 13.5, pal.text_muted, pal.text_primary);
    let btn = egui::Button::new(job)
        .fill(pal.bg_card)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(8))
        .min_size(Vec2::new(0.0, CONTROL_H));
    ui.add(btn)
}

/// Active/toggled secondary button (soft Apple Blue tint, exact `CONTROL_H` = 34px).
pub fn toggle_icon_button(
    ui: &mut Ui,
    pal: Palette,
    active: bool,
    icon: Option<Icon>,
    label: &str,
) -> egui::Response {
    let fg = if active { pal.accent } else { pal.text_primary };
    let icon_fg = if active { pal.accent } else { pal.text_muted };
    let fill = if active { pal.accent_soft } else { pal.bg_card };
    let border = if active {
        pal.accent.gamma_multiply(0.45)
    } else {
        pal.border
    };
    let job = icon_label_job(icon, label, 13.5, icon_fg, fg);
    let btn = egui::Button::new(job)
        .fill(fill)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(CornerRadius::same(8))
        .min_size(Vec2::new(0.0, CONTROL_H));
    ui.add(btn)
}

/// Soft-tinted destructive button (exact `CONTROL_H` = 34px).
pub fn danger_button(ui: &mut Ui, pal: Palette, label: &str) -> egui::Response {
    danger_icon_button(ui, pal, None, label)
}

pub fn danger_icon_button(
    ui: &mut Ui,
    pal: Palette,
    icon: Option<Icon>,
    label: &str,
) -> egui::Response {
    let job = icon_label_job(icon, label, 13.5, pal.danger, pal.danger);
    let btn = egui::Button::new(job)
        .fill(pal.danger_soft)
        .stroke(Stroke::new(1.0, pal.danger.gamma_multiply(0.35)))
        .corner_radius(CornerRadius::same(8))
        .min_size(Vec2::new(0.0, CONTROL_H));
    ui.add(btn)
}

/// Authentic macOS segmented control pill bar with exact `CONTROL_H` (34px) outer height.
pub fn segmented_control<T: Copy + PartialEq>(
    ui: &mut Ui,
    pal: Palette,
    current: &mut T,
    options: &[(T, &str)],
) -> bool {
    let mut changed = false;
    egui::Frame::new()
        .fill(pal.bg_control)
        .corner_radius(CornerRadius::same(9))
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.spacing_mut().button_padding = Vec2::new(11.0, 0.0);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                for &(val, label) in options {
                    let active = *current == val;
                    let fill = if active {
                        pal.bg_card
                    } else {
                        Color32::TRANSPARENT
                    };
                    let stroke = if active {
                        Stroke::new(0.75, pal.border)
                    } else {
                        Stroke::NONE
                    };
                    let text_col = if active {
                        pal.text_primary
                    } else {
                        pal.text_muted
                    };
                    let btn = egui::Button::new(semibold(label, 13.0, text_col))
                        .fill(fill)
                        .stroke(stroke)
                        .corner_radius(CornerRadius::same(6))
                        .min_size(Vec2::new(0.0, CONTROL_H - 6.0));
                    if ui.add(btn).clicked() && !active {
                        *current = val;
                        changed = true;
                    }
                }
            });
        });
    changed
}

/// Crisp Apple rounded search field matching exact `CONTROL_H` (34px) height,
/// with leading Lucide search icon and inline clear button. Returns `true` if text changed.
pub fn search_input(ui: &mut Ui, pal: Palette, query: &mut String, hint: &str, width: f32) -> bool {
    let mut changed = false;
    egui::Frame::new()
        .fill(pal.bg_card)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 0))
        .show(ui, |ui| {
            ui.allocate_ui_with_layout(
                Vec2::new((width - 20.0).max(120.0), CONTROL_H - 2.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 7.0;
                    ui.label(icon_text(Icon::Search, 14.0, pal.text_muted));
                    let clear_space = if query.is_empty() { 0.0 } else { 22.0 };
                    let edit_w = (ui.available_width() - clear_space).max(60.0);
                    let resp = ui.add(
                        egui::TextEdit::singleline(query)
                            .frame(egui::Frame::NONE)
                            .desired_width(edit_w)
                            .hint_text(RichText::new(hint).size(13.5).color(pal.text_muted)),
                    );
                    if resp.changed() {
                        changed = true;
                    }
                    if !query.is_empty()
                        && ui
                            .add(
                                egui::Button::new(icon_text(Icon::X, 13.5, pal.text_muted))
                                    .frame(false)
                                    .min_size(Vec2::splat(20.0)),
                            )
                            .clicked()
                    {
                        query.clear();
                        changed = true;
                    }
                },
            );
        });
    changed
}

/// Rounded single-line text input matching exact `CONTROL_H` (34px) height for Settings/Profiles.
pub fn text_input(ui: &mut Ui, pal: Palette, value: &mut String, hint: &str, width: f32) -> bool {
    let mut changed = false;
    egui::Frame::new()
        .fill(pal.bg_card)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 0))
        .show(ui, |ui| {
            ui.allocate_ui_with_layout(
                Vec2::new((width - 20.0).max(80.0), CONTROL_H - 2.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    let resp = ui.add(
                        egui::TextEdit::singleline(value)
                            .frame(egui::Frame::NONE)
                            .desired_width(ui.available_width())
                            .hint_text(RichText::new(hint).size(13.5).color(pal.text_muted)),
                    );
                    if resp.changed() {
                        changed = true;
                    }
                },
            );
        });
    changed
}

/// Draws a crisp Lucide icon + status label for the sidebar footer or diagnostics.
pub fn status_icon_row(
    ui: &mut Ui,
    icon: Icon,
    icon_color: Color32,
    text: &str,
    text_color: Color32,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.label(icon_text(icon, 14.5, icon_color));
        ui.label(semibold(text, 13.0, text_color));
    });
}

/// Plain-language user-facing tier labels (avoids cryptic jargon while preserving accuracy).
pub const fn tier_plain_label(tier: ClassificationTier, lang: Language) -> &'static str {
    match (tier, lang) {
        (ClassificationTier::Recommended, Language::English) => "Safe to Clean",
        (ClassificationTier::Recommended, Language::Vietnamese) => "Nên dọn",
        (ClassificationTier::Optional, Language::English) => "Optional",
        (ClassificationTier::Optional, Language::Vietnamese) => "Tùy chọn",
        (ClassificationTier::Advanced, Language::English) => "Advanced",
        (ClassificationTier::Advanced, Language::Vietnamese) => "Nâng cao",
        (ClassificationTier::Expert, Language::English) => "Expert",
        (ClassificationTier::Expert, Language::Vietnamese) => "Chuyên sâu",
        (ClassificationTier::Unsafe, Language::English) => "Protected",
        (ClassificationTier::Unsafe, Language::Vietnamese) => "Hệ thống lõi",
        (ClassificationTier::Unknown, Language::English) => "Unknown",
        (ClassificationTier::Unknown, Language::Vietnamese) => "Chưa rõ",
    }
}

/// Derives a clean, human-readable app title from an Android package ID with zero ADB overhead.
pub fn humanize_package_id(pkg: &str) -> String {
    match pkg {
        "android" => return "Android System".into(),
        "com.android.systemui" => return "System UI".into(),
        "com.android.settings" => return "Settings".into(),
        "com.android.phone" => return "Phone Services".into(),
        "com.android.launcher" | "com.android.launcher3" => return "Home Screen".into(),
        "com.android.chrome" => return "Google Chrome".into(),
        "com.android.vending" => return "Google Play Store".into(),
        "com.google.android.gms" => return "Google Play Services".into(),
        "com.google.android.gsf" => return "Google Services Framework".into(),
        "com.google.android.webview" => return "Android System WebView".into(),
        "com.google.android.youtube" => return "YouTube".into(),
        "com.google.android.gm" => return "Gmail".into(),
        "com.google.android.apps.maps" => return "Google Maps".into(),
        "com.google.android.apps.photos" => return "Google Photos".into(),
        "com.google.android.apps.docs" => return "Google Drive".into(),
        "com.google.android.calendar" => return "Google Calendar".into(),
        "com.google.android.inputmethod.latin" => return "Gboard".into(),
        "com.facebook.katana" => return "Facebook".into(),
        "com.facebook.orca" => return "Messenger".into(),
        "com.facebook.system" => return "Meta App Installer".into(),
        "com.facebook.appmanager" => return "Meta App Manager".into(),
        "com.facebook.services" => return "Meta Services".into(),
        "com.instagram.android" => return "Instagram".into(),
        "com.whatsapp" => return "WhatsApp".into(),
        "com.zhiliaoapp.musically" | "com.ss.android.ugc.trill" => return "TikTok".into(),
        "com.zing.zalo" => return "Zalo".into(),
        "com.vng.inputmethod.labankey" => return "Laban Key".into(),
        "com.adobe.lrmobile" => return "Adobe Lightroom".into(),
        "com.agoda.mobile.consumer" => return "Agoda".into(),
        "cn.wps.moffice_eng" => return "WPS Office".into(),
        "com.heytap.market" => return "App Market (HeyTap)".into(),
        "com.heytap.browser" => return "OPPO Browser".into(),
        "com.heytap.cloud" => return "HeyTap Cloud".into(),
        _ => {}
    }

    let parts: Vec<&str> = pkg.split('.').collect();
    if parts.len() <= 1 {
        return title_case_token(pkg);
    }

    let generic_prefixes = [
        "com", "org", "net", "io", "cn", "vn", "app", "android", "mobile",
    ];
    let meaningful: Vec<&str> = parts
        .iter()
        .copied()
        .skip_while(|p| generic_prefixes.contains(&p.to_ascii_lowercase().as_str()))
        .collect();

    let chosen: Vec<&str> = if meaningful.is_empty() {
        parts
            .iter()
            .copied()
            .rev()
            .take(2)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect()
    } else if meaningful.len() <= 2 {
        meaningful
    } else {
        meaningful[meaningful.len() - 2..].to_vec()
    };

    let words: Vec<String> = chosen
        .into_iter()
        .flat_map(|seg| seg.split(['_', '-']))
        .filter(|tok| !tok.is_empty())
        .map(title_case_token)
        .collect();

    if words.is_empty() {
        pkg.to_string()
    } else {
        words.join(" ")
    }
}

fn title_case_token(token: &str) -> String {
    let lower = token.to_ascii_lowercase();
    match lower.as_str() {
        "ui" => return "UI".into(),
        "ime" => return "IME".into(),
        "sim" => return "SIM".into(),
        "sms" => return "SMS".into(),
        "mms" => return "MMS".into(),
        "nfc" => return "NFC".into(),
        "vpn" => return "VPN".into(),
        "gps" => return "GPS".into(),
        "adb" => return "ADB".into(),
        "sdk" => return "SDK".into(),
        "apk" => return "APK".into(),
        "ai" => return "AI".into(),
        "ar" => return "AR".into(),
        "ota" => return "OTA".into(),
        "oppo" => return "OPPO".into(),
        "oplus" => return "OPlus".into(),
        "miui" => return "MIUI".into(),
        "webview" => return "WebView".into(),
        "bluetooth" => return "Bluetooth".into(),
        "wifi" => return "Wi-Fi".into(),
        _ => {}
    }

    let mut chars = token.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => {
            let mut out = String::with_capacity(token.len());
            for c in first.to_uppercase() {
                out.push(c);
            }
            out.push_str(chars.as_str());
            out
        }
    }
}
