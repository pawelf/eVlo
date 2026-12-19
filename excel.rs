use crate::model::{AppState, CaseRecord, CrmContactEntry};
use rust_xlsxwriter::{Workbook, Worksheet, XlsxError};
use std::fs;
use std::path::Path;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Exportiert ausschließlich einen einzelnen Fall und dessen CRM-Kontakte
/// (ohne andere Fälle, Benutzerliste, Admin-Passwort-Hash oder verstecktes `_Sync`-Blatt).
pub fn write_case_export_workbook(
    path_str: &str,
    case: &CaseRecord,
    contacts: &[CrmContactEntry],
) -> Result<(), String> {
    let target = Path::new(path_str);
    ensure_parent_dir(target)?;

    let mut wb = Workbook::new();
    let s_data = wb.add_worksheet();
    s_data.set_name("Falldaten").map_err(xlsx_err)?;
    write_case_headers(s_data)?;
    write_case_row(s_data, 1, case)?;

    let s_crm = wb.add_worksheet();
    s_crm.set_name("CRM_Kontakte").map_err(xlsx_err)?;
    write_crm_sheet(s_crm, contacts)?;

    save_workbook_atomic(&mut wb, target)
}

fn ensure_parent_dir(target: &Path) -> Result<(), String> {
    if let Some(parent) = target.parent() {
        if !parent.as_os_str().is_empty() && !parent.exists() {
            fs::create_dir_all(parent).map_err(|e| {
                format!("Zielordner nicht erreichbar/anlegbar: {} ({e})", parent.display())
            })?;
        }
    }
    Ok(())
}

pub fn write_vl_workbook_to_drive(path_str: &str, state: &AppState) -> Result<(), String> {
    let target = Path::new(path_str);
    ensure_parent_dir(target)?;

    let mut last_err = String::new();
    for attempt in 1..=3 {
        match try_write(target, state) {
            Ok(()) => return Ok(()),
            Err(e) => {
                last_err = format!("Versuch {attempt}/3 fehlgeschlagen: {e}");
                thread::sleep(Duration::from_millis(250));
            }
        }
    }
    Err(last_err)
}

fn write_case_headers(sheet: &mut Worksheet) -> Result<(), String> {
    let headers = [
        "Aktenzeichen",
        "Stadtteil/Bezirk",
        "Geschlecht",
        "Alter Erstkontakt",
        "Sorgerecht / Betreuung",
        "Staatsangehörigkeit",
        "Einrichtungsbesuch",
        "Datum Erstkontakt",
        "Kontaktaufnahme durch …",
        "Zugang zum VL über …",
        "Grundanliegen Erstkontakt",
        "Med. Reha Stand",
        "Arbeit Stand",
        "Bildung Stand",
        "Soziale Teilhabe Stand",
        "Kontakte telefonisch",
        "Kontakte persönlich",
        "Kontakte schriftlich",
        "Beendigungsdatum",
        "Beendigung …",
        "Zuständig (Lotse)",
    ];
    for (col, h) in headers.iter().enumerate() {
        sheet.write_string(0, col as u16, *h).map_err(xlsx_err)?;
    }
    Ok(())
}

fn write_case_row(sheet: &mut Worksheet, r: u32, c: &CaseRecord) -> Result<(), String> {
    sheet.write_string(r, 0, &c.file_number).map_err(xlsx_err)?;
    sheet.write_string(r, 1, &c.district).map_err(xlsx_err)?;
    sheet.write_string(r, 2, c.gender.label()).map_err(xlsx_err)?;
    match c.age_at_first_contact {
        Some(a) => {
            sheet.write_number(r, 3, a as f64).map_err(xlsx_err)?;
        }
        None => {
            sheet.write_string(r, 3, "k.A.").map_err(xlsx_err)?;
        }
    }
    sheet.write_string(r, 4, &c.custody_info).map_err(xlsx_err)?;
    sheet.write_string(r, 5, &c.nationality).map_err(xlsx_err)?;
    sheet.write_string(r, 6, &c.institution_visit).map_err(xlsx_err)?;
    sheet.write_string(r, 7, &c.first_contact_date).map_err(xlsx_err)?;
    sheet.write_string(r, 8, &c.contacted_by).map_err(xlsx_err)?;
    sheet.write_string(r, 9, &c.access_via).map_err(xlsx_err)?;
    sheet.write_string(r, 10, c.basic_request.label()).map_err(xlsx_err)?;
    sheet.write_string(r, 11, c.med_reha.stage.label()).map_err(xlsx_err)?;
    sheet.write_string(r, 12, c.work_rehab.stage.label()).map_err(xlsx_err)?;
    sheet.write_string(r, 13, c.edu_rehab.stage.label()).map_err(xlsx_err)?;
    sheet.write_string(r, 14, c.social_rehab.stage.label()).map_err(xlsx_err)?;
    sheet.write_number(r, 15, c.contacts_phone as f64).map_err(xlsx_err)?;
    sheet.write_number(r, 16, c.contacts_personal as f64).map_err(xlsx_err)?;
    sheet.write_number(r, 17, c.contacts_written as f64).map_err(xlsx_err)?;
    sheet.write_string(r, 18, &c.end_date).map_err(xlsx_err)?;
    sheet.write_string(r, 19, &c.end_reason).map_err(xlsx_err)?;
    sheet.write_string(r, 20, &c.owner).map_err(xlsx_err)?;
    Ok(())
}

fn write_crm_sheet(sheet: &mut Worksheet, contacts: &[CrmContactEntry]) -> Result<(), String> {
    let crm_headers = ["Aktenzeichen", "Datum", "Medium", "Kontakttyp", "Minuten", "Lotse", "Notiz"];
    for (col, h) in crm_headers.iter().enumerate() {
        sheet.write_string(0, col as u16, *h).map_err(xlsx_err)?;
    }
    for (idx, k) in contacts.iter().enumerate() {
        let r = (idx + 1) as u32;
        sheet.write_string(r, 0, &k.file_number).map_err(xlsx_err)?;
        sheet.write_string(r, 1, &k.date).map_err(xlsx_err)?;
        sheet.write_string(r, 2, k.medium.label()).map_err(xlsx_err)?;
        sheet.write_string(r, 3, &k.contact_type).map_err(xlsx_err)?;
        sheet.write_number(r, 4, k.minutes as f64).map_err(xlsx_err)?;
        sheet.write_string(r, 5, &k.owner).map_err(xlsx_err)?;
        sheet.write_string(r, 6, &k.note).map_err(xlsx_err)?;
    }
    Ok(())
}

fn try_write(target: &Path, state: &AppState) -> Result<(), String> {
    let mut wb = Workbook::new();

    let s_data = wb.add_worksheet();
    s_data.set_name("Daten").map_err(xlsx_err)?;
    write_case_headers(s_data)?;
    for (idx, c) in state.cases.iter().enumerate() {
        write_case_row(s_data, (idx + 1) as u32, c)?;
    }

    let s_crm = wb.add_worksheet();
    s_crm.set_name("CRM_Kontakte").map_err(xlsx_err)?;
    write_crm_sheet(s_crm, &state.contacts)?;

    let stats = state.compute_period_statistics();
    let s_eval = wb.add_worksheet();
    s_eval.set_name("Auswertung").map_err(xlsx_err)?;
    s_eval.write_string(0, 0, "Berichtszeitraum von").map_err(xlsx_err)?;
    s_eval.write_string(0, 1, &state.period_from).map_err(xlsx_err)?;
    s_eval.write_string(1, 0, "Berichtszeitraum bis").map_err(xlsx_err)?;
    s_eval.write_string(1, 1, &state.period_to).map_err(xlsx_err)?;

    s_eval.write_string(3, 0, "Neufälle").map_err(xlsx_err)?;
    s_eval.write_number(3, 1, stats.new_cases as f64).map_err(xlsx_err)?;
    s_eval.write_string(4, 0, "beendete Fälle").map_err(xlsx_err)?;
    s_eval.write_number(4, 1, stats.ended_cases as f64).map_err(xlsx_err)?;
    s_eval.write_string(5, 0, "laufende/aktive Fälle").map_err(xlsx_err)?;
    s_eval.write_number(5, 1, stats.active_cases as f64).map_err(xlsx_err)?;
    s_eval.write_string(6, 0, "CRM-Kontakte im Zeitraum").map_err(xlsx_err)?;
    s_eval.write_number(6, 1, stats.total_crm_contacts as f64).map_err(xlsx_err)?;
    s_eval.write_string(7, 0, "CRM-Minuten im Zeitraum").map_err(xlsx_err)?;
    s_eval.write_number(7, 1, stats.total_minutes as f64).map_err(xlsx_err)?;

    let mut row: u32 = 9;
    for (title, map) in [
        ("Altersgruppen (aktive Fälle)", &stats.by_age_group_active),
        ("Geschlecht (aktive Fälle)", &stats.by_gender_active),
        ("Leistungsgruppen (aktive Fälle)", &stats.by_lg_count_active),
    ] {
        s_eval.write_string(row, 0, title).map_err(xlsx_err)?;
        s_eval.write_string(row, 1, "Anzahl").map_err(xlsx_err)?;
        row += 1;
        for (k, v) in map {
            s_eval.write_string(row, 0, k).map_err(xlsx_err)?;
            s_eval.write_number(row, 1, *v as f64).map_err(xlsx_err)?;
            row += 1;
        }
        row += 1;
    }

    // Verstecktes Blatt mit der vollständigen, maschinenlesbaren Datenbasis (JSON je Datensatz).
    // Aus ihm lesen alle Lotsen-Anwendungen; die sichtbaren Blätter sind nur die Lese-Ansicht.
    let s_sync = wb.add_worksheet();
    s_sync.set_name(SYNC_SHEET).map_err(xlsx_err)?;
    for (col, h) in ["typ", "schluessel", "json"].iter().enumerate() {
        s_sync.write_string(0, col as u16, *h).map_err(xlsx_err)?;
    }
    let mut r: u32 = 1;
    let mut put = |kind: &str, key: &str, json: String| -> Result<(), String> {
        s_sync.write_string(r, 0, kind).map_err(xlsx_err)?;
        s_sync.write_string(r, 1, key).map_err(xlsx_err)?;
        s_sync.write_string(r, 2, &json).map_err(xlsx_err)?;
        r += 1;
        Ok(())
    };
    put("meta", "version", "1".to_string())?;
    for c in &state.cases {
        put("case", &c.file_number, to_json(c)?)?;
    }
    for k in &state.contacts {
        put("contact", &k.id, to_json(k)?)?;
    }
    for u in &state.users {
        put("user", &u.id.to_string(), to_json(u)?)?;
    }
    put("settings", "contact_types", to_json(&state.contact_types)?)?;
    put("settings", "admin_hash", to_json(&state.admin_password_hash)?)?;
    s_sync.set_hidden(true);

    save_workbook_atomic(&mut wb, target)
}

fn save_workbook_atomic(wb: &mut Workbook, target: &Path) -> Result<(), String> {
    // Eindeutige temporäre Datei pro Prozess/Zeitstempel vermeidet Kollisionen im Intranet
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp_name = format!(
        "{}.{}.{}.tmp",
        target
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Datenerfassung_VL_Export.xlsx"),
        std::process::id(),
        nanos
    );
    let tmp_path = target.with_file_name(tmp_name);
    wb.save(&tmp_path).map_err(xlsx_err)?;
    if let Err(e) = fs::rename(&tmp_path, target) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("Datei auf Laufwerk konnte nicht aktualisiert werden: {e}"));
    }
    Ok(())
}

pub const SYNC_SHEET: &str = "_Sync";

fn to_json<T: serde::Serialize>(v: &T) -> Result<String, String> {
    serde_json::to_string(v).map_err(|e| format!("Serialisierung fehlgeschlagen: {e}"))
}

fn xlsx_err(e: XlsxError) -> String {
    format!("Excel-Fehler: {e}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{new_contact_id, ContactMedium};
    use calamine::{open_workbook, Reader, Xlsx};

    #[test]
    fn einzel_export_enthaelt_kein_sync_und_nur_einen_fall() {
        let case = AppState::default().cases[0].clone();
        let contacts = vec![CrmContactEntry {
            id: new_contact_id("Lotse A", &case.file_number, "Notiz"),
            file_number: case.file_number.clone(),
            date: "2026-06-01".into(),
            medium: ContactMedium::Telefonisch,
            contact_type: "Erstkontakt".into(),
            minutes: 20,
            owner: "Lotse A".into(),
            note: "Notiz".into(),
            attachment_path: String::new(),
        }];
        let path = std::env::temp_dir().join(format!("vl_case_export_{}.xlsx", std::process::id()));
        let _ = fs::remove_file(&path);
        write_case_export_workbook(&path.to_string_lossy(), &case, &contacts).unwrap();

        let mut wb: Xlsx<_> = open_workbook(&path).unwrap();
        assert!(wb.worksheet_range(SYNC_SHEET).is_err(), "_Sync darf nicht im Einzel-Export sein");
        let falldaten = wb.worksheet_range("Falldaten").unwrap();
        assert_eq!(falldaten.rows().count(), 2, "Kopf + genau 1 Fall");
        let crm = wb.worksheet_range("CRM_Kontakte").unwrap();
        assert_eq!(crm.rows().count(), 2, "Kopf + genau 1 Kontakt");
        let _ = fs::remove_file(&path);
    }
}
