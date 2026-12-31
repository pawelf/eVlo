//! Register „Rechteverwaltung“: Personen, Windows-Kennungen und Kontaktarten.

use super::*;

impl EvloApp {
    /// Rückfrage beim Entfernen einer Person. Hat sie Fälle, wird gewählt,
    /// wer diese übernimmt.
    pub(super) fn delete_dialog(&mut self, ctx: &egui::Context) {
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

    /// Zeichnet die Rechteverwaltung.
    pub(super) fn permissions_view(&mut self, ui: &mut Ui) {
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
                     nur ihre eigenen Fälle, die Teamleitung alle. Wer lesen und schreiben darf, bestimmen die Windows-Berechtigungen des Laufwerks.",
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
