//! Gemeinsame Excel als Datenbasis für mehrere Lotsen-Anwendungen.
//!
//! Ablauf eines Abgleichs:
//!   1. (nur bei lokalen Änderungen) Sperrdatei `<Datei>.lock` anlegen
//!   2. Excel lesen (verstecktes Blatt `_Sync`)
//!   3. Zusammenführen: pro Aktenzeichen / Kontakt-ID – nur lokal geänderte Datensätze werden
//!      übernommen, alles andere kommt aus der Excel
//!   4. Bei Änderungen: Datei komplett neu schreiben (temporär + Umbenennen) und Sperre lösen

use crate::excel::{write_vl_workbook_to_drive, SYNC_SHEET};
use crate::model::{AppState, CaseRecord, CrmContactEntry, UserAccount};
use calamine::{open_workbook, Data, Reader, Xlsx};
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::hash::{Hash, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

const TICK_INTERVAL: Duration = Duration::from_secs(1);
const DEBOUNCE: Duration = Duration::from_millis(2500);
const POLL_INTERVAL: Duration = Duration::from_secs(15);
const RETRY_AFTER_ERROR: Duration = Duration::from_secs(10);
const PATH_SETTLE: Duration = Duration::from_millis(2000);
const LOCK_STALE_AFTER: Duration = Duration::from_secs(60);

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

struct RemoteData {
    cases: Vec<CaseRecord>,
    contacts: Vec<CrmContactEntry>,
    users: Vec<UserAccount>,
    contact_types: Vec<String>,
    admin_hash: Option<String>,
}

#[derive(Default)]
struct Dirty {
    cases: HashSet<String>,
    new_contacts: usize,
    users: bool,
    types: bool,
    hash: bool,
    signature: u64,
}

impl Dirty {
    fn any(&self) -> bool {
        !self.cases.is_empty() || self.new_contacts > 0 || self.users || self.types || self.hash
    }
}

pub struct SyncEngine {
    baseline_cases: HashMap<String, String>,
    baseline_users: String,
    baseline_types: Vec<String>,
    baseline_hash: String,
    known_contacts: HashSet<String>,
    deleted_cases: HashSet<String>,
    last_mtime: Option<SystemTime>,
    last_tick: Instant,
    last_poll: Instant,
    last_change: Instant,
    last_signature: u64,
    next_attempt: Instant,
    seen_path: String,
    path_changed_at: Instant,
    pub force_sync: bool,
    pub status: SyncStatus,
    /// Meldung des letzten Abgleichs (z. B. Konflikte) – wird einmal in der Statuszeile gezeigt
    pub notice: Option<String>,
}

// ------------------------------------------------------------------------------------------
// Hilfsfunktionen
// ------------------------------------------------------------------------------------------

fn json<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_string(v).unwrap_or_default()
}

fn now_label() -> String {
    chrono::Local::now().format("%H:%M:%S").to_string()
}

fn mtime_of(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// Sperrdatei: verhindert, dass zwei Anwendungen gleichzeitig schreiben.
struct LockGuard {
    path: PathBuf,
}

impl LockGuard {
    fn acquire(target: &Path, who: &str) -> Result<Self, String> {
        let lock = target.with_extension("xlsx.lock");
        for _ in 0..24 {
            match OpenOptions::new().write(true).create_new(true).open(&lock) {
                Ok(mut f) => {
                    let _ = writeln!(
                        f,
                        "{who} {}",
                        chrono::Local::now().format("%d.%m.%Y %H:%M:%S")
                    );
                    return Ok(Self { path: lock });
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    // Verwaiste Sperre (Absturz / Netzwerkabbruch) nach 60 s entfernen
                    let stale = fs::metadata(&lock)
                        .and_then(|m| m.modified())
                        .ok()
                        .and_then(|t| t.elapsed().ok())
                        .map(|age| age > LOCK_STALE_AFTER)
                        .unwrap_or(false);
                    if stale {
                        let _ = fs::remove_file(&lock);
                    } else {
                        thread::sleep(Duration::from_millis(250));
                    }
                }
                Err(e) => return Err(format!("Sperrdatei nicht anlegbar: {e}")),
            }
        }
        let holder = fs::read_to_string(&lock).unwrap_or_default();
        Err(format!(
            "Excel wird gerade von einem anderen Nutzer gespeichert ({})",
            holder.trim()
        ))
    }
}

impl Drop for LockGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// Erkennt „Zugriff verweigert“ (Windows-Fehler 5 bzw. Permission denied), auch lokalisiert.
pub fn is_denied(msg: &str) -> bool {
    msg.contains("(os error 5)")
        || msg.contains("Zugriff verweigert")
        || msg.contains("Permission denied")
        || msg.contains("Access is denied")
}

/// Prüft ohne Änderung an der Datei, ob das Windows-Konto schreiben darf.
/// Ob geschrieben werden darf, entscheiden allein die Windows-Berechtigungen des Laufwerks.
fn check_write_access(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Ok(()); // Anlegen wird beim Sperren/Schreiben geprüft
    }
    match OpenOptions::new().write(true).open(path) {
        Ok(_) => Ok(()),
        // 32/33: Datei gerade in Excel geöffnet – kein Rechteproblem, später erneut versuchen
        Err(e) if matches!(e.raw_os_error(), Some(32) | Some(33)) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied || is_denied(&e.to_string()) => {
            Err(format!("Keine Schreibrechte für Ihr Windows-Konto ({e})"))
        }
        Err(_) => Ok(()),
    }
}

fn cell_text(c: Option<&Data>) -> String {
    match c {
        Some(Data::String(s)) => s.clone(),
        Some(Data::Empty) | None => String::new(),
        Some(other) => other.to_string(),
    }
}

/// `Ok(None)`: Datei existiert noch nicht (Ordner ist erreichbar).
fn read_remote(path_str: &str) -> Result<Option<RemoteData>, String> {
    let path = Path::new(path_str);
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() && !parent.exists() {
            return Err(format!("Ordner nicht erreichbar: {}", parent.display()));
        }
    }
    if !path.exists() {
        return Ok(None);
    }

    let mut last_err = String::new();
    for _ in 0..3 {
        match open_workbook::<Xlsx<_>, _>(path) {
            Ok(mut wb) => {
                let range = wb.worksheet_range(SYNC_SHEET).map_err(|_| {
                    format!(
                        "Die Datei enthält kein Blatt „{SYNC_SHEET}“ (ältere Export-Datei?). \
                         Bitte eine neue Datei wählen oder die alte umbenennen."
                    )
                })?;
                let mut data = RemoteData {
                    cases: Vec::new(),
                    contacts: Vec::new(),
                    users: Vec::new(),
                    contact_types: Vec::new(),
                    admin_hash: None,
                };
                for row in range.rows().skip(1) {
                    let kind = cell_text(row.first());
                    let key = cell_text(row.get(1));
                    let payload = cell_text(row.get(2));
                    let bad = |what: &str, e: serde_json::Error| {
                        format!("Datensatz {what} „{key}“ in der Excel nicht lesbar: {e}")
                    };
                    match kind.as_str() {
                        "case" => data
                            .cases
                            .push(serde_json::from_str(&payload).map_err(|e| bad("Fall", e))?),
                        "contact" => data
                            .contacts
                            .push(serde_json::from_str(&payload).map_err(|e| bad("Kontakt", e))?),
                        "user" => data
                            .users
                            .push(serde_json::from_str(&payload).map_err(|e| bad("Benutzer", e))?),
                        "settings" if key == "contact_types" => {
                            data.contact_types =
                                serde_json::from_str(&payload).map_err(|e| bad("Einstellung", e))?
                        }
                        "settings" if key == "admin_hash" => {
                            data.admin_hash = Some(
                                serde_json::from_str(&payload)
                                    .map_err(|e| bad("Einstellung", e))?,
                            )
                        }
                        _ => {}
                    }
                }
                return Ok(Some(data));
            }
            Err(e) => {
                last_err = format!("Excel-Datei konnte nicht gelesen werden: {e}");
                thread::sleep(Duration::from_millis(300));
            }
        }
    }
    Err(last_err)
}

// ------------------------------------------------------------------------------------------
// Engine
// ------------------------------------------------------------------------------------------

impl SyncEngine {
    /// Startet mit dem Excel-Stand (falls erreichbar). Die Excel gewinnt gegenüber lokalen Daten;
    /// existiert sie noch nicht, werden die lokalen Daten beim ersten Abgleich dort angelegt.
    pub fn start(state: &mut AppState) -> Self {
        let now = Instant::now();
        let mut engine = Self {
            baseline_cases: HashMap::new(),
            baseline_users: String::new(),
            baseline_types: Vec::new(),
            baseline_hash: String::new(),
            known_contacts: HashSet::new(),
            deleted_cases: HashSet::new(),
            last_mtime: None,
            last_tick: now,
            last_poll: now,
            last_change: now,
            last_signature: 0,
            next_attempt: now,
            seen_path: state.excel_path.clone(),
            path_changed_at: now.checked_sub(PATH_SETTLE).unwrap_or(now),
            force_sync: false,
            status: SyncStatus::Starting,
            notice: None,
        };
        state.ensure_contact_ids();

        match read_remote(&state.excel_path) {
            Ok(Some(remote)) => {
                engine.apply_remote(state, remote);
                engine.take_baseline(state);
                engine.last_mtime = mtime_of(Path::new(&state.excel_path));
                engine.status = SyncStatus::Synced(now_label());
                state.status_msg = "Gemeinsame Excel geladen.".into();
            }
            Ok(None) => {
                // Neue Datei: Baseline bleibt leer → alles gilt als „neu“ und wird angelegt
                engine.status = SyncStatus::Pending;
            }
            Err(e) => {
                engine.take_baseline(state);
                engine.status = SyncStatus::Offline(e);
            }
        }
        engine
    }

    fn take_baseline(&mut self, state: &AppState) {
        self.baseline_cases = state
            .cases
            .iter()
            .map(|c| (c.file_number.clone(), json(c)))
            .collect();
        self.baseline_users = json(&state.users);
        self.baseline_types = state.contact_types.clone();
        self.baseline_hash = state.admin_password_hash.clone();
        self.known_contacts = state.contacts.iter().map(|k| k.id.clone()).collect();
    }

    pub fn mark_case_deleted(&mut self, file_number: &str) {
        self.deleted_cases.insert(file_number.to_string());
        self.baseline_cases.remove(file_number);
        self.force_sync = true;
    }

    fn apply_remote(&self, state: &mut AppState, remote: RemoteData) {
        state.cases = remote.cases;
        state.contacts = remote.contacts;
        if !remote.users.is_empty() {
            state.users = remote.users;
        }
        if !remote.contact_types.is_empty() {
            state.contact_types = remote.contact_types;
        }
        if let Some(h) = remote.admin_hash {
            state.admin_password_hash = h;
        }
        Self::fix_active_user(state);
    }

    fn fix_active_user(state: &mut AppState) {
        if !state.users.iter().any(|u| u.id == state.active_user_id) {
            if let Some(first) = state.users.first() {
                state.active_user_id = first.id;
            }
        }
    }

    fn dirty(&self, state: &AppState, force_all: bool) -> Dirty {
        let mut d = Dirty::default();
        let mut hasher = DefaultHasher::new();
        for c in &state.cases {
            let j = json(c);
            if force_all || self.baseline_cases.get(&c.file_number) != Some(&j) {
                d.cases.insert(c.file_number.clone());
                j.hash(&mut hasher);
            }
        }
        for k in &state.contacts {
            if force_all || !self.known_contacts.contains(&k.id) {
                d.new_contacts += 1;
                k.id.hash(&mut hasher);
                k.note.hash(&mut hasher);
            }
        }
        let users = json(&state.users);
        if force_all || users != self.baseline_users {
            d.users = true;
            users.hash(&mut hasher);
        }
        if force_all
            || state
                .contact_types
                .iter()
                .any(|t| !self.baseline_types.contains(t))
        {
            d.types = true;
            state.contact_types.hash(&mut hasher);
        }
        if force_all || state.admin_password_hash != self.baseline_hash {
            d.hash = true;
            state.admin_password_hash.hash(&mut hasher);
        }
        if !self.deleted_cases.is_empty() {
            for fnr in &self.deleted_cases {
                d.cases.insert(fnr.clone());
                fnr.hash(&mut hasher);
            }
        }
        d.signature = hasher.finish();
        d
    }

    /// Wird in jedem Frame aufgerufen, arbeitet aber höchstens einmal pro Sekunde.
    /// Gibt `true` zurück, wenn sich `state` durch einen Abgleich geändert hat.
    pub fn tick(&mut self, state: &mut AppState, actor: &str, is_admin: bool) -> bool {
        let now = Instant::now();
        let manual = std::mem::take(&mut self.force_sync);
        if !manual && now.duration_since(self.last_tick) < TICK_INTERVAL {
            return false;
        }
        self.last_tick = now;

        // Pfad wird gerade geändert → erst nach kurzer Ruhephase reagieren
        if state.excel_path != self.seen_path {
            self.seen_path = state.excel_path.clone();
            self.path_changed_at = now;
        }
        if now.duration_since(self.path_changed_at) < PATH_SETTLE && !manual {
            return false;
        }
        if !manual && now < self.next_attempt {
            return false;
        }

        state.ensure_contact_ids();
        let path = Path::new(&state.excel_path).to_path_buf();
        let file_state = fs::metadata(&path);
        let file_missing = matches!(&file_state, Err(e) if e.kind() == std::io::ErrorKind::NotFound)
            && path.parent().map(|p| p.as_os_str().is_empty() || p.exists()).unwrap_or(true);

        let dirty = self.dirty(state, false);
        let mut run = manual;

        if dirty.any() {
            if dirty.signature != self.last_signature {
                self.last_signature = dirty.signature;
                self.last_change = now;
            }
            if !matches!(self.status, SyncStatus::NoAccess(_)) {
                self.status = SyncStatus::Pending;
            }
            if now.duration_since(self.last_change) >= DEBOUNCE {
                run = true;
            }
        } else if file_missing {
            run = true; // Datei wurde gelöscht oder ist neu → aus lokalem Stand neu anlegen
        } else if now.duration_since(self.last_poll) >= POLL_INTERVAL {
            self.last_poll = now;
            let current = file_state.ok().and_then(|m| m.modified().ok());
            if current.is_none() {
                self.status = SyncStatus::Offline("Excel nicht erreichbar".into());
            } else if current != self.last_mtime {
                run = true;
            }
        }

        if !run {
            return false;
        }

        match self.sync(state, actor, is_admin, file_missing) {
            Ok(changed) => {
                self.last_poll = Instant::now();
                self.status = SyncStatus::Synced(now_label());
                changed
            }
            Err(e) if is_denied(&e) => {
                self.status = SyncStatus::NoAccess(e);
                self.next_attempt = Instant::now() + Duration::from_secs(60);
                false
            }
            Err(e) => {
                self.status = SyncStatus::Offline(e);
                self.next_attempt = Instant::now() + RETRY_AFTER_ERROR;
                false
            }
        }
    }

    fn sync(
        &mut self,
        state: &mut AppState,
        actor: &str,
        is_admin: bool,
        file_missing: bool,
    ) -> Result<bool, String> {
        let path_str = state.excel_path.clone();
        let path = Path::new(&path_str);

        let mtime_before = mtime_of(path);
        let remote = read_remote(&path_str)?;
        let force_all = remote.is_none() || file_missing;
        let dirty = self.dirty(state, force_all);
        let need_write = dirty.any();
        if need_write {
            check_write_access(path)?;
        }

        // Sperre erst jetzt (nur zum Schreiben) und danach noch einmal frisch lesen
        let _lock = if need_write {
            Some(LockGuard::acquire(path, actor)?)
        } else {
            None
        };
        let remote = if need_write { read_remote(&path_str)? } else { remote };

        let mut notes: Vec<String> = Vec::new();
        let mut merged = state.clone();

        match remote {
            Some(r) => {
                // ---- Fälle -----------------------------------------------------------
                let mut cases = r.cases;
                if !self.deleted_cases.is_empty() {
                    cases.retain(|c| !self.deleted_cases.contains(&c.file_number));
                }
                let mut index: HashMap<String, usize> = cases
                    .iter()
                    .enumerate()
                    .map(|(i, c)| (c.file_number.clone(), i))
                    .collect();
                let mut renamed: HashMap<String, String> = HashMap::new();

                for local in &state.cases {
                    let key = local.file_number.clone();
                    if !dirty.cases.contains(&key) {
                        continue;
                    }
                    if !is_admin && local.owner != actor {
                        notes.push(format!(
                            "Änderung an Fall {key} nicht übernommen: Er gehört einem anderen Lotsen."
                        ));
                        continue;
                    }
                    let lj = json(local);
                    match index.get(&key).copied() {
                        Some(i) => {
                            let rj = json(&cases[i]);
                            if rj == lj {
                                continue;
                            }
                            match self.baseline_cases.get(&key) {
                                None => {
                                    // Neues lokales Aktenzeichen, das es in der Excel schon gibt
                                    let mut n = 2;
                                    let new_key = loop {
                                        let cand = format!("{key}-{n}");
                                        if !index.contains_key(&cand) {
                                            break cand;
                                        }
                                        n += 1;
                                    };
                                    let mut copy = local.clone();
                                    copy.file_number = new_key.clone();
                                    notes.push(format!(
                                        "Aktenzeichen {key} gab es bereits – Ihr Fall wurde als {new_key} angelegt."
                                    ));
                                    index.insert(new_key.clone(), cases.len());
                                    cases.push(copy);
                                    renamed.insert(key, new_key);
                                }
                                Some(base) => {
                                    if &rj != base {
                                        notes.push(format!(
                                            "Fall {key} wurde zwischenzeitlich auch von jemand anderem geändert – Ihre Version wurde gespeichert."
                                        ));
                                    }
                                    cases[i] = local.clone();
                                }
                            }
                        }
                        None => {
                            index.insert(key, cases.len());
                            cases.push(local.clone());
                        }
                    }
                }
                merged.cases = cases;

                // ---- Kontakte --------------------------------------------------------
                let mut contacts = r.contacts;
                if !self.deleted_cases.is_empty() {
                    contacts.retain(|k| !self.deleted_cases.contains(&k.file_number));
                }
                let mut ids: HashSet<String> = contacts.iter().map(|k| k.id.clone()).collect();
                for k in &state.contacts {
                    if self.known_contacts.contains(&k.id) || ids.contains(&k.id) {
                        continue;
                    }
                    let mut k = k.clone();
                    if let Some(new_key) = renamed.get(&k.file_number) {
                        k.file_number = new_key.clone();
                    }
                    ids.insert(k.id.clone());
                    contacts.push(k);
                }
                merged.contacts = contacts;

                // ---- Benutzer / Einstellungen ---------------------------------------
                if (dirty.users || force_all) && !state.users.is_empty() {
                    if json(&r.users) != self.baseline_users && !r.users.is_empty() {
                        notes.push(
                            "Die Benutzerliste wurde zwischenzeitlich auch geändert – Ihre Version wurde gespeichert."
                                .into(),
                        );
                    }
                } else if !r.users.is_empty() {
                    merged.users = r.users;
                }
                let mut types = r.contact_types;
                for t in &state.contact_types {
                    if !types.contains(t) {
                        types.push(t.clone());
                    }
                }
                if !types.is_empty() {
                    merged.contact_types = types;
                }
                if !(dirty.hash || force_all) {
                    if let Some(h) = r.admin_hash {
                        merged.admin_password_hash = h;
                    }
                }
            }
            None => { /* Neue Datei: lokaler Stand ist die Basis */ }
        }
        Self::fix_active_user(&mut merged);

        if need_write {
            write_vl_workbook_to_drive(&path_str, &merged)?;
        }

        let changed = merged.cases.len() != state.cases.len()
            || json(&merged.cases) != json(&state.cases)
            || json(&merged.contacts) != json(&state.contacts)
            || json(&merged.users) != json(&state.users)
            || merged.contact_types != state.contact_types
            || merged.admin_password_hash != state.admin_password_hash;

        state.cases = merged.cases;
        state.contacts = merged.contacts;
        state.users = merged.users;
        state.contact_types = merged.contact_types;
        state.admin_password_hash = merged.admin_password_hash;
        Self::fix_active_user(state);

        self.deleted_cases.clear();
        self.take_baseline(state);
        self.last_mtime = if need_write {
            mtime_of(path)
        } else {
            mtime_before.or_else(|| mtime_of(path))
        };
        self.last_signature = 0;

        if !notes.is_empty() {
            self.notice = Some(notes.join(" "));
        }
        Ok(changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{new_contact_id, ContactMedium};

    fn fresh_state(path: &str) -> AppState {
        let mut s = AppState::default();
        s.cases.clear();
        s.contacts.clear();
        s.excel_path = path.to_string();
        s
    }

    fn sync_now(e: &mut SyncEngine, s: &mut AppState, who: &str) {
        e.force_sync = true;
        e.tick(s, who, true);
        assert!(
            matches!(e.status, SyncStatus::Synced(_)),
            "Status nach Abgleich von {who}: {:?}",
            e.status
        );
    }

    #[test]
    fn zwei_lotsen_teilen_eine_excel() {
        let sample = AppState::default().cases[0].clone();
        let path = std::env::temp_dir().join(format!("vl_sync_test_{}.xlsx", std::process::id()));
        let _ = fs::remove_file(&path);
        let p = path.to_string_lossy().to_string();

        // Lotse A startet (Datei gibt es noch nicht) und legt VL-1 an
        let mut a = fresh_state(&p);
        let mut ea = SyncEngine::start(&mut a);
        let mut c1 = sample.clone();
        c1.file_number = "VL-1".into();
        c1.district = "Mitte".into();
        a.cases.push(c1);
        sync_now(&mut ea, &mut a, "A");
        assert!(path.exists(), "Excel wurde nicht angelegt");

        // Lotse B startet und sieht VL-1
        let mut b = fresh_state(&p);
        let mut eb = SyncEngine::start(&mut b);
        assert_eq!(b.cases.len(), 1, "B sieht VL-1 nicht");

        // Gleichzeitig: B legt VL-2 + Kontakt an, A legt VL-3 an
        let mut c2 = sample.clone();
        c2.file_number = "VL-2".into();
        b.cases.push(c2);
        b.contacts.push(CrmContactEntry {
            id: new_contact_id("B", "VL-2", "x"),
            file_number: "VL-2".into(),
            date: "2026-06-02".into(),
            medium: ContactMedium::Telefonisch,
            contact_type: "Erstkontakt / Anliegenklärung".into(),
            minutes: 10,
            owner: "B".into(),
            note: "x".into(),
            attachment_path: String::new(),
        });
        let mut c3 = sample.clone();
        c3.file_number = "VL-3".into();
        a.cases.push(c3);
        sync_now(&mut ea, &mut a, "A");
        sync_now(&mut eb, &mut b, "B");
        sync_now(&mut ea, &mut a, "A");
        let keys = |s: &AppState| {
            let mut k: Vec<_> = s.cases.iter().map(|c| c.file_number.clone()).collect();
            k.sort();
            k
        };
        assert_eq!(keys(&a), vec!["VL-1", "VL-2", "VL-3"], "A");
        assert_eq!(keys(&b), vec!["VL-1", "VL-2", "VL-3"], "B");
        assert_eq!(a.contacts.len(), 1, "Kontakt bei A");
        assert_eq!(b.contacts.len(), 1, "Kontakt bei B");

        // Konflikt auf demselben Fall: B speichert zuletzt und gewinnt, mit Hinweis
        a.cases.iter_mut().find(|c| c.file_number == "VL-1").unwrap().district = "Nord".into();
        b.cases.iter_mut().find(|c| c.file_number == "VL-1").unwrap().district = "Süd".into();
        sync_now(&mut ea, &mut a, "A");
        sync_now(&mut eb, &mut b, "B");
        assert!(eb.notice.is_some(), "Konflikthinweis fehlt");
        sync_now(&mut ea, &mut a, "A");
        assert_eq!(
            a.cases.iter().find(|c| c.file_number == "VL-1").unwrap().district,
            "Süd"
        );

        // Gleiches neues Aktenzeichen auf beiden Seiten → zweites wird umbenannt
        let mut x = sample.clone();
        x.file_number = "VL-9".into();
        x.district = "A-Seite".into();
        a.cases.push(x);
        let mut y = sample.clone();
        y.file_number = "VL-9".into();
        y.district = "B-Seite".into();
        b.cases.push(y);
        sync_now(&mut ea, &mut a, "A");
        sync_now(&mut eb, &mut b, "B");
        sync_now(&mut ea, &mut a, "A");
        assert_eq!(a.cases.len(), 5, "A: 5 Fälle erwartet");
        let _ = &eb;
        assert!(a.cases.iter().any(|c| c.file_number == "VL-9-2" && c.district == "B-Seite"));
        assert!(a.cases.iter().any(|c| c.file_number == "VL-9" && c.district == "A-Seite"));

        // Lotsen dürfen fremde Fälle nicht überschreiben (Besitzer-Schutz)
        let mut eb2 = SyncEngine::start(&mut b);
        b.cases.iter_mut().find(|c| c.file_number == "VL-3").unwrap().district = "Fremd".into();
        eb2.force_sync = true;
        eb2.tick(&mut b, "Lotse B", false);
        assert!(eb2.notice.is_some(), "Hinweis zum Besitzer-Schutz fehlt");
        let mut chk = fresh_state(&p);
        let _ = SyncEngine::start(&mut chk);
        assert_ne!(
            chk.cases.iter().find(|c| c.file_number == "VL-3").unwrap().district,
            "Fremd"
        );

        // Sichtbare Blätter und verstecktes Blatt sind vorhanden
        let mut wb: Xlsx<_> = open_workbook(&path).unwrap();
        let daten = wb.worksheet_range("Daten").unwrap();
        assert_eq!(daten.rows().count(), 6, "Blatt Daten: Kopf + 5 Fälle");
        assert!(wb.worksheet_range(SYNC_SHEET).is_ok());

        // Keine Sperrdatei übrig
        assert!(!path.with_extension("xlsx.lock").exists());
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn fremde_datei_wird_nicht_ueberschrieben() {
        let path = std::env::temp_dir().join(format!("vl_fremd_{}.xlsx", std::process::id()));
        let mut wb = rust_xlsxwriter::Workbook::new();
        wb.add_worksheet().write_string(0, 0, "hallo").unwrap();
        wb.save(&path).unwrap();
        let mut s = fresh_state(&path.to_string_lossy());
        let e = SyncEngine::start(&mut s);
        assert!(matches!(e.status, SyncStatus::Offline(_)), "{:?}", e.status);
        let _ = fs::remove_file(&path);
    }
}
