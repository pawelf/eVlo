//! Wiederverwendbare Bausteine, die das Verhalten der Website-CSS nachbilden
//! (auto-fit-Raster, Feld mit Beschriftung oben, Eingabefelder mit Fokus-Rand, Karten …).

use crate::model::{LegalRemedy, LeistungsGruppeState, ProcessStage};
use crate::theme::{
    self, bold, card_frame, semibold, subtle_frame, ACCENT_RED, ACCENT_RED_HOVER, BORDER_LIGHT, BTN_NEUTRAL, BTN_NEUTRAL_HOVER, ROW_DIVIDER, TEXT_MUTED, TEXT_PRIMARY,
};
use chrono::NaiveDate;
use eframe::egui::{
    self, Align, Color32, Layout, Margin, Response, RichText, Rounding, Stroke, Ui,
};
use egui_extras::DatePickerButton;
use std::collections::BTreeMap;
use std::hash::Hash;

pub const DATE_STORE_FMT: &str = "%Y-%m-%d";
pub const INPUT_HEIGHT: f32 = 32.0;

// ------------------------------------------------------------------------------------------
// Raster: grid-template-columns: repeat(auto-fit, minmax(min_w, 1fr))
// ------------------------------------------------------------------------------------------

pub type Cell<'a> = Box<dyn FnOnce(&mut Ui, f32) + 'a>;

pub fn cell<'a>(span: usize, f: impl FnOnce(&mut Ui, f32) + 'a) -> (usize, Cell<'a>) {
    (span, Box::new(f))
}

pub fn grid(ui: &mut Ui, min_w: f32, gap_x: f32, gap_y: f32, cells: Vec<(usize, Cell<'_>)>) {
    if cells.is_empty() {
        return;
    }
    let avail = ui.available_width();
    let cols = ((((avail + gap_x) / (min_w + gap_x)).floor() as usize).max(1)).min(cells.len());
    let col_w = ((avail - gap_x * (cols as f32 - 1.0)) / cols as f32).max(60.0);

    let mut rows: Vec<Vec<(usize, Cell<'_>)>> = Vec::new();
    let mut current: Vec<(usize, Cell<'_>)> = Vec::new();
    let mut used = 0usize;
    for (span, cell) in cells {
        let span = span.clamp(1, cols);
        if used + span > cols {
            rows.push(std::mem::take(&mut current));
            used = 0;
        }
        current.push((span, cell));
        used += span;
    }
    if !current.is_empty() {
        rows.push(current);
    }

    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = gap_y;
        for row in rows {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap_x;
                for (span, cell) in row {
                    let w = col_w * span as f32 + gap_x * (span as f32 - 1.0);
                    cell(ui, w);
                }
            });
        }
    });
}

// ------------------------------------------------------------------------------------------
// Karte + Kartenkopf (.card / .card-header)
// ------------------------------------------------------------------------------------------

pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    card_frame()
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

pub fn card_header(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        ui.label(bold(title).size(16.0).color(TEXT_PRIMARY));
        ui.label(RichText::new(subtitle).size(12.5).color(TEXT_MUTED));
    });
    ui.add_space(6.0);
}

// ------------------------------------------------------------------------------------------
// Feld mit Beschriftung oben (.field)
// ------------------------------------------------------------------------------------------

pub fn field<R>(ui: &mut Ui, width: f32, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.vertical(|ui| {
        ui.set_width(width);
        ui.spacing_mut().item_spacing.y = 4.0;
        let text = if label.is_empty() { " " } else { label };
        ui.label(semibold(text).size(12.5).color(TEXT_MUTED));
        add(ui)
    })
    .inner
}

// ------------------------------------------------------------------------------------------
// Eingabefelder (input[type=text|password|number|date], select)
// ------------------------------------------------------------------------------------------

/// Textfeld: Hintergrund #edf1f7, Rand 1px; bei Fokus weiß mit rotem Rand (input:focus).
pub fn text_input(
    ui: &mut Ui,
    id_salt: impl Hash,
    text: &mut String,
    width: f32,
    hint: &str,
    password: bool,
) -> Response {
    let id = ui.make_persistent_id(id_salt);
    let focused = ui.memory(|m| m.has_focus(id));
    let (fill, stroke) = if focused {
        (Color32::WHITE, Stroke::new(1.0_f32, ACCENT_RED))
    } else {
        (BTN_NEUTRAL, Stroke::new(1.0_f32, BORDER_LIGHT))
    };
    egui::Frame::none()
        .fill(fill)
        .stroke(stroke)
        .rounding(Rounding::same(6.0))
        .inner_margin(Margin::symmetric(10.0, 6.0))
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::singleline(text)
                    .id(id)
                    .frame(false)
                    .margin(Margin::ZERO)
                    .hint_text(RichText::new(hint).color(TEXT_MUTED))
                    .password(password)
                    .desired_width((width - 20.0).max(20.0)),
            )
        })
        .inner
}

/// Zahlenfeld (input[type=number]): linksbündig, nur Ziffern, auf `max` begrenzt.
pub fn number_input(
    ui: &mut Ui,
    id_salt: impl Hash,
    width: f32,
    value: &mut u32,
    max: u32,
) -> Response {
    let id = ui.make_persistent_id(&id_salt);
    let focused = ui.memory(|m| m.has_focus(id));
    let mut buf = if focused {
        ui.data_mut(|d| d.get_temp::<String>(id))
            .unwrap_or_else(|| value.to_string())
    } else {
        value.to_string()
    };
    let resp = text_input(ui, &id_salt, &mut buf, width, "", false);
    if resp.changed() {
        buf.retain(|c| c.is_ascii_digit());
        *value = buf.parse::<u32>().unwrap_or(0).min(max);
    }
    if focused || resp.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, buf));
    } else {
        ui.data_mut(|d| d.remove_temp::<String>(id));
    }
    resp
}

/// Auswahlfeld (select)
pub fn select<T: Clone + PartialEq>(
    ui: &mut Ui,
    id_salt: impl Hash,
    width: f32,
    value: &mut T,
    options: &[T],
    label_of: impl Fn(&T) -> String,
) {
    // Eigener Platz mit fester Breite, damit lange Texte abgeschnitten statt das Layout zu sprengen
    ui.allocate_ui_with_layout(
        egui::vec2(width, INPUT_HEIGHT),
        Layout::left_to_right(Align::Center),
        |ui| {
            egui::ComboBox::from_id_salt(id_salt)
                .width(width)
                .wrap_mode(egui::TextWrapMode::Truncate)
                .selected_text(label_of(value))
                .show_ui(ui, |ui| {
                    for option in options {
                        ui.selectable_value(value, option.clone(), label_of(option));
                    }
                });
        },
    );
}

/// Datumsfeld (input[type=date]) mit Kalender-Popup. Gespeichert wird weiter als JJJJ-MM-TT.
/// `optional`: leeres Datum erlaubt (mit „×“ zum Entfernen).
pub fn date_input(ui: &mut Ui, id: &str, value: &mut String, width: f32, optional: bool) {
    let parsed = NaiveDate::parse_from_str(value.trim(), DATE_STORE_FMT).ok();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let clear_w = 30.0;
        let main_w = if optional && parsed.is_some() {
            width - clear_w - 4.0
        } else {
            width
        };
        match parsed {
            Some(mut date) => {
                let before = date;
                ui.add_sized(
                    [main_w, INPUT_HEIGHT],
                    DatePickerButton::new(&mut date)
                        .id_salt(id)
                        .show_icon(false)
                        .format(DATE_STORE_FMT),
                );
                if date != before {
                    *value = date.format(DATE_STORE_FMT).to_string();
                }
                if optional
                    && ui
                        .add_sized([clear_w, INPUT_HEIGHT], egui::Button::new("×"))
                        .on_hover_text("Datum entfernen")
                        .clicked()
                {
                    value.clear();
                }
            }
            None => {
                let empty = egui::Button::new(RichText::new("JJJJ-MM-TT").color(TEXT_MUTED));
                if ui
                    .add_sized([main_w, INPUT_HEIGHT], empty)
                    .on_hover_text("Klicken, um das heutige Datum zu setzen")
                    .clicked()
                {
                    *value = chrono::Local::now()
                        .date_naive()
                        .format(DATE_STORE_FMT)
                        .to_string();
                }
            }
        }
    });
}

// ------------------------------------------------------------------------------------------
// Schaltflächen (.btn / .btn-primary / .nav-btn)
// ------------------------------------------------------------------------------------------

pub fn button(ui: &mut Ui, text: &str) -> Response {
    ui.add(egui::Button::new(semibold(text)))
}

pub fn primary_button(ui: &mut Ui, text: &str) -> Response {
    styled_button(
        ui,
        text,
        (ACCENT_RED, ACCENT_RED),
        (ACCENT_RED_HOVER, ACCENT_RED_HOVER),
        Color32::WHITE,
    )
}

pub fn nav_button(ui: &mut Ui, text: &str, active: bool) -> Response {
    if active {
        styled_button(
            ui,
            text,
            (ACCENT_RED, ACCENT_RED),
            (ACCENT_RED, ACCENT_RED),
            Color32::WHITE,
        )
    } else {
        styled_button(
            ui,
            text,
            (BTN_NEUTRAL, BORDER_LIGHT),
            (BTN_NEUTRAL_HOVER, ACCENT_RED),
            TEXT_PRIMARY,
        )
    }
}

/// `normal` / `hover`: (Füllfarbe, Randfarbe)
fn styled_button(
    ui: &mut Ui,
    text: &str,
    normal: (Color32, Color32),
    hover: (Color32, Color32),
    text_color: Color32,
) -> Response {
    ui.scope(|ui| {
        {
            let w = &mut ui.style_mut().visuals.widgets;
            w.inactive.weak_bg_fill = normal.0;
            w.inactive.bg_stroke = Stroke::new(1.0_f32, normal.1);
            w.hovered.weak_bg_fill = hover.0;
            w.hovered.bg_stroke = Stroke::new(1.0_f32, hover.1);
            w.active.weak_bg_fill = hover.0;
            w.active.bg_stroke = Stroke::new(1.0_f32, hover.1);
        }
        ui.add(egui::Button::new(semibold(text).color(text_color)))
    })
    .inner
}

// ------------------------------------------------------------------------------------------
// Fachbausteine
// ------------------------------------------------------------------------------------------

/// .lg-box: Titel + zwei Auswahlfelder nebeneinander (Stand | Rechtsmittel)
pub fn lg_box(ui: &mut Ui, width: f32, title: &str, key: &str, lg: &mut LeistungsGruppeState) {
    subtle_frame(12.0, 10.0).show(ui, |ui| {
        ui.vertical(|ui| {
            let inner = (width - 24.0).max(120.0);
            ui.set_width(inner);
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
            ui.label(bold(title).size(13.0));
            // Stand-Texte sind länger als Rechtsmittel-Texte → etwas mehr Platz für den Stand
            let rest = inner - 6.0;
            let stage_w = rest * 0.58;
            let remedy_w = rest - stage_w;
            ui.horizontal(|ui| {
                select(ui, (key, "stage"), stage_w, &mut lg.stage, &ProcessStage::ALL, |s| {
                    s.label().to_string()
                });
                select(ui, (key, "remedy"), remedy_w, &mut lg.remedy, &LegalRemedy::ALL, |r| {
                    r.label().to_string()
                });
            });
        });
    });
}

/// .kpi-tile
pub fn kpi_tile(ui: &mut Ui, width: f32, label: &str, value: String, hint: &str, accent: Color32) {
    theme::kpi_frame(accent).show(ui, |ui| {
        ui.vertical(|ui| {
            ui.set_width((width - 32.0).max(60.0));
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(bold(label).size(12.0).color(TEXT_MUTED));
            ui.label(bold(value).size(26.0).color(accent));
            ui.label(RichText::new(hint).size(11.5).color(TEXT_MUTED));
        });
    });
}

/// Statistik-Karte mit .stat-row-Zeilen
pub fn stat_card(ui: &mut Ui, width: f32, title: &str, data: &BTreeMap<String, usize>) {
    ui.vertical(|ui| {
        ui.set_width(width);
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(bold(title).size(14.5));
            ui.add_space(8.0);
            if data.is_empty() {
                ui.label(
                    RichText::new("Keine Daten im Zeitraum")
                        .size(13.0)
                        .color(TEXT_MUTED),
                );
            }
            for (k, v) in data {
                ui.add_space(5.0);
                let row = ui.horizontal(|ui| {
                    ui.label(RichText::new(k).size(13.5));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(bold(v.to_string()).size(13.5));
                    });
                });
                ui.add_space(5.0);
                let r = row.response.rect;
                ui.painter().hline(
                    r.x_range(),
                    r.bottom() + 5.0,
                    Stroke::new(1.0_f32, ROW_DIVIDER),
                );
            }
        });
    });
}

/// Kasten für eine Benutzerzeile in der Rechteverwaltung
pub fn user_row_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(theme::BG_SUBTLE)
        .stroke(Stroke::new(1.0_f32, BORDER_LIGHT))
        .rounding(Rounding::same(6.0))
        .inner_margin(Margin::symmetric(12.0, 8.0))
}

/// .table-wrap: grauer Kasten in voller Breite um eine Tabelle
pub fn subtle_wrap<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    subtle_frame(0.0, 0.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}
