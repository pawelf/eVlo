//! Lokale Einstellungen pro PC (z. B. Datenordner).
//! Gespeichert unter %APPDATA%\Verfahrenslotsen\config.json (Windows) bzw. ~/.config/verfahrenslotsen/.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Default)]
struct LocalConfig {
    #[serde(default)]
    #[serde(alias = "excel_path")]
    data_dir: String,
}

fn base_dir() -> Option<PathBuf> {
    if let Ok(appdata) = std::env::var("APPDATA") {
        if !appdata.is_empty() {
            return Some(PathBuf::from(appdata).join("Verfahrenslotsen"));
        }
    }
    std::env::var("HOME")
        .ok()
        .map(|h| PathBuf::from(h).join(".config").join("verfahrenslotsen"))
}

/// Lokaler Standardordner für den Einzel-PC-Betrieb.
pub fn default_data_dir() -> PathBuf {
    let home = std::env::var("USERPROFILE")
        .map(|p| PathBuf::from(p).join("Documents"))
        .or_else(|_| std::env::var("HOME").map(PathBuf::from))
        .unwrap_or_default();
    let dir = home.join("Verfahrenslotsen");
    let _ = fs::create_dir_all(&dir);
    dir
}

/// Konfigurierter Ordner; ein alter Pfad zur .xlsx wird auf deren Ordner umgesetzt.
pub fn effective_data_dir(configured: &str) -> String {
    let t = configured.trim();
    if t.is_empty() {
        return default_data_dir().to_string_lossy().to_string();
    }
    match t.to_lowercase().ends_with(".xlsx") {
        true => t[..t.rfind(['\\', '/']).unwrap_or(0)].to_string(),
        false => t.to_string(),
    }
}

fn load_from(dir: &Path) -> Option<String> {
    let text = fs::read_to_string(dir.join("config.json")).ok()?;
    let cfg: LocalConfig = serde_json::from_str(&text).ok()?;
    let p = cfg.data_dir.trim().to_string();
    if p.is_empty() {
        None
    } else {
        Some(p)
    }
}

fn save_to(dir: &Path, data_dir: &str) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("Einstellungsordner nicht anlegbar: {e}"))?;
    let cfg = LocalConfig {
        data_dir: data_dir.trim().to_string(),
    };
    let text = serde_json::to_string_pretty(&cfg).map_err(|e| e.to_string())?;
    fs::write(dir.join("config.json"), text)
        .map_err(|e| format!("Einstellungen nicht speicherbar: {e}"))
}

pub fn load_data_dir() -> Option<String> {
    load_from(&base_dir()?)
}

pub fn save_data_dir(path: &str) -> Result<(), String> {
    save_to(&base_dir().ok_or("Kein Einstellungsordner gefunden")?, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pfad_wird_pro_pc_gemerkt() {
        let dir = std::env::temp_dir().join(format!("vl_cfg_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(load_from(&dir), None);
        save_to(&dir, r"\\server\vl\daten.xlsx").unwrap();
        assert_eq!(load_from(&dir).as_deref(), Some(r"\\server\vl\daten.xlsx"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn fallback_liefert_pfad() {
        let eff = effective_data_dir("   ");
        assert!(eff.ends_with("Verfahrenslotsen"));
    }
}
