//! SQLite-Speicher im gemeinsamen Datenordner.
//!
//!   <Ordner>/stammdaten/team.db    Personen, Einstellungen   (Leitung: ändern, Lotsen: lesen)
//!   <Ordner>/lotse_<id>/faelle.db  Fälle und Kontakte        (Lotse <id> und Leitung: ändern)
//!   <Ordner>/lotse_<id>/anhaenge/  Dateien zu den Fällen
//!
//! Wer was lesen und schreiben darf, entscheiden allein die Windows-Berechtigungen.
//! Geschrieben werden nur geänderte Datensätze.

use crate::model::{AppState, CaseRecord, CrmContactEntry, UserAccount};
use rusqlite::{params, Connection, OpenFlags, OptionalExtension, TransactionBehavior};
use serde::de::DeserializeOwned;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const POLL: Duration = Duration::from_secs(15);
const DEBOUNCE: Duration = Duration::from_millis(2500);
const RETRY: Duration = Duration::from_secs(10);

#[derive(Clone, Debug, PartialEq)]
pub enum SyncStatus {
    /// Noch nichts abgeglichen
    Starting,
    /// Alles abgeglichen (Uhrzeit des letzten Abgleichs)
    Synced(String),
    /// Lokale Änderungen warten auf den Abgleich
    Pending,
    /// Excel nicht erreichbar / gesperrt – es wird weiter versucht
    Offline(String),
    /// Windows verweigert dem angemeldeten Konto das Schreiben auf die Datei / das Laufwerk
    NoAccess(String),
}

/// Datensatz als JSON-Text; so steht er auch in der Datenbank.
fn json<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_string(v).unwrap_or_default()
}

/// Macht aus einem Fehler eine verständliche Meldung.
fn e<E: std::fmt::Display>(x: E) -> String {
    format!("Datenbank: {x}")
}

/// Erkennt, ob eine Meldung auf fehlende Windows-Rechte zurückgeht.
pub fn is_denied(msg: &str) -> bool {
    ["(os error 5)", "Zugriff verweigert", "Permission denied", "Access is denied", "readonly database"]
        .iter()
        .any(|p| msg.contains(p))
}

/// Ordner einer Person im Datenordner.
pub fn lotse_dir(root: &str, id: u32) -> PathBuf {
    Path::new(root).join(format!("lotse_{id}"))
}

/// Pfad der Datenbank mit Personen und Einstellungen.
fn team_db(root: &str) -> PathBuf {
    Path::new(root).join("stammdaten").join("team.db")
}

/// Öffnet eine Datenbank nur zum Lesen.
fn open_read(p: &Path) -> Result<Connection, String> {
    let c = Connection::open_with_flags(p, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(e)?;
    c.busy_timeout(Duration::from_secs(5)).map_err(e)?;
    Ok(c)
}

/// Kein WAL: das funktioniert auf Netzlaufwerken nicht.
fn open_write(p: &Path, schema: &str) -> Result<Connection, String> {
    if let Some(d) = p.parent() {
        fs::create_dir_all(d).map_err(e)?;
    }
    let c = Connection::open(p).map_err(e)?;
    c.busy_timeout(Duration::from_secs(5)).map_err(e)?;
    c.execute_batch(schema).map_err(e)?;
    Ok(c)
}

const TEAM_SCHEMA: &str = "CREATE TABLE IF NOT EXISTS users(id INTEGER PRIMARY KEY, data TEXT NOT NULL);
    CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, data TEXT NOT NULL);";
const CASE_SCHEMA: &str = "CREATE TABLE IF NOT EXISTS cases(id TEXT PRIMARY KEY, data TEXT NOT NULL);
    CREATE TABLE IF NOT EXISTS contacts(id TEXT PRIMARY KEY, data TEXT NOT NULL);";

/// Liest alle Zeilen einer Abfrage und wandelt das JSON zurück.
fn rows<T: DeserializeOwned>(c: &Connection, sql: &str) -> Result<Vec<T>, String> {
    let mut st = c.prepare(sql).map_err(e)?;
    let texts = st.query_map([], |r| r.get::<_, String>(0)).map_err(e)?;
    texts
        .map(|t| serde_json::from_str(&t.map_err(e)?).map_err(e))
        .collect()
}

#[derive(Default)]
struct Team {
    users: Vec<UserAccount>,
    types: Vec<String>,
    hash: Option<String>,
}

#[derive(Default)]
struct Store {
    team: Option<Team>,
    cases: Vec<(PathBuf, CaseRecord)>,
    contacts: Vec<(PathBuf, CrmContactEntry)>,
}

/// Liest alle Ordner, auf die das Windows-Konto zugreifen darf.
fn read_store(root: &str) -> Result<Store, String> {
    let dirs = fs::read_dir(root).map_err(|x| format!("Ordner nicht erreichbar: {root} ({x})"))?;
    let mut s = Store::default();
    let team = team_db(root);
    if team.try_exists().map_err(e)? {
        let c = open_read(&team)?;
        let setting = |k: &str| -> Result<Option<String>, String> {
            c.query_row("SELECT data FROM settings WHERE key=?1", [k], |r| r.get(0))
                .optional()
                .map_err(e)
        };
        s.team = Some(Team {
            users: rows(&c, "SELECT data FROM users ORDER BY id")?,
            types: setting("contact_types")?
                .and_then(|t| serde_json::from_str(&t).ok())
                .unwrap_or_default(),
            hash: setting("admin_hash")?,
        });
    }
    let mut paths: Vec<PathBuf> = dirs
        .flatten()
        .filter(|d| d.file_name().to_string_lossy().starts_with("lotse_"))
        .map(|d| d.path())
        .collect();
    paths.sort();
    for dir in paths {
        let db = dir.join("faelle.db");
        match db.try_exists() {
            Ok(true) => {}
            Ok(false) => continue,
            Err(x) if x.kind() == std::io::ErrorKind::PermissionDenied => continue,
            Err(x) => return Err(e(x)),
        }
        // Fremde Ordner sind für Lotsen gesperrt
        if let Err(x) = fs::File::open(&db) {
            if x.kind() == std::io::ErrorKind::PermissionDenied {
                continue;
            }
        }
        let c = open_read(&db)?;
        for x in rows(&c, "SELECT data FROM cases ORDER BY id")? {
            s.cases.push((dir.clone(), x));
        }
        for x in rows(&c, "SELECT data FROM contacts ORDER BY rowid")? {
            s.contacts.push((dir.clone(), x));
        }
    }
    Ok(s)
}

/// Schreibt (`Some`) oder löscht (`None`) einen Datensatz.
fn put(dir: &Path, table: &str, id: &str, data: Option<String>) -> Result<(), String> {
    let mut c = open_write(&dir.join("faelle.db"), CASE_SCHEMA)?;
    let tx = c
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(e)?;
    match data {
        Some(d) => tx.execute(
            &format!("INSERT INTO {table}(id,data) VALUES(?1,?2) ON CONFLICT(id) DO UPDATE SET data=?2"),
            params![id, d],
        ),
        None => tx.execute(&format!("DELETE FROM {table} WHERE id=?1"), [id]),
    }
    .map_err(e)?;
    tx.commit().map_err(e)
}

/// Schreibt Personen und Einstellungen (darf nur die Teamleitung).
fn write_team(state: &AppState) -> Result<(), String> {
    let mut c = open_write(&team_db(&state.data_dir), TEAM_SCHEMA)?;
    let tx = c
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(e)?;
    tx.execute("DELETE FROM users", []).map_err(e)?;
    for u in &state.users {
        tx.execute("INSERT INTO users(id,data) VALUES(?1,?2)", params![u.id, json(u)])
            .map_err(e)?;
    }
    for (k, v) in [
        ("contact_types", json(&state.contact_types)),
        ("admin_hash", state.admin_password_hash.clone()),
    ] {
        tx.execute("INSERT OR REPLACE INTO settings(key,data) VALUES(?1,?2)", params![k, v])
            .map_err(e)?;
    }
    tx.commit().map_err(e)
}

/// Ordner des Lotsen, dem ein Fall gehört.
fn owner_dir(state: &AppState, owner: &str) -> PathBuf {
    let id = state
        .users
        .iter()
        .find(|u| u.name == owner)
        .map(|u| u.id)
        .unwrap_or(state.active_user_id);
    lotse_dir(&state.data_dir, id)
}

/// Fall samt Kontakten und Anhängen in den Ordner des neuen Lotsen verschieben.
/// Erst kopieren, dann löschen: bei einem Abbruch geht nichts verloren.
fn move_case(store: &Store, from: &Path, to: &Path, case: &CaseRecord) -> Result<(), String> {
    let fnr = &case.file_number;
    let folder = crate::ui::sanitize_folder_name(fnr, "Fall");
    let old = from.join("anhaenge").join(&folder);
    let new = to.join("anhaenge").join(&folder);
    if old.is_dir() {
        fs::create_dir_all(&new).map_err(e)?;
        for f in fs::read_dir(&old).map_err(e)?.flatten() {
            fs::copy(f.path(), new.join(f.file_name())).map_err(e)?;
        }
    }
    put(to, "cases", fnr, Some(json(case)))?;
    for (dir, k) in &store.contacts {
        if dir == from && &k.file_number == fnr {
            let mut k = k.clone();
            k.attachment_path = k.attachment_path.replace(
                &old.to_string_lossy().to_string(),
                &new.to_string_lossy(),
            );
            put(to, "contacts", &k.id, Some(json(&k)))?;
            put(from, "contacts", &k.id, None)?;
        }
    }
    put(from, "cases", fnr, None)?;
    if old.is_dir() {
        let _ = fs::remove_dir_all(old);
    }
    Ok(())
}

pub struct SyncEngine {
    base_cases: HashMap<String, String>,
    base_contacts: HashMap<String, String>,
    base_team: String,
    deleted_cases: HashSet<String>,
    seen_path: String,
    last_poll: Instant,
    last_change: Instant,
    last_signature: String,
    next_attempt: Instant,
    keep_missing: bool,
    pub force_sync: bool,
    pub status: SyncStatus,
    pub notice: Option<String>,
}

/// Vergleichswert, um Änderungen an Personen und Einstellungen zu erkennen.
fn team_sig(s: &AppState) -> String {
    json(&(&s.users, &s.contact_types, &s.admin_password_hash))
}

/// Uhrzeit für die Statusleiste.
fn now_label() -> String {
    chrono::Local::now().format("%H:%M:%S").to_string()
}

impl SyncEngine {
    /// Liest beim Programmstart den gemeinsamen Stand.
    pub fn start(state: &mut AppState) -> Self {
        let now = Instant::now();
        state.ensure_contact_ids();
        let mut s = Self {
            base_cases: HashMap::new(),
            base_contacts: HashMap::new(),
            base_team: String::new(),
            deleted_cases: HashSet::new(),
            seen_path: state.data_dir.clone(),
            last_poll: now,
            last_change: now,
            last_signature: String::new(),
            next_attempt: now,
            keep_missing: false,
            force_sync: false,
            status: SyncStatus::Starting,
            notice: None,
        };
        match read_store(&state.data_dir) {
            Ok(store) if store.team.is_some() => {
                s.load(state, store);
                s.status = SyncStatus::Synced(now_label());
                state.status_msg = "Datenbank geladen.".into();
            }
            Ok(_) => s.status = SyncStatus::Pending,
            Err(x) => {
                s.baseline(state);
                s.status = SyncStatus::Offline(x);
            }
        }
        s
    }

    /// Merkt sich den Stand, mit dem spätere Änderungen verglichen werden.
    fn baseline(&mut self, state: &AppState) {
        self.base_cases = state.cases.iter().map(|c| (c.file_number.clone(), json(c))).collect();
        self.base_contacts = state.contacts.iter().map(|k| (k.id.clone(), json(k))).collect();
        self.base_team = team_sig(state);
    }

    /// Gemeinsamen Stand übernehmen.
    fn load(&mut self, state: &mut AppState, store: Store) {
        if let Some(t) = store.team {
            if !t.users.is_empty() {
                state.users = t.users;
            }
            if !t.types.is_empty() {
                state.contact_types = t.types;
            }
            if let Some(h) = t.hash {
                state.admin_password_hash = h;
            }
        }
        let mut seen = HashSet::new();
        for (_, c) in &store.cases {
            if !seen.insert(c.file_number.clone()) {
                self.notice = Some(format!("Aktenzeichen {} ist doppelt vergeben, bitte klären.", c.file_number));
            }
        }
        state.cases = store.cases.into_iter().map(|x| x.1).collect();
        state.contacts = store.contacts.into_iter().map(|x| x.1).collect();
        self.baseline(state);
        // Von Lotsen neu angelegte Kontaktarten ergänzen
        for k in &state.contacts {
            if !state.contact_types.contains(&k.contact_type) {
                state.contact_types.push(k.contact_type.clone());
            }
        }
        self.base_team = team_sig(state);
        if !state.users.iter().any(|u| u.id == state.active_user_id) {
            state.active_user_id = state.users.first().map(|u| u.id).unwrap_or(1);
        }
    }

    /// Vormerken: Fall beim nächsten Abgleich aus der Datenbank löschen.
    pub fn mark_case_deleted(&mut self, file_number: &str) {
        self.deleted_cases.insert(file_number.to_string());
        self.force_sync = true;
    }

    /// Nach einem JSON-Import: was in der Datei fehlt, wird nicht gelöscht.
    pub fn keep_missing_records(&mut self) {
        self.keep_missing = true;
        self.force_sync = true;
    }

    /// Kurzfassung aller ungespeicherten Änderungen; leer, wenn es keine gibt.
    fn signature(&self, state: &AppState) -> String {
        let cases: Vec<String> = state
            .cases
            .iter()
            .map(json)
            .zip(&state.cases)
            .filter(|(j, c)| self.base_cases.get(&c.file_number) != Some(j))
            .map(|x| x.0)
            .collect();
        let contacts: Vec<String> = state
            .contacts
            .iter()
            .map(json)
            .zip(&state.contacts)
            .filter(|(j, k)| self.base_contacts.get(&k.id) != Some(j))
            .map(|x| x.0)
            .collect();
        let ids: HashSet<&String> = state.contacts.iter().map(|k| &k.id).collect();
        let gone = self.base_contacts.keys().filter(|id| !ids.contains(id)).count();
        let team = team_sig(state) != self.base_team;
        if cases.is_empty() && contacts.is_empty() && gone == 0 && !team && self.deleted_cases.is_empty() {
            return String::new();
        }
        format!("{cases:?}{contacts:?}{gone}{}{:?}", team_sig(state), self.deleted_cases)
    }

    /// Gibt `true` zurück, wenn sich `state` durch den Abgleich geändert hat.
    pub fn tick(&mut self, state: &mut AppState, actor: &str, is_admin: bool) -> bool {
        let now = Instant::now();
        let manual = std::mem::take(&mut self.force_sync);
        if state.data_dir != self.seen_path {
            // Anderer Ordner: erst nach kurzer Ruhe, dann ohne Löschungen
            self.seen_path = state.data_dir.clone();
            self.last_change = now;
            self.keep_missing = true;
            self.last_signature.clear();
        }
        if !manual && (now < self.next_attempt || now - self.last_change < DEBOUNCE) {
            return false;
        }
        let sig = self.signature(state);
        if !manual {
            if sig != self.last_signature {
                self.last_signature = sig;
                self.last_change = now;
                if !self.last_signature.is_empty() {
                    self.status = SyncStatus::Pending;
                }
                return false;
            }
            if sig.is_empty() && now - self.last_poll < POLL && self.status != SyncStatus::Pending {
                return false;
            }
        }
        self.last_poll = now;
        let before = json(&(&state.cases, &state.contacts, &state.users, &state.contact_types));
        match self.sync(state, actor, is_admin) {
            Ok(()) => self.status = SyncStatus::Synced(now_label()),
            Err(x) => {
                self.next_attempt = now + RETRY;
                self.status = if is_denied(&x) {
                    SyncStatus::NoAccess(x)
                } else {
                    SyncStatus::Offline(x)
                };
            }
        }
        before != json(&(&state.cases, &state.contacts, &state.users, &state.contact_types))
    }

    /// Ein Abgleich: lesen, eigene Änderungen schreiben, neu lesen.
    /// Nur geänderte Datensätze werden geschrieben.
    fn sync(&mut self, state: &mut AppState, actor: &str, is_admin: bool) -> Result<(), String> {
        state.ensure_contact_ids();
        let root = state.data_dir.clone();
        let store = read_store(&root)?;
        let new_store = store.team.is_none();
        let mut notes = Vec::new();

        if new_store || (is_admin && team_sig(state) != self.base_team) {
            write_team(state)?;
        }
        if new_store {
            self.base_cases.clear();
            self.base_contacts.clear();
        }

        for i in 0..state.cases.len() {
            let mut c = state.cases[i].clone();
            let fnr = c.file_number.clone();
            let base = self.base_cases.get(&fnr);
            if base == Some(&json(&c)) || self.deleted_cases.contains(&fnr) {
                continue;
            }
            if !is_admin && !new_store && c.owner != actor {
                notes.push(format!("Fall {fnr} gehört einem anderen Lotsen und wurde nicht gespeichert."));
                continue;
            }
            let target = owner_dir(state, &c.owner);
            let found = store
                .cases
                .iter()
                .filter(|x| x.1.file_number == fnr)
                .min_by_key(|x| x.0 != target);
            match found {
                Some((dir, old)) => {
                    if base.is_none() && json(old) != json(&c) {
                        let n = (2..).find(|n| {
                            let k = format!("{fnr}-{n}");
                            !store.cases.iter().any(|x| x.1.file_number == k)
                        });
                        c.file_number = format!("{fnr}-{}", n.unwrap_or(2));
                        notes.push(format!("{fnr} gab es schon, angelegt als {}.", c.file_number));
                        for k in state.contacts.iter_mut() {
                            if k.file_number == fnr && !self.base_contacts.contains_key(&k.id) {
                                k.file_number = c.file_number.clone();
                            }
                        }
                        put(&target, "cases", &c.file_number, Some(json(&c)))?;
                    } else {
                        if base.is_some_and(|b| b != &json(old)) {
                            notes.push(format!("Fall {fnr} wurde auch von anderer Stelle geändert, Ihre Version gilt."));
                        }
                        if dir != &target && old.owner != c.owner {
                            move_case(&store, dir, &target, &c)?;
                        } else {
                            put(dir, "cases", &fnr, Some(json(&c)))?;
                        }
                    }
                }
                None if base.is_none() => put(&target, "cases", &c.file_number, Some(json(&c)))?,
                None => notes.push(format!("Fall {fnr} wurde inzwischen gelöscht oder übergeben.")),
            }
        }

        // Erneut lesen: Fälle können verschoben worden sein
        let store = read_store(&root)?;
        for k in &state.contacts {
            if self.base_contacts.get(&k.id) == Some(&json(k)) || self.deleted_cases.contains(&k.file_number) {
                continue;
            }
            match store.cases.iter().find(|x| x.1.file_number == k.file_number) {
                Some((dir, _)) => put(dir, "contacts", &k.id, Some(json(k)))?,
                None => notes.push(format!("Kontakt zu {} nicht gespeichert: Fall fehlt.", k.file_number)),
            }
        }
        let ids: HashSet<&String> = state.contacts.iter().map(|k| &k.id).collect();
        for (dir, k) in &store.contacts {
            let removed = !self.keep_missing && self.base_contacts.contains_key(&k.id) && !ids.contains(&k.id);
            if removed || self.deleted_cases.contains(&k.file_number) {
                put(dir, "contacts", &k.id, None)?;
            }
        }
        for (dir, c) in &store.cases {
            if self.deleted_cases.contains(&c.file_number) {
                put(dir, "cases", &c.file_number, None)?;
            }
        }

        let fresh = read_store(&root)?;
        self.deleted_cases.clear();
        self.keep_missing = false;
        self.last_signature.clear();
        self.load(state, fresh);
        if !notes.is_empty() {
            self.notice = Some(notes.join(" "));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ContactMedium, Role};

    fn sync_now(en: &mut SyncEngine, s: &mut AppState, who: &str, admin: bool) {
        en.force_sync = true;
        en.tick(s, who, admin);
        assert!(matches!(en.status, SyncStatus::Synced(_)), "{:?}", en.status);
    }

    #[test]
    fn speichern_aendern_uebergeben_loeschen() {
        let root = std::env::temp_dir().join(format!("evlo_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();

        let mut a = AppState::default();
        let mut second = a.users[1].clone();
        second.id = 3;
        second.name = "Lotse B".into();
        assert!(second.role == Role::Lotse);
        a.users.push(second);
        a.data_dir = root.to_string_lossy().to_string();
        a.contacts.push(CrmContactEntry {
            id: "k1".into(),
            file_number: "VL-2026-001".into(),
            date: "2026-06-02".into(),
            medium: ContactMedium::Telefonisch,
            contact_type: a.contact_types[0].clone(),
            minutes: 10,
            owner: "Lotse A".into(),
            note: "alt".into(),
            attachment_path: String::new(),
        });
        let mut en = SyncEngine::start(&mut a);
        sync_now(&mut en, &mut a, "Admin Leitung", true);
        assert!(lotse_dir(&a.data_dir, 2).join("faelle.db").exists());

        // Kontakt ändern bleibt erhalten
        a.contacts[0].note = "neu".into();
        sync_now(&mut en, &mut a, "Lotse A", false);
        assert_eq!(a.contacts[0].note, "neu");

        // Übergabe an Lotse B nimmt Kontakte mit
        a.cases[0].owner = "Lotse B".into();
        sync_now(&mut en, &mut a, "Admin Leitung", true);
        let s = read_store(&a.data_dir).unwrap();
        assert_eq!(s.cases.len(), 1);
        assert_eq!(s.cases[0].0, lotse_dir(&a.data_dir, 3));
        assert_eq!(s.contacts[0].0, lotse_dir(&a.data_dir, 3));

        // Einzelnen Kontakt löschen
        a.contacts.clear();
        sync_now(&mut en, &mut a, "Lotse B", false);
        assert!(a.contacts.is_empty());

        // Fall löschen
        en.mark_case_deleted("VL-2026-001");
        a.cases.clear();
        sync_now(&mut en, &mut a, "Admin Leitung", true);
        assert!(a.cases.is_empty());
        let _ = fs::remove_dir_all(&root);
    }
}
