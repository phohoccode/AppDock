//! Reusable Apple-style UI primitives with:
//! - Exact `CONTROL_H` (34px) uniform height across toolbar controls
//! - Sub-pixel optical vertical centering of Lucide icons beside Segoe UI text (`mesh_bounds`)
//! - Exact `22px` compact pill badges and `24×24` Lucide lock badge
//! - Hybrid Apple Squircle / Real Android App Icon widget (`30×30`, `44×44`, `24×24`)

use crate::i18n::Language;
use crate::theme::{Palette, lucide_family, semibold_family};
use appdock_android::PackageOrigin;
use appdock_classify::ClassificationTier;
use appdock_safety::PackageAction;
use egui::{
    Align, Color32, CornerRadius, FontId, Layout, Margin, Rect, RichText, Stroke, TextFormat, Ui,
    Vec2, text::LayoutJob,
};
use lucide_icons::Icon;

/// Single source of truth for inline toolbar control height (buttons, search, segmented, inputs).
pub const CONTROL_H: f32 = 34.0;

/// Standard centered column width for form/settings/recovery pages (Apple System Settings style).
pub const CENTERED_PAGE_W: f32 = 840.0;

/// Returns the optical cap-height center Y of a font using a neutral uppercase reference (`"H"`).
/// Prevents Vietnamese stacked diacritics (`ế`, `ồ`, `ệ`) or descenders (`g`, `p`, `y`) from
/// shifting text vertically out of alignment with adjacent Lucide icons.
fn optical_text_center_y(ui: &Ui, font_id: FontId) -> f32 {
    let ref_galley = ui
        .painter()
        .layout_no_wrap("H".to_owned(), font_id, Color32::WHITE);
    if ref_galley.mesh_bounds.is_finite() {
        ref_galley.mesh_bounds.center().y
    } else {
        ref_galley.size().y * 0.5
    }
}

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

/// Combined `LayoutJob` used only where egui requires a `WidgetText` (such as `ComboBox`).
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
                font_id: FontId::new(text_size, lucide_family()),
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

/// Paints an optically-centered button where BOTH the Lucide icon and Semibold text
/// align on the exact same optical centerline (cap-height reference `"H"` for text,
/// geometric `mesh_bounds` center for icon — immune to Vietnamese diacritics & descenders).
#[allow(clippy::too_many_arguments)]
fn painted_icon_button(
    ui: &mut Ui,
    icon: Option<Icon>,
    label: &str,
    text_size: f32,
    icon_color: Color32,
    text_color: Color32,
    fill: Color32,
    hover_fill: Color32,
    stroke: Stroke,
    corner_radius: u8,
    min_width: f32,
    height: f32,
    pad_x: f32,
    align_left: bool,
) -> egui::Response {
    let text_font = FontId::new(text_size, semibold_family());
    let text_galley = (!label.is_empty()).then(|| {
        ui.painter()
            .layout_no_wrap(label.to_owned(), text_font.clone(), text_color)
    });
    let icon_galley = icon.map(|ic| {
        ui.painter().layout_no_wrap(
            char::from(ic).to_string(),
            FontId::new(text_size + 0.5, lucide_family()),
            icon_color,
        )
    });

    let gap = if icon_galley.is_some() && text_galley.is_some() {
        7.0
    } else {
        0.0
    };
    let icon_w = icon_galley.as_ref().map_or(0.0, |g| {
        if g.mesh_bounds.is_finite() {
            g.mesh_bounds.width()
        } else {
            g.size().x
        }
    });
    let text_w = text_galley.as_ref().map_or(0.0, |g| g.size().x);
    let total_w = (pad_x * 2.0 + icon_w + gap + text_w).max(min_width).ceil();

    let (rect, resp) = ui.allocate_exact_size(Vec2::new(total_w, height), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let enabled = ui.is_enabled();
        let bg = if !enabled {
            if fill == Color32::TRANSPARENT {
                Color32::TRANSPARENT
            } else {
                fill.gamma_multiply(0.55)
            }
        } else if resp.hovered() || resp.is_pointer_button_down_on() {
            hover_fill
        } else {
            fill
        };
        let eff_stroke = if enabled {
            stroke
        } else {
            Stroke::new(stroke.width, stroke.color.gamma_multiply(0.55))
        };
        if bg != Color32::TRANSPARENT || eff_stroke.width > 0.0 {
            ui.painter().rect(
                rect,
                CornerRadius::same(corner_radius),
                bg,
                eff_stroke,
                egui::StrokeKind::Inside,
            );
        }

        let content_w = icon_w + gap + text_w;
        let mut x = if align_left {
            rect.left() + pad_x
        } else {
            rect.center().x - content_w * 0.5
        };
        let cy = rect.center().y;

        if let Some(ig) = icon_galley {
            let ic_col = if enabled {
                icon_color
            } else {
                icon_color.gamma_multiply(0.5)
            };
            let min_x = if ig.mesh_bounds.is_finite() {
                ig.mesh_bounds.min.x
            } else {
                0.0
            };
            let iy = cy - ig.mesh_bounds.center().y;
            ui.painter().galley(egui::pos2(x - min_x, iy), ig, ic_col);
            x += icon_w + gap;
        }
        if let Some(tg) = text_galley {
            let tx_col = if enabled {
                text_color
            } else {
                text_color.gamma_multiply(0.5)
            };
            let ty = cy - optical_text_center_y(ui, text_font);
            ui.painter().galley(egui::pos2(x, ty), tg, tx_col);
        }
    }
    resp
}

/// Renders a vertically scrollable, horizontally centered page column (macOS System Settings feel).
/// Both page header and cards share the exact same aligned width, while the scrollbar stays cleanly
/// at the outer edge without overlapping card borders.
pub fn centered_scroll_page<R>(
    ui: &mut Ui,
    max_width: f32,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let gutter = 14.0;
            let avail_w = (ui.available_width() - gutter).max(320.0);
            let col_w = avail_w.min(max_width);
            let side_pad = ((avail_w - col_w) * 0.5).max(0.0);
            ui.horizontal_top(|ui| {
                if side_pad > 0.5 {
                    ui.add_space(side_pad);
                }
                ui.vertical(|ui| {
                    ui.set_width(col_w);
                    ui.set_max_width(col_w);
                    let r = add_contents(ui);
                    ui.add_space(24.0);
                    r
                })
                .inner
            })
            .inner
        })
        .inner
}

/// Flush-left form label vertically centered beside a 34px control (fixed column width so every
/// control in a card snaps to the exact same left vertical line).
pub fn form_row<R>(
    ui: &mut Ui,
    pal: Palette,
    label_width: f32,
    label: &str,
    add_control: impl FnOnce(&mut Ui) -> R,
) -> R {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        ui.allocate_ui_with_layout(
            Vec2::new(label_width, CONTROL_H),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_min_width(label_width);
                ui.set_max_width(label_width);
                ui.label(semibold(label, 14.0, pal.text_muted));
            },
        );
        add_control(ui)
    })
    .inner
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

/// Sleek Apple-style compact pill badge (exact 22px tall everywhere, optically centered via cap-height).
pub fn pill_badge(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) -> egui::Response {
    let font_id = FontId::new(11.5, semibold_family());
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font_id.clone(), fg);
    let size = Vec2::new((galley.size().x + 16.0).ceil(), 22.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().rect_filled(rect, CornerRadius::same(6), bg);
        let text_pos = egui::pos2(
            rect.center().x - galley.size().x * 0.5,
            rect.center().y - optical_text_center_y(ui, font_id),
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
            rect.center().x - galley.mesh_bounds.center().x,
            rect.center().y - galley.mesh_bounds.center().y,
        );
        ui.painter().galley(text_pos, galley, fg);
    }
    resp
}

/// Sidebar navigation button with optically centered Lucide icon & crisp active highlight.
pub fn nav_item_button(
    ui: &mut Ui,
    pal: Palette,
    selected: bool,
    icon: Icon,
    label: &str,
) -> egui::Response {
    let fill = if selected {
        pal.accent_soft
    } else {
        Color32::TRANSPARENT
    };
    let hover = if selected {
        pal.accent_soft
    } else {
        pal.bg_control
    };
    let fg = if selected {
        pal.accent
    } else {
        pal.text_primary
    };
    let ic_col = if selected { pal.accent } else { pal.text_muted };
    painted_icon_button(
        ui,
        Some(icon),
        label,
        14.0,
        ic_col,
        fg,
        fill,
        hover,
        Stroke::NONE,
        9,
        180.0,
        38.0,
        12.0,
        true,
    )
}

/// Frameless table column sort header with optically centered ArrowUp/ArrowDown icon.
pub fn sort_header_button(
    ui: &mut Ui,
    pal: Palette,
    label: &str,
    active: bool,
    asc: bool,
) -> egui::Response {
    let ic = if active {
        Some(if asc { Icon::ArrowUp } else { Icon::ArrowDown })
    } else {
        None
    };
    let col = if active {
        pal.text_primary
    } else {
        pal.text_muted
    };
    painted_icon_button(
        ui,
        ic,
        label,
        13.0,
        col,
        col,
        Color32::TRANSPARENT,
        pal.bg_control.gamma_multiply(0.5),
        Stroke::NONE,
        6,
        0.0,
        26.0,
        4.0,
        true,
    )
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
    painted_icon_button(
        ui,
        icon,
        label,
        13.5,
        Color32::WHITE,
        Color32::WHITE,
        pal.accent,
        pal.accent.gamma_multiply(0.88),
        Stroke::NONE,
        8,
        0.0,
        CONTROL_H,
        13.0,
        false,
    )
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
    painted_icon_button(
        ui,
        icon,
        label,
        13.5,
        pal.text_muted,
        pal.text_primary,
        pal.bg_card,
        pal.bg_control,
        Stroke::new(1.0, pal.border),
        8,
        0.0,
        CONTROL_H,
        13.0,
        false,
    )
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
    let hover = if active {
        pal.accent_soft
    } else {
        pal.bg_control
    };
    let border = if active {
        pal.accent.gamma_multiply(0.45)
    } else {
        pal.border
    };
    painted_icon_button(
        ui,
        icon,
        label,
        13.5,
        icon_fg,
        fg,
        fill,
        hover,
        Stroke::new(1.0, border),
        8,
        0.0,
        CONTROL_H,
        13.0,
        false,
    )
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
    painted_icon_button(
        ui,
        icon,
        label,
        13.5,
        pal.danger,
        pal.danger,
        pal.danger_soft,
        pal.danger_soft.gamma_multiply(0.9),
        Stroke::new(1.0, pal.danger.gamma_multiply(0.35)),
        8,
        0.0,
        CONTROL_H,
        13.0,
        false,
    )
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
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                for &(val, label) in options {
                    let active = *current == val;
                    let fill = if active {
                        pal.bg_card
                    } else {
                        Color32::TRANSPARENT
                    };
                    let hover = if active {
                        pal.bg_card
                    } else {
                        pal.bg_control_hover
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
                    if painted_icon_button(
                        ui,
                        None,
                        label,
                        13.0,
                        text_col,
                        text_col,
                        fill,
                        hover,
                        stroke,
                        6,
                        0.0,
                        CONTROL_H - 6.0,
                        11.0,
                        false,
                    )
                    .clicked()
                        && !active
                    {
                        *current = val;
                        changed = true;
                    }
                }
            });
        });
    changed
}

/// Crisp Apple rounded search field matching exact `CONTROL_H` (34px) height,
/// with optically centered Lucide search icon and inline clear button.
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
                    // Optically centered Lucide search icon
                    let ig = ui.painter().layout_no_wrap(
                        char::from(Icon::Search).to_string(),
                        FontId::new(14.0, lucide_family()),
                        pal.text_muted,
                    );
                    let (icon_rect, _) =
                        ui.allocate_exact_size(Vec2::new(15.0, 20.0), egui::Sense::hover());
                    ui.painter().galley(
                        egui::pos2(
                            icon_rect.center().x - ig.mesh_bounds.center().x,
                            icon_rect.center().y - ig.mesh_bounds.center().y,
                        ),
                        ig,
                        pal.text_muted,
                    );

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
                        && painted_icon_button(
                            ui,
                            Some(Icon::X),
                            "",
                            13.0,
                            pal.text_muted,
                            pal.text_muted,
                            Color32::TRANSPARENT,
                            pal.bg_control,
                            Stroke::NONE,
                            6,
                            20.0,
                            20.0,
                            0.0,
                            false,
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

/// Optically centered Lucide icon + status label for the sidebar footer or diagnostics.
pub fn status_icon_row(
    ui: &mut Ui,
    icon: Icon,
    icon_color: Color32,
    text: &str,
    text_color: Color32,
) {
    let text_font = FontId::new(13.0, semibold_family());
    let ig = ui.painter().layout_no_wrap(
        char::from(icon).to_string(),
        FontId::new(14.5, lucide_family()),
        icon_color,
    );
    let tg = ui
        .painter()
        .layout_no_wrap(text.to_owned(), text_font.clone(), text_color);
    let icon_w = if ig.mesh_bounds.is_finite() {
        ig.mesh_bounds.width()
    } else {
        ig.size().x
    };
    let min_x = if ig.mesh_bounds.is_finite() {
        ig.mesh_bounds.min.x
    } else {
        0.0
    };
    let gap = 8.0;
    let total_w = (icon_w + gap + tg.size().x).ceil();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(total_w, 22.0), egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        let cy = rect.center().y;
        let ix = rect.left();
        let tx = ix + icon_w + gap;
        ui.painter().galley(
            egui::pos2(ix - min_x, cy - ig.mesh_bounds.center().y),
            ig,
            icon_color,
        );
        ui.painter().galley(
            egui::pos2(tx, cy - optical_text_center_y(ui, text_font)),
            tg,
            text_color,
        );
    }
}

/// Renders either the real cached Android app icon (inside an Apple squircle) or an instant
/// smart Apple pastel squircle (category Lucide icon for system/recognized groups, or crisp
/// bold monogram initial for user apps).
#[allow(clippy::too_many_arguments)]
pub fn app_icon(
    ui: &mut Ui,
    pal: Palette,
    dark: bool,
    real_texture: Option<&egui::TextureHandle>,
    package_id: &str,
    friendly_name: &str,
    origin: Option<PackageOrigin>,
    size: f32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    if !ui.is_rect_visible(rect) {
        return resp;
    }

    let radius = ((size * 0.23).round() as u8).clamp(5, 11);
    let cr = CornerRadius::same(radius);

    if let Some(tex) = real_texture {
        let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        ui.painter().image(tex.id(), rect, uv, Color32::WHITE);
        ui.painter().rect_stroke(
            rect,
            cr,
            Stroke::new(0.75, pal.border.gamma_multiply(0.7)),
            egui::StrokeKind::Inside,
        );
        return resp;
    }

    // Instant smart Apple pastel squircle (category Lucide icon or bold monogram)
    let (fg, bg, category_icon) = smart_squircle_style(package_id, origin, dark);
    ui.painter().rect_filled(rect, cr, bg);
    ui.painter().rect_stroke(
        rect,
        cr,
        Stroke::new(0.75, fg.gamma_multiply(0.18)),
        egui::StrokeKind::Inside,
    );

    if let Some(ic) = category_icon {
        let glyph_size = (size * 0.50).clamp(12.0, 22.0);
        let galley = ui.painter().layout_no_wrap(
            char::from(ic).to_string(),
            FontId::new(glyph_size, lucide_family()),
            fg,
        );
        let pos = egui::pos2(
            rect.center().x - galley.mesh_bounds.center().x,
            rect.center().y - galley.mesh_bounds.center().y,
        );
        ui.painter().galley(pos, galley, fg);
    } else {
        let initial = friendly_name
            .chars()
            .find(|c| c.is_alphanumeric())
            .map_or('A', |c| c.to_ascii_uppercase());
        let glyph_size = (size * 0.46).clamp(11.0, 20.0);
        let galley = ui.painter().layout_no_wrap(
            initial.to_string(),
            FontId::new(glyph_size, semibold_family()),
            fg,
        );
        let pos = egui::pos2(
            rect.center().x - galley.mesh_bounds.center().x,
            rect.center().y - galley.mesh_bounds.center().y,
        );
        ui.painter().galley(pos, galley, fg);
    }

    resp
}

fn smart_squircle_style(
    pkg: &str,
    origin: Option<PackageOrigin>,
    dark: bool,
) -> (Color32, Color32, Option<Icon>) {
    let lower = pkg.to_ascii_lowercase();

    // Category-aware Apple pastel squircles for instant visual recognition
    let matched: Option<(Icon, usize)> = if lower.contains("camera")
        || lower.contains("photo")
        || lower.contains("gallery")
        || lower.contains("soda")
        || lower.contains("lrmobile")
        || lower.contains("snapseed")
        || lower.contains("picsart")
    {
        Some((Icon::Camera, 4)) // Purple/Pink
    } else if lower.contains("bluetooth") {
        Some((Icon::Bluetooth, 0)) // Blue
    } else if lower.contains("wifi") || lower.contains("network") || lower.contains("connectivity")
    {
        Some((Icon::Wifi, 0)) // Blue
    } else if lower.contains("browser")
        || lower.contains("chrome")
        || lower.contains("webview")
        || lower.contains("coccoc")
    {
        Some((Icon::Globe, 1)) // Teal/Blue
    } else if lower.contains("phone") || lower.contains("dialer") || lower.contains("telecom") {
        Some((Icon::Phone, 2)) // Green
    } else if lower.contains("mms")
        || lower.contains("sms")
        || lower.contains("messaging")
        || lower.contains("zalo")
        || lower.contains("whatsapp")
        || lower.contains("orca")
    {
        Some((Icon::MessageSquare, 2)) // Green
    } else if lower.contains("mail") || lower == "com.google.android.gm" {
        Some((Icon::Mail, 5)) // Red/Coral
    } else if lower.contains("calendar") {
        Some((Icon::Calendar, 5)) // Red
    } else if lower.contains("music")
        || lower.contains("mp3")
        || lower.contains("nct")
        || lower.contains("audio")
        || lower.contains("sound")
    {
        Some((Icon::Music, 4)) // Indigo/Pink
    } else if lower.contains("youtube")
        || lower.contains("video")
        || lower.contains("vieon")
        || lower.contains("iqiyi")
        || lower.contains("tiktok")
        || lower.contains("musically")
        || lower.contains("trill")
    {
        Some((Icon::Play, 5)) // Red
    } else if lower.contains("shopee")
        || lower.contains("lazada")
        || lower.contains("sendo")
        || lower.contains("market")
        || lower.contains("vending")
        || lower.contains("mall")
        || lower.contains("shop")
    {
        Some((Icon::ShoppingBag, 3)) // Orange
    } else if lower.contains("bank")
        || lower.contains("pay")
        || lower.contains("mbmobile")
        || lower.contains("credit")
        || lower.contains("fintech")
    {
        Some((Icon::CreditCard, 1)) // Teal
    } else if lower.contains("maps") || lower.contains("location") || lower.contains("grab") {
        Some((Icon::MapPin, 2)) // Green
    } else if lower.contains("game") || lower.contains("roblox") {
        Some((Icon::Gamepad2, 4)) // Purple
    } else if lower.contains("file") || lower.contains("drive") || lower.contains("dubox") {
        Some((Icon::Folder, 0)) // Blue
    } else if lower.contains("office") || lower.contains("docs") || lower.contains("note") {
        Some((Icon::FileText, 0)) // Blue
    } else if lower.contains("security")
        || lower.contains("safety")
        || lower.contains("verifier")
        || lower.contains("permission")
        || lower.contains("keystore")
    {
        Some((Icon::Shield, 1)) // Teal
    } else if lower == "android"
        || lower.contains("systemui")
        || lower.contains("settings")
        || lower.contains("overlay")
        || lower.contains("auto_generated_rro")
    {
        Some((Icon::Settings, 6)) // Neutral Slate
    } else if matches!(
        origin,
        Some(PackageOrigin::System | PackageOrigin::UpdatedSystem)
    ) {
        Some((Icon::Cpu, 6)) // Neutral Slate for unrecognized system services
    } else {
        None
    };

    let palettes_light: [(Color32, Color32); 7] = [
        (
            Color32::from_rgb(0, 113, 227),
            Color32::from_rgb(227, 240, 255),
        ), // 0 Blue
        (
            Color32::from_rgb(0, 128, 128),
            Color32::from_rgb(224, 244, 244),
        ), // 1 Teal
        (
            Color32::from_rgb(36, 138, 61),
            Color32::from_rgb(232, 248, 237),
        ), // 2 Green
        (
            Color32::from_rgb(194, 85, 0),
            Color32::from_rgb(255, 240, 224),
        ), // 3 Orange
        (
            Color32::from_rgb(137, 68, 171),
            Color32::from_rgb(243, 232, 252),
        ), // 4 Purple
        (
            Color32::from_rgb(215, 0, 21),
            Color32::from_rgb(255, 236, 238),
        ), // 5 Red
        (
            Color32::from_rgb(99, 99, 102),
            Color32::from_rgb(236, 236, 241),
        ), // 6 Slate
    ];
    let palettes_dark: [(Color32, Color32); 7] = [
        (
            Color32::from_rgb(64, 156, 255),
            Color32::from_rgb(24, 48, 76),
        ),
        (
            Color32::from_rgb(90, 200, 210),
            Color32::from_rgb(22, 52, 56),
        ),
        (
            Color32::from_rgb(48, 209, 88),
            Color32::from_rgb(22, 52, 34),
        ),
        (
            Color32::from_rgb(255, 159, 10),
            Color32::from_rgb(56, 40, 20),
        ),
        (
            Color32::from_rgb(191, 90, 242),
            Color32::from_rgb(48, 30, 62),
        ),
        (
            Color32::from_rgb(255, 69, 58),
            Color32::from_rgb(58, 28, 30),
        ),
        (
            Color32::from_rgb(152, 152, 157),
            Color32::from_rgb(44, 44, 48),
        ),
    ];
    let table = if dark { palettes_dark } else { palettes_light };

    if let Some((ic, idx)) = matched {
        let (fg, bg) = table[idx];
        (fg, bg, Some(ic))
    } else {
        // Deterministic pastel hue for user-app monograms (indices 0..6)
        let hash = pkg.bytes().fold(0u32, |acc, b| {
            acc.wrapping_mul(31).wrapping_add(u32::from(b))
        });
        let (fg, bg) = table[(hash as usize) % 6];
        (fg, bg, None)
    }
}

/// Plain-language localized action label for Review Changes & Recovery views.
pub const fn friendly_action_label(action: PackageAction, lang: Language) -> &'static str {
    match (action, lang) {
        (PackageAction::Disable, Language::English) => "Disable",
        (PackageAction::Disable, Language::Vietnamese) => "Tắt",
        (PackageAction::Enable, Language::English) => "Enable",
        (PackageAction::Enable, Language::Vietnamese) => "Bật lại",
        (PackageAction::UninstallForUser { .. }, Language::English) => "Remove",
        (PackageAction::UninstallForUser { .. }, Language::Vietnamese) => "Gỡ bỏ",
        (PackageAction::RestoreExisting, Language::English) => "Restore",
        (PackageAction::RestoreExisting, Language::Vietnamese) => "Khôi phục",
        (PackageAction::UninstallSystemUpdate, Language::English) => "Reset Updates",
        (PackageAction::UninstallSystemUpdate, Language::Vietnamese) => "Gỡ bản cập nhật",
    }
}

/// Present-continuous localized verb used inside the live Progress Sheet.
pub const fn friendly_action_progress_verb(action: PackageAction, lang: Language) -> &'static str {
    match (action, lang) {
        (PackageAction::Disable, Language::English) => "Disabling",
        (PackageAction::Disable, Language::Vietnamese) => "Đang tắt",
        (PackageAction::Enable, Language::English) => "Enabling",
        (PackageAction::Enable, Language::Vietnamese) => "Đang bật lại",
        (PackageAction::UninstallForUser { .. }, Language::English) => "Removing",
        (PackageAction::UninstallForUser { .. }, Language::Vietnamese) => "Đang gỡ bỏ",
        (PackageAction::RestoreExisting, Language::English) => "Restoring",
        (PackageAction::RestoreExisting, Language::Vietnamese) => "Đang khôi phục",
        (PackageAction::UninstallSystemUpdate, Language::English) => "Resetting updates for",
        (PackageAction::UninstallSystemUpdate, Language::Vietnamese) => "Đang gỡ cập nhật",
    }
}

/// Translates stored SQLite journal action strings (`"UninstallForUser"`, `"Disable"`, etc.)
/// into natural localized labels for Recent Activity.
pub fn friendly_action_str(raw: &str, lang: Language) -> &'static str {
    if raw.starts_with("UninstallForUser") {
        lang.pick("Removed", "Đã gỡ")
    } else if raw == "Disable" {
        lang.pick("Disabled", "Đã tắt")
    } else if raw == "Enable" {
        lang.pick("Enabled", "Đã bật lại")
    } else if raw == "RestoreExisting" {
        lang.pick("Restored", "Đã khôi phục")
    } else if raw == "UninstallSystemUpdate" {
        lang.pick("Reset updates", "Gỡ cập nhật")
    } else {
        lang.pick("Updated", "Đã cập nhật")
    }
}

/// Formats an RFC-3339 / ISO-8601 timestamp into clean human-readable time (no nanoseconds/T/Z).
pub fn format_friendly_timestamp(iso: &str, lang: Language) -> String {
    if let Ok(ts) = iso.trim().parse::<jiff::Timestamp>() {
        let local = ts.to_zoned(jiff::tz::TimeZone::system());
        let dt = local.datetime();
        let tz_suffix = if local.offset() == jiff::tz::Offset::UTC {
            " UTC"
        } else {
            ""
        };
        return match lang {
            Language::Vietnamese => format!(
                "{:02}/{:02}/{:04} · {:02}:{:02}{tz_suffix}",
                dt.day(),
                dt.month(),
                dt.year(),
                dt.hour(),
                dt.minute()
            ),
            Language::English => {
                let month = match dt.month() {
                    1 => "Jan",
                    2 => "Feb",
                    3 => "Mar",
                    4 => "Apr",
                    5 => "May",
                    6 => "Jun",
                    7 => "Jul",
                    8 => "Aug",
                    9 => "Sep",
                    10 => "Oct",
                    11 => "Nov",
                    12 => "Dec",
                    _ => "",
                };
                format!(
                    "{month} {:02}, {:04} · {:02}:{:02}{tz_suffix}",
                    dt.day(),
                    dt.year(),
                    dt.hour(),
                    dt.minute()
                )
            }
        };
    }
    // Fallback for already-formatted timestamps (e.g. `2026-12-28 10:32:14`)
    iso.trim().to_string()
}

/// Converts internal snapshot labels containing raw UUIDs (`Auto pre-operation (<uuid>)`,
/// `CLI pre-op (<uuid>)`, `Saved state`) into clean, user-friendly titles.
pub fn friendly_snapshot_label(raw: &str, lang: Language) -> String {
    let trimmed = raw.trim();
    if trimmed.starts_with("Auto pre-operation") {
        lang.pick("Auto-saved before changes", "Tự động lưu trước thao tác")
            .to_string()
    } else if trimmed.starts_with("CLI pre-op") {
        lang.pick("Auto-saved (CLI)", "Tự động lưu (CLI)")
            .to_string()
    } else if trimmed.eq_ignore_ascii_case("Saved state") || trimmed.is_empty() {
        lang.pick("Manual save", "Lưu thủ công").to_string()
    } else {
        trimmed.to_string()
    }
}

/// Separates raw `http://` / `https://` reference URLs from a catalog summary so the main
/// Inspector description stays clean and concise while links remain accessible in Technical Details.
pub fn split_summary_urls(raw: &str) -> (String, Vec<String>) {
    let mut clean_lines = Vec::new();
    let mut urls = Vec::new();

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
            urls.push(trimmed.to_string());
            continue;
        }
        // Also extract inline URLs without breaking surrounding sentence flow
        let mut kept_words = Vec::new();
        for tok in trimmed.split_whitespace() {
            let stripped =
                tok.trim_matches(|c| matches!(c, '(' | ')' | '[' | ']' | '<' | '>' | ',' | '.'));
            if stripped.starts_with("http://") || stripped.starts_with("https://") {
                urls.push(stripped.to_string());
            } else {
                kept_words.push(tok);
            }
        }
        let cleaned = kept_words.join(" ");
        let cleaned = cleaned.trim_end_matches(':').trim();
        if !cleaned.is_empty() {
            clean_lines.push(cleaned.to_string());
        }
    }

    (clean_lines.join("\n"), urls)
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
        "com.shopee.vn" => return "Shopee".into(),
        "com.lazada.android" => return "Lazada".into(),
        "com.grabtaxi.passenger" => return "Grab".into(),
        "com.mbmobile" => return "MB Bank".into(),
        "com.vnid" => return "VNeID".into(),
        "com.coccoc.trinhduyet" => return "Cốc Cốc".into(),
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
