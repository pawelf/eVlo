use crate::model::{CaseRecord, CrmContactEntry};
use rust_xlsxwriter::{Workbook, Worksheet, XlsxError};
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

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

/// Gesamtexport zur Sicherung: alle übergebenen Fälle und Kontakte.
pub fn write_all_export(
    path_str: &str,
    cases: &[CaseRecord],
    contacts: &[CrmContactEntry],
) -> Result<(), String> {
    let target = Path::new(path_str);
    ensure_parent_dir(target)?;
    let mut wb = Workbook::new();
    let s_data = wb.add_worksheet();
    s_data.set_name("Falldaten").map_err(xlsx_err)?;
    write_case_headers(s_data)?;
    for (i, c) in cases.iter().enumerate() {
        write_case_row(s_data, i as u32 + 1, c)?;
    }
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
        "Vorname Kind",
        "Nachname Kind",
        "Anschrift Familie",
        "Telefon Familie",
        "E-Mail Familie",
        "Zuständiges Amt",
        "Ansprechpartner Amt",
        "Aktenzeichen Amt",
        "Telefon Amt",
        "E-Mail Amt",
        "Dritte: Name/Stelle",
        "Dritte: Rolle",
        "Dritte: Telefon",
        "Dritte: E-Mail",
        "Phase zu Beginn",
        "Körperlich",
        "Geistig",
        "Seelisch",
        "Sinne",
        "Med. Reha Rechtsmittel",
        "Arbeit Rechtsmittel",
        "Bildung Rechtsmittel",
        "Soziale Teilhabe Rechtsmittel",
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
    let more: [&str; 23] = [
        &c.child_first_name,
        &c.child_last_name,
        &c.family_address,
        &c.family_phone,
        &c.family_email,
        &c.responsible_office,
        &c.office_contact_person,
        &c.office_file_number,
        &c.office_phone,
        &c.office_email,
        &c.third_party_name,
        &c.third_party_role,
        &c.third_party_phone,
        &c.third_party_email,
        &c.start_phase,
        if c.imp_physical { "ja" } else { "nein" },
        if c.imp_mental { "ja" } else { "nein" },
        if c.imp_psych { "ja" } else { "nein" },
        if c.imp_sensory { "ja" } else { "nein" },
        c.med_reha.remedy.label(),
        c.work_rehab.remedy.label(),
        c.edu_rehab.remedy.label(),
        c.social_rehab.remedy.label(),
    ];
    for (i, v) in more.iter().enumerate() {
        sheet.write_string(r, 21 + i as u16, *v).map_err(xlsx_err)?;
    }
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

fn xlsx_err(e: XlsxError) -> String {
    format!("Excel-Fehler: {e}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{new_contact_id, AppState, ContactMedium};
    use calamine::{open_workbook, Reader, Xlsx};

    const SYNC_SHEET: &str = "_Sync";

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

#[cfg(test)]
mod export_tests {
    use super::*;
    use crate::model::AppState;

    #[test]
    fn export_enthaelt_amtsdaten() {
        let mut c = AppState::default().cases[0].clone();
        c.office_file_number = "JA-4711".into();
        let p = std::env::temp_dir().join(format!("evlo_exp_{}.xlsx", std::process::id()));
        write_all_export(&p.to_string_lossy(), &[c], &[]).unwrap();
        use calamine::{open_workbook, Reader, Xlsx};
        let mut wb: Xlsx<_> = open_workbook(&p).unwrap();
        let r = wb.worksheet_range("Falldaten").unwrap();
        let col = (0..r.width()).find(|&i| r.get((0, i)).unwrap().to_string() == "Aktenzeichen Amt").unwrap();
        assert_eq!(r.get((1, col)).unwrap().to_string(), "JA-4711");
        let _ = std::fs::remove_file(p);
    }
}
