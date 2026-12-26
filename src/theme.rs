//! Farben, Schriften und Grundstil der Anwendung.

use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, FontId, Margin, RichText, Rounding,
    Stroke, TextStyle, Theme, Visuals,
};
use std::path::PathBuf;

pub const BG_CANVAS: Color32 = Color32::from_rgb(243, 243, 243); // --bg-canvas
pub const BG_CARD: Color32 = Color32::WHITE; // --bg-card
pub const BG_SUBTLE: Color32 = Color32::from_rgb(248, 250, 252); // --bg-subtle
pub const BORDER_LIGHT: Color32 = Color32::from_rgb(209, 209, 209); // --border-light
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(24, 34, 48); // --text-primary
pub const TEXT_MUTED: Color32 = Color32::from_rgb(95, 108, 125); // --text-muted
pub const ACCENT_RED: Color32 = Color32::from_rgb(0, 103, 192); // --accent-red
pub const ACCENT_RED_HOVER: Color32 = Color32::from_rgb(0, 90, 170); // --accent-red-hover
pub const STATUS_GREEN: Color32 = Color32::from_rgb(22, 130, 76);
pub const STATUS_BLUE: Color32 = Color32::from_rgb(29, 98, 185);
pub const STATUS_AMBER: Color32 = Color32::from_rgb(180, 105, 14);
pub const BTN_NEUTRAL: Color32 = Color32::from_rgb(251, 251, 251); // --btn-neutral
pub const BTN_NEUTRAL_HOVER: Color32 = Color32::from_rgb(229, 241, 251); // .nav-btn:hover
pub const TABLE_HEADER: Color32 = Color32::from_rgb(240, 240, 240); // th
pub const ROW_DIVIDER: Color32 = Color32::from_rgb(240, 243, 247); // .stat-row

// ---------------------------------------------------------------------------------------------
// Schriften: Die Website nutzt "Segoe UI" (600 / 700). Auf Windows wird sie aus dem Systemordner
// geladen; fehlt sie (z. B. unter Linux), bleibt die egui-Standardschrift als Rückfall.
// ---------------------------------------------------------------------------------------------

pub fn semibold_family() -> FontFamily {
    FontFamily::Name("Semibold".into())
}

pub fn bold_family() -> FontFamily {
    FontFamily::Name("Bold".into())
}

/// Entspricht font-weight: 600
pub fn semibold(text: impl Into<String>) -> RichText {
    RichText::new(text).family(semibold_family())
}

/// Entspricht font-weight: 700
pub fn bold(text: impl Into<String>) -> RichText {
    RichText::new(text).family(bold_family())
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let dir = std::env::var("WINDIR")
        .map(|w| PathBuf::from(w).join("Fonts"))
        .unwrap_or_else(|_| PathBuf::from(r"C:\Windows\Fonts"));

    let mut load = |file: &str, key: &str| -> bool {
        match std::fs::read(dir.join(file)) {
            Ok(bytes) => {
                fonts
                    .font_data
                    .insert(key.to_owned(), FontData::from_owned(bytes));
                true
            }
            Err(_) => false,
        }
    };

    let has_regular = load("segoeui.ttf", "segoe-regular");
    let has_semibold = load("seguisb.ttf", "segoe-semibold");
    let has_bold = load("segoeuib.ttf", "segoe-bold");

    let base_chain = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    let mut regular_chain = base_chain.clone();
    if has_regular {
        regular_chain.insert(0, "segoe-regular".to_owned());
    }

    let mut semibold_chain = regular_chain.clone();
    if has_semibold {
        semibold_chain.insert(0, "segoe-semibold".to_owned());
    } else if has_bold {
        semibold_chain.insert(0, "segoe-bold".to_owned());
    }

    let mut bold_chain = regular_chain.clone();
    if has_bold {
        bold_chain.insert(0, "segoe-bold".to_owned());
    } else if has_semibold {
        bold_chain.insert(0, "segoe-semibold".to_owned());
    }

    fonts
        .families
        .insert(FontFamily::Proportional, regular_chain);
    fonts.families.insert(semibold_family(), semibold_chain);
    fonts.families.insert(bold_family(), bold_chain);

    ctx.set_fonts(fonts);
}

// ---------------------------------------------------------------------------------------------
// Globaler Stil
// ---------------------------------------------------------------------------------------------

pub fn apply_fresh_theme(ctx: &egui::Context) {
    ctx.set_theme(Theme::Light);

    let mut visuals = Visuals::light();
    visuals.dark_mode = false;
    visuals.window_fill = BG_CANVAS;
    visuals.panel_fill = BG_CANVAS;
    visuals.extreme_bg_color = BTN_NEUTRAL; // Hintergrund von Eingabefeldern
    visuals.faint_bg_color = BG_SUBTLE;
    visuals.window_rounding = Rounding::same(4.0);
    visuals.menu_rounding = Rounding::same(3.0);
    visuals.window_stroke = Stroke::new(1.0_f32, BORDER_LIGHT);
    visuals.popup_shadow = egui::Shadow {
        offset: egui::vec2(0.0, 4.0),
        blur: 14.0,
        spread: 0.0,
        color: Color32::from_black_alpha(28),
    };

    let rounding = Rounding::same(3.0);

    visuals.widgets.noninteractive.bg_fill = BG_CARD;
    visuals.widgets.noninteractive.weak_bg_fill = BG_SUBTLE;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_LIGHT);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.noninteractive.rounding = rounding;

    visuals.widgets.inactive.bg_fill = BTN_NEUTRAL;
    visuals.widgets.inactive.weak_bg_fill = BTN_NEUTRAL;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_LIGHT);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.inactive.rounding = rounding;
    visuals.widgets.inactive.expansion = 0.0;

    // .btn:hover → nur der Rand wird rot
    visuals.widgets.hovered.bg_fill = BTN_NEUTRAL;
    visuals.widgets.hovered.weak_bg_fill = BTN_NEUTRAL;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT_RED);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.hovered.rounding = rounding;
    visuals.widgets.hovered.expansion = 0.0;

    visuals.widgets.active.bg_fill = BTN_NEUTRAL_HOVER;
    visuals.widgets.active.weak_bg_fill = BTN_NEUTRAL_HOVER;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT_RED);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.active.rounding = rounding;
    visuals.widgets.active.expansion = 0.0;

    visuals.widgets.open.bg_fill = BTN_NEUTRAL;
    visuals.widgets.open.weak_bg_fill = BTN_NEUTRAL;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, ACCENT_RED);
    visuals.widgets.open.rounding = rounding;

    // Fokus (input:focus → roter Rand) und Auswahl in Listen
    visuals.selection.bg_fill = Color32::from_rgb(204, 228, 247);
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT_RED);

    ctx.set_visuals_of(Theme::Light, visuals);

    ctx.style_mut_of(Theme::Light, |style| {
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 4.0);
        style.spacing.interact_size = egui::vec2(40.0, 24.0);
        style.spacing.combo_width = 160.0;
        style.spacing.icon_width = 16.0;
        style.spacing.icon_spacing = 6.0;
        style.text_styles = [
            (TextStyle::Heading, FontId::new(18.0, FontFamily::Proportional)),
            (TextStyle::Body, FontId::new(14.0, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(14.0, semibold_family())),
            (TextStyle::Small, FontId::new(12.5, FontFamily::Proportional)),
            (TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace)),
        ]
        .into();
    });
}

// ---------------------------------------------------------------------------------------------
// Rahmen (.card, .kpi-tile, .lg-box …)
// ---------------------------------------------------------------------------------------------

/// .card: padding 18px 20px, Radius 10
pub fn card_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0_f32, BORDER_LIGHT))
        .rounding(Rounding::same(4.0))
        .inner_margin(Margin::symmetric(12.0, 10.0))
}

/// .kpi-tile: Rand 1.5px in Akzentfarbe
pub fn kpi_frame(accent: Color32) -> egui::Frame {
    egui::Frame::none()
        .fill(BG_CARD)
        .stroke(Stroke::new(1.5_f32, accent))
        .rounding(Rounding::same(4.0))
        .inner_margin(Margin::symmetric(16.0, 12.0))
}

/// .lg-box / .table-wrap: dezent grauer Kasten, Radius 8
pub fn subtle_frame(h: f32, v: f32) -> egui::Frame {
    egui::Frame::none()
        .fill(BG_SUBTLE)
        .stroke(Stroke::new(1.0_f32, BORDER_LIGHT))
        .rounding(Rounding::same(4.0))
        .inner_margin(Margin::symmetric(h, v))
}

pub const ERROR: Color32 = Color32::from_rgb(196, 43, 28);
