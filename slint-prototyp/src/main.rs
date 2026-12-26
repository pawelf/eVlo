//! Prototyp der Oberfläche in Slint. Zeigt die Daten nur an und ändert nichts.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![allow(dead_code)]

#[path = "../../src/config.rs"]
mod config;
#[path = "../../src/model.rs"]
mod model;
#[path = "../../src/sync.rs"]
mod sync;
mod ui {
    pub fn sanitize_folder_name(raw: &str, _fallback: &str) -> String {
        raw.replace(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_'), "_")
    }
}

use model::{resolve_identity, AppState, CaseRecord, Identity, Role};
use slint::{ModelRc, SharedString, StandardListViewItem, VecModel};
use std::rc::Rc;

slint::slint! {
    import { StandardTableView, TabWidget, Button, LineEdit, GroupBox, AboutSlint, HorizontalBox, VerticalBox, GridBox } from "std-widgets.slint";

    export struct Zeile { name: string, wert: string }

    component Felder inherits VerticalBox {
        in property <[Zeile]> zeilen;
        alignment: start;
        for z in zeilen: HorizontalLayout {
            spacing: 8px;
            Text { text: z.name; width: 170px; vertical-alignment: center; }
            LineEdit { text: z.wert; read-only: true; }
        }
    }

    export component Hauptfenster inherits Window {
        title: "eVlo – Verfahrenslotsen (Prototyp)";
        preferred-width: 1100px;
        preferred-height: 700px;
        in property <[[StandardListViewItem]]> faelle;
        in property <[Zeile]> stammdaten;
        in property <[Zeile]> familie;
        in property <[Zeile]> leistungen;
        in property <[[StandardListViewItem]]> kontakte;
        in property <string> status;
        callback gewaehlt(int);
        callback neu-laden();

        MenuBar {
            Menu {
                title: "Datei";
                MenuItem { title: "Aktualisieren"; activated => { root.neu-laden(); } }
                MenuItem { title: "Beenden"; activated => { root.hide(); } }
            }
        }

        VerticalLayout {
            HorizontalBox {
                alignment: start;
                Button { text: "Aktualisieren"; clicked => { root.neu-laden(); } }
                Button { text: "Neuer Fall"; enabled: false; }
                Button { text: "Kontakt erfassen"; enabled: false; }
            }
            VerticalBox {
                StandardTableView {
                    vertical-stretch: 1;
                    min-height: 180px;
                    columns: [
                        { title: "Aktenzeichen" }, { title: "Name" }, { title: "Erstkontakt" },
                        { title: "Status" }, { title: "Lotse" },
                    ];
                    rows: root.faelle;
                    current-row-changed(i) => { root.gewaehlt(i); }
                }
                TabWidget {
                    vertical-stretch: 1;
                    min-height: 300px;
                    Tab { title: "Stammdaten"; Felder { zeilen: root.stammdaten; } }
                    Tab { title: "Familie"; Felder { zeilen: root.familie; } }
                    Tab { title: "Leistungsgruppen"; Felder { zeilen: root.leistungen; } }
                    Tab {
                        title: "Kontakte";
                        StandardTableView {
                            columns: [ { title: "Datum" }, { title: "Art" }, { title: "Minuten" }, { title: "Vermerk" } ];
                            rows: root.kontakte;
                        }
                    }
                    Tab { title: "Info"; AboutSlint { } }
                }
            }
            HorizontalBox { Text { text: root.status; } }
        }
    }
}

fn table(rows: Vec<Vec<String>>) -> ModelRc<ModelRc<StandardListViewItem>> {
    let rows: Vec<ModelRc<StandardListViewItem>> = rows
        .into_iter()
        .map(|r| {
            let cells: Vec<StandardListViewItem> = r
                .into_iter()
                .map(|t| StandardListViewItem::from(SharedString::from(t)))
                .collect();
            ModelRc::new(VecModel::from(cells))
        })
        .collect();
    ModelRc::new(VecModel::from(rows))
}

fn fields(v: &[(&str, String)]) -> ModelRc<Zeile> {
    let z: Vec<Zeile> = v
        .iter()
        .map(|(n, w)| Zeile { name: (*n).into(), wert: w.into() })
        .collect();
    ModelRc::new(VecModel::from(z))
}

fn show(w: &Hauptfenster, s: &AppState, c: Option<&CaseRecord>) {
    let Some(c) = c else {
        w.set_stammdaten(fields(&[]));
        w.set_familie(fields(&[]));
        w.set_leistungen(fields(&[]));
        w.set_kontakte(table(vec![]));
        return;
    };
    w.set_stammdaten(fields(&[
        ("Stadtteil", c.district.clone()),
        ("Geschlecht", c.gender.label().to_string()),
        ("Alter", c.age_at_first_contact.map(|a| a.to_string()).unwrap_or_default()),
        ("Erstkontakt", c.first_contact_date.clone()),
        ("Grundanliegen", c.basic_request.label().to_string()),
        ("Zuständig", c.owner.clone()),
    ]));
    w.set_familie(fields(&[
        ("Vorname", c.child_first_name.clone()),
        ("Nachname", c.child_last_name.clone()),
        ("Anschrift", c.family_address.clone()),
        ("Telefon", c.family_phone.clone()),
        ("E-Mail", c.family_email.clone()),
    ]));
    let lg = |l: &model::LeistungsGruppeState| format!("{} / {}", l.stage.label(), l.remedy.label());
    w.set_leistungen(fields(&[
        ("Medizinische Reha", lg(&c.med_reha)),
        ("Teilhabe Arbeit", lg(&c.work_rehab)),
        ("Teilhabe Bildung", lg(&c.edu_rehab)),
        ("Soziale Teilhabe", lg(&c.social_rehab)),
    ]));
    w.set_kontakte(table(
        s.contacts
            .iter()
            .filter(|k| k.file_number == c.file_number)
            .map(|k| vec![k.date.clone(), k.contact_type.clone(), k.minutes.to_string(), k.note.clone()])
            .collect(),
    ));
}

/// Liest die Datenbanken neu und liefert die für dieses Konto sichtbaren Fälle.
fn load(w: &Hauptfenster, dir: &str) -> (AppState, Vec<CaseRecord>) {
    let mut s = AppState::default();
    s.cases.clear();
    s.data_dir = dir.to_string();
    // Ohne Datenbank nichts anzeigen und nichts anlegen
    let engine = sync::SyncEngine::start(&mut s);
    let user = match resolve_identity(&s.users, &whoami::username()) {
        Identity::Matched(id) => s.users.iter().find(|u| u.id == id).cloned(),
        Identity::Setup => s.users.first().cloned(),
        Identity::Denied => None,
    };
    let visible: Vec<CaseRecord> = user
        .map(|u| {
            s.cases
                .iter()
                .filter(|c| c.visible_to(u.role == Role::Admin, &u.name))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    w.set_faelle(table(
        visible
            .iter()
            .map(|c| {
                let status = if c.end_date.trim().is_empty() { "aktiv" } else { "beendet" };
                vec![
                    c.file_number.clone(),
                    format!("{} {}", c.child_first_name, c.child_last_name),
                    c.first_contact_date.clone(),
                    status.to_string(),
                    c.owner.clone(),
                ]
            })
            .collect(),
    ));
    w.set_status(match engine.status {
        sync::SyncStatus::Synced(t) => format!("Stand {t} · {dir} · nur Ansicht").into(),
        sync::SyncStatus::Offline(e) => e.into(),
        _ => format!("Keine Datenbank in {dir}").into(),
    });
    show(w, &s, visible.first());
    (s, visible)
}

fn main() -> Result<(), slint::PlatformError> {
    // Aufruf: evlo-slint [Datenordner]; sonst der in eVlo gespeicherte Ordner
    let dir = std::env::args()
        .nth(1)
        .unwrap_or_else(|| config::effective_excel_path(&config::load_excel_path().unwrap_or_default()));
    let window = Hauptfenster::new()?;
    let data = Rc::new(std::cell::RefCell::new(load(&window, &dir)));
    let (weak, d) = (window.as_weak(), data.clone());
    window.on_gewaehlt(move |i| {
        if let Some(w) = weak.upgrade() {
            let d = d.borrow();
            show(&w, &d.0, d.1.get(i as usize));
        }
    });
    let weak = window.as_weak();
    window.on_neu_laden(move || {
        if let Some(w) = weak.upgrade() {
            let fresh = load(&w, &dir);
            *data.borrow_mut() = fresh;
        }
    });
    window.run()
}
