//! Register „Fälle & CRM“: Fallliste links, Falldetails rechts.
//!
//! Neue Fälle brauchen Vor- und Nachname. Angaben ohne Auswahl bleiben „keine Angabe“.

use super::*;

pub(super) const KA: &str = "keine Angabe";
const CUSTODY: &[&str] = &[KA, "gemeinsame Sorge", "alleinige Sorge Mutter", "alleinige Sorge Vater", "Vormundschaft", "Pflegschaft für Teilbereiche", "volljährig", "Sonstiges"];
const NATIONALITY: &[&str] = &[KA, "deutsch", "EU-Ausland", "Nicht-EU", "staatenlos", "ungeklärt"];
const INSTITUTION: &[&str] = &[KA, "keine", "Kindertagesstätte", "Grundschule", "weiterführende Schule", "Förderschule", "Berufsschule / Ausbildung", "Werkstatt / Tagesförderung", "Sonstiges"];
const CONTACTED_BY: &[&str] = &[KA, "junger Mensch selbst", "Eltern(-teil)", "Pflegeeltern", "Vormund / gesetzliche Vertretung", "Fachkraft", "Sonstige"];
const ACCESS_VIA: &[&str] = &[KA, "Jugendamt", "Sozialamt", "Kita / Schule", "Arzt / Klinik / Therapie", "Beratungsstelle", "Internet / Flyer", "persönliche Empfehlung", "Sonstiges"];

/// Auswahlfelder zur Person, beim Anlegen und in den Falldetails. Gibt `true` bei Änderung zurück.
pub(super) fn profile_fields(ui: &mut egui::Ui, id: &str, values: [&mut String; 5], imp: [&mut bool; 4]) -> bool {
    let mut changed = false;
    let lists = [
        ("Sorgerecht", CUSTODY),
        ("Staatsangehörigkeit", NATIONALITY),
        ("Einrichtung", INSTITUTION),
        ("Kontaktaufnahme durch", CONTACTED_BY),
        ("Zugang über", ACCESS_VIA),
    ];
    egui::Grid::new(id).num_columns(2).show(ui, |ui| {
        for (value, (label, options)) in values.into_iter().zip(lists) {
            ui.label(label);
            egui::ComboBox::from_id_salt((id, label))
                .width(190.0)
                .selected_text(value.as_str())
                .show_ui(ui, |ui| {
                    for o in options {
                        changed |= ui.selectable_value(value, o.to_string(), *o).changed();
                    }
                });
            ui.end_row();
        }
    });
    ui.label("Beeinträchtigungen (nichts angekreuzt = keine Angabe)");
    ui.horizontal_wrapped(|ui| {
        for (on, label) in imp.into_iter().zip(["körperlich", "geistig", "seelisch", "Sinnesbeeinträchtigung"]) {
            changed |= ui.checkbox(on, label).changed();
        }
    });
    changed
}

/// Nur-Lese-Übersicht über alle Angaben eines Falls.
pub(super) fn render_full_case_view(ui: &mut Ui, c: &CaseRecord, case_contacts_count: usize) {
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

impl EvloApp {
    /// Zeichnet entweder die Liste (`list_pane`) oder die Details.
    /// Änderungen werden gesammelt und am Ende auf die Fälle angewendet,
    /// weil der Zustand während des Zeichnens ausgeliehen ist.
    pub(super) fn cases_view(
        &mut self,
        ui: &mut Ui,
        can_edit_cases: bool,
        can_edit_contacts: bool,
        actor_name: &str,
        is_admin: bool,
        visible: &[usize],
        list_pane: bool,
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

        if list_pane {
        card(ui, |ui| {
            card_header(
                ui,
                "Fälle",
                "Doppelklick öffnet Kontakte",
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
                });
            });
            ui.add_space(6.0);
            egui::ScrollArea::vertical()
                .id_salt("home_cases_table_scroll")
                .max_height(ui.available_height() * 0.6)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for idx in ordered.iter().copied() {
                        let c = &self.state.cases[idx];
                        let status = if c.end_date.trim().is_empty() { "aktiv" } else { "beendet" };
                        let text = format!(
                            "{}  ·  {}\n{}  ·  {}  ·  {}",
                            c.file_number,
                            case_overview_name(c),
                            format_date_de(&c.first_contact_date),
                            status,
                            c.owner
                        );
                        let resp = ui.add_sized(
                            [ui.available_width(), 38.0],
                            egui::SelectableLabel::new(self.selected_case_idx == idx, text),
                        );
                        if resp.clicked() {
                            picked_case_idx = Some(idx);
                        }
                        if resp.double_clicked() {
                            open_crm_case_idx = Some(idx);
                        }
                        resp.context_menu(|ui| {
                            if ui.button("Kontakte öffnen").clicked() {
                                open_crm_case_idx = Some(idx);
                                ui.close_menu();
                            }
                            if is_admin && ui.button("Fall löschen").clicked() {
                                self.confirm_case_delete = Some(c.file_number.clone());
                                ui.close_menu();
                            }
                        });
                    }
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
                                field(ui, cw, "Vorname *", |ui| {
                                    text_input(ui, "new_first_name", &mut self.new_child_first_name, cw, "Pflichtfeld", false);
                                })
                            }),
                            cell(1, |ui, cw| {
                                field(ui, cw, "Nachname *", |ui| {
                                    text_input(ui, "new_last_name", &mut self.new_child_last_name, cw, "Pflichtfeld", false);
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
                        let [a, b, c, d, e] = &mut self.new_profile;
                        let [f, g, h, i] = &mut self.new_imp;
                        profile_fields(ui, "new_profile", [a, b, c, d, e], [f, g, h, i]);
                        ui.add_space(6.0);
                        let complete = !self.new_child_first_name.trim().is_empty()
                            && !self.new_child_last_name.trim().is_empty();
                        if !complete {
                            ui.label("* Vorname und Nachname sind Pflicht.");
                        }
                        ui.add_enabled_ui(complete, |ui| {
                            if primary_button(ui, "+ Fall anlegen").clicked() {
                                create_case = true;
                            }
                        });
                    });
            }
        });
        }

        // Falldetails & Leistungsgruppen für den ausgewählten Fall
        if !list_pane && !ordered.is_empty() && self.selected_case_idx < self.state.cases.len() {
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
                    ui.label(bold("Angaben zur Person bearbeiten").size(13.5));
                    if profile_fields(
                        ui,
                        "edit_profile",
                        [&mut c.custody_info, &mut c.nationality, &mut c.institution_visit, &mut c.contacted_by, &mut c.access_via],
                        [&mut c.imp_physical, &mut c.imp_mental, &mut c.imp_psych, &mut c.imp_sensory],
                    ) {
                        self.engine.force_sync = true;
                    }
                });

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

        if list_pane {
            if let Some(fnr) = self.confirm_case_delete.clone() {
                egui::Window::new("Fall löschen")
                    .collapsible(false)
                    .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ui.ctx(), |ui| {
                        ui.label(format!("Fall {fnr} samt Kontakten endgültig löschen?"));
                        ui.horizontal(|ui| {
                            if ui.button("Löschen").clicked() {
                                delete_case_fnr = Some(fnr.clone());
                                self.confirm_case_delete = None;
                            }
                            if ui.button("Abbrechen").clicked() {
                                self.confirm_case_delete = None;
                            }
                        });
                    });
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
                    self.new_file_number = next_free_file_number(&self.state.cases, &self.new_first_date, self.state.active_user_id);
                    self.state.status_msg = format!("Fall {fnr} und zugehörige Kontakte gelöscht.");
                    ui.ctx().request_repaint();
                }
            }
        }

        if pick_free_fnr {
            self.new_file_number = next_free_file_number(&self.state.cases, &self.new_first_date, self.state.active_user_id);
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
                let suggestion = next_free_file_number(&self.state.cases, &self.new_first_date, self.state.active_user_id);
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
                    custody_info: self.new_profile[0].clone(),
                    nationality: self.new_profile[1].clone(),
                    institution_visit: self.new_profile[2].clone(),
                    first_contact_date: self.new_first_date.trim().into(),
                    contacted_by: self.new_profile[3].clone(),
                    access_via: self.new_profile[4].clone(),
                    basic_request: self.new_basic_request,
                    first_contact_locked: true,
                    imp_physical: self.new_imp[0],
                    imp_mental: self.new_imp[1],
                    imp_psych: self.new_imp[2],
                    imp_sensory: self.new_imp[3],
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
                    child_first_name: self.new_child_first_name.trim().into(),
                    child_last_name: self.new_child_last_name.trim().into(),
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
                self.new_file_number = next_free_file_number(&self.state.cases, &self.new_first_date, self.state.active_user_id);
                self.new_child_first_name.clear();
                self.new_child_last_name.clear();
                self.new_profile = std::array::from_fn(|_| KA.to_string());
                self.new_imp = [false; 4];
                self.state.status_msg = format!("Fall {fn_nr} angelegt.");
                ui.ctx().request_repaint();
            }
        }
    }
}
