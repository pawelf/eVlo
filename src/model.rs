use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::Path;

/// Kurzer, stabiler Hash (erste 16 Hex-Zeichen von SHA-256) – für Kontakt-IDs
pub fn short_hash(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    let full = format!("{:x}", hasher.finalize());
    full[..16].to_string()
}

/// Neue, eindeutige Kontakt-ID (Zeit + Lotse + Inhalt)
pub fn new_contact_id(actor: &str, file_number: &str, note: &str) -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    short_hash(&format!("{nanos}|{actor}|{file_number}|{note}"))
}

pub fn hash_password(password: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(password.as_bytes());
    format!("{:x}", hasher.finalize())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Role {
    Admin,
    Lotse,
}

impl Role {
    /// Anzeigename (Admin = Teamleitung)
    pub fn label(&self) -> &'static str {
        match self {
            Role::Admin => "Teamleitung",
            Role::Lotse => "Lotse",
        }
    }
}

/// Ergebnis der Zuordnung des Windows-Kontos zu einem Benutzer der Anwendung
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Identity {
    /// Windows-Konto ist einem Benutzer zugeordnet → Anmeldung fest
    Matched(u32),
    /// Noch kein Benutzer hat eine Windows-Kennung → Einrichtungsmodus (freie Auswahl)
    Setup,
    /// Es gibt Zuordnungen, aber nicht für dieses Windows-Konto → kein Zugriff
    Denied,
}

/// Höchstzahl der Lotsen (mindestens 1)
pub const MAX_LOTSEN: usize = 8;

/// Prüft die Benutzerliste; leer = in Ordnung.
pub fn user_rule_violations(users: &[UserAccount]) -> Vec<String> {
    let mut v = Vec::new();
    let admins = users.iter().filter(|u| u.role == Role::Admin).count();
    let lotsen = users.iter().filter(|u| u.role == Role::Lotse).count();
    if admins == 0 {
        v.push("Mindestens eine Teamleitung ist erforderlich.".to_string());
    }
    if lotsen == 0 {
        v.push("Mindestens ein Lotse ist erforderlich.".to_string());
    }
    if !users.iter().any(|u| u.perms.can_manage_users) {
        v.push("Mindestens eine Person braucht das Recht „Rechte verwalten“.".to_string());
    }
    if lotsen > MAX_LOTSEN {
        v.push(format!("Höchstens {MAX_LOTSEN} Lotsen sind möglich (aktuell {lotsen})."));
    }
    if users.iter().any(|u| u.name.trim().is_empty()) {
        v.push("Jede Person braucht einen Namen.".to_string());
    }
    let mut seen = BTreeSet::new();
    for u in users {
        let n = u.name.trim().to_lowercase();
        if !n.is_empty() && !seen.insert(n) {
            v.push(format!("Der Name „{}“ ist doppelt vergeben.", u.name.trim()));
        }
    }
    let mut seen_win = BTreeSet::new();
    for u in users {
        let w = strip_domain(&u.windows_username);
        if !w.is_empty() && !seen_win.insert(w) {
            v.push(format!(
                "Die Windows-Kennung „{}“ ist doppelt vergeben.",
                u.windows_username.trim()
            ));
        }
    }
    v
}

/// Zieht Umbenennungen von Personen in den Fällen nach (Besitzvermerk ist der Name).
/// `previous`: Namen aus dem letzten Durchlauf (Id → Name). Gibt die Zahl geänderter Fälle zurück.
pub fn apply_user_renames(
    previous: &HashMap<u32, String>,
    users: &[UserAccount],
    cases: &mut [CaseRecord],
) -> usize {
    let mut changed = 0;
    for u in users {
        if let Some(old) = previous.get(&u.id) {
            if !old.is_empty() && *old != u.name {
                for c in cases.iter_mut().filter(|c| c.owner == *old) {
                    c.owner = u.name.clone();
                    changed += 1;
                }
            }
        }
    }
    changed
}

fn strip_domain(name: &str) -> String {
    name.trim()
        .rsplit('\\')
        .next()
        .unwrap_or("")
        .trim()
        .to_lowercase()
}

pub fn resolve_identity(users: &[UserAccount], windows_name: &str) -> Identity {
    let needle = strip_domain(windows_name);
    let any_mapped = users
        .iter()
        .any(|u| !strip_domain(&u.windows_username).is_empty());
    if !needle.is_empty() {
        if let Some(u) = users.iter().find(|u| {
            let w = strip_domain(&u.windows_username);
            !w.is_empty() && w == needle
        }) {
            return Identity::Matched(u.id);
        }
    }
    if any_mapped {
        Identity::Denied
    } else {
        Identity::Setup
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Permissions {
    pub can_manage_users: bool,
    pub can_edit_contacts: bool,
    pub can_edit_cases: bool,
    /// Veraltet: Schreibrechte auf die Excel kommen jetzt aus der Windows-Anmeldung.
    /// Das Feld bleibt nur für ältere JSON-/Excel-Stände erhalten.
    #[serde(default = "default_true")]
    pub can_export_excel: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UserAccount {
    pub id: u32,
    pub name: String,
    pub windows_username: String,
    pub role: Role,
    pub perms: Permissions,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Gender {
    Maennlich,
    Weiblich,
    Divers,
    Unbekannt,
}

impl Gender {
    pub const ALL: [Self; 4] = [Self::Maennlich, Self::Weiblich, Self::Divers, Self::Unbekannt];

    pub fn label(&self) -> &'static str {
        match self {
            Self::Maennlich => "männlich",
            Self::Weiblich => "weiblich",
            Self::Divers => "divers",
            Self::Unbekannt => "unbekannt",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum BasicRequest {
    Information,
    Unterstuetzung,
    Begleitung,
}

impl BasicRequest {
    pub const ALL: [Self; 3] = [Self::Information, Self::Unterstuetzung, Self::Begleitung];

    pub fn label(&self) -> &'static str {
        match self {
            Self::Information => "Information",
            Self::Unterstuetzung => "Unterstützung",
            Self::Begleitung => "Begleitung",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum ProcessStage {
    Keine,
    Orientierungsphase,
    Antragsphase,
    Leistungsbezug,
    Beendigung,
    Zustaendigkeitsuebergang,
}

impl ProcessStage {
    pub const ALL: [Self; 6] = [
        Self::Keine,
        Self::Orientierungsphase,
        Self::Antragsphase,
        Self::Leistungsbezug,
        Self::Beendigung,
        Self::Zustaendigkeitsuebergang,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Self::Keine => "-",
            Self::Orientierungsphase => "Orientierungsphase",
            Self::Antragsphase => "Antragsphase",
            Self::Leistungsbezug => "Leistungsbezug",
            Self::Beendigung => "Beendigung",
            Self::Zustaendigkeitsuebergang => "Zuständigkeitsübergang",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum LegalRemedy {
    Kein,
    Anhoerung,
    Widerspruch,
    Klage,
}

impl LegalRemedy {
    pub const ALL: [Self; 4] = [Self::Kein, Self::Anhoerung, Self::Widerspruch, Self::Klage];

    pub fn label(&self) -> &'static str {
        match self {
            Self::Kein => "-",
            Self::Anhoerung => "Anhörung",
            Self::Widerspruch => "Widerspruch",
            Self::Klage => "Klage",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LeistungsGruppeState {
    pub stage: ProcessStage,
    pub remedy: LegalRemedy,
}

impl Default for LeistungsGruppeState {
    fn default() -> Self {
        Self {
            stage: ProcessStage::Keine,
            remedy: LegalRemedy::Kein,
        }
    }
}

pub fn age_group_from_years(age: Option<u32>) -> &'static str {
    match age {
        None => "keine Angaben",
        Some(0..=2) => "0 bis u3",
        Some(3..=5) => "3 bis u6",
        Some(6..=9) => "6 bis u10",
        Some(10..=13) => "10 bis u14",
        Some(14..=17) => "14 bis u18",
        Some(18..=20) => "18 bis u21",
        Some(_) => "21 und älter",
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CaseRecord {
    pub file_number: String,
    pub district: String,
    pub gender: Gender,
    pub age_at_first_contact: Option<u32>,
    pub custody_info: String,
    pub nationality: String,
    pub institution_visit: String,
    pub first_contact_date: String,
    pub contacted_by: String,
    pub access_via: String,
    pub basic_request: BasicRequest,
    pub first_contact_locked: bool,
    pub imp_physical: bool,
    pub imp_mental: bool,
    pub imp_psych: bool,
    pub imp_sensory: bool,
    pub med_reha: LeistungsGruppeState,
    pub work_rehab: LeistungsGruppeState,
    pub edu_rehab: LeistungsGruppeState,
    pub social_rehab: LeistungsGruppeState,
    pub contacts_phone: u32,
    pub contacts_personal: u32,
    pub contacts_written: u32,
    pub end_date: String,
    pub end_reason: String,
    pub owner: String,
    #[serde(default)]
    pub child_first_name: String,
    #[serde(default)]
    pub child_last_name: String,
    // Kontaktdaten der Familie
    #[serde(default)]
    pub family_address: String,
    #[serde(default)]
    pub family_phone: String,
    #[serde(default)]
    pub family_email: String,
    // Zuständiges Amt & Ansprechpartner
    #[serde(default)]
    pub responsible_office: String,
    #[serde(default)]
    pub office_contact_person: String,
    #[serde(default)]
    pub office_file_number: String,
    #[serde(default)]
    pub office_phone: String,
    #[serde(default)]
    pub office_email: String,
    // Weitere beteiligte Dritte (z. B. Träger, Schule, Kita, Arzt, Anwalt)
    #[serde(default)]
    pub third_party_name: String,
    #[serde(default)]
    pub third_party_role: String,
    #[serde(default)]
    pub third_party_phone: String,
    #[serde(default)]
    pub third_party_email: String,
    // Phase zu Beginn des Falls
    #[serde(default)]
    pub start_phase: String,
}

impl CaseRecord {
    /// Alle angemeldeten Personen (Teamleitung und Lotsen) sehen alle Fälle;
    /// bearbeitet werden dürfen Fälle nur von der Teamleitung oder dem zuständigen Lotsen.
    pub fn visible_to(&self, _is_admin: bool, _actor: &str) -> bool {
        true
    }

    pub fn editable_by(&self, is_admin: bool, actor: &str) -> bool {
        is_admin || (!actor.trim().is_empty() && self.owner == actor)
    }

    pub fn active_lg_count(&self) -> u32 {
        [
            &self.med_reha,
            &self.work_rehab,
            &self.edu_rehab,
            &self.social_rehab,
        ]
        .iter()
        .filter(|lg| lg.stage != ProcessStage::Keine || lg.remedy != LegalRemedy::Kein)
        .count() as u32
    }

    pub fn is_new_in_period(&self, from_date: &str, to_date: &str) -> bool {
        !self.first_contact_date.is_empty()
            && self.first_contact_date.as_str() >= from_date
            && self.first_contact_date.as_str() <= to_date
    }

    pub fn is_ended_in_period(&self, from_date: &str, to_date: &str) -> bool {
        !self.end_date.is_empty()
            && self.end_date.as_str() >= from_date
            && self.end_date.as_str() <= to_date
    }

    pub fn is_active_in_period(&self, from_date: &str, to_date: &str) -> bool {
        let started_before_or_in =
            self.first_contact_date.is_empty() || self.first_contact_date.as_str() <= to_date;
        let not_ended_before =
            self.end_date.is_empty() || self.end_date.as_str() >= from_date;
        started_before_or_in && not_ended_before
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum ContactMedium {
    Telefonisch,
    Persoenlich,
    Schriftlich,
    Videokonferenz,
}

impl ContactMedium {
    pub const ALL: [Self; 4] = [
        Self::Telefonisch,
        Self::Persoenlich,
        Self::Schriftlich,
        Self::Videokonferenz,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Self::Telefonisch => "telefonisch",
            Self::Persoenlich => "persönlich",
            Self::Schriftlich => "schriftlich",
            Self::Videokonferenz => "Videokonferenz",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CrmContactEntry {
    /// Eindeutige Kennung (für den Abgleich über die gemeinsame Excel)
    #[serde(default)]
    pub id: String,
    pub file_number: String,
    pub date: String,
    pub medium: ContactMedium,
    pub contact_type: String,
    pub minutes: u32,
    pub owner: String,
    pub note: String,
    #[serde(default)]
    pub attachment_path: String,
}

#[derive(Clone, Debug, Default)]
pub struct PeriodStatistics {
    pub new_cases: usize,
    pub ended_cases: usize,
    pub active_cases: usize,
    pub total_crm_contacts: usize,
    pub total_minutes: u32,
    pub by_district_new: BTreeMap<String, usize>,
    pub by_gender_active: BTreeMap<String, usize>,
    pub by_age_group_active: BTreeMap<String, usize>,
    pub by_request_new: BTreeMap<String, usize>,
    pub by_lg_count_active: BTreeMap<String, usize>,
    pub by_end_reason: BTreeMap<String, usize>,
    pub by_month_new: BTreeMap<String, usize>,
    pub by_start_phase: BTreeMap<String, usize>,
    pub by_office_need: BTreeMap<String, usize>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AppState {
    pub users: Vec<UserAccount>,
    pub active_user_id: u32,
    pub admin_password_hash: String,
    pub contact_types: Vec<String>,
    pub cases: Vec<CaseRecord>,
    pub contacts: Vec<CrmContactEntry>,
    pub period_from: String,
    pub period_to: String,
    pub excel_path: String,
    #[serde(skip)]
    pub status_msg: String,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            users: vec![
                UserAccount {
                    id: 1,
                    name: "Admin Leitung".into(),
                    windows_username: String::new(),
                    role: Role::Admin,
                    perms: Permissions {
                        can_manage_users: true,
                        can_edit_contacts: true,
                        can_edit_cases: true,
                        can_export_excel: true,
                    },
                },
                UserAccount {
                    id: 2,
                    name: "Lotse A".into(),
                    windows_username: String::new(),
                    role: Role::Lotse,
                    perms: Permissions {
                        can_manage_users: false,
                        can_edit_contacts: true,
                        can_edit_cases: true,
                        can_export_excel: true,
                    },
                },
            ],
            active_user_id: 1,
            admin_password_hash: hash_password("admin123"),
            contact_types: vec![
                "Erstkontakt / Anliegenklärung".into(),
                "Antragstellung / Teilhabeprüfung".into(),
                "Hilfe- / Gesamtplan / Reha".into(),
                "Rücksprache / Koordination".into(),
            ],
            cases: vec![CaseRecord {
                file_number: "VL-2026-001".into(),
                district: "Mitte".into(),
                gender: Gender::Weiblich,
                age_at_first_contact: Some(12),
                custody_info: "gemeinsames Sorgerecht".into(),
                nationality: "deutsch".into(),
                institution_visit: "Grundschule".into(),
                first_contact_date: "2026-03-15".into(),
                contacted_by: "Eltern(-teil)".into(),
                access_via: "Beratungsstelle".into(),
                basic_request: BasicRequest::Unterstuetzung,
                first_contact_locked: true,
                imp_physical: false,
                imp_mental: false,
                imp_psych: true,
                imp_sensory: false,
                med_reha: LeistungsGruppeState::default(),
                work_rehab: LeistungsGruppeState::default(),
                edu_rehab: LeistungsGruppeState {
                    stage: ProcessStage::Antragsphase,
                    remedy: LegalRemedy::Kein,
                },
                social_rehab: LeistungsGruppeState {
                    stage: ProcessStage::Orientierungsphase,
                    remedy: LegalRemedy::Kein,
                },
                contacts_phone: 1,
                contacts_personal: 1,
                contacts_written: 0,
                end_date: String::new(),
                end_reason: String::new(),
                owner: "Lotse A".into(),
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
            }],
            contacts: Vec::new(),
            period_from: "2026-01-01".into(),
            period_to: "2026-12-31".into(),
            excel_path: r"Z:\Verfahrenslotsen\Datenerfassung_VL_Export.xlsx".into(),
            status_msg: "Bereit".into(),
        }
    }
}

impl AppState {
    /// Ältere JSON-Stände kennen keine Kontakt-IDs: stabile ID aus dem Inhalt vergeben,
    /// damit derselbe Altbestand auf mehreren Rechnern nicht doppelt in der Excel landet.
    pub fn ensure_contact_ids(&mut self) {
        for k in self.contacts.iter_mut() {
            if k.id.is_empty() {
                k.id = short_hash(&format!(
                    "legacy|{}|{}|{}|{}|{}|{}|{}",
                    k.file_number,
                    k.date,
                    k.medium.label(),
                    k.contact_type,
                    k.minutes,
                    k.owner,
                    k.note
                ));
            }
        }
    }

    pub fn current_user(&self) -> Option<&UserAccount> {
        self.users.iter().find(|u| u.id == self.active_user_id)
    }

    pub fn verify_admin_password(&self, candidate: &str) -> bool {
        hash_password(candidate) == self.admin_password_hash
    }

    pub fn set_admin_password(&mut self, new_password: &str) {
        self.admin_password_hash = hash_password(new_password);
    }

    pub fn save_to_json(&self, path_str: &str) -> Result<(), String> {
        let target = Path::new(path_str);
        if let Some(parent) = target.parent() {
            if !parent.as_os_str().is_empty() && !parent.exists() {
                return Err(format!("JSON-Zielordner nicht erreichbar: {}", parent.display()));
            }
        }

        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("JSON-Serialisierung fehlgeschlagen: {e}"))?;

        let tmp_path = target.with_extension("json.tmp");
        fs::write(&tmp_path, json)
            .map_err(|e| format!("Temporäre JSON-Datei konnte nicht geschrieben werden: {e}"))?;

        if let Err(e) = fs::rename(&tmp_path, target) {
            let _ = fs::remove_file(&tmp_path);
            return Err(format!("JSON-Datei konnte nicht aktualisiert werden: {e}"));
        }

        Ok(())
    }

    pub fn load_from_json(path_str: &str) -> Result<Self, String> {
        let content = fs::read_to_string(path_str)
            .map_err(|e| format!("JSON-Datei konnte nicht gelesen werden: {e}"))?;
        let mut state: Self = serde_json::from_str(&content)
            .map_err(|e| format!("Ungültiges JSON-Format: {e}"))?;
        state.status_msg = format!("Datenstand geladen aus: {path_str}");
        Ok(state)
    }

    pub fn compute_period_statistics(&self) -> PeriodStatistics {
        self.compute_period_statistics_for(None)
    }

    /// `owner = Some(name)`: nur Fälle dieses Lotsen (und deren Kontakte)
    pub fn compute_period_statistics_for(&self, owner: Option<&str>) -> PeriodStatistics {
        let mut stats = PeriodStatistics::default();
        let own_cases: BTreeSet<&str> = self
            .cases
            .iter()
            .filter(|c| owner.is_none_or(|o| c.owner == o))
            .map(|c| c.file_number.as_str())
            .collect();

        for c in self
            .cases
            .iter()
            .filter(|c| owner.is_none_or(|o| c.owner == o))
        {
            if c.is_new_in_period(&self.period_from, &self.period_to) {
                stats.new_cases += 1;
                *stats.by_district_new.entry(c.district.clone()).or_insert(0) += 1;
                *stats
                    .by_request_new
                    .entry(c.basic_request.label().to_string())
                    .or_insert(0) += 1;
                if c.first_contact_date.len() >= 7 {
                    let month_key = c.first_contact_date[..7].to_string();
                    *stats.by_month_new.entry(month_key).or_insert(0) += 1;
                }
                let phase = if c.start_phase.trim().is_empty() {
                    "nicht angegeben".to_string()
                } else {
                    c.start_phase.trim().to_string()
                };
                *stats.by_start_phase.entry(phase).or_insert(0) += 1;
            }
            if c.is_ended_in_period(&self.period_from, &self.period_to) {
                stats.ended_cases += 1;
                let reason = if c.end_reason.trim().is_empty() {
                    "ohne Angabe".to_string()
                } else {
                    c.end_reason.clone()
                };
                *stats.by_end_reason.entry(reason).or_insert(0) += 1;
            }
            if c.is_active_in_period(&self.period_from, &self.period_to) {
                stats.active_cases += 1;
                *stats
                    .by_gender_active
                    .entry(c.gender.label().to_string())
                    .or_insert(0) += 1;
                *stats
                    .by_age_group_active
                    .entry(age_group_from_years(c.age_at_first_contact).to_string())
                    .or_insert(0) += 1;
                let lg_key = format!("{} LG", c.active_lg_count());
                *stats.by_lg_count_active.entry(lg_key).or_insert(0) += 1;
                let office = if c.responsible_office.trim().is_empty() {
                    "noch nicht zugeordnet".to_string()
                } else {
                    c.responsible_office.trim().to_string()
                };
                *stats.by_office_need.entry(office).or_insert(0) += 1;
            }
        }

        for k in self
            .contacts
            .iter()
            .filter(|k| own_cases.contains(k.file_number.as_str()))
        {
            if !k.date.is_empty()
                && k.date.as_str() >= self.period_from.as_str()
                && k.date.as_str() <= self.period_to.as_str()
            {
                stats.total_crm_contacts += 1;
                stats.total_minutes += k.minutes;
            }
        }

        stats
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(id: u32, name: &str, win: &str, role: Role) -> UserAccount {
        UserAccount {
            id,
            name: name.into(),
            windows_username: win.into(),
            role,
            perms: Permissions {
                can_manage_users: role == Role::Admin,
                can_edit_contacts: true,
                can_edit_cases: true,
                can_export_excel: true,
            },
        }
    }

    #[test]
    fn windows_konto_bestimmt_den_benutzer() {
        let users = vec![
            user(1, "Chef", "chef", Role::Admin),
            user(2, "Lotse A", "CORP\\lotse.a", Role::Lotse),
        ];
        assert_eq!(resolve_identity(&users, "Chef"), Identity::Matched(1));
        assert_eq!(resolve_identity(&users, "lotse.a"), Identity::Matched(2));
        assert_eq!(resolve_identity(&users, "CORP\\LOTSE.A"), Identity::Matched(2));
        assert_eq!(resolve_identity(&users, "fremder"), Identity::Denied);
        assert_eq!(resolve_identity(&users, ""), Identity::Denied);
    }

    #[test]
    fn ohne_zuordnung_gilt_einrichtungsmodus() {
        let users = vec![user(1, "Chef", "", Role::Admin)];
        assert_eq!(resolve_identity(&users, "irgendwer"), Identity::Setup);
    }

    #[test]
    fn alle_sehen_alle_faelle_bearbeiten_nur_eigene_oder_teamleitung() {
        let mut st = AppState::default();
        let mut a = st.cases[0].clone();
        a.owner = "Lotse A".into();
        let mut b = st.cases[0].clone();
        b.file_number = "VL-B".into();
        b.owner = "Lotse B".into();
        st.cases = vec![a, b];
        let sichtbar = |admin: bool, who: &str| {
            st.cases.iter().filter(|c| c.visible_to(admin, who)).count()
        };
        let bearbeitbar = |admin: bool, who: &str| {
            st.cases.iter().filter(|c| c.editable_by(admin, who)).count()
        };
        assert_eq!(sichtbar(false, "Lotse A"), 2);
        assert_eq!(sichtbar(false, "Lotse B"), 2);
        assert_eq!(sichtbar(true, "Chef"), 2);
        assert_eq!(bearbeitbar(false, "Lotse A"), 1);
        assert_eq!(bearbeitbar(false, "Lotse B"), 1);
        assert_eq!(bearbeitbar(true, "Chef"), 2);

        st.period_from = "2000-01-01".into();
        st.period_to = "2100-12-31".into();
        let alle = st.compute_period_statistics_for(None).active_cases;
        let nur_a = st.compute_period_statistics_for(Some("Lotse A")).active_cases;
        assert_eq!(alle, 2);
        assert_eq!(nur_a, 1);
    }

    /// Erzeugt Demo-Stände für Screenshots (cargo test -- --ignored demo_staende)
    #[test]
    #[ignore]
    fn demo_staende() {
        let me = whoami::username();
        for (dir, mapped) in [("lotse", "Lotse A"), ("teamleitung", "Teamleitung Müller"), ("fremd", "")] {
            let mut st = AppState::default();
            let mut a = st.cases[0].clone();
            a.file_number = "VL-2026-001".into();
            a.owner = "Lotse A".into();
            a.district = "Mitte".into();
            let mut b = a.clone();
            b.file_number = "VL-2026-007".into();
            b.owner = "Lotse B".into();
            b.district = "Nord".into();
            st.cases = vec![a, b];
            st.contacts.clear();
            st.users = vec![
                user(1, "Teamleitung Müller", if mapped == "Teamleitung Müller" { &me } else { "mueller" }, Role::Admin),
                user(2, "Lotse A", if mapped == "Lotse A" { &me } else { "lotse.a" }, Role::Lotse),
                user(3, "Lotse B", "lotse.b", Role::Lotse),
            ];
            st.excel_path = "/nonexistent_dir/vl.xlsx".into();
            let d = format!("/tmp/vl_demo_{dir}");
            std::fs::create_dir_all(&d).unwrap();
            st.save_to_json(&format!("{d}/datenstand_vl.json")).unwrap();
        }
    }

    #[test]
    fn benutzerregeln_lotsen_eins_bis_acht() {
        let mut users = vec![user(1, "Chef", "chef", Role::Admin)];
        assert!(!user_rule_violations(&users).is_empty(), "0 Lotsen muss abgelehnt werden");
        users.push(user(2, "L1", "l1", Role::Lotse));
        assert!(user_rule_violations(&users).is_empty());
        for i in 3..=9 {
            users.push(user(i, &format!("L{}", i - 1), &format!("l{}", i - 1), Role::Lotse));
        }
        assert_eq!(users.iter().filter(|u| u.role == Role::Lotse).count(), 8);
        assert!(user_rule_violations(&users).is_empty(), "8 Lotsen sind erlaubt");
        users.push(user(10, "L9", "l9", Role::Lotse));
        assert!(!user_rule_violations(&users).is_empty(), "9 Lotsen sind zu viel");
        users.pop();
        users[0].role = Role::Lotse;
        assert!(!user_rule_violations(&users).is_empty(), "ohne Teamleitung unzulässig");
    }

    #[test]
    fn doppelte_oder_leere_namen_werden_erkannt() {
        let users = vec![
            user(1, "Chef", "chef", Role::Admin),
            user(2, "Anna", "a", Role::Lotse),
            user(3, " anna ", "b", Role::Lotse),
        ];
        assert!(user_rule_violations(&users).iter().any(|m| m.contains("doppelt")));
        let users = vec![user(1, "Chef", "x", Role::Admin), user(2, "", "x", Role::Lotse)];
        let v = user_rule_violations(&users);
        assert!(v.iter().any(|m| m.contains("Namen")));
        assert!(v.iter().any(|m| m.contains("Windows-Kennung")));
    }

    #[test]
    fn umbenennung_zieht_faelle_nach() {
        let st = AppState::default();
        let mut c1 = st.cases[0].clone();
        c1.owner = "Lotse A".into();
        let mut c2 = c1.clone();
        c2.file_number = "VL-X".into();
        c2.owner = "Lotse B".into();
        let mut cases = vec![c1, c2];
        let prev: HashMap<u32, String> = [(2, "Lotse A".to_string())].into();
        let users = vec![user(2, "Anna Beispiel", "a", Role::Lotse)];
        assert_eq!(apply_user_renames(&prev, &users, &mut cases), 1);
        assert_eq!(cases[0].owner, "Anna Beispiel");
        assert_eq!(cases[1].owner, "Lotse B");
    }
}
