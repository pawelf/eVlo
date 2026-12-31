//! Hauptfenster der Anwendung (egui).
//!
//! Ablauf: egui ruft `update` für jedes Bild neu auf. Dort wird zuerst geprüft, wer
//! angemeldet ist, dann mit den Datenbanken abgeglichen und zuletzt gezeichnet.
//!
//! Weitere Teile: `ui/cases.rs` (Fälle), `ui/contacts.rs` (Kontaktfenster),
//! `ui/permissions.rs` (Rechteverwaltung).

use crate::config;
use crate::model::{
    apply_user_renames, new_contact_id, resolve_identity, user_rule_violations, AppState,
    BasicRequest, CaseRecord, ContactMedium, CrmContactEntry, Gender, Identity,
    LeistungsGruppeState, Permissions, Role, UserAccount, MAX_LOTSEN,
};
use crate::sync::{SyncEngine, SyncStatus};
use crate::theme::{
    self, bold, semibold, ACCENT_RED, BG_CARD, BORDER_LIGHT, STATUS_AMBER, STATUS_BLUE,
    STATUS_GREEN, TABLE_HEADER, TEXT_MUTED, TEXT_PRIMARY,
};
use crate::widgets::{
    self as w, button, card, card_header, cell, field, grid, number_input, primary_button, select,
    text_input,
};
use eframe::egui::{self, Align, Color32, Layout, Margin, RichText, Stroke, Ui};
use egui_extras::{Column, TableBuilder};
use std::collections::{HashMap, HashSet};
use std::path::Path;

use crate::dialogs::{pick_file, pick_folder, save_file_dialog, show_message_box};

mod cases;
mod contacts;
mod permissions;

use cases::KA;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    CasesAndCrm,
    Statistics,
    Permissions,
}

pub struct EvloApp {
    pub state: AppState,
    pub engine: SyncEngine,
    pub prev_user_names: HashMap<u32, String>,
    pub pending_delete: Option<u32>,
    pub reassign_to: u32,
    pub saved_data_dir: String,
    pub settings_open: bool,
    pub export_all: bool,
    pub confirm_case_delete: Option<String>,
    /// Windows-Konto des angemeldeten Nutzers (aus dem Betriebssystem, nicht aus Umgebungsvariablen)
    pub windows_user: String,
    pub emergency_admin: bool,
    pub emergency_password: String,
    pub confirm_json_import: bool,
    pub json_path: String,
    pub active_tab: ActiveTab,
    pub selected_case_idx: usize,
    pub sort_newest_first: bool,
    pub new_file_number: String,
    pub new_child_first_name: String,
    pub new_child_last_name: String,
    pub new_profile: [String; 5],
    pub new_imp: [bool; 4],
    pub new_district: String,
    pub new_gender: Gender,
    pub new_age: u32,
    pub new_first_date: String,
    pub new_basic_request: BasicRequest,
    pub crm_date: String,
    pub crm_medium: ContactMedium,
    pub crm_type: String,
    pub new_crm_type: String,
    pub crm_minutes: u32,
    pub crm_doc_category: String,
    pub crm_attachment: String,
    pub crm_note: String,
    /// Eigenes Fenster für alle Kontakte des Einzelfalls & Einzelkontakt-Bearbeitung
    pub contact_window_open: bool,
    pub export_dir: String,

    pub selected_contact_id: Option<String>,
    pub edit_crm_date: String,
    pub edit_crm_medium: ContactMedium,
    pub edit_crm_type: String,
    pub edit_crm_minutes: u32,
    pub edit_crm_doc_category: String,
    pub edit_crm_attachment: String,
    pub edit_crm_note: String,
    pub admin_unlocked: bool,
    pub password_input: String,
    pub new_admin_password: String,
    pub new_user_name: String,
    pub new_user_win_username: String,
    pub new_user_role: Role,
}

impl Default for EvloApp {
    /// Programmstart: Datenstand laden, Datenordner bestimmen, Abgleich starten.
    fn default() -> Self {
        let default_json = "datenstand_vl.json".to_string();
        let started_from_defaults = !Path::new(&default_json).exists();
        let mut st = if Path::new(&default_json).exists() {
            AppState::load_from_json(&default_json).unwrap_or_else(|err| AppState {
                status_msg: format!("Standarddaten geladen ({err})"),
                ..Default::default()
            })
        } else {
            AppState::default()
        };

        if started_from_defaults {
            // Die eingebauten Beispieldaten gehören nicht in den gemeinsamen Datenbestand
            st.cases.clear();
            st.contacts.clear();
        }

        // Datenordner: pro PC gemerkt, überschreibt den Standardpfad
        if let Some(p) = config::load_data_dir() {
            st.data_dir = config::effective_data_dir(&p);
        } else {
            st.data_dir = config::effective_data_dir(&st.data_dir);
        }
        let saved_data_dir = st.data_dir.clone();

        // Die SQLite-Datenbanken sind die gemeinsame Basis: beim Start gewinnt ihr Stand
        let engine = SyncEngine::start(&mut st);
        let prev_user_names: HashMap<u32, String> =
            st.users.iter().map(|u| (u.id, u.name.clone())).collect();
        let initial_file_number = next_free_file_number(&st.cases, &current_date_iso(), st.active_user_id);

        let default_type = st.contact_types.first().cloned().unwrap_or_default();
        Self {
            state: st,
            engine,
            prev_user_names,
            pending_delete: None,
            reassign_to: 0,
            saved_data_dir,
            settings_open: false,
            export_all: false,
            confirm_case_delete: None,
            windows_user: whoami::username(),
            emergency_admin: false,
            emergency_password: String::new(),
            confirm_json_import: false,
            json_path: default_json,
            active_tab: ActiveTab::CasesAndCrm,
            selected_case_idx: 0,
            sort_newest_first: true,
            new_file_number: initial_file_number,
            new_child_first_name: String::new(),
            new_child_last_name: String::new(),
            new_profile: std::array::from_fn(|_| KA.to_string()),
            new_imp: [false; 4],
            new_district: "Mitte".into(),
            new_gender: Gender::Maennlich,
            new_age: 10,
            new_first_date: current_date_iso(),
            new_basic_request: BasicRequest::Information,
            crm_date: current_date_iso(),
            crm_medium: ContactMedium::Telefonisch,
            crm_type: default_type.clone(),
            new_crm_type: String::new(),
            crm_minutes: 30,
            crm_doc_category: "Schweigepflichtsentbindung".into(),
            crm_attachment: String::new(),
            crm_note: String::new(),
            contact_window_open: false,
            export_dir: config::default_data_dir().to_string_lossy().to_string(),

            selected_contact_id: None,
            edit_crm_date: current_date_iso(),
            edit_crm_medium: ContactMedium::Telefonisch,
            edit_crm_type: default_type,
            edit_crm_minutes: 30,
            edit_crm_doc_category: "Schweigepflichtsentbindung".into(),
            edit_crm_attachment: String::new(),
            edit_crm_note: String::new(),
            admin_unlocked: false,
            password_input: String::new(),
            new_admin_password: String::new(),
            new_user_name: String::new(),
            new_user_win_username: String::new(),
            new_user_role: Role::Lotse,
        }
    }
}

/// Heutiges Datum als JJJJ-MM-TT (so wird gespeichert).
fn current_date_iso() -> String {
    chrono::Local::now()
        .date_naive()
        .format(w::DATE_STORE_FMT)
        .to_string()
}

/// JJJJ-MM-TT für die Anzeige als TT.MM.JJJJ.
fn format_date_de(iso: &str) -> String {
    let parts: Vec<&str> = iso.trim().split('-').collect();
    if parts.len() == 3 && parts[0].len() == 4 {
        format!("{}.{}.{}", parts[2], parts[1], parts[0])
    } else {
        iso.trim().to_string()
    }
}

/// Mehrzeiliges Notizfeld.
fn multiline_note_input(ui: &mut Ui, id_salt: impl std::hash::Hash, width: f32, val: &mut String, hint: &str) {
    ui.push_id(id_salt, |ui| {
        let inner_w = (width - 16.0).max(120.0);
        egui::Frame::none()
            .fill(Color32::WHITE)
            .stroke(Stroke::new(1.0_f32, BORDER_LIGHT))
            .rounding(egui::Rounding::same(6.0))
            .inner_margin(Margin::symmetric(8.0, 6.0))
            .show(ui, |ui| {
                ui.set_width(inner_w);
                egui::ScrollArea::vertical()
                    .id_salt("note_scroll_inner")
                    .max_height(110.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        let edit = egui::TextEdit::multiline(val)
                            .desired_rows(3)
                            .desired_width((inner_w - 14.0).max(100.0))
                            .hint_text(hint)
                            .frame(false);
                        ui.add(edit);
                    });
            });
    });
}

/// Nächstes freies Aktenzeichen, z. B. VL-2026-L2-001.
fn next_free_file_number(cases: &[CaseRecord], first_date: &str, lotse: u32) -> String {
    let year = first_date
        .split('-')
        .next()
        .filter(|y| y.len() == 4 && y.chars().all(|c| c.is_ascii_digit()))
        .unwrap_or("2026");
    // Lotsen sehen fremde Nummern nicht, daher ein eigener Nummernkreis je Person
    let prefix = format!("VL-{year}-L{lotse}-");
    let used: HashSet<String> = cases.iter().map(|c| c.file_number.trim().to_string()).collect();

    let mut max_seq: u32 = 0;
    for k in &used {
        if let Some(rest) = k.strip_prefix(&prefix) {
            if let Ok(num) = rest.parse::<u32>() {
                if num > max_seq {
                    max_seq = num;
                }
            }
        }
    }

    for n in 1..=(max_seq.saturating_add(1)) {
        let cand = format!("{prefix}{n:03}");
        if !used.contains(&cand) {
            return cand;
        }
    }
    let next_n = max_seq.saturating_add(1);
    format!("{prefix}{next_n:03}")
}

/// Fasst Dokumentart und Dateipfad zu einem gespeicherten Text zusammen.
fn pack_attachment(category: &str, path: &str) -> String {
    let p = path.trim();
    if p.is_empty() {
        return String::new();
    }
    let cat = category.trim();
    if cat.is_empty() {
        p.to_string()
    } else {
        format!("[{cat}] {p}")
    }
}

/// Gegenstück zu `pack_attachment`: liefert (Dokumentart, Pfad).
fn unpack_attachment(raw: &str) -> (String, String) {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix('[') {
        if let Some((cat, path)) = rest.split_once(']') {
            return (cat.trim().to_string(), path.trim().to_string());
        }
    }
    ("Schweigepflichtsentbindung".to_string(), trimmed.to_string())
}

/// Beschriftetes Textfeld mit Abstand darunter.
fn labeled_input(ui: &mut Ui, width: f32, label: &str, id: &str, value: &mut String, hint: &str) {
    field(ui, width, label, |ui| {
        let _ = text_input(ui, id, value, width, hint, false);
    });
    ui.add_space(6.0);
}

/// Eine der drei Spalten im Kontaktfenster.
fn group_card(ui: &mut Ui, width: f32, title: &str, color: egui::Color32, add: impl FnOnce(&mut Ui, f32)) {
    ui.vertical(|ui| {
        ui.set_width(width);
        egui::Frame::none()
            .fill(BG_CARD)
            .stroke(Stroke::new(1.0_f32, BORDER_LIGHT))
            .rounding(egui::Rounding::same(8.0))
            .inner_margin(Margin::same(14.0))
            .show(ui, |ui| {
                ui.label(bold(title).size(13.0).color(color));
                ui.add_space(4.0);
                add(ui, (width - 28.0).max(160.0));
            });
    });
}

const DOC_CATEGORIES: &[&str] = &[
    "Schweigepflichtsentbindung",
    "Vollmacht / Einwilligung",
    "Bescheid / Antrag",
    "Gesprächsprotokoll",
    "Sonstiges Dokument",
];

/// Auswahlliste der Dokumentarten.
fn doc_category_select(ui: &mut Ui, id: &str, width: f32, value: &mut String) {
    let options: Vec<String> = DOC_CATEGORIES.iter().map(|s| (*s).to_string()).collect();
    select(ui, id, width, value, &options, |d| d.clone());
}

/// Datei wählen und in den Fallordner kopieren.
fn attach_file(attachment: &mut String, fallback_dir: &str, state: &AppState, case_fnr: &str) {
    let start = Path::new(attachment.as_str())
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .filter(|p| !p.is_empty())
        .unwrap_or_else(|| fallback_dir.to_string());
    if let Some(chosen) = pick_file(&start) {
        *attachment = copy_attachment_to_case_folder(&chosen, state, case_fnr);
    }
}

/// Macht aus einem Text einen unter Windows erlaubten Ordnernamen.
pub(crate) fn sanitize_folder_name(raw: &str, fallback: &str) -> String {
    let trimmed = raw.trim();
    let src = if trimmed.is_empty() { fallback.trim() } else { trimmed };
    let cleaned: String = src
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join("_");
    if collapsed.is_empty() {
        "Unbekannt".to_string()
    } else {
        collapsed
    }
}

/// Anhang-Ordner eines Falls: `<Datenordner>/lotse_<id>/anhaenge/<Aktenzeichen>`.
fn vl_case_dir(state: &AppState, case_fnr: &str) -> std::path::PathBuf {
    let id = state
        .cases
        .iter()
        .find(|c| c.file_number == case_fnr)
        .and_then(|c| state.users.iter().find(|u| u.name == c.owner))
        .map(|u| u.id)
        .unwrap_or(state.active_user_id);
    crate::sync::lotse_dir(&state.data_dir, id)
        .join("anhaenge")
        .join(sanitize_folder_name(case_fnr, "Fall"))
}

/// Kopiert eine Datei in den Fallordner und liefert den neuen Pfad.
fn copy_attachment_to_case_folder(
    src_path: &str,
    state: &AppState,
    case_fnr: &str,
) -> String {
    let src = std::path::Path::new(src_path.trim());
    if !src.exists() || !src.is_file() {
        return src_path.trim().to_string();
    }
    let dest_dir = vl_case_dir(state, case_fnr);
    if std::fs::create_dir_all(&dest_dir).is_err() {
        return src_path.trim().to_string();
    }
    let Some(file_name) = src.file_name() else {
        return src_path.trim().to_string();
    };
    let mut dest = dest_dir.join(file_name);
    // Vorhandene Dateien nie überschreiben
    let mut n = 2;
    while dest != src && dest.exists() {
        dest = dest_dir.join(format!("{n}_{}", file_name.to_string_lossy()));
        n += 1;
    }
    if dest == src {
        return dest.to_string_lossy().to_string();
    }
    match std::fs::copy(src, &dest) {
        Ok(_) => dest.to_string_lossy().to_string(),
        Err(_) => src_path.trim().to_string(),
    }
}
/// Öffnet einen Anhang mit dem Standardprogramm des Betriebssystems.
fn open_attachment_in_os(raw_attachment: &str) -> Result<String, String> {
    let (_, path) = unpack_attachment(raw_attachment);
    if path.is_empty() {
        return Err("Keine Datei hinterlegt.".to_string());
    }
    if !Path::new(&path).exists() {
        return Err(format!("Datei nicht gefunden: {path}"));
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer.exe").arg(&path)
            .spawn()
            .map_err(|e| format!("Datei konnte nicht geöffnet werden: {e}"))?;
        Ok(format!("Datei geöffnet: {path}"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        std::process::Command::new("xdg-open")
            .arg(&path)
            .spawn()
            .map_err(|e| format!("Datei konnte nicht geöffnet werden: {e}"))?;
        Ok(format!("Datei geöffnet: {path}"))
    }
}

/// Zählt die Kontakte je Medium im Fall hoch (`delta` > 0) oder herunter.
/// Videokonferenzen zählen als persönliche Kontakte.
fn adjust_case_contact_counter(case: &mut CaseRecord, medium: ContactMedium, delta: i32) {
    let apply = |val: &mut u32| {
        if delta >= 0 {
            *val = val.saturating_add(delta as u32);
        } else {
            *val = val.saturating_sub(delta.unsigned_abs());
        }
    };
    match medium {
        ContactMedium::Telefonisch => apply(&mut case.contacts_phone),
        ContactMedium::Schriftlich => apply(&mut case.contacts_written),
        ContactMedium::Persoenlich | ContactMedium::Videokonferenz => {
            apply(&mut case.contacts_personal)
        }
    }
}

/// Breite der Hauptspalte (main { max-width: 1280px; padding: 20px })
const MAIN_MAX_WIDTH: f32 = 1280.0;
const MAIN_PADDING: f32 = 20.0;
const SECTION_GAP: f32 = 16.0;

impl eframe::App for EvloApp {
    /// Wird für jedes Bild aufgerufen: Anmeldung, Abgleich, Oberfläche.
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Anmeldung kommt aus dem Windows-Konto
        let identity = resolve_identity(&self.state.users, &self.windows_user);
        match &identity {
            Identity::Matched(id) => {
                if self.state.active_user_id != *id {
                    self.state.active_user_id = *id;
                    self.admin_unlocked = false;
                    self.new_file_number = next_free_file_number(&self.state.cases, &self.new_first_date, *id);
                }
            }
            Identity::Denied if self.emergency_admin => {
                if let Some(a) = self.state.users.iter().find(|u| u.role == Role::Admin) {
                    self.state.active_user_id = a.id;
                }
            }
            _ => {}
        }
        // Während die Teamleitung die Rechteverwaltung entsperrt hat, bleibt sie angemeldet –
        // sonst würde sie sich beim Eintragen der Kennungen selbst aussperren.
        if identity == Identity::Denied && !self.emergency_admin && !self.admin_unlocked {
            // Nur lesend abgleichen, damit spätere Zuordnungen durch die Teamleitung ankommen
            self.engine.tick(&mut self.state, "", false);
            ctx.request_repaint_after(std::time::Duration::from_secs(1));
            self.denied_screen(ctx);
            return;
        }

        let current = self.state.current_user().cloned();
        let perms = current.as_ref().map(|u| u.perms.clone()).unwrap_or(Permissions {
            can_manage_users: false,
            can_edit_contacts: false,
            can_edit_cases: false,
            can_export_excel: false,
        });
        let role = current.as_ref().map(|u| u.role).unwrap_or(Role::Lotse);
        let actor_name = current
            .as_ref()
            .map(|u| u.name.clone())
            .unwrap_or_else(|| "Unbekannt".into());
        let is_admin = role == Role::Admin;

        if !perms.can_manage_users && self.active_tab == ActiveTab::Permissions {
            self.active_tab = ActiveTab::CasesAndCrm;
        }

        // Abgleich mit den Datenbanken (höchstens 1× pro Sekunde aktiv)
        let selected_key = self
            .state
            .cases
            .get(self.selected_case_idx)
            .map(|c| c.file_number.clone());
        // Bei ungültiger Benutzerliste (z. B. Name leer) pausiert der Abgleich
        let users_ok = user_rule_violations(&self.state.users).is_empty();
        if users_ok && self.engine.tick(&mut self.state, &actor_name, is_admin) {
            if let Some(key) = selected_key {
                if let Some(i) = self.state.cases.iter().position(|c| c.file_number == key) {
                    self.selected_case_idx = i;
                }
            }
            if !self.state.contact_types.contains(&self.crm_type) {
                self.crm_type = self.state.contact_types.first().cloned().unwrap_or_default();
            }
        }
        if self.selected_case_idx >= self.state.cases.len() {
            self.selected_case_idx = self.state.cases.len().saturating_sub(1);
        }
        // Umbenennungen von Personen in den Fällen nachziehen (Name = Besitzvermerk)
        if is_admin {
            apply_user_renames(&self.prev_user_names, &self.state.users, &mut self.state.cases);
        }
        self.prev_user_names = self
            .state
            .users
            .iter()
            .map(|u| (u.id, u.name.clone()))
            .collect();
        // Funktionierenden Datenordner für diesen PC merken
        if matches!(self.engine.status, SyncStatus::Synced(_))
            && self.state.data_dir != self.saved_data_dir
            && config::save_data_dir(&self.state.data_dir).is_ok()
        {
            self.saved_data_dir = self.state.data_dir.clone();
        }
        if let Some(n) = self.engine.notice.take() {
            self.state.status_msg = n;
        }
        // Lotsen sehen nur ihre eigenen Fälle, die Teamleitung alle
        let visible: Vec<usize> = self
            .state
            .cases
            .iter()
            .enumerate()
            .filter(|(_, c)| c.visible_to(is_admin, &actor_name))
            .map(|(i, _)| i)
            .collect();
        if !visible.contains(&self.selected_case_idx) {
            self.selected_case_idx = visible.first().copied().unwrap_or(0);
        }
        ctx.request_repaint_after(std::time::Duration::from_secs(1));

        self.top_bar(ctx, perms.can_manage_users, role, &actor_name, &identity);
        self.footer(ctx, is_admin, perms.can_edit_contacts);

        if std::mem::take(&mut self.export_all) {
            let name = format!("eVlo_Sicherung_{}.xlsx", current_date_iso());
            if let Some(path) = save_file_dialog(&name) {
                let cases: Vec<CaseRecord> = visible.iter().map(|&i| self.state.cases[i].clone()).collect();
                let contacts: Vec<_> = self
                    .state
                    .contacts
                    .iter()
                    .filter(|k| cases.iter().any(|c| c.file_number == k.file_number))
                    .cloned()
                    .collect();
                match crate::excel::write_all_export(&path, &cases, &contacts) {
                    Ok(()) => show_message_box(
                        "Export fertig",
                        &format!("{} Fälle und {} Kontakte gespeichert:\n{path}", cases.len(), contacts.len()),
                        false,
                    ),
                    Err(x) => show_message_box("Export fehlgeschlagen", &x, true),
                }
            }
        }

        if self.active_tab == ActiveTab::CasesAndCrm {
            egui::SidePanel::left("case_list")
                .default_width(360.0)
                .width_range(280.0..=520.0)
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        self.cases_view(ui, perms.can_edit_cases, perms.can_edit_contacts, &actor_name, is_admin, &visible, true)
                    });
                });
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(theme::BG_CANVAS))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let avail = ui.available_width();
                        let content_w =
                            (avail - 2.0 * MAIN_PADDING).clamp(300.0, MAIN_MAX_WIDTH);
                        let side = ((avail - content_w) / 2.0).max(0.0);
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            ui.add_space(side);
                            ui.vertical(|ui| {
                                ui.set_width(content_w);
                                ui.spacing_mut().item_spacing = egui::vec2(10.0, SECTION_GAP);
                                ui.add_space(MAIN_PADDING - SECTION_GAP);
                                if self.active_tab == ActiveTab::CasesAndCrm && visible.is_empty() {
                                    ui.label("Noch keine Fälle. Links „Neuen Fall anlegen“ öffnen.");
                                }
                                match self.active_tab {
                                    ActiveTab::CasesAndCrm => self.cases_view(
                                        ui,
                                        perms.can_edit_cases,
                                        perms.can_edit_contacts,
                                        &actor_name,
                                        is_admin,
                                        &visible,
                                        false,
                                    ),
                                    ActiveTab::Statistics => {
                                        self.stats_view(ui, is_admin, &actor_name)
                                    }
                                    ActiveTab::Permissions => self.permissions_view(ui),
                                }
                                ui.add_space(MAIN_PADDING - SECTION_GAP);
                            });
                        });
                    });
            });

        let active_case_editable = self
            .state
            .cases
            .get(self.selected_case_idx)
            .map(|c| perms.can_edit_contacts && c.editable_by(is_admin, &actor_name))
            .unwrap_or(false);
        self.case_contacts_window(ctx, active_case_editable, is_admin);
    }
}

/// Name des Kindes für die Fallliste, sonst „-“.
fn case_overview_name(c: &CaseRecord) -> String {
    let ln = c.child_last_name.trim();
    let fn_ = c.child_first_name.trim();
    if !ln.is_empty() && !fn_.is_empty() {
        return format!("{ln}, {fn_}");
    }
    if !ln.is_empty() {
        return ln.to_string();
    }
    if !fn_.is_empty() {
        return fn_.to_string();
    }
    let addr = c.family_address.split(',').next().unwrap_or("").trim();
    if !addr.is_empty() {
        return addr.to_string();
    }
    "-".to_string()
}

impl EvloApp {
    /// Menüleiste, Register, Tastenkürzel und Anzeige der angemeldeten Person.
    fn top_bar(
        &mut self,
        ctx: &egui::Context,
        can_manage: bool,
        role: Role,
        actor_name: &str,
        identity: &Identity,
    ) {
        let key = |k| ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, k));
        if key(egui::Key::Num1) {
            self.active_tab = ActiveTab::CasesAndCrm;
        }
        if key(egui::Key::Num2) {
            self.active_tab = ActiveTab::Statistics;
        }
        if key(egui::Key::Num3) && can_manage {
            self.active_tab = ActiveTab::Permissions;
        }
        if key(egui::Key::Comma) {
            self.settings_open = true;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F5)) {
            self.engine.force_sync = true;
        }

        egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
            egui::menu::bar(ui, |ui| {
                ui.menu_button("Datei", |ui| {
                    if ui.button("Jetzt abgleichen    F5").clicked() {
                        self.engine.force_sync = true;
                        ui.close_menu();
                    }
                    if ui.button("Alles nach Excel exportieren …").clicked() {
                        self.export_all = true;
                        ui.close_menu();
                    }
                    if ui.button("Einstellungen …    Strg+,").clicked() {
                        self.settings_open = true;
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Beenden    Alt+F4").clicked() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
                ui.menu_button("Ansicht", |ui| {
                    for (tab, label, allowed) in [
                        (ActiveTab::CasesAndCrm, "Fälle & CRM    Strg+1", true),
                        (ActiveTab::Statistics, "Statistik & Bericht    Strg+2", true),
                        (ActiveTab::Permissions, "Rechteverwaltung    Strg+3", can_manage),
                    ] {
                        if allowed && ui.radio_value(&mut self.active_tab, tab, label).clicked() {
                            ui.close_menu();
                        }
                    }
                });
                ui.menu_button("Hilfe", |ui| {
                    ui.label(format!("eVlo {}", env!("CARGO_PKG_VERSION")));
                    ui.label("Verfahrenslotsen (§ 10b SGB VIII)");
                });
            });
            ui.separator();
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.active_tab, ActiveTab::CasesAndCrm, "Fälle & CRM");
                ui.selectable_value(&mut self.active_tab, ActiveTab::Statistics, "Statistik & Bericht");
                if can_manage {
                    ui.selectable_value(&mut self.active_tab, ActiveTab::Permissions, "Rechteverwaltung");
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let avail = 440.0;
                    let band = egui::vec2(0.0, 24.0);
                let draw_user = |ui: &mut Ui, app: &mut EvloApp| -> f32 {
                    ui.allocate_ui_with_layout(
                        egui::vec2(avail, band.y),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.label(RichText::new("Angemeldet:").size(13.0).color(TEXT_MUTED));
                            if let Identity::Matched(_) = identity {
                                // Anmeldung ist fest an das Windows-Konto gebunden
                                ui.label(
                                    bold(format!("{} ({})", actor_name, role.label()))
                                        .size(14.0),
                                )
                                .on_hover_text(format!("Windows-Konto: {}", app.windows_user));
                            } else {
                                if *identity == Identity::Setup {
                                    ui.label(
                                        RichText::new("Einrichtungsmodus")
                                            .size(12.0)
                                            .color(STATUS_AMBER),
                                    );
                                }
                                let mut selected_id = app.state.active_user_id;
                                let label = format!("{} ({})", actor_name, role.label());
                                egui::ComboBox::from_id_salt("user_switcher")
                                    .width(190.0)
                                    .selected_text(label)
                                    .show_ui(ui, |ui| {
                                        for u in &app.state.users {
                                            ui.selectable_value(
                                                &mut selected_id,
                                                u.id,
                                                format!("{} ({})", u.name, u.role.label()),
                                            );
                                        }
                                    });
                                if selected_id != app.state.active_user_id {
                                    app.state.active_user_id = selected_id;
                                    app.admin_unlocked = false;
                                    app.password_input.clear();
                                }
                            }
                        },
                    )
                    .response
                    .rect
                    .width()
                };

                    draw_user(ui, self);
                });
            });
        });
    }

    /// Statusleiste, Einstellungsdialog und Rückfrage beim JSON-Import.
    fn footer(&mut self, ctx: &egui::Context, is_admin: bool, can_edit_contacts: bool) {
        egui::TopBottomPanel::bottom("bottom_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                    let (color, text) = match &self.engine.status {
                        SyncStatus::Starting => {
                            (TEXT_MUTED, "Datenbank wird geöffnet…".to_string())
                        }
                        SyncStatus::Synced(t) => (STATUS_GREEN, format!("Gespeichert / abgeglichen um {t}")),
                        SyncStatus::Pending => {
                            (STATUS_AMBER, "Änderungen werden gespeichert…".to_string())
                        }
                        SyncStatus::Offline(e) => (
                            theme::ERROR,
                            format!("Datenordner nicht erreichbar: {e} – neuer Versuch alle 10 s"),
                        ),
                        SyncStatus::NoAccess(e) => (
                            theme::ERROR,
                            format!("{e} – Änderungen werden NICHT gespeichert. Bitte Teamleitung/IT wegen der Laufwerksberechtigung fragen"),
                        ),
                    };
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(9.0, 9.0), egui::Sense::hover());
                    ui.painter().circle_filled(rect.center(), 4.0, color);
                    ui.label(RichText::new(text).size(12.5).color(color));
                    ui.label(RichText::new("·").size(12.5).color(TEXT_MUTED));
                    ui.label(
                        RichText::new(&self.state.status_msg)
                            .size(12.5)
                            .color(TEXT_MUTED),
                    );
            });
        });

        let mut open = self.settings_open;
        let mut save_json = false;
        let mut ask_load_json = false;
        let mut sync_now = false;
        let mut use_local_default = false;
        egui::Window::new("Einstellungen")
            .open(&mut open)
            .collapsible(false)
            .default_width(460.0)
            .show(ctx, |ui| {
                if is_admin {
                    ui.label("Datenordner");
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.state.data_dir).desired_width(340.0));
                        if ui.button("Durchsuchen …").clicked() {
                            if let Some(dir) = pick_folder() {
                                self.state.data_dir = dir;
                            }
                        }
                    });
                    use_local_default = ui.button("Einzel-PC Standard").clicked();
                    ui.separator();
                    ui.label("JSON-Sicherung");
                    ui.add(egui::TextEdit::singleline(&mut self.json_path).desired_width(340.0));
                    ui.horizontal(|ui| {
                        save_json = ui.button("JSON speichern").clicked();
                        ask_load_json = ui.button("JSON laden …").clicked();
                    });
                } else if can_edit_contacts {
                    save_json = ui.button("JSON speichern").clicked();
                }
                ui.separator();
                sync_now = ui.button("Jetzt abgleichen").clicked();
            });
        self.settings_open = open;
                if use_local_default {
                    let local_path = config::default_data_dir()
                        .to_string_lossy()
                        .to_string();
                    self.state.data_dir = local_path.clone();
                    let _ = config::save_data_dir(&local_path);
                    self.saved_data_dir = local_path.clone();
                    self.engine.force_sync = true;
                    self.state.status_msg = format!("Einzel-PC-Standardpfad gesetzt: {local_path}");
                }
                if save_json {
                    self.state.status_msg = match self.state.save_to_json(&self.json_path) {
                        Ok(()) => format!("Lokale Sicherung gespeichert: {}", self.json_path),
                        Err(e) => e,
                    };
                }
                if ask_load_json {
                    self.confirm_json_import = true;
                }
                if sync_now {
                    self.engine.force_sync = true;
                }

        // Sicherheitsabfrage: JSON-Import überschreibt den gemeinsamen Datenbestand
        if self.confirm_json_import {
            let mut do_import = false;
            let mut cancel = false;
            egui::Window::new("JSON-Datei importieren?")
                .collapsible(false)
                .resizable(true)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.set_max_width(430.0);
                    ui.label(
                        "Der Stand aus der JSON-Datei wird in die Datenbank übernommen. \
                         Fälle mit gleichem Aktenzeichen sowie Benutzerliste und Admin-Passwort \
                         werden dort überschrieben – auch die Einträge der anderen Lotsen.",
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if button(ui, "Abbrechen").clicked() {
                            cancel = true;
                        }
                        if primary_button(ui, "Importieren").clicked() {
                            do_import = true;
                        }
                    });
                });
            if cancel {
                self.confirm_json_import = false;
            }
            if do_import {
                self.confirm_json_import = false;
                match AppState::load_from_json(&self.json_path) {
                    Ok(mut loaded) => {
                        loaded.data_dir = self.state.data_dir.clone();
                        loaded.active_user_id = self.state.active_user_id;
                        loaded.ensure_contact_ids();
                        self.engine.keep_missing_records();
                        self.state = loaded;
                        self.selected_case_idx = 0;
                        self.selected_contact_id = None;
                        self.admin_unlocked = false;
                        if let Some(first_type) = self.state.contact_types.first() {
                            self.crm_type = first_type.clone();
                        }
                        self.state.status_msg =
                            "JSON importiert – wird gespeichert.".into();
                    }
                    Err(e) => self.state.status_msg = e,
                }
            }
        }
    }

    /// Hinweisseite, wenn das Windows-Konto keiner Person zugeordnet ist.
    fn denied_screen(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(theme::BG_CANVAS).inner_margin(Margin::same(40.0)))
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.set_max_width(560.0);
                    card(ui, |ui| {
                        card_header(ui, "Kein Zugriff", "eVlo · Verfahrenslotsen");
                        ui.label(format!(
                            "Ihr Windows-Konto „{}“ ist keiner Person in der Anwendung zugeordnet. \
                             Bitte wenden Sie sich an die Teamleitung, damit Ihre Windows-Kennung \
                             in der Rechteverwaltung hinterlegt wird.",
                            self.windows_user
                        ));
                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("Notzugang für die Teamleitung")
                                .size(12.5)
                                .color(TEXT_MUTED),
                        );
                        let mut go = false;
                        ui.horizontal(|ui| {
                            let r = text_input(
                                ui,
                                "emergency_pw",
                                &mut self.emergency_password,
                                220.0,
                                "Admin-Passwort",
                                true,
                            );
                            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            if button(ui, "Als Teamleitung öffnen").clicked() || enter {
                                go = true;
                            }
                        });
                        if go {
                            if self.state.verify_admin_password(&self.emergency_password) {
                                self.emergency_admin = true;
                                self.state.status_msg = "Notzugang als Teamleitung aktiv.".into();
                            } else {
                                self.state.status_msg = "Ungültiges Admin-Passwort.".into();
                            }
                            self.emergency_password.clear();
                        }
                        ui.label(
                            RichText::new(&self.state.status_msg)
                                .size(12.5)
                                .color(TEXT_MUTED),
                        );
                    });
                });
            });
    }

    /// Register „Statistik & Bericht“.
    fn stats_view(&mut self, ui: &mut Ui, is_admin: bool, actor_name: &str) {
        let owner_filter: Option<&str> = if is_admin { None } else { Some(actor_name) };
        let stats = self.state.compute_period_statistics_for(owner_filter);
        card(ui, |ui| {
            card_header(
                ui,
                "Berichtszeitraum & Kennzahlen",
                "Auswertung nach Vorgaben der Datenerfassung und § 10b Abs. 2 SGB VIII",
            );
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                field(ui, 190.0, "Von (JJJJ-MM-TT)", |ui| {
                    w::date_input(ui, "stat_from", &mut self.state.period_from, 190.0, false);
                });
                field(ui, 190.0, "Bis (JJJJ-MM-TT)", |ui| {
                    w::date_input(ui, "stat_to", &mut self.state.period_to, 190.0, false);
                });
            });
            ui.add_space(6.0);

            let kpis = vec![
                cell(1, |ui, cw| {
                    w::kpi_tile(
                        ui,
                        cw,
                        "NEUFÄLLE",
                        stats.new_cases.to_string(),
                        "Erstkontakt im Zeitraum",
                        STATUS_BLUE,
                    )
                }),
                cell(1, |ui, cw| {
                    w::kpi_tile(
                        ui,
                        cw,
                        "LAUFENDE / AKTIVE FÄLLE",
                        stats.active_cases.to_string(),
                        "Im Berichtszeitraum aktiv",
                        STATUS_GREEN,
                    )
                }),
                cell(1, |ui, cw| {
                    w::kpi_tile(
                        ui,
                        cw,
                        "BEENDETE FÄLLE",
                        stats.ended_cases.to_string(),
                        "Abschluss im Zeitraum",
                        STATUS_AMBER,
                    )
                }),
                cell(1, |ui, cw| {
                    w::kpi_tile(
                        ui,
                        cw,
                        "CRM-KONTAKTE / ZEIT",
                        format!("{} ({} Min.)", stats.total_crm_contacts, stats.total_minutes),
                        "Kontakte im Zeitraum",
                        ACCENT_RED,
                    )
                }),
            ];
            grid(ui, 210.0, 12.0, 12.0, kpis);
        });

        let cards = vec![
            cell(1, |ui, cw| {
                w::stat_card(ui, cw, "Lotsenbedarf nach Amt (aktive Fälle)", &stats.by_office_need)
            }),
            cell(1, |ui, cw| {
                w::stat_card(ui, cw, "Neufälle nach Monat (JJJJ-MM)", &stats.by_month_new)
            }),
            cell(1, |ui, cw| {
                w::stat_card(ui, cw, "Phase zu Beginn (Neufälle)", &stats.by_start_phase)
            }),
            cell(1, |ui, cw| {
                w::stat_card(ui, cw, "Altersgruppen (aktive Fälle)", &stats.by_age_group_active)
            }),
            cell(1, |ui, cw| {
                w::stat_card(ui, cw, "Geschlecht (aktive Fälle)", &stats.by_gender_active)
            }),
            cell(1, |ui, cw| {
                w::stat_card(
                    ui,
                    cw,
                    "Leistungsgruppen (aktive Fälle)",
                    &stats.by_lg_count_active,
                )
            }),
        ];
        grid(ui, 280.0, 14.0, 14.0, cards);
    }

}
