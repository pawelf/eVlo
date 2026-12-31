//! Kontaktfenster eines Falls: oben Familie, Amt und Dritte, darunter die
//! erfassten Kontakte und das Formular für einen neuen Kontakt.

use super::*;

impl EvloApp {
    /// Übernimmt einen vorhandenen Kontakt in die Bearbeitungsfelder.
    pub(super) fn load_contact_into_editor(&mut self, entry: &CrmContactEntry) {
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

    /// Zeichnet das Kontaktfenster, sofern es geöffnet ist.
    pub(super) fn case_contacts_window(&mut self, ctx: &egui::Context, can_edit_contacts: bool, is_admin: bool) {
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


        let editing_existing = self.selected_contact_id.is_some();

        egui::Window::new(format!("Dokumentation & Kontakte · Fall {case_fnr}"))
            .collapsible(true)
            .resizable([false, true])
            .default_height(640.0)
            .open(&mut open)
            .show(ctx, |ui| {
                // Feste Breite: sonst wächst das Fenster Bild für Bild mit seinem Inhalt
                let width = (ui.ctx().screen_rect().width() - 40.0).min(1100.0);
                ui.set_width(width);
                egui::ScrollArea::both()
                    .id_salt("doc_window_outer_scroll")
                    .max_width(width)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                ui.set_width(width - 16.0);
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
                            let col_w = ((total_w - 2.0 * col_gap - 8.0) / 3.0).max(210.0);

                            ui.add_space(6.0);
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = col_gap;

                                // Gruppe 1 (links): Familie
                                group_card(ui, col_w, "Familie", ACCENT_RED, |ui, iw| {
                                        labeled_input(ui, iw, "Vorname Indexkind", "child_fn", &mut c.child_first_name, "Vorname");
                                        labeled_input(ui, iw, "Nachname Indexkind", "child_ln", &mut c.child_last_name, "Nachname / Familienname");
                                        labeled_input(ui, iw, "Adresse der Familie", "fam_addr", &mut c.family_address, "Straße, Hausnr., PLZ Ort");
                                        labeled_input(ui, iw, "Telefon Familie", "fam_phone", &mut c.family_phone, "Telefonnummer");
                                        labeled_input(ui, iw, "E-Mail Familie", "fam_email", &mut c.family_email, "name@beispiel.de");
                                        field(ui, iw, "Phase zu Beginn", |ui| {
                                            select(ui, "start_phase", iw, &mut c.start_phase, &phases, |p| p.clone());
                                        });
                                });

                                // Gruppe 2 (Mitte): Ämter
                                group_card(ui, col_w, "Ämter", STATUS_BLUE, |ui, iw| {
                                        field(ui, iw, "Zuständiges Amt", |ui| {
                                            select(ui, "resp_office", iw, &mut c.responsible_office, &offices, |o| {
                                                if o.is_empty() { "– bitte wählen –".to_string() } else { o.clone() }
                                            });
                                        });
                                        ui.add_space(6.0);
                                        labeled_input(ui, iw, "Ansprechpartner im Amt", "off_person", &mut c.office_contact_person, "Name Ansprechpartner");
                                        labeled_input(ui, iw, "Aktenzeichen Amt", "off_fnr", &mut c.office_file_number, "z. B. AZ-123/26");
                                        labeled_input(ui, iw, "Telefon Amt", "off_phone", &mut c.office_phone, "Durchwahl / Tel.");
                                        labeled_input(ui, iw, "E-Mail Amt", "off_email", &mut c.office_email, "amt@stadt.de");
                                });

                                // Gruppe 3 (rechts): Weitere beteiligte Dritte
                                group_card(ui, col_w, "Weitere beteiligte Dritte", STATUS_GREEN, |ui, iw| {
                                        labeled_input(ui, iw, "Name / Stelle / Träger", "tp_name", &mut c.third_party_name, "z. B. Schule, Kita, Arzt, Anwalt");
                                        labeled_input(ui, iw, "Rolle / Funktion", "tp_role", &mut c.third_party_role, "z. B. Schulbegleitung, Beistand");
                                        labeled_input(ui, iw, "Telefon", "tp_phone", &mut c.third_party_phone, "Telefonnummer");
                                        labeled_input(ui, iw, "E-Mail", "tp_email", &mut c.third_party_email, "kontakt@stelle.de");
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
                                let base_dir = vl_case_dir(&self.state, &case_fnr);
                                let _ = std::fs::create_dir_all(&base_dir);
                                let fam_clean = sanitize_folder_name(&case_fnr, "Fall");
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
                    if let Some(orig) = self.state.contacts.iter().find(|k| &k.id == cid).cloned() {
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
                                        doc_category_select(ui, "edit_doc_cat", cw, &mut self.edit_crm_doc_category);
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
                                                attach_file(&mut self.edit_crm_attachment, &self.export_dir, &self.state, &case_fnr);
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
                                    doc_category_select(ui, "win_new_doc_cat", cw, &mut self.crm_doc_category);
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
                                            attach_file(&mut self.crm_attachment, &self.export_dir, &self.state, &case_fnr);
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
}
