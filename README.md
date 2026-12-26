# eVlo

Fachanwendung für **Verfahrenslotsen** (§ 10b SGB VIII): Fallsteuerung, CRM-Kontaktdokumentation und Statistik.
Windows-Programm (Rust, [egui](https://github.com/emilk/egui)) mit **SQLite-Datenbank** im gemeinsamen Datenordner (lokal oder auf einem Netzlaufwerk) sowie **Excel-Export**.

- Anmeldung über das **Windows-Konto**; Schreibrechte auf die Datenbank-Ordner kommen von **Windows**
- **Getrennte Datenbanken** pro Lotse + gemeinsame Stammdaten (`team.db`, `lotse_<id>/faelle.db`, `anhaenge/`)
- Alle angemeldeten Personen sehen die **Fallübersicht**; Lotsen öffnen und bearbeiten nur ihre **eigenen Fälle**, die Teamleitung **alle**
- **1 bis 8 Lotsen**, Verwaltung der Personen und Rechte durch die Teamleitung
- Excel-Export für Auswertungen (**Alles nach Excel exportieren …**) und für Einzelfälle (ohne fremde Fälle, Benutzerliste oder Passwort-Hash)
- Native Windows-Dateidialoge und automatisches App-Icon (`build.rs`)

Einrichtung und Start: **[Installationsanleitung für Lotsen & Teamleitung](docs/INSTALLATION_LOTSEN.md)**

<img width="1278" height="885" alt="image" src="https://github.com/user-attachments/assets/4c8cdf87-c56e-4a6a-9405-dd182b6f1880" />

## Bitte beachten!

- **Teststand:** Das Programm wurde lokal getestet, jedoch **noch nicht in einem echten Netzwerk**. Im Mehrbenutzerbetrieb auf einem Netzlaufwerk kann es daher zu Fehlern kommen.
- **Hinweis besonders für Verfahrenslotsen:** Für einen Produktiveinsatz in einer Stadtverwaltung müssen vorab zwingend der **Datenschutzbeauftragte** und gegebenenfalls der **Personalrat** einbezogen werden.

## Download

Eine unsignierte Windows-Version kann hier heruntergeladen werden: **[Download latest release for Windows](../../releases/latest)**

Windows zeigt bei unsignierten Dateien eine Sicherheitswarnung (SmartScreen). Später ist eine Signierung mit *Certum Open Source Code Signing* vorgesehen, damit diese Meldungen entfallen.

## Aufbau des Repositories

| Pfad | Inhalt |
|---|---|
| `src/` | Rust-Quellcode (`ui.rs` Oberfläche, `sync.rs` SQLite-Speicher & Abgleich, `model.rs` Daten & Regeln, `excel.rs` Excel-Export, `config.rs` lokale PC-Einstellungen, `theme.rs`, `widgets.rs`) |
| `build.rs` & `assets/` | App-Icon (`evlo.ico`, `evlo.rc`, `evlo_64.rgba`) für `.exe` und Fenster |
| `docs/INSTALLATION_LOTSEN.md` | Installations- und Startanweisung für Lotsen und Teamleitung |
| `.github/workflows/` | Automatische Tests, Builds und Releases |
| `LICENSE` | MIT-Lizenz |

## Lokal bauen und testen

Voraussetzung: Rust (<https://rustup.rs>), unter Windows zusätzlich die „Microsoft C++ Build Tools“.

```text
cargo test
cargo build --release      # Ergebnis: target\release\eVlo.exe
```

Lokale Datenbanken, Excel-Dateien, Sicherungen und `target/` werden über `.gitignore` ausgeschlossen – bitte niemals echte Personendaten einchecken.

## Lizenz

Diese Software steht unter der **MIT-Lizenz** (siehe [LICENSE](LICENSE)) und kann von jedem frei genutzt, verändert und weitergegeben werden.
