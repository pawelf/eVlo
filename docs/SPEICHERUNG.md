# Speicherung in SQLite

Diese Datei ersetzt die Angaben zur gemeinsamen Excel in README und Installationsanleitung.

## Ordner und Windows-Rechte (einmalig durch die IT)

| Ordner | Lotse N | andere Lotsen | Teamleitung |
|---|---|---|---|
| `eVlo\` (nur dieser Ordner) | Lesen | Lesen | Ändern |
| `eVlo\stammdaten\` | Lesen | Lesen | Ändern |
| `eVlo\lotse_N\` | Ändern | kein Zugriff | Ändern |

`N` ist die interne Personennummer: Die erste Teamleitung hat 1, der erste Lotse 2, neue Personen zählen weiter.
Die Ordner `lotse_N` vorab anlegen. Neue Aktenzeichen haben die Form `VL-2026-L2-001`.

## Umstieg von der Excel

1. In der alten Version als Teamleitung „JSON speichern“ und die Excel aufbewahren.
2. In der neuen Version den Datenordner eintragen, „Jetzt abgleichen“, dann „JSON laden“.
3. Fälle, Kontakte und Personen prüfen.

Vorhandene Anhänge werden nicht automatisch verschoben. Sie liegen weiter neben der alten exe.

## Sicherung

Den ganzen Datenordner in die tägliche Server-Sicherung aufnehmen.
