//! Native Dialoge. Unter anderen Systemen (Tests) ohne Wirkung.

#[cfg(target_os = "windows")]
mod native {
    fn path(p: std::path::PathBuf) -> String {
        p.to_string_lossy().to_string()
    }
    pub fn pick_file(initial_dir: &str) -> Option<String> {
        rfd::FileDialog::new()
            .set_title("Datei auswählen")
            .set_directory(initial_dir)
            .pick_file()
            .map(path)
    }
    pub fn pick_folder() -> Option<String> {
        rfd::FileDialog::new().pick_folder().map(path)
    }
    pub fn save_file_dialog(name: &str) -> Option<String> {
        rfd::FileDialog::new()
            .set_file_name(name)
            .add_filter("Excel", &["xlsx"])
            .save_file()
            .map(path)
    }
    pub fn show_message_box(title: &str, text: &str, is_error: bool) {
        let level = if is_error {
            rfd::MessageLevel::Error
        } else {
            rfd::MessageLevel::Info
        };
        rfd::MessageDialog::new()
            .set_level(level)
            .set_title(title)
            .set_description(text)
            .show();
    }
}

#[cfg(not(target_os = "windows"))]
mod native {
    pub fn pick_file(_initial_dir: &str) -> Option<String> {
        None
    }
    pub fn pick_folder() -> Option<String> {
        None
    }
    pub fn save_file_dialog(_name: &str) -> Option<String> {
        None
    }
    pub fn show_message_box(_title: &str, _text: &str, _is_error: bool) {}
}

pub use native::*;
