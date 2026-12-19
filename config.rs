//! Lokale Einstellungen pro PC (z. B. Pfad zur gemeinsamen Excel).
//! Gespeichert unter %APPDATA%\Verfahrenslotsen\config.json (Windows) bzw. ~/.config/verfahrenslotsen/.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Default)]
struct LocalConfig {
    #[serde(default)]
    excel_path: String,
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

/// Lokaler Standardpfad für den Einzel-PC-Betrieb (Dokumente\Verfahrenslotsen\Datenerfassung_VL_Export.xlsx).
pub fn default_local_excel_path() -> PathBuf {
    if let Ok(profile) = std::env::var("USERPROFILE") {
        if !profile.trim().is_empty() {
            return PathBuf::from(profile)
                .join("Documents")
                .join("Verfahrenslotsen")
                .join("Datenerfassung_VL_Export.xlsx");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.trim().is_empty() {
            return PathBuf::from(home)
                .join("Verfahrenslotsen")
                .join("Datenerfassung_VL_Export.xlsx");
        }
    }
    PathBuf::from("Datenerfassung_VL_Export.xlsx")
}

/// Liefert den konfigurierten Pfad oder – falls leer – den lokalen Einzel-PC-Standardpfad.
pub fn effective_excel_path(configured: &str) -> String {
    let trimmed = configured.trim();
    if trimmed.is_empty() {
        default_local_excel_path().to_string_lossy().to_string()
    } else {
        trimmed.to_string()
    }
}

fn load_from(dir: &Path) -> Option<String> {
    let text = fs::read_to_string(dir.join("config.json")).ok()?;
    let cfg: LocalConfig = serde_json::from_str(&text).ok()?;
    let p = cfg.excel_path.trim().to_string();
    if p.is_empty() {
        None
    } else {
        Some(p)
    }
}

fn save_to(dir: &Path, excel_path: &str) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("Einstellungsordner nicht anlegbar: {e}"))?;
    let cfg = LocalConfig {
        excel_path: excel_path.trim().to_string(),
    };
    let text = serde_json::to_string_pretty(&cfg).map_err(|e| e.to_string())?;
    fs::write(dir.join("config.json"), text)
        .map_err(|e| format!("Einstellungen nicht speicherbar: {e}"))
}

pub fn load_excel_path() -> Option<String> {
    load_from(&base_dir()?)
}

pub fn save_excel_path(path: &str) -> Result<(), String> {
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
        let eff = effective_excel_path("   ");
        assert!(eff.ends_with("Datenerfassung_VL_Export.xlsx"));
    }
}
