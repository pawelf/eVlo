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
    pub saved_excel_path: String,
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
            // Die eingebauten Beispieldaten gehören nicht in die gemeinsame Excel
            st.cases.clear();
            st.contacts.clear();
        }

        // Pfad zur gemeinsamen Excel: pro PC gemerkt, überschreibt den Standardpfad
        if let Some(p) = config::load_excel_path() {
            st.excel_path = p;
        } else {
            st.excel_path = config::effective_excel_path(&st.excel_path);
        }
        let saved_excel_path = st.excel_path.clone();

        // Excel ist die gemeinsame Datenbasis: beim Start gewinnt ihr Stand
        let engine = SyncEngine::start(&mut st);
        let prev_user_names: HashMap<u32, String> =
            st.users.iter().map(|u| (u.id, u.name.clone())).collect();
        let initial_file_number = next_free_file_number(&st.cases, &current_date_iso());

        let default_type = st.contact_types.first().cloned().unwrap_or_default();
        Self {
            state: st,
            engine,
            prev_user_names,
            pending_delete: None,
            reassign_to: 0,
            saved_excel_path,
            windows_user: whoami::username(),
            emergency_admin: false,
            emergency_password: String::new(),
            confirm_json_import: false,
            json_path: default_json,
            active_tab: ActiveTab::CasesAndCrm,
            selected_case_idx: 0,
            sort_newest_first: true,
            new_file_number: initial_file_number,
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
            export_dir: config::default_local_excel_path()
                .parent()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| "C:\\Temp".to_string()),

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

fn current_date_iso() -> String {
    chrono::Local::now()
        .date_naive()
        .format(w::DATE_STORE_FMT)
        .to_string()
}

fn format_date_de(iso: &str) -> String {
    let parts: Vec<&str> = iso.trim().split('-').collect();
    if parts.len() == 3 && parts[0].len() == 4 {
        format!("{}.{}.{}", parts[2], parts[1], parts[0])
    } else {
        iso.trim().to_string()
    }
}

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

fn next_free_file_number(cases: &[CaseRecord], first_date: &str) -> String {
    let year = first_date
        .split('-')
        .next()
        .filter(|y| y.len() == 4 && y.chars().all(|c| c.is_ascii_digit()))
        .unwrap_or("2026");
    let prefix = format!("VL-{year}-");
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

fn unpack_attachment(raw: &str) -> (String, String) {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix('[') {
        if let Some((cat, path)) = rest.split_once(']') {
            return (cat.trim().to_string(), path.trim().to_string());
        }
    }
    ("Schweigepflichtsentbindung".to_string(), trimmed.to_string())
}


#[cfg(target_os = "windows")]
fn pick_file_windows(initial_dir: &str) -> Option<String> {
    let script = format!(
        "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Title = 'Datei / Schweigepflichtsentbindung auswaehlen'; $d.Filter = 'Alle Dateien (*.*)|*.*|PDF (*.pdf)|*.pdf|Dokumente (*.docx;*.doc)|*.docx;*.doc'; if (Test-Path '{0}') {{ $d.InitialDirectory = '{0}'; }} if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {{ Write-Output $d.FileName }}",
        initial_dir.replace("'", "''")
    );
    use std::os::windows::process::CommandExt; let mut cmd = std::process::Command::new("powershell"); cmd.args(["-NoProfile", "-STA", "-Command", &script]).creation_flags(0x0800_0000); let out = cmd.output().ok()?;
    if out.status.success() {
        let v = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !v.is_empty() { return Some(v); }
    }
    None
}
#[cfg(not(target_os = "windows"))]
fn pick_file_windows(_initial_dir: &str) -> Option<String> { None }
#[cfg(target_os = "windows")]
fn show_message_box(title: &str, text: &str, is_error: bool) {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(
            hwnd: *mut core::ffi::c_void,
            text: *const u16,
            caption: *const u16,
            utype: u32,
        ) -> i32;
    }

    fn to_wide(val: &str) -> Vec<u16> {
        OsStr::new(val).encode_wide().chain(std::iter::once(0)).collect()
    }

    let w_text = to_wide(text);
    let w_title = to_wide(title);
    let flags: u32 = if is_error { 0x0000_0010 } else { 0x0000_0040 };
    unsafe {
        MessageBoxW(std::ptr::null_mut(), w_text.as_ptr(), w_title.as_ptr(), flags);
    }
}

#[cfg(not(target_os = "windows"))]
fn show_message_box(_title: &str, _text: &str, _is_error: bool) {}

fn sanitize_folder_name(raw: &str, fallback: &str) -> String {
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

fn family_name_for_case(cases: &[CaseRecord], case_fnr: &str) -> String {
    let child_ln = cases.iter().find(|c| c.file_number == case_fnr).map(|c| c.child_last_name.trim()).unwrap_or(""); if !child_ln.is_empty() { return sanitize_folder_name(child_ln, case_fnr); } let raw = cases
        .iter()
        .find(|c| c.file_number == case_fnr)
        .map(|c| c.family_address.split(',').next().unwrap_or("").trim())
        .unwrap_or("");
    sanitize_folder_name(raw, case_fnr)
}

fn vl_family_dir(cases: &[CaseRecord], case_fnr: &str) -> std::path::PathBuf {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let base = exe_dir.join("Verfahrenslotsen");
    let fam_folder = family_name_for_case(cases, case_fnr);
    base.join(fam_folder)
}

fn copy_attachment_to_case_folder(
    src_path: &str,
    cases: &[CaseRecord],
    case_fnr: &str,
) -> String {
    let src = std::path::Path::new(src_path.trim());
    if !src.exists() || !src.is_file() {
        return src_path.trim().to_string();
    }
    let dest_dir = vl_family_dir(cases, case_fnr);
    if std::fs::create_dir_all(&dest_dir).is_err() {
        return src_path.trim().to_string();
    }
    let Some(file_name) = src.file_name() else {
        return src_path.trim().to_string();
    };
    let dest = dest_dir.join(file_name);
    if dest == src {
        return dest.to_string_lossy().to_string();
    }
    match std::fs::copy(src, &dest) {
        Ok(_) => dest.to_string_lossy().to_string(),
        Err(_) => src_path.trim().to_string(),
    }
}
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

/// Kompakte Fallübersicht & vollständige Fallansicht mit allen Angaben aus CaseRecord.
fn render_full_case_view(ui: &mut Ui, c: &CaseRecord, case_contacts_count: usize) {
    ui.add_space(6.0);
    w::subtle_wrap(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(bold(format!("Fallübersicht & Fallakte · {}", c.file_number)).size(14.0));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("Erfasste CRM-Kontakte im Fall: {case_contacts_count}"))
                        .size(12.5)
                        .color(STATUS_BLUE),
                );
            });
        });
        ui.add_space(4.0);

        let age_txt = c
            .age_at_first_contact
            .map(|a| format!("{a} Jahre"))
            .unwrap_or_else(|| "k.A.".to_string());

        let mut impairments = Vec::new();
        if c.imp_physical {
            impairments.push("körperlich");
        }
        if c.imp_mental {
            impairments.push("geistig");
        }
        if c.imp_psych {
            impairments.push("seelisch");
        }
        if c.imp_sensory {
            impairments.push("Sinne");
        }
        let imp_txt = if impairments.is_empty() {
            "keine angegeben".to_string()
        } else {
            impairments.join(", ")
        };

        let lg_txt = |lg: &LeistungsGruppeState| {
            format!("{} / Rechtsmittel: {}", lg.stage.label(), lg.remedy.label())
        };

        egui::Grid::new(("full_case_grid", &c.file_number))
            .num_columns(2)
            .spacing([18.0, 5.0])
            .show(ui, |ui| {
                ui.label(semibold("Bezirk / Alter / Geschlecht:"));
                ui.label(format!(
                    "{} · {} · {}",
                    c.district,
                    age_txt,
                    c.gender.label()
                ));
                ui.end_row();

                ui.label(semibold("Zuständig / Grundanliegen:"));
                ui.label(format!("{} · {}", c.owner, c.basic_request.label()));
                ui.end_row();

                ui.label(semibold("Erstkontakt / Zugang:"));
                ui.label(format!(
                    "{} (gesperrt: {}) · durch: {} · über: {}",
                    c.first_contact_date,
                    if c.first_contact_locked { "ja" } else { "nein" },
                    c.contacted_by,
                    c.access_via
                ));
                ui.end_row();

                ui.label(semibold("Sorgerecht / Staatsang. / Einrichtung:"));
                ui.label(format!(
                    "{} · {} · {}",
                    c.custody_info, c.nationality, c.institution_visit
                ));
                ui.end_row();

                ui.label(semibold("Beeinträchtigungen:"));
                ui.label(&imp_txt);
                ui.end_row();

                ui.label(semibold("Medizinische Reha:"));
                ui.label(lg_txt(&c.med_reha));
                ui.end_row();

                ui.label(semibold("Teilhabe Arbeit:"));
                ui.label(lg_txt(&c.work_rehab));
                ui.end_row();

                ui.label(semibold("Teilhabe Bildung:"));
                ui.label(lg_txt(&c.edu_rehab));
                ui.end_row();

                ui.label(semibold("Soziale Teilhabe:"));
                ui.label(lg_txt(&c.social_rehab));
                ui.end_row();

                ui.label(semibold("Kontakte (Tel / Pers / Schrift):"));
                ui.label(format!(
                    "{} / {} / {}  (aktive LG: {})",
                    c.contacts_phone,
                    c.contacts_personal,
                    c.contacts_written,
                    c.active_lg_count()
                ));
                ui.end_row();

                ui.label(semibold("Beendigung:"));
                ui.label(format!(
                    "Datum: {} · Grund: {}",
                    if c.end_date.trim().is_empty() {
                        "-"
                    } else {
                        c.end_date.trim()
                    },
                    if c.end_reason.trim().is_empty() {
                        "-"
                    } else {
                        c.end_reason.trim()
                    }
                ));
                ui.end_row();
            });
    });
}

/// Breite der Hauptspalte (main { max-width: 1280px; padding: 20px })
const MAIN_MAX_WIDTH: f32 = 1280.0;
const MAIN_PADDING: f32 = 20.0;
const SECTION_GAP: f32 = 16.0;

impl eframe::App for EvloApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Anmeldung kommt aus dem Windows-Konto
        let identity = resolve_identity(&self.state.users, &self.windows_user);
        match &identity {
            Identity::Matched(id) => {
                if self.state.active_user_id != *id {
                    self.state.active_user_id = *id;
                    self.admin_unlocked = false;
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

        // Abgleich mit der gemeinsamen Excel (höchstens 1× pro Sekunde aktiv)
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
        // Funktionierenden Excel-Pfad für diesen PC merken
        if matches!(self.engine.status, SyncStatus::Synced(_))
            && self.state.excel_path != self.saved_excel_path
            && config::save_excel_path(&self.state.excel_path).is_ok()
        {
            self.saved_excel_path = self.state.excel_path.clone();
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
                                match self.active_tab {
                                    ActiveTab::CasesAndCrm => self.cases_view(
                                        ui,
                                        perms.can_edit_cases,
                                        perms.can_edit_contacts,
                                        &actor_name,
                                        is_admin,
                                        &visible,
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
    // ---------------------------------------------------------------------------------------
    // Kopfzeile (<header>): Marke links, Reiter mittig, Benutzerwahl rechts
    // ---------------------------------------------------------------------------------------
    fn top_bar(
        &mut self,
        ctx: &egui::Context,
        can_manage: bool,
        role: Role,
        actor_name: &str,
        identity: &Identity,
    ) {
        egui::TopBottomPanel::top("top_bar")
            .frame(
                egui::Frame::none()
                    .fill(BG_CARD)
                    .stroke(Stroke::new(1.0_f32, BORDER_LIGHT))
                    .inner_margin(Margin::symmetric(24.0, 12.0)),
            )
            .show(ctx, |ui| {
                // Breiten aus dem vorigen Frame → "justify-content: space-between"
                let id = egui::Id::new("topbar_widths");
                let prev: [f32; 3] = ctx.data(|d| d.get_temp(id)).unwrap_or([0.0; 3]);
                let avail = ui.available_width();
                let sum: f32 = prev.iter().sum();
                let stacked = sum + 24.0 > avail && sum > 0.0;
                let gap = ((avail - sum) / 2.0).max(12.0);
                let mut widths = prev;
                let band = egui::vec2(0.0, 40.0);

                let draw_brand = |ui: &mut Ui| -> f32 {
                    ui.allocate_ui_with_layout(
                        egui::vec2(avail, band.y),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                            ui.spacing_mut().item_spacing.x = 12.0;
                            let (rect, _) = ui.allocate_exact_size(
                                egui::vec2(6.0, 36.0),
                                egui::Sense::hover(),
                            );
                            ui.painter()
                                .rect_filled(rect, egui::Rounding::same(3.0), ACCENT_RED);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.label(bold("eVlo").size(22.0).color(TEXT_PRIMARY));
                                ui.label(
                                    RichText::new(
                                        "Verfahrenslotsen · Fallsteuerung, CRM & Statistik (§ 10b SGB VIII)",
                                    )
                                    .size(12.0)
                                    .color(TEXT_MUTED),
                                );
                            });
                        },
                    )
                    .response
                    .rect
                    .width()
                };

                let draw_nav = |ui: &mut Ui, tab: &mut ActiveTab| -> f32 {
                    ui.allocate_ui_with_layout(
                        egui::vec2(avail, band.y),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if w::nav_button(ui, "Fälle & CRM", *tab == ActiveTab::CasesAndCrm)
                                .clicked()
                            {
                                *tab = ActiveTab::CasesAndCrm;
                            }
                            if w::nav_button(
                                ui,
                                "Statistik & Bericht",
                                *tab == ActiveTab::Statistics,
                            )
                            .clicked()
                            {
                                *tab = ActiveTab::Statistics;
                            }
                            if can_manage
                                && w::nav_button(
                                    ui,
                                    "Rechteverwaltung",
                                    *tab == ActiveTab::Permissions,
                                )
                                .clicked()
                            {
                                *tab = ActiveTab::Permissions;
                            }
                        },
                    )
                    .response
                    .rect
                    .width()
                };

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

                if stacked {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        widths[0] = draw_brand(ui);
                        ui.add_space((ui.available_width() - prev[2]).max(12.0));
                        widths[2] = draw_user(ui, self);
                    });
                    widths[1] = ui.horizontal(|ui| draw_nav(ui, &mut self.active_tab)).inner;
                } else {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        widths[0] = draw_brand(ui);
                        ui.add_space(gap);
                        widths[1] = draw_nav(ui, &mut self.active_tab);
                        ui.add_space(gap);
                        widths[2] = draw_user(ui, self);
                    });
                }

                if widths
                    .iter()
                    .zip(prev.iter())
                    .any(|(a, b)| (a - b).abs() > 0.5)
                {
                    ctx.data_mut(|d| d.insert_temp(id, widths));
                    ctx.request_repaint();
                }
            });
    }

    // ---------------------------------------------------------------------------------------
    // Fußzeile (<footer>): gemeinsame Excel + Abgleichstatus, lokale JSON-Sicherung
    // ---------------------------------------------------------------------------------------
    fn footer(&mut self, ctx: &egui::Context, is_admin: bool, can_edit_contacts: bool) {
        egui::TopBottomPanel::bottom("bottom_bar")
            .frame(
                egui::Frame::none()
                    .fill(BG_CARD)
                    .stroke(Stroke::new(1.0_f32, BORDER_LIGHT))
                    .inner_margin(Margin::symmetric(24.0, 10.0)),
            )
            .show(ctx, |ui| {
                let wide = ui.available_width() >= 1460.0;
                let mut save_json = false;
                let mut ask_load_json = false;
                let mut sync_now = false;
                let mut use_local_default = false;

                let json_path = &mut self.json_path;
                let excel_path = &mut self.state.excel_path;

                let mut excel_group = |ui: &mut Ui| {
                    if is_admin {
                        ui.label(bold("Gemeinsame Excel:").size(13.5));
                        text_input(ui, "excel_path", excel_path, 240.0, "", false);
                        if button(ui, "Einzel-PC Standard").clicked() {
                            use_local_default = true;
                        }
                    } else {
                        ui.label(bold("Datenabgleich:").size(13.5));
                    }
                    if primary_button(ui, "Jetzt abgleichen").clicked() {
                        sync_now = true;
                    }
                };

                let mut json_group = |ui: &mut Ui| {
                    if is_admin {
                        if button(ui, "JSON laden").clicked() {
                            ask_load_json = true;
                        }
                        if button(ui, "JSON speichern").clicked() {
                            save_json = true;
                        }
                        text_input(ui, "json_path", json_path, 170.0, "", false);
                        ui.label(bold("Lokale Sicherung:").size(13.5));
                    } else if can_edit_contacts
                        && button(ui, "JSON speichern").clicked()
                    {
                        save_json = true;
                    }
                };

                if wide {
                    ui.horizontal(|ui| {
                        excel_group(ui);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            json_group(ui);
                        });
                    });
                } else {
                    ui.horizontal_wrapped(|ui| excel_group(ui));
                    if is_admin || can_edit_contacts {
                        ui.horizontal_wrapped(|ui| {
                            json_group(ui);
                        });
                    }
                }

                ui.add_space(2.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let (color, text) = match &self.engine.status {
                        SyncStatus::Starting => {
                            (TEXT_MUTED, "Verbindung zur Excel wird hergestellt…".to_string())
                        }
                        SyncStatus::Synced(t) => (STATUS_GREEN, format!("Excel abgeglichen um {t}")),
                        SyncStatus::Pending => {
                            (STATUS_AMBER, "Änderungen werden in die Excel übertragen…".to_string())
                        }
                        SyncStatus::Offline(e) => (
                            ACCENT_RED,
                            format!("Excel nicht erreichbar: {e} – neuer Versuch alle 10 s"),
                        ),
                        SyncStatus::NoAccess(e) => (
                            ACCENT_RED,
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

                if use_local_default {
                    let local_path = config::default_local_excel_path()
                        .to_string_lossy()
                        .to_string();
                    self.state.excel_path = local_path.clone();
                    let _ = config::save_excel_path(&local_path);
                    self.saved_excel_path = local_path.clone();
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
            });

        // Sicherheitsabfrage: JSON-Import überschreibt Daten in der gemeinsamen Excel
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
                        "Der Stand aus der JSON-Datei wird in die gemeinsame Excel übernommen. \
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
                        loaded.excel_path = self.state.excel_path.clone();
                        loaded.active_user_id = self.state.active_user_id;
                        loaded.ensure_contact_ids();
                        self.state = loaded;
                        self.selected_case_idx = 0;
                        self.selected_contact_id = None;
                        self.admin_unlocked = false;
                        if let Some(first_type) = self.state.contact_types.first() {
                            self.crm_type = first_type.clone();
                        }
                        self.state.status_msg =
                            "JSON importiert – wird in die Excel übernommen.".into();
                    }
                    Err(e) => self.state.status_msg = e,
                }
            }
        }
    }

    fn load_contact_into_editor(&mut self, entry: &CrmContactEntry) {
        let (doc_cat, doc_path) = unpack_attachment(&entry.attachment_path);
        self.selected_contact_id = Some(entry.id.clone());
        self.edit_crm_date = entry.date.clone();
        self.edit_crm_medium = entry.medium;
        self.edit_crm_type = entry.contact_type.clone();
        self.edit_crm_minutes = entry.minutes;
        self.edit_crm_doc_category = doc_cat;
        self.edit_crm_attachment = doc_path;
        self.edit_crm_note = entry.note.clone();
    }

    // ---------------------------------------------------------------------------------------
    // Eigenes Fenster: Alle Kontakte des Einzelfalls & Einzelkontakt-Ansicht/-Bearbeitung
    // ---------------------------------------------------------------------------------------
    fn case_contacts_window(&mut self, ctx: &egui::Context, can_edit_contacts: bool, is_admin: bool) {
        if !self.contact_window_open {
            return;
        }
        let Some(case_fnr) = self
            .state
            .cases
            .get(self.selected_case_idx)
            .map(|c| c.file_number.clone())
        else {
            self.contact_window_open = false;
            return;
        };

        let mut open = self.contact_window_open;
        let mut select_id: Option<String> = None;
        let mut save_new = false;
        let mut add_type = false;
        let mut save_edit = false;
        let mut delete_id: Option<String> = None;
        let mut open_doc_raw: Option<String> = None;

        const DOC_CATEGORIES: &[&str] = &[
            "Schweigepflichtsentbindung",
            "Vollmacht / Einwilligung",
            "Bescheid / Antrag",
            "Gesprächsprotokoll",
            "Sonstiges Dokument",
        ];

        let editing_existing = self.selected_contact_id.is_some();

        egui::Window::new(format!("Dokumentation & Kontakte · Fall {case_fnr}"))
            .collapsible(true)
            .resizable(true)
            .default_size([900.0, 640.0])
            .open(&mut open)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("doc_window_outer_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                let case_contacts: Vec<CrmContactEntry> = self
                    .state
                    .contacts
                    .iter()
                    .filter(|k| k.file_number == case_fnr)
                    .cloned()
                    .collect();

                // Bearbeitbare Einzelfall-Stammdaten: Familie, zuständiges Amt & Startphase
                if let Some(c) = self.state.cases.iter_mut().find(|c| c.file_number == case_fnr) {
                    egui::CollapsingHeader::new(
                        bold("Einzelfall-Kontaktdaten: Familie | Ämter | Weitere beteiligte Dritte").size(13.5)
                    )
                    .default_open(true)
                    .show(ui, |ui| {
                        ui.add_enabled_ui(can_edit_contacts, |ui| {
                            const OFFICES: &[&str] = &[
                                "",
                                "Jugendamt",
                                "Sozialamt",
                                "Jugendamt & Sozialamt",
                                "Sonstiges Amt / Träger",
                            ];
                            const PHASES: &[&str] = &[
                                "Erstkontakt / Klärung",
                                "Antragstellung / Teilhabeprüfung",
                                "Widerspruch / Klage",
                                "Laufende Begleitung / Hilfeplan",
                            ];
                            let offices: Vec<String> = OFFICES.iter().map(|s| (*s).to_string()).collect();
                            let phases: Vec<String> = PHASES.iter().map(|s| (*s).to_string()).collect();
                            let snap_before: [String; 15] = [
                                c.family_address.clone(),
                                c.family_phone.clone(),
                                c.family_email.clone(),
                                c.responsible_office.clone(),
                                c.office_contact_person.clone(),
                                c.office_file_number.clone(),
                                c.office_phone.clone(),
                                c.office_email.clone(),
                                c.third_party_name.clone(),
                                c.third_party_role.clone(),
                                c.third_party_phone.clone(),
                                c.third_party_email.clone(),
                                c.start_phase.clone(),
                                c.child_first_name.clone(),
                                c.child_last_name.clone(),
                            ];

                            let total_w = ui.available_width();
                            let col_gap = 16.0;
                            let col_w = ((total_w - 2.0 * col_gap) / 3.0).max(210.0);

                            ui.add_space(6.0);
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = col_gap;

                                // Gruppe 1 (links): Familie
                                ui.vertical(|ui| {
                                    ui.set_width(col_w);
                                    egui::Frame::none()
                                        .fill(BG_CARD)
                                        .stroke(Stroke::new(1.0_f32, BORDER_LIGHT))
                                        .rounding(egui::Rounding::same(8.0))
                                        .inner_margin(Margin::same(14.0))
                                        .show(ui, |ui| {
                                        let iw = (col_w - 28.0).max(160.0);
                                        ui.label(bold("Familie").size(13.0).color(ACCENT_RED));
                                        ui.add_space(4.0);
                                        field(ui, iw, "Vorname Indexkind", |ui| {
                                            let _ = text_input(ui, "child_fn", &mut c.child_first_name, iw, "Vorname", false);
                                        });
                                        ui.add_space(6.0);
                                        field(ui, iw, "Nachname Indexkind", |ui| {
                                            let _ = text_input(ui, "child_ln", &mut c.child_last_name, iw, "Nachname / Familienname", false);
                                        });
                                        ui.add_space(6.0);
                                        field(ui, iw, "Adresse der Familie", |ui| {
                                            let _ = text_input(ui, "fam_addr", &mut c.family_address, iw, "Straße, Hausnr., PLZ Ort", false);
                                        });
                                        ui.add_space(6.0);
                                        field(ui, iw, "Telefon Familie", |ui| {
                                            let _ = text_input(ui, "fam_phone", &mut c.family_phone, iw, "Telefonnummer", false);
                                        });
                                        ui.add_space(6.0);
                                        field(ui, iw, "E-Mail Familie", |ui| {
                                            let _ = text_input(ui, "fam_email", &mut c.family_email, iw, "name@beispiel.de", false);
                                        });
                                        ui.add_space(6.0);
                                        field(ui, iw, "Phase zu Beginn", |ui| {
                                            select(ui, "start_phase", iw, &mut c.start_phase, &phases, |p| p.clone());
                                        });
                                    });
                                });

                                // Gruppe 2 (Mitte): Ämter
                                ui.vertical(|ui| {
                                    ui.set_width(col_w);
                                    egui::Frame::none()
                                        .fill(BG_CARD)
                                        .stroke(Stroke::new(1.0_f32, BORDER_LIGHT))
                                        .rounding(egui::Rounding::same(8.0))
                                        .inner_margin(Margin::same(14.0))
                                        .show(ui, |ui| {
                                        let iw = (col_w - 28.0).max(160.0);
                                        ui.label(bold("Ämter").size(13.0).color(STATUS_BLUE));
                                        ui.add_space(4.0);
                                        field(ui, iw, "Zuständiges Amt", |ui| {
                                            select(ui, "resp_office", iw, &mut c.responsible_office, &offices, |o| {
                                                if o.is_empty() { "– bitte wählen –".to_string() } else { o.clone() }
                                            });
                                        });
                                        ui.add_space(6.0);
                                        field(ui, iw, "Ansprechpartner im Amt", |ui| {
                                            let _ = text_input(ui, "off_person", &mut c.office_contact_person, iw, "Name Ansprechpartner", false);
                                        });
                                        ui.add_space(6.0);
                                        field(ui, iw, "Aktenzeichen Amt", |ui| {
                                            let _ = text_input(ui, "off_fnr", &mut c.office_file_number, iw, "z. B. AZ-123/26", false);
                                        });
                                        ui.add_space(6.0);
                                        field(ui, iw, "Telefon Amt", |ui| {
                                            let _ = text_input(ui, "off_phone", &mut c.office_phone, iw, "Durchwahl / Tel.", false);
                                        });
                                        ui.add_space(6.0);
                                        field(ui, iw, "E-Mail Amt", |ui| {
                                            let _ = text_input(ui, "off_email", &mut c.office_email, iw, "amt@stadt.de", false);
                                        });
                                    });
                                });

                                // Gruppe 3 (rechts): Weitere beteiligte Dritte
                                ui.vertical(|ui| {
                                    ui.set_width(col_w);
                                    egui::Frame::none()
                                        .fill(BG_CARD)
                                        .stroke(Stroke::new(1.0_f32, BORDER_LIGHT))
                                        .rounding(egui::Rounding::same(8.0))
                                        .inner_margin(Margin::same(14.0))
                                        .show(ui, |ui| {
                                        let iw = (col_w - 28.0).max(160.0);
                                        ui.label(bold("Weitere beteiligte Dritte").size(13.0).color(STATUS_GREEN));
                                        ui.add_space(4.0);
                                        field(ui, iw, "Name / Stelle / Träger", |ui| {
                                            let _ = text_input(ui, "tp_name", &mut c.third_party_name, iw, "z. B. Schule, Kita, Arzt, Anwalt", false);
                                        });
                                        ui.add_space(6.0);
                                        field(ui, iw, "Rolle / Funktion", |ui| {
                                            let _ = text_input(ui, "tp_role", &mut c.third_party_role, iw, "z. B. Schulbegleitung, Beistand", false);
                                        });
                                        ui.add_space(6.0);
                                        field(ui, iw, "Telefon", |ui| {
                                            let _ = text_input(ui, "tp_phone", &mut c.third_party_phone, iw, "Telefonnummer", false);
                                        });
                                        ui.add_space(6.0);
                                        field(ui, iw, "E-Mail", |ui| {
                                            let _ = text_input(ui, "tp_email", &mut c.third_party_email, iw, "kontakt@stelle.de", false);
                                        });
                                    });
                                });
                            });

                            let snap_after: [&str; 15] = [
                                c.family_address.as_str(),
                                c.family_phone.as_str(),
                                c.family_email.as_str(),
                                c.responsible_office.as_str(),
                                c.office_contact_person.as_str(),
                                c.office_file_number.as_str(),
                                c.office_phone.as_str(),
                                c.office_email.as_str(),
                                c.third_party_name.as_str(),
                                c.third_party_role.as_str(),
                                c.third_party_phone.as_str(),
                                c.third_party_email.as_str(),
                                c.start_phase.as_str(),
                                c.child_first_name.as_str(),
                                c.child_last_name.as_str(),
                            ];
                            if snap_before
                                .iter()
                                .zip(snap_after.iter())
                                .any(|(before, after)| before.as_str() != *after)
                            {
                                self.engine.force_sync = true;
                            }
                        });
                    });
                    ui.add_space(6.0);
                    ui.separator();
                    ui.add_space(6.0);
                }

                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        bold(format!(
                            "Erfasste Kontakte & Dokumente im Fall {case_fnr} ({})",
                            case_contacts.len()
                        ))
                        .size(14.0),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if button(ui, "Als Excel exportieren").clicked() {
                            if let Some(case) = self.state.cases.iter().find(|c| c.file_number == case_fnr) {
                                let base_dir = vl_family_dir(&self.state.cases, &case_fnr);
                                let _ = std::fs::create_dir_all(&base_dir);
                                let fam_clean = family_name_for_case(&self.state.cases, &case_fnr);
                                let secs = std::time::SystemTime::now()
                                    .duration_since(std::time::UNIX_EPOCH)
                                    .map(|d| d.as_secs())
                                    .unwrap_or(0);
                                let stamp = format!("{}_{}", current_date_iso().replace('-', ""), secs % 86400);
                                let target = base_dir.join(format!("Kontaktdokumentation_{fam_clean}_{stamp}.xlsx"));
                                match crate::excel::write_case_export_workbook(
                                    &target.to_string_lossy(),
                                    case,
                                    &case_contacts,
                                ) {
                                    Ok(()) => {
                                        let msg = format!("Excel-Export abgeschlossen:\n{}", target.display());
                                        self.state.status_msg = msg.replace('\n', " ");
                                        show_message_box("Excel-Export erfolgreich", &msg, false);
                                    }
                                    Err(e) => {
                                        let msg = format!("Excel-Export fehlgeschlagen:\n{e}");
                                        self.state.status_msg = msg.replace('\n', " ");
                                        show_message_box("Fehler beim Excel-Export", &msg, true);
                                    }
                                }
                            }
                        }
                    });
                });

                if case_contacts.is_empty() {
                    ui.label(
                        RichText::new("Für diesen Fall sind noch keine Kontakte erfasst.")
                            .size(13.0)
                            .color(TEXT_MUTED),
                    );
                } else {
                    let list_max_h = (ui.available_height() - 250.0).max(140.0);
                    egui::ScrollArea::vertical()
                        .max_height(list_max_h)
                        .auto_shrink([false, true])
                        .id_salt("win_case_contacts_scroll")
                        .show(ui, |ui| {
                            let header_cell = |ui: &mut Ui, label: &str| {
                                let rect = ui.max_rect();
                                ui.painter().rect_filled(rect, 0.0, TABLE_HEADER);
                                ui.painter().hline(
                                    rect.x_range(),
                                    rect.bottom() - 0.5,
                                    Stroke::new(1.0_f32, BORDER_LIGHT),
                                );
                                egui::Frame::none()
                                    .inner_margin(Margin::symmetric(8.0, 6.0))
                                    .show(ui, |ui| {
                                        ui.label(bold(label).size(12.5));
                                    });
                            };

                            TableBuilder::new(ui)
                                .striped(true)
                                .vscroll(false)
                                .resizable(true)
                                .column(Column::initial(96.0).resizable(true))   // Datum
                                .column(Column::initial(105.0).resizable(true))  // Medium
                                .column(Column::initial(195.0).resizable(true))  // Kontakttyp
                                .column(Column::initial(64.0).resizable(true))   // Dauer
                                .column(Column::initial(125.0).resizable(true))  // Lotse
                                .column(Column::initial(135.0).resizable(true))  // Vermerk (12 Zeichen + ...)
                                .column(Column::remainder().at_least(150.0).resizable(true)) // Datei / Download
                                .header(30.0, |mut header| {
                                    for h in [
                                        "Datum",
                                        "Medium",
                                        "Kontakttyp",
                                        "Min.",
                                        "Lotse",
                                        "Vermerk",
                                        "Datei",
                                    ] {
                                        header.col(|ui| header_cell(ui, h));
                                    }
                                })
                                .body(|body| {
                                    body.rows(30.0, case_contacts.len(), |mut row| {
                                        let k = &case_contacts[row.index()];
                                        let is_sel = self.selected_contact_id.as_deref()
                                            == Some(k.id.as_str());

                                        let note_one_line = k.note.replace(['\r', '\n'], " ");
                                        let note_trimmed = note_one_line.trim();
                                        const PREVIEW_MAX_CHARS: usize = 12;
                                        let (note_preview, was_truncated) =
                                            if note_trimmed.is_empty() {
                                                ("–".to_string(), false)
                                            } else {
                                                let mut chars = note_trimmed.chars();
                                                let short: String =
                                                    chars.by_ref().take(PREVIEW_MAX_CHARS).collect();
                                                if chars.next().is_some() {
                                                    (format!("{}...", short), true)
                                                } else {
                                                    (note_trimmed.to_string(), false)
                                                }
                                            };

                                        let paint_cell_bg = |ui: &mut Ui| {
                                            let rect = ui.max_rect();
                                            if is_sel {
                                                ui.painter().rect_filled(
                                                    rect,
                                                    0.0,
                                                    Color32::from_rgb(252, 232, 234),
                                                );
                                            }
                                            ui.painter().hline(
                                                rect.x_range(),
                                                rect.bottom() - 0.5,
                                                Stroke::new(1.0_f32, BORDER_LIGHT),
                                            );
                                        };

                                        let mut text_cell = |ui: &mut Ui, txt: &str, tooltip: Option<&str>| {
                                            paint_cell_bg(ui);
                                            let resp = egui::Frame::none()
                                                .inner_margin(Margin::symmetric(8.0, 5.0))
                                                .show(ui, |ui| {
                                                    let rt = RichText::new(txt)
                                                        .size(12.5)
                                                        .color(TEXT_PRIMARY);
                                                    let rt = if is_sel { rt.strong() } else { rt };
                                                    ui.add(
                                                        egui::Label::new(rt)
                                                            .sense(egui::Sense::click()),
                                                    )
                                                })
                                                .inner;
                                            let resp = if let Some(tip) = tooltip {
                                                resp.on_hover_text(tip)
                                            } else {
                                                resp
                                            };
                                            if resp.clicked() {
                                                select_id = Some(k.id.clone());
                                            }
                                        };

                                        row.col(|ui| text_cell(ui, &format_date_de(&k.date), Some(&k.date)));
                                        row.col(|ui| text_cell(ui, k.medium.label(), None));
                                        row.col(|ui| text_cell(ui, &k.contact_type, Some(&k.contact_type)));
                                        row.col(|ui| text_cell(ui, &format!("{} Min.", k.minutes), None));
                                        row.col(|ui| text_cell(ui, &k.owner, Some(&k.owner)));
                                        row.col(|ui| {
                                            let tip = if was_truncated {
                                                Some(k.note.trim())
                                            } else {
                                                None
                                            };
                                            text_cell(ui, &note_preview, tip);
                                        });
                                        row.col(|ui| {
                                            paint_cell_bg(ui);
                                            egui::Frame::none()
                                                .inner_margin(Margin::symmetric(8.0, 3.0))
                                                .show(ui, |ui| {
                                                    if !k.attachment_path.trim().is_empty() {
                                                        if button(ui, "Öffnen / Download").clicked() {
                                                            open_doc_raw = Some(k.attachment_path.clone());
                                                        }
                                                    } else {
                                                        ui.label(
                                                            RichText::new("–")
                                                                .size(12.5)
                                                                .color(TEXT_MUTED),
                                                        );
                                                    }
                                                });
                                        });
                                    });
                                });
                        });
                }

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(6.0);

                if let Some(ref cid) = self.selected_contact_id {
                    if let Some(orig) = self.state.contacts.iter().find(|k| &k.id == cid) {
                        ui.label(
                            bold(format!("Kontakt bearbeiten · ID: {}", orig.id)).size(14.0),
                        );
                        ui.label(
                            RichText::new(format!(
                                "Fall: {}  |  Erfasst von: {}  |  Datum (DE): {}",
                                orig.file_number,
                                orig.owner,
                                format_date_de(&self.edit_crm_date)
                            ))
                            .size(12.0)
                            .color(TEXT_MUTED),
                        );
                        ui.add_space(4.0);

                        ui.add_enabled_ui(can_edit_contacts, |ui| {
                            let media = ContactMedium::ALL;
                            let types = self.state.contact_types.clone();
                            let edit_cells = vec![
                                cell(1, |ui, cw| {
                                    field(ui, cw, &format!("Datum ({})", format_date_de(&self.edit_crm_date)), |ui| {
                                        ui.horizontal(|ui| {
                                            let btn_w = 56.0;
                                            let sp = ui.spacing().item_spacing.x;
                                            let dw = (cw - btn_w - sp).max(95.0);
                                            w::date_input(ui, "edit_crm_date", &mut self.edit_crm_date, dw, false);
                                            if button(ui, "Heute").clicked() {
                                                self.edit_crm_date = current_date_iso();
                                            }
                                        });
                                    })
                                }),
                                cell(1, |ui, cw| {
                                    field(ui, cw, "Medium", |ui| {
                                        select(
                                            ui,
                                            "edit_crm_med",
                                            cw,
                                            &mut self.edit_crm_medium,
                                            &media,
                                            |m| m.label().to_string(),
                                        );
                                    })
                                }),
                                cell(1, |ui, cw| {
                                    field(ui, cw, "Kontakttyp", |ui| {
                                        select(
                                            ui,
                                            "edit_crm_typ",
                                            cw,
                                            &mut self.edit_crm_type,
                                            &types,
                                            |t| t.clone(),
                                        );
                                    })
                                }),
                                cell(1, |ui, cw| {
                                    field(ui, cw, "Dauer (Min.)", |ui| {
                                        number_input(ui, "edit_crm_min", cw, &mut self.edit_crm_minutes, 999);
                                    })
                                }),
                                cell(1, |ui, cw| {
                                    field(ui, cw, "Dokumentart", |ui| {
                                        let opts: Vec<String> = DOC_CATEGORIES.iter().map(|s| (*s).to_string()).collect();
                                        select(
                                            ui,
                                            "edit_doc_cat",
                                            cw,
                                            &mut self.edit_crm_doc_category,
                                            &opts,
                                            |d| d.clone(),
                                        );
                                    })
                                }),
                                cell(2, |ui, cw| {
                                    field(ui, cw, "Datei / Schweigepflichtsentbindung", |ui| {
                                        ui.horizontal(|ui| {
                                            let btn_w = 104.0;
                                            let sp = ui.spacing().item_spacing.x;
                                            let inp_w = (cw - btn_w - sp).max(100.0);
                                            text_input(
                                                ui,
                                                "edit_crm_file",
                                                &mut self.edit_crm_attachment,
                                                inp_w,
                                                "Dateipfad...",
                                                false,
                                            );
                                            if button(ui, "Datei laden...").clicked() {
                                                let init_dir = std::path::Path::new(&self.edit_crm_attachment)
                                                    .parent()
                                                    .map(|p| p.to_string_lossy().to_string())
                                                    .filter(|x| !x.is_empty())
                                                    .unwrap_or_else(|| self.export_dir.clone());
                                                if let Some(chosen) = pick_file_windows(&init_dir) {
                                                    self.edit_crm_attachment = copy_attachment_to_case_folder(&chosen, &self.state.cases, &case_fnr);
                                                }
                                            }
                                        });
                                    })
                                }),
                                cell(3, |ui, cw| {
                                    field(ui, cw, "Dokumentation / Vermerk (Zeilenumbruch möglich)", |ui| {
                                        multiline_note_input(
                                            ui,
                                            "edit_crm_note_ml",
                                            cw,
                                            &mut self.edit_crm_note,
                                            "Mehrzeiliger Vermerk (Enter für Zeilenumbruch)...",
                                        );
                                    })
                                }),
                            ];
                            grid(ui, 200.0, 14.0, 10.0, edit_cells);

                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                if primary_button(ui, "Änderungen speichern").clicked() {
                                    save_edit = true;
                                }
                                if !orig.attachment_path.trim().is_empty()
                                    && button(ui, "Angehängte Datei öffnen").clicked()
                                {
                                    open_doc_raw = Some(orig.attachment_path.clone());
                                }
                                if is_admin && button(ui, "Kontakt löschen").clicked() {
                                    delete_id = Some(orig.id.clone());
                                }
                            });

                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                let is_ended = self
                                    .state
                                    .cases
                                    .iter()
                                    .find(|c| c.file_number == case_fnr)
                                    .map(|c| !c.end_date.trim().is_empty())
                                    .unwrap_or(false);
                                if !is_ended {
                                    if button(ui, "Fall beenden").clicked() {
                                        if let Some(c) = self
                                            .state
                                            .cases
                                            .iter_mut()
                                            .find(|c| c.file_number == case_fnr)
                                        {
                                            c.end_date = current_date_iso();
                                            if c.end_reason.trim().is_empty() {
                                                c.end_reason = "abgeschlossen".to_string();
                                            }
                                            self.engine.force_sync = true;
                                            self.state.status_msg = format!(
                                                "Fall {} als beendet markiert ({}).",
                                                c.file_number, c.end_date
                                            );
                                            ui.ctx().request_repaint();
                                        }
                                    }
                                } else if is_admin
                                    && button(ui, "Fall wieder aktivieren").clicked()
                                {
                                    if let Some(c) = self
                                        .state
                                        .cases
                                        .iter_mut()
                                        .find(|c| c.file_number == case_fnr)
                                    {
                                        c.end_date.clear();
                                        c.end_reason.clear();
                                        self.engine.force_sync = true;
                                        self.state.status_msg = format!(
                                            "Fall {} wieder aktiviert.",
                                            c.file_number
                                        );
                                        ui.ctx().request_repaint();
                                    }
                                }
                            });
                        });
                    }
                }

                if !editing_existing {
                    ui.label(bold("Neuen CRM-Kontakt & Dokumentationsnachweis erfassen").size(14.0));
                    ui.label(
                        RichText::new(format!("Datum (DE): {}", format_date_de(&self.crm_date)))
                            .size(12.0)
                            .color(TEXT_MUTED),
                    );
                    ui.add_space(4.0);
                    ui.add_enabled_ui(can_edit_contacts, |ui| {
                        let media = ContactMedium::ALL;
                        let types = self.state.contact_types.clone();
                        let new_cells = vec![
                            cell(1, |ui, cw| {
                                field(ui, cw, &format!("Datum ({})", format_date_de(&self.crm_date)), |ui| {
                                    ui.horizontal(|ui| {
                                        let btn_w = 56.0;
                                        let sp = ui.spacing().item_spacing.x;
                                        let dw = (cw - btn_w - sp).max(95.0);
                                        w::date_input(ui, "win_new_crm_date", &mut self.crm_date, dw, false);
                                        if button(ui, "Heute").clicked() {
                                            self.crm_date = current_date_iso();
                                        }
                                    });
                                })
                            }),
                            cell(1, |ui, cw| {
                                field(ui, cw, "Medium", |ui| {
                                    select(
                                        ui,
                                        "win_new_crm_med",
                                        cw,
                                        &mut self.crm_medium,
                                        &media,
                                        |m| m.label().to_string(),
                                    );
                                })
                            }),
                            cell(1, |ui, cw| {
                                field(ui, cw, "Kontakttyp", |ui| {
                                    select(
                                        ui,
                                        "win_new_crm_typ",
                                        cw,
                                        &mut self.crm_type,
                                        &types,
                                        |t| t.clone(),
                                    );
                                })
                            }),
                            cell(1, |ui, cw| {
                                field(ui, cw, "Dauer (Min.)", |ui| {
                                    number_input(ui, "win_new_crm_min", cw, &mut self.crm_minutes, 999);
                                })
                            }),
                            cell(1, |ui, cw| {
                                field(ui, cw, "Dokumentart", |ui| {
                                    let opts: Vec<String> = DOC_CATEGORIES.iter().map(|s| (*s).to_string()).collect();
                                    select(
                                        ui,
                                        "win_new_doc_cat",
                                        cw,
                                        &mut self.crm_doc_category,
                                        &opts,
                                        |d| d.clone(),
                                    );
                                })
                            }),
                            cell(2, |ui, cw| {
                                field(ui, cw, "Datei / Dateipfad (z. B. Schweigepflichtsentbindung.pdf)", |ui| {
                                    ui.horizontal(|ui| {
                                        let btn_w = 86.0;
                                        let spacing = ui.spacing().item_spacing.x;
                                        let inp_w = (cw - btn_w - spacing).max(110.0);
                                        text_input(
                                            ui,
                                            "win_new_crm_file",
                                            &mut self.crm_attachment,
                                            inp_w,
                                            "Pfad zur Datei eingeben...",
                                            false,
                                        );
                                        if button(ui, "Datei wählen").on_hover_text("Datei auswählen und in den Fallordner kopieren").clicked() {
                                            let init_dir = Path::new(&self.crm_attachment)
                                                .parent()
                                                .map(|p| p.to_string_lossy().to_string())
                                                .filter(|x| !x.is_empty())
                                                .unwrap_or_else(|| self.export_dir.clone());
                                            if let Some(chosen) = pick_file_windows(&init_dir) {
                                                self.crm_attachment = copy_attachment_to_case_folder(&chosen, &self.state.cases, &case_fnr);
                                            }
                                        }
                                    });
                                })
                            }),
                            cell(3, |ui, cw| {
                                field(ui, cw, "Dokumentation / Vermerk (Zeilenumbruch möglich)", |ui| {
                                    multiline_note_input(
                                        ui,
                                        "win_new_crm_note_ml",
                                        cw,
                                        &mut self.crm_note,
                                        "Inhalt, Ergebnis & nächster Schritt (Enter für Zeilenumbruch)...",
                                    );
                                })
                            }),
                        ];
                        grid(ui, 200.0, 14.0, 10.0, new_cells);

                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if primary_button(ui, "Kontakt speichern").clicked() {
                                save_new = true;
                            }
                            if !self.crm_attachment.trim().is_empty()
                                && button(ui, "Datei entfernen").clicked()
                            {
                                self.crm_attachment.clear();
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if button(ui, "Typ ergänzen").clicked() {
                                    add_type = true;
                                }
                                text_input(
                                    ui,
                                    "win_new_crm_type",
                                    &mut self.new_crm_type,
                                    180.0,
                                    "z.B. Netzwerkkonferenz",
                                    false,
                                );
                                ui.label(
                                    RichText::new("Neuer Kontakttyp:").size(12.5).color(TEXT_MUTED),
                                );
                            });
                        });
                    });
                }
                });
            });

        self.contact_window_open = open;

        if let Some(raw_doc) = open_doc_raw {
            self.state.status_msg = match open_attachment_in_os(&raw_doc) {
                Ok(msg) => msg,
                Err(err) => err,
            };
        }

        if let Some(id) = select_id {
            if let Some(k) = self.state.contacts.iter().find(|k| k.id == *id).cloned() {
                self.load_contact_into_editor(&k);
            }
        }

        if add_type {
            let t = self.new_crm_type.trim().to_string();
            if !t.is_empty() {
                if !self.state.contact_types.contains(&t) {
                    self.state.contact_types.push(t.clone());
                }
                self.crm_type = t;
                self.new_crm_type.clear();
            }
        }

        if save_new && can_edit_contacts {
            let actor_name = self
                .state
                .current_user()
                .map(|u| u.name.clone())
                .unwrap_or_else(|| "Unbekannt".into());
            if let Some(case) = self.state.cases.iter_mut().find(|c| c.file_number == case_fnr) {
                adjust_case_contact_counter(case, self.crm_medium, 1);
                let packed_doc = pack_attachment(&self.crm_doc_category, &self.crm_attachment);
                let new_entry = CrmContactEntry {
                    id: new_contact_id(&actor_name, &case_fnr, &self.crm_note),
                    file_number: case_fnr.clone(),
                    date: self.crm_date.trim().into(),
                    medium: self.crm_medium,
                    contact_type: self.crm_type.clone(),
                    minutes: self.crm_minutes,
                    owner: actor_name,
                    note: self.crm_note.trim_end_matches(['\r', '\n', ' ']).to_string(),
                    attachment_path: packed_doc,
                };
                self.load_contact_into_editor(&new_entry);
                self.state.contacts.push(new_entry);
                self.crm_attachment.clear();
                self.crm_note.clear();
                self.state.status_msg = "CRM-Kontakt & Dokumentation gespeichert.".into();
            }
        }

        if save_edit {
            if let Some(ref id) = self.selected_contact_id {
                if let Some(k) = self.state.contacts.iter_mut().find(|k| &k.id == id) {
                    let old_med = k.medium;
                    let new_med = self.edit_crm_medium;
                    k.date = self.edit_crm_date.trim().to_string();
                    k.medium = new_med;
                    k.contact_type = self.edit_crm_type.clone();
                    k.minutes = self.edit_crm_minutes;
                    k.attachment_path =
                        pack_attachment(&self.edit_crm_doc_category, &self.edit_crm_attachment);
                    k.note = self.edit_crm_note.trim_end_matches(['\r', '\n', ' ']).to_string();

                    if old_med != new_med {
                        if let Some(c) = self
                            .state
                            .cases
                            .iter_mut()
                            .find(|c| c.file_number == k.file_number)
                        {
                            adjust_case_contact_counter(c, old_med, -1);
                            adjust_case_contact_counter(c, new_med, 1);
                        }
                    }
                    self.state.status_msg = "Einzelkontakt aktualisiert.".into();
                }
            }
        }

        if is_admin {
            if let Some(id) = delete_id {
            if let Some(pos) = self.state.contacts.iter().position(|k| k.id == id) {
                let removed = self.state.contacts.remove(pos);
                if let Some(c) = self
                    .state
                    .cases
                    .iter_mut()
                    .find(|c| c.file_number == removed.file_number)
                {
                    adjust_case_contact_counter(c, removed.medium, -1);
                }
                if self.selected_contact_id.as_deref() == Some(id.as_str()) {
                    self.selected_contact_id = None;
                }
                self.state.status_msg = "Einzelkontakt gelöscht.".into();
                }
            }
        }
    }

    // ---------------------------------------------------------------------------------------
    // Kein Zugriff: Windows-Konto ist keinem Benutzer zugeordnet
    // ---------------------------------------------------------------------------------------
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

    // ---------------------------------------------------------------------------------------
    // Reiter „Fälle & CRM“:
    //   1. Fallübersicht (inkl. Neuanlage & Admin-Löschfunktion)
    //   2. Einzelfallansicht (inkl. fallbezogener Kontaktdokumentation nur im aktiven Fall)
    // ---------------------------------------------------------------------------------------
    fn cases_view(
        &mut self,
        ui: &mut Ui,
        can_edit_cases: bool,
        can_edit_contacts: bool,
        actor_name: &str,
        is_admin: bool,
        visible: &[usize],
    ) {
        let mut create_case = false;
        let mut picked_case_idx: Option<usize> = None;
        let mut open_crm_case_idx: Option<usize> = None;
        let mut delete_case_fnr: Option<String> = None;
        let mut pick_free_fnr = false;
        let mut reassign_change: Option<(String, String)> = None;

        let sort_by_fnr_id = egui::Id::new(format!("home_cases_sort_by_fnr_{}", self.windows_user));
        let sort_by_fnr = ui
            .ctx()
            .memory(|m| m.data.get_temp::<bool>(sort_by_fnr_id))
            .unwrap_or(false);

        // Sortierte Sicht auf die sichtbaren Fälle (Datum oder Aktenzeichen)
        let mut ordered: Vec<usize> = visible.to_vec();
        let cases_ref = &self.state.cases;
        ordered.sort_by(|&a, &b| {
            let ca = &cases_ref[a];
            let cb = &cases_ref[b];
            let ord = if sort_by_fnr {
                ca.file_number.cmp(&cb.file_number)
            } else {
                ca.first_contact_date
                    .cmp(&cb.first_contact_date)
                    .then_with(|| ca.file_number.cmp(&cb.file_number))
            };
            if self.sort_newest_first {
                ord.reverse()
            } else {
                ord
            }
        });

        card(ui, |ui| {
            card_header(
                ui,
                "Fälle",
                "Doppelklick auf einen Fall öffnet die CRM-Einträge (für Berechtigte)",
            );

            ui.horizontal(|ui| {
                ui.label(bold(format!("Fallliste ({})", ordered.len())).size(14.0));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let modes = [true, false];
                    let prev_sort = self.sort_newest_first;
                    select(
                        ui,
                        "case_sort_dir",
                        215.0,
                        &mut self.sort_newest_first,
                        &modes,
                        |newest| {
                            if *newest {
                                "Neueste zuerst (absteigend)".to_string()
                            } else {
                                "1 bis .. (aufsteigend)".to_string()
                            }
                        },
                    );
                    if self.sort_newest_first != prev_sort {
                        ui.ctx().memory_mut(|m| m.data.insert_temp(sort_by_fnr_id, false));
                    }
                    ui.label(
                        RichText::new("Reihenfolge:")
                            .size(12.5)
                            .color(TEXT_MUTED),
                    );
                });
            });
            ui.add_space(6.0);
            egui::ScrollArea::vertical()
                .id_salt("home_cases_table_scroll")
                .max_height(320.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    TableBuilder::new(ui)
                        .id_salt(format!("home_cases_tbl_{}", self.windows_user))
                        .striped(true)
                        .resizable(true)
                        .cell_layout(Layout::left_to_right(Align::Center))
                        .column(Column::initial(125.0).resizable(true))
                        .column(Column::initial(175.0).resizable(true))
                        .column(Column::initial(105.0).resizable(true))
                        .column(Column::initial(145.0).resizable(true))
                        .column(Column::initial(115.0).resizable(true))
                        .column(Column::initial(75.0).resizable(true))
                        .column(Column::initial(75.0).resizable(true))
                        .column(Column::initial(155.0).resizable(true))
                        .column(Column::remainder().at_least(110.0).resizable(true))
                        .header(30.0, |mut header| {
                            header.col(|ui| {
                                let arrow = if sort_by_fnr {
                                    if self.sort_newest_first { "▼" } else { "▲" }
                                } else {
                                    "⇅"
                                };
                                if ui.button(format!("Aktenzeichen {arrow}")).clicked() {
                                    if sort_by_fnr {
                                        self.sort_newest_first = !self.sort_newest_first;
                                    } else {
                                        ui.ctx().memory_mut(|m| m.data.insert_temp(sort_by_fnr_id, true));
                                    }
                                    ui.ctx().request_repaint();
                                }
                            });
                            for h in [
                                "Name",
                                "Stadtteil",
                                "Grundanliegen",
                                "Erstkontakt",
                                "Status",
                                "Kontakte",
                                "Lotse",
                                "Aktion",
                            ] {
                                header.col(|ui| {
                                    ui.strong(h);
                                });
                            }
                        })
                        .body(|mut body| {
                            for idx in ordered.iter().copied() {
                                let c = &self.state.cases[idx];
                                let fnr = c.file_number.clone();
                                let name = case_overview_name(c);
                                let district = c.district.clone();
                                let concern = c.basic_request.label();
                                let first_dt = c.first_contact_date.clone();
                                let status = if c.end_date.trim().is_empty() {
                                    "aktiv"
                                } else {
                                    "beendet"
                                };
                                let owner = c.owner.clone();
                                let contact_cnt = self
                                    .state
                                    .contacts
                                    .iter()
                                    .filter(|k| k.file_number == fnr)
                                    .count();
                                let is_selected = self.selected_case_idx == idx;
                                body.row(34.0, |mut row| {
                                    let paint_row_bg = |ui: &mut Ui| {
                                        if is_selected {
                                            let rect = ui.max_rect().expand2(egui::vec2(8.0, 2.0));
                                            ui.painter().rect_filled(
                                                rect,
                                                4.0,
                                                Color32::from_rgba_unmultiplied(198, 40, 40, 28),
                                            );
                                        }
                                    };
                                    let mut handle_row_resp = |resp: &egui::Response| {
                                        if resp.clicked() {
                                            picked_case_idx = Some(idx);
                                        }
                                        if resp.double_clicked() {
                                            open_crm_case_idx = Some(idx);
                                        }
                                    };
                                    row.col(|ui| {
                                        paint_row_bg(ui);
                                        let resp = ui.add(
                                            egui::Label::new(RichText::new(&fnr).strong())
                                                .sense(egui::Sense::click()),
                                        );
                                        handle_row_resp(&resp);
                                    });
                                    for text in [
                                        name.as_str(),
                                        district.as_str(),
                                        concern,
                                        first_dt.as_str(),
                                        status,
                                        &contact_cnt.to_string(),
                                        owner.as_str(),
                                    ] {
                                        row.col(|ui| {
                                            paint_row_bg(ui);
                                            let resp = ui.add(
                                                egui::Label::new(text)
                                                    .sense(egui::Sense::click()),
                                            );
                                            handle_row_resp(&resp);
                                        });
                                    }
                                    row.col(|ui| {
                                        paint_row_bg(ui);
                                        if is_admin && ui.small_button("Fall löschen").clicked() {
                                            delete_case_fnr = Some(fnr.clone());
                                        }
                                    });
                                });
                            }
                        });
                });

            if can_edit_cases {
                ui.add_space(10.0);
                egui::CollapsingHeader::new(bold("Neuen Fall anlegen").size(13.5))
                    .id_salt("new_case_section")
                    .default_open(false)
                    .show(ui, |ui| {
                        let new_cells = vec![
                            cell(1, |ui, cw| {
                                field(ui, cw, "Aktenzeichen", |ui| {
                                    ui.horizontal(|ui| {
                                        let btn_w = 52.0;
                                        let sp = ui.spacing().item_spacing.x;
                                        text_input(
                                            ui,
                                            "new_fnr",
                                            &mut self.new_file_number,
                                            (cw - btn_w - sp).max(80.0),
                                            "VL-2026-001",
                                            false,
                                        );
                                        if button(ui, "Frei")
                                            .on_hover_text("Nächstes freies Aktenzeichen vorschlagen")
                                            .clicked()
                                        {
                                            pick_free_fnr = true;
                                        }
                                    });
                                })
                            }),
                            cell(1, |ui, cw| {
                                field(ui, cw, "Stadtteil / Bezirk", |ui| {
                                    text_input(
                                        ui,
                                        "new_district",
                                        &mut self.new_district,
                                        cw,
                                        "z. B. Mitte",
                                        false,
                                    );
                                })
                            }),
                            cell(1, |ui, cw| {
                                field(ui, cw, "Datum Erstkontakt", |ui| {
                                    w::date_input(ui, "new_first_date", &mut self.new_first_date, cw, false);
                                })
                            }),
                            cell(1, |ui, cw| {
                                field(ui, cw, "Geschlecht", |ui| {
                                    select(
                                        ui,
                                        "new_gender",
                                        cw,
                                        &mut self.new_gender,
                                        &Gender::ALL,
                                        |g| g.label().to_string(),
                                    );
                                })
                            }),
                            cell(1, |ui, cw| {
                                field(ui, cw, "Alter (Erstkontakt)", |ui| {
                                    number_input(ui, "new_age", cw, &mut self.new_age, 99);
                                })
                            }),
                            cell(1, |ui, cw| {
                                field(ui, cw, "Grundanliegen", |ui| {
                                    select(
                                        ui,
                                        "new_basic_req",
                                        cw,
                                        &mut self.new_basic_request,
                                        &BasicRequest::ALL,
                                        |r| r.label().to_string(),
                                    );
                                })
                            }),
                        ];
                        grid(ui, 190.0, 12.0, 10.0, new_cells);
                        ui.add_space(6.0);
                        if primary_button(ui, "+ Fall anlegen").clicked() {
                            create_case = true;
                        }
                    });
            }
        });

        // Falldetails & Leistungsgruppen für den ausgewählten Fall
        if !ordered.is_empty() && self.selected_case_idx < self.state.cases.len() {
            let selected_fnr = self.state.cases[self.selected_case_idx].file_number.clone();
            let selected_contacts_count = self
                .state
                .contacts
                .iter()
                .filter(|k| k.file_number == selected_fnr)
                .count();
            let all_users: Vec<String> = self.state.users.iter().map(|u| u.name.clone()).collect();
            let can_edit_selected = can_edit_cases
                && self.state.cases[self.selected_case_idx].editable_by(is_admin, actor_name);

            card(ui, |ui| {
                let c = &mut self.state.cases[self.selected_case_idx];
                card_header(
                    ui,
                    &format!("Falldetails · {}", c.file_number),
                    "Vollständige Übersicht, Zuständigkeit und Leistungsgruppen",
                );

                if is_admin {
                    let mut owner_sel = c.owner.clone();
                    let is_ended = !c.end_date.trim().is_empty();
                    ui.horizontal_wrapped(|ui| {
                        ui.label(semibold("Zuständiger Lotse:"));
                        select(ui, ("case_owner", &c.file_number), 200.0, &mut owner_sel, &all_users, |n| {
                            n.clone()
                        });
                        if owner_sel != c.owner {
                            reassign_change = Some((c.file_number.clone(), owner_sel));
                        }
                        if is_ended && button(ui, "Fall wieder aktivieren").clicked() {
                            reassign_change = Some((c.file_number.clone(), "__REACTIVATE__".into()));
                        }
                    });
                    ui.add_space(6.0);
                }

                render_full_case_view(ui, c, selected_contacts_count);

                ui.add_space(8.0);
                ui.add_enabled_ui(can_edit_selected, |ui| {
                    ui.label(bold("Leistungsgruppen bearbeiten").size(13.5));
                    ui.add_space(4.0);
                    let lg_cells = vec![
                        cell(1, |ui, cw| {
                            w::lg_box(ui, cw, "Medizinische Reha", "lg_med", &mut c.med_reha)
                        }),
                        cell(1, |ui, cw| {
                            w::lg_box(ui, cw, "Teilhabe Arbeit", "lg_work", &mut c.work_rehab)
                        }),
                        cell(1, |ui, cw| {
                            w::lg_box(ui, cw, "Teilhabe Bildung", "lg_edu", &mut c.edu_rehab)
                        }),
                        cell(1, |ui, cw| {
                            w::lg_box(ui, cw, "Soziale Teilhabe", "lg_social", &mut c.social_rehab)
                        }),
                    ];
                    grid(ui, 290.0, 12.0, 10.0, lg_cells);
                });
            });
        }

        if let Some((fnr, new_owner)) = reassign_change {
            if is_admin {
                if let Some(c) = self.state.cases.iter_mut().find(|c| c.file_number == fnr) {
                    if new_owner == "__REACTIVATE__" {
                        c.end_date.clear();
                        c.end_reason.clear();
                        self.engine.force_sync = true;
                        self.state.status_msg = format!("Fall {fnr} wieder aktiviert.");
                    } else {
                        c.owner = new_owner.clone();
                        self.engine.force_sync = true;
                        self.state.status_msg = format!("Fall {fnr} dem Lotsen „{new_owner}“ zugewiesen.");
                    }
                    ui.ctx().request_repaint();
                }
            }
        }

        if let Some(fnr) = delete_case_fnr {
            if is_admin {
                if let Some(pos) = self.state.cases.iter().position(|c| c.file_number == fnr) {
                    self.state.cases.remove(pos);
                    self.state.contacts.retain(|k| k.file_number != fnr);
                    self.engine.mark_case_deleted(&fnr);
                    self.engine.force_sync = true;
                    self.selected_case_idx = 0;
                    self.selected_contact_id = None;
                    self.new_file_number = next_free_file_number(&self.state.cases, &self.new_first_date);
                    self.state.status_msg = format!("Fall {fnr} und zugehörige Kontakte gelöscht.");
                    ui.ctx().request_repaint();
                }
            }
        }

        if pick_free_fnr {
            self.new_file_number = next_free_file_number(&self.state.cases, &self.new_first_date);
        }

        if let Some(i) = picked_case_idx {
            self.selected_case_idx = i;
            self.selected_contact_id = None;
        }

        if let Some(i) = open_crm_case_idx {
            self.selected_case_idx = i;
            if let Some(c) = self.state.cases.get(i) {
                let authorized = can_edit_contacts && c.editable_by(is_admin, actor_name);
                if authorized {
                    let fnr = c.file_number.clone();
                    if let Some(first) = self
                        .state
                        .contacts
                        .iter()
                        .find(|k| k.file_number == fnr)
                        .cloned()
                    {
                        self.load_contact_into_editor(&first);
                    } else {
                        self.selected_contact_id = None;
                    }
                    self.contact_window_open = true;
                } else {
                    let msg = format!(
                        "Kein Zugriff auf CRM-Einträge zu Fall {} (Zuständig: {}).",
                        c.file_number, c.owner
                    );
                    self.state.status_msg = msg.clone();
                    show_message_box("Zugriff verweigert", &msg, true);
                }
            }
        }

        if create_case {
            let fn_nr = self.new_file_number.trim().to_string();
            if !can_edit_cases {
                self.state.status_msg =
                    "Neuanlage nicht möglich: Recht „Fälle pflegen“ fehlt.".into();
            } else if fn_nr.is_empty() {
                self.state.status_msg = "Bitte ein Aktenzeichen eingeben.".into();
            } else if self.state.cases.iter().any(|c| c.file_number == fn_nr) {
                let suggestion = next_free_file_number(&self.state.cases, &self.new_first_date);
                self.new_file_number = suggestion.clone();
                self.state.status_msg = format!("Aktenzeichen {fn_nr} existiert bereits – neuer Vorschlag: {suggestion}.");
            } else {
                let owner_val = if actor_name.trim().is_empty() || actor_name == "Unbekannt" {
                    self.state
                        .users
                        .first()
                        .map(|u| u.name.clone())
                        .unwrap_or_else(|| "System".to_string())
                } else {
                    actor_name.to_string()
                };
                self.state.cases.push(CaseRecord {
                    file_number: fn_nr.clone(),
                    district: self.new_district.trim().into(),
                    gender: self.new_gender,
                    age_at_first_contact: Some(self.new_age),
                    custody_info: "gemeinsames Sorgerecht".into(),
                    nationality: "deutsch".into(),
                    institution_visit: "Schule".into(),
                    first_contact_date: self.new_first_date.trim().into(),
                    contacted_by: "Eltern(-teil)".into(),
                    access_via: "Beratungsstelle".into(),
                    basic_request: self.new_basic_request,
                    first_contact_locked: true,
                    imp_physical: false,
                    imp_mental: false,
                    imp_psych: false,
                    imp_sensory: false,
                    med_reha: LeistungsGruppeState::default(),
                    work_rehab: LeistungsGruppeState::default(),
                    edu_rehab: LeistungsGruppeState::default(),
                    social_rehab: LeistungsGruppeState::default(),
                    contacts_phone: 0,
                    contacts_personal: 0,
                    contacts_written: 0,
                    end_date: String::new(),
                    end_reason: String::new(),
                    owner: owner_val,
                    child_first_name: String::new(),
                    child_last_name: String::new(),
                    family_address: String::new(),
                    family_phone: String::new(),
                    family_email: String::new(),
                    responsible_office: String::new(),
                    office_contact_person: String::new(),
                    office_file_number: String::new(),
                    office_phone: String::new(),
                    office_email: String::new(),
                    third_party_name: String::new(),
                    third_party_role: String::new(),
                    third_party_phone: String::new(),
                    third_party_email: String::new(),
                    start_phase: "Erstkontakt / Klärung".into(),
                });
                let new_idx = self.state.cases.len() - 1;
                self.selected_case_idx = new_idx;
                self.selected_contact_id = None;
                self.engine.force_sync = true;
                self.new_file_number = next_free_file_number(&self.state.cases, &self.new_first_date);
                self.state.status_msg = format!("Fall {fn_nr} angelegt.");
                ui.ctx().request_repaint();
            }
        }
    }

    // ---------------------------------------------------------------------------------------
    // Reiter „Statistik & Bericht“
    // ---------------------------------------------------------------------------------------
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

    // ---------------------------------------------------------------------------------------
    // Reiter „Rechteverwaltung“
    // ---------------------------------------------------------------------------------------
    /// Rückfrage beim Entfernen einer Person, die noch Fälle hat: Fälle übertragen.
    fn delete_dialog(&mut self, ctx: &egui::Context) {
        let Some(id) = self.pending_delete else {
            return;
        };
        let Some(user) = self.state.users.iter().find(|u| u.id == id).cloned() else {
            self.pending_delete = None;
            return;
        };
        let owned = self.state.cases.iter().filter(|c| c.owner == user.name).count();
        let targets: Vec<(u32, String)> = self
            .state
            .users
            .iter()
            .filter(|u| u.id != id)
            .map(|u| (u.id, u.name.clone()))
            .collect();
        let mut cancel = false;
        let mut confirm = false;
        egui::Window::new("Person entfernen")
            .collapsible(false)
            .resizable(true)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_max_width(430.0);
                ui.label(format!(
                    "{} hat noch {} Fall/Fälle. Die Fälle müssen vor dem Entfernen an eine andere Person übertragen werden.",
                    user.name, owned
                ));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(semibold("Übertragen an:"));
                    select(
                        ui,
                        "reassign_target",
                        220.0,
                        &mut self.reassign_to,
                        &targets.iter().map(|t| t.0).collect::<Vec<_>>(),
                        |tid| {
                            targets
                                .iter()
                                .find(|t| t.0 == *tid)
                                .map(|t| t.1.clone())
                                .unwrap_or_default()
                        },
                    );
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if button(ui, "Abbrechen").clicked() {
                        cancel = true;
                    }
                    if primary_button(ui, "Übertragen und entfernen").clicked() {
                        confirm = true;
                    }
                });
            });
        if cancel {
            self.pending_delete = None;
        }
        if confirm {
            if let Some((_, target_name)) = targets.iter().find(|t| t.0 == self.reassign_to) {
                for c in self.state.cases.iter_mut().filter(|c| c.owner == user.name) {
                    c.owner = target_name.clone();
                }
                self.state.users.retain(|u| u.id != id);
                self.state.status_msg = format!(
                    "{} entfernt, {} Fall/Fälle an {} übertragen.",
                    user.name, owned, target_name
                );
            }
            self.pending_delete = None;
        }
    }

    fn permissions_view(&mut self, ui: &mut Ui) {
        if !self.admin_unlocked {
            card(ui, |ui| {
                card_header(
                    ui,
                    "Rechteverwaltung entsperren",
                    "Geschützter Bereich für Rollen-, Benutzer- und Passwortverwaltung",
                );
                let mut unlock = false;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    ui.label("Admin-Passwort:");
                    let resp = text_input(
                        ui,
                        "admin_pw",
                        &mut self.password_input,
                        220.0,
                        "",
                        true,
                    );
                    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if primary_button(ui, "Entsperren").clicked() || enter {
                        unlock = true;
                    }
                });
                if unlock {
                    if self.state.verify_admin_password(&self.password_input) {
                        self.admin_unlocked = true;
                        self.state.status_msg = "Rechteverwaltung entsperrt.".into();
                    } else {
                        self.state.status_msg = "Ungültiges Admin-Passwort.".into();
                    }
                    self.password_input.clear();
                }
            });
            return;
        }

        let mut lock = false;
        let mut add_user = false;
        let mut set_pw = false;
        let mut delete_req: Option<u32> = None;
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(bold("Benutzer & Einzelrechte").size(16.0));
                    ui.label(
                        RichText::new("Windows-Kennungen und Berechtigungen verwalten")
                            .size(12.5)
                            .color(TEXT_MUTED),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    if button(ui, "Bereich sperren").clicked() {
                        lock = true;
                    }
                });
            });
            ui.add_space(8.0);

            let admins_n = self.state.users.iter().filter(|u| u.role == Role::Admin).count();
            let lotsen_n = self.state.users.iter().filter(|u| u.role == Role::Lotse).count();
            ui.label(
                RichText::new(format!(
                    "Lotsen: {lotsen_n} von höchstens {MAX_LOTSEN} (mindestens 1)  ·  Teamleitung: {admins_n}"
                ))
                .size(13.0)
                .color(TEXT_MUTED),
            );
            for v in user_rule_violations(&self.state.users) {
                ui.label(RichText::new(format!("⚠ {v}")).size(13.0).color(ACCENT_RED));
            }
            ui.add_space(4.0);

            let lotsen_full = lotsen_n >= MAX_LOTSEN;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(12.0, 8.0);
                text_input(
                    ui,
                    "nu_name",
                    &mut self.new_user_name,
                    190.0,
                    "Anzeigename",
                    false,
                );
                text_input(
                    ui,
                    "nu_win",
                    &mut self.new_user_win_username,
                    170.0,
                    "Windows-Kennung",
                    false,
                );
                select(
                    ui,
                    "nu_role",
                    145.0,
                    &mut self.new_user_role,
                    &[Role::Lotse, Role::Admin],
                    |r| r.label().to_string(),
                );
                let blocked = lotsen_full && self.new_user_role == Role::Lotse;
                ui.add_enabled_ui(!blocked, |ui| {
                    if primary_button(ui, "+ Person anlegen").clicked() {
                        add_user = true;
                    }
                });
                if blocked {
                    ui.label(
                        RichText::new(format!("Maximal {MAX_LOTSEN} Lotsen erreicht"))
                            .size(12.5)
                            .color(STATUS_AMBER),
                    );
                }
            });
            ui.add_space(8.0);

            ui.spacing_mut().item_spacing.y = 8.0;
            let active_id = self.state.active_user_id;
            for u in self.state.users.iter_mut() {
                let delete_block: Option<&str> = if u.id == active_id {
                    Some("Das eigene Konto kann nicht entfernt werden")
                } else if u.role == Role::Admin && admins_n <= 1 {
                    Some("Die letzte Teamleitung kann nicht entfernt werden")
                } else if u.role == Role::Lotse && lotsen_n <= 1 {
                    Some("Mindestens ein Lotse muss bleiben")
                } else {
                    None
                };
                w::user_row_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        text_input(ui, ("user_name", u.id), &mut u.name, 170.0, "Name", false);
                        select(
                            ui,
                            ("user_role", u.id),
                            145.0,
                            &mut u.role,
                            &[Role::Lotse, Role::Admin],
                            |r| r.label().to_string(),
                        );
                        ui.label(RichText::new("Windows-Kennung:").size(13.0).color(TEXT_MUTED));
                        text_input(
                            ui,
                            ("win_user", u.id),
                            &mut u.windows_username,
                            150.0,
                            "z. B. m.muster",
                            false,
                        );
                        ui.checkbox(&mut u.perms.can_edit_cases, "Fälle pflegen");
                        ui.checkbox(&mut u.perms.can_edit_contacts, "CRM-Kontakte");
                        ui.checkbox(&mut u.perms.can_manage_users, "Rechte verwalten");
                        ui.add_enabled_ui(delete_block.is_none(), |ui| {
                            let r = button(ui, "Entfernen");
                            if r.clicked() {
                                delete_req = Some(u.id);
                            }
                        })
                        .response
                        .on_disabled_hover_text(delete_block.unwrap_or(""));
                    });
                });
            }

            ui.add_space(2.0);
            ui.label(
                RichText::new(
                    "Die Anmeldung erfolgt über das Windows-Konto. Alle sehen die Fallübersicht; Lotsen öffnen und bearbeiten \
                     nur ihre eigenen Fälle, die Teamleitung alle. Ob auf die Excel geschrieben werden darf, bestimmen die Windows-Berechtigungen des Laufwerks.",
                )
                .size(12.5)
                .color(TEXT_MUTED),
            );
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                ui.label(bold("Neues Admin-Passwort:").size(15.0));
                text_input(ui, "new_admin_pw", &mut self.new_admin_password, 220.0, "", true);
                if button(ui, "Passwort setzen").clicked() {
                    set_pw = true;
                }
            });
        });

        if lock {
            self.admin_unlocked = false;
            self.state.status_msg = "Rechteverwaltung gesperrt.".into();
        }
        if add_user && !self.new_user_name.trim().is_empty() {
            let next_id = self.state.users.iter().map(|u| u.id).max().unwrap_or(0) + 1;
            let is_admin = self.new_user_role == Role::Admin;
            let candidate = UserAccount {
                id: next_id,
                name: self.new_user_name.trim().into(),
                windows_username: self.new_user_win_username.trim().to_lowercase(),
                role: self.new_user_role,
                perms: Permissions {
                    can_manage_users: is_admin,
                    can_edit_contacts: true,
                    can_edit_cases: true,
                    can_export_excel: true,
                },
            };
            let mut test_list = self.state.users.clone();
            test_list.push(candidate.clone());
            match user_rule_violations(&test_list).into_iter().next() {
                Some(problem) => self.state.status_msg = problem,
                None => {
                    self.state.users.push(candidate);
                    self.new_user_name.clear();
                    self.new_user_win_username.clear();
                    self.state.status_msg = "Person angelegt.".into();
                }
            }
        }
        if let Some(id) = delete_req {
            if let Some(u) = self.state.users.iter().find(|u| u.id == id).cloned() {
                let owned = self.state.cases.iter().filter(|c| c.owner == u.name).count();
                if owned == 0 {
                    self.state.users.retain(|x| x.id != id);
                    self.state.status_msg = format!("{} wurde entfernt.", u.name);
                } else {
                    self.pending_delete = Some(id);
                    self.reassign_to = self
                        .state
                        .users
                        .iter()
                        .find(|x| x.id != id && x.role == Role::Lotse)
                        .or_else(|| self.state.users.iter().find(|x| x.id != id))
                        .map(|x| x.id)
                        .unwrap_or(0);
                }
            }
        }
        self.delete_dialog(ui.ctx());
        if set_pw && !self.new_admin_password.is_empty() {
            self.state.set_admin_password(&self.new_admin_password);
            self.new_admin_password.clear();
            self.state.status_msg = "Admin-Passwort aktualisiert.".into();
        }
    }
}
