# eVlo – Installations- und Startanweisung für Lotsen & Teamleitung

Diese Anleitung richtet sich an **Verfahrenslotsen** und die **Teamleitung**, die `eVlo.exe` herunterladen und im Alltag einsetzen möchten – egal ob **gemeinsam im Team (Netzlaufwerk)** oder **allein auf einem PC (lokal)**.

Die App benötigt **keine Installation** und **keinen Datenbankserver**. Alle Daten werden direkt als **SQLite-Datenbanken** in einem gemeinsamen **Datenordner** gespeichert; Excel dient ausschließlich als **Exportformat** für Auswertungen und Einzelfalldokumentationen.

---

## Überblick: Wie Teamleitung und Lotsen zusammenspielen

```text
1. Teamleitung lädt eVlo.exe herunter & richtet den Datenordner ein (Netzordner oder lokal)
2. Teamleitung legt sich selbst + alle Lotsen (mit Windows-Kennung & Rechten) an
3. IT/Teamleitung setzt (bei Netzbetrieb) die Windows-Ordnerrechte für stammdaten\ und lotse_<id>\
4. Lotsen laden dieselbe eVlo.exe herunter und speichern sie lokal auf ihrem PC
5. App erkennt jeden Lotsen automatisch über das Windows-Konto
```

---

## Teil 1 – Einmalige Einrichtung durch die Teamleitung

*(Wird nur einmal durchgeführt, bevor die Lotsen starten.)*

### 1.1 `eVlo.exe` herunterladen und lokal ablegen
1. `eVlo.exe` aus dem GitHub-Release ([Releases](../../releases/latest)) oder dem internen Übergabeordner herunterladen.
   - *Optional:* SHA-256-Prüfsumme aus `eVlo.exe.sha256` per PowerShell (`Get-FileHash .\eVlo.exe`) abgleichen.
2. Die Datei **lokal** speichern, z. B. in `C:\Users\<IhrName>\AppData\Local\Verfahrenslotsen\eVlo.exe` (nicht direkt aus einem Netzlaufwerk starten).
3. Bei Bedarf eine Desktop-Verknüpfung anlegen (Rechtsklick → **Senden an** → **Desktop**).

### 1.2 Datenordner festlegen (Netzordner oder lokal)
Beim ersten Start erscheint oben rechts **„Einrichtungsmodus“**.
Öffnen Sie **`Datei → Einstellungen …`** (oder **`Strg+,`**):

- **Option A – Gemeinsamer Netzordner (für Teams):**
  1. Bei **„Datenordner“** auf **„Durchsuchen …“** klicken und den gewünschten Ordner auf dem Netzlaufwerk auswählen (z. B. `\\server\freigabe\Verfahrenslotsen`).
     *(Ein UNC-Pfad mit `\\server\...` ist zuverlässiger als ein Laufwerksbuchstabe wie `Z:\`.)*
  2. Auf **„Jetzt abgleichen“** (oder **`F5`**) klicken.
  3. Die Statuszeile unten wird **grün: „Gespeichert / abgeglichen um …“**.
- **Option B – Lokaler Einzel-PC (nur für einen Arbeitsplatz):**
  1. Auf **„Einzel-PC Standard“** klicken.
  2. Die App verwendet automatisch `Dokumente\Verfahrenslotsen`.
  3. Auf **„Jetzt abgleichen“** klicken, bis der Status **grün** ist.

> Der gewählte Pfad wird automatisch pro PC unter `%APPDATA%\Verfahrenslotsen\config.json` gespeichert.

### 1.3 So ist der Datenordner aufgebaut (wichtig für Backup & Rechte)
Die App legt im Datenordner automatisch folgende Struktur an:

```text
<Datenordner>\
├── stammdaten\
│   └── team.db              Personen & Einstellungen   (Teamleitung: Ändern | Lotsen: Lesen)
├── lotse_<id>\
│   ├── faelle.db            Fälle & Kontakte des Lotsen (Lotse <id> & Teamleitung: Ändern)
│   └── anhaenge\<AZ>\       Dateianhänge & Einzelfall-Excel-Exporte
```

- **Windows-Ordnerrechte (durch IT im Netzbetrieb):**
  - `stammdaten\`: Teamleitung **Ändern**, Lotsen **Lesen**
  - `lotse_<id>\`: jeweiliger Lotse und Teamleitung **Ändern**
  - Alle anderen Personen: **kein Zugriff** (enthält personenbezogene Daten)
- **Datensicherung:** Den gesamten `<Datenordner>` in die regelmäßige Serversicherung aufnehmen.

### 1.4 Admin-Passwort ändern & Benutzerrechte vergeben
1. **`Ansicht → Rechteverwaltung`** öffnen (oder **`Strg+3`**).
2. Mit dem Startpasswort **`admin123`** auf **„Entsperren“** klicken.
3. **Sofort ein eigenes Passwort setzen:** unten bei **„Neues Admin-Passwort:“** eingeben → **„Passwort setzen“**.
4. **Zuerst sich selbst eintragen** (Zeile *„Admin Leitung“*):
   - **Anzeigename** ändern (z. B. `Teamleitung Muster`)
   - **Windows-Kennung** eintragen (Teil nach dem `\`, z. B. `m.muster` – Groß-/Kleinschreibung ist egal)
   - Rolle: **Teamleitung**
5. **Lotsen anlegen / anpassen** (1 bis 8 Lotsen möglich):
   - Vorhandene Zeile *„Lotse A“* anpassen oder über **„+ Person anlegen“** weitere Personen hinzufügen.
   - Je Person eintragen: **Anzeigename**, **Windows-Kennung**, Rolle **Lotse**.
   - Einzelrechte festlegen:
     - **Fälle pflegen** – neue Fälle anlegen und Falldaten/Leistungsgruppen bearbeiten
     - **CRM-Kontakte** – Kontakte, Vermerke und Dokumente erfassen
     - **Rechte verwalten** – Zugriff auf die Rechteverwaltung (normalerweise nur Teamleitung)
6. **Windows-Kennung herausfinden:** `Windows-Taste + R` → `cmd` → `whoami` (z. B. `DOMAENE\v.nachname` → einzutragen ist `v.nachname`). Alternativ zeigt `eVlo.exe` beim ersten Start eines noch nicht eingetragenen Lotsen die Kennung direkt im Bildschirm **„Kein Zugriff“** an.
7. Kurz **`F5` („Jetzt abgleichen“)** drücken, bis die Statuszeile **grün** ist.

> **Notzugang:** Falls Sie sich versehentlich aussperren, gelangen Sie im Bildschirm **„Kein Zugriff“** über **„Notzugang für die Teamleitung“** mit dem Admin-Passwort wieder hinein.

---

## Teil 2 – Installation und Start für Lotsen

### Schritt 1: `eVlo.exe` herunterladen
1. Die von der Teamleitung bereitgestellte **`eVlo.exe`** herunterladen.
2. In einen **lokalen Ordner** auf dem eigenen PC kopieren, z. B.:
   `C:\Users\<IhrName>\AppData\Local\Verfahrenslotsen\eVlo.exe`
   *(Nicht direkt aus dem Download-Ordner oder vom Netzlaufwerk starten.)*
3. *Optional:* Verknüpfung auf dem Desktop anlegen (Rechtsklick → **Senden an** → **Desktop**).

### Schritt 2: Erster Start & SmartScreen-Hinweis
1. `eVlo.exe` per Doppelklick starten.
2. Falls Windows SmartScreen bei einer unsignierten Version warnt: **Weitere Informationen** → **Trotzdem ausführen**.

### Schritt 3: Automatische Anmeldung über Windows
Es gibt **kein eigenes Lotsen-Passwort**:

- **Windows-Kennung bereits eingetragen:** Die App öffnet direkt mit Ihrem Namen und der Rolle **(Lotse)**.
- **Es erscheint „Kein Zugriff“:** Die dort angezeigte Windows-Kennung an die Teamleitung geben. Sobald sie eingetragen und abgeglichen wurde, öffnet sich die App nach ca. **15 Sekunden automatisch**.

### Schritt 4: Statuszeile prüfen

| Farbe | Meldung | Bedeutung |
|---|---|---|
| **Grau** | `Datenbank wird geöffnet…` | Kurzer Startvorgang beim Öffnen. |
| **Grün** | `Gespeichert / abgeglichen um …` | Alles bereit – Änderungen werden automatisch gespeichert. |
| **Gelb** | `Änderungen werden gespeichert…` | Kurze Zwischenphase (ca. 2–3 Sekunden nach einer Änderung). |
| **Rot** | `Datenordner nicht erreichbar: …` | Netzlaufwerk/VPN prüfen oder Pfad von der Teamleitung setzen lassen (neuer Versuch alle 10 s). |
| **Rot** | `… Änderungen werden NICHT gespeichert. Bitte Teamleitung/IT wegen der Laufwerksberechtigung fragen` | Es fehlen die Windows-Schreibrechte für Ihren Ordner `lotse_<id>\` – Teamleitung/IT kontaktieren. |

> **Hinweis für den Rollout:** Das Feld **„Datenordner“** in den Einstellungen (`Strg+,`) ist nur für die Teamleitung sichtbar. Für Lotsen-PCs trägt die Teamleitung den Pfad einmalig auf dem PC ein oder verteilt die vorbereitete `%APPDATA%\Verfahrenslotsen\config.json`.

---

## Teil 3 – Kurze Übersicht für den Alltag

- **Navigation & Kürzel:**
  - `F5`: Jetzt abgleichen
  - `Strg+,`: Einstellungen (Datenordner / JSON-Sicherung / Abgleich)
  - `Strg+1`: Fälle & CRM · `Strg+2`: Statistik & Bericht · `Strg+3`: Rechteverwaltung (nur mit Recht)
  - `Alt+F4`: Beenden
- **Fälle & Sichtbarkeit:**
  - Alle angemeldeten Personen sehen die **Fallübersicht**.
  - **Lotsen** öffnen und bearbeiten nur ihre **eigenen Fälle** (Doppelklick).
  - Die **Teamleitung** öffnet und bearbeitet **alle Fälle** und kann Fälle neu zuweisen.
- **Neuen Fall anlegen:**
  Im Bereich **„Fälle & CRM“** auf **„Neuen Fall anlegen“** klicken → **„Frei“** schlägt das nächste freie Aktenzeichen vor → **„+ Fall anlegen“**.
- **Kontakte & Dateianhänge:**
  Doppelklick auf einen eigenen Fall öffnet *„Dokumentation & Kontakte“*. Über **„Datei wählen“** können Dateien (z. B. Schweigepflichtsentbindungen) angehängt werden – sie werden in `<Datenordner>\lotse_<id>\anhaenge\<Aktenzeichen>\` abgelegt.
- **Excel-Export:**
  - **Gesamtexport:** `Datei → Alles nach Excel exportieren …`
  - **Einzelfall-Export:** Im Fallfenster auf **„Als Excel exportieren“** (enthält ausschließlich diesen Fall und dessen Kontakte – ohne fremde Fälle, Benutzerliste oder Passwort-Hash).
- **Lokale Sicherung:**
  Über `Datei → Einstellungen …` → **„JSON speichern“** können Berechtigte jederzeit eine zusätzliche lokale Sicherungskopie anlegen.

---

## Teil 4 – Kurz-Check bei Problemen

| Problem | Lösung |
|---|---|
| `Kein Zugriff` | Angezeigte Windows-Kennung an die Teamleitung senden; nach Eintragung ~15 s warten. |
| `Datenordner nicht erreichbar` | Netzlaufwerk/VPN prüfen, danach `F5` drücken. |
| `Änderungen werden NICHT gespeichert` | IT/Teamleitung prüfen lassen, ob das Windows-Konto **Ändern**-Rechte auf `lotse_<id>\` hat (Teamleitung zusätzlich auf `stammdaten\`). |
| Falscher Datenordner auf einem Lotsen-PC | Teamleitung setzt den Pfad unter `Strg+,` (wird in `%APPDATA%\Verfahrenslotsen\config.json` gespeichert). |

---

## Hinweis für Stadtverwaltungen

Auch wenn die Software technisch funktioniert, wurde sie bisher **nicht in einem echten Netzwerk** getestet. Vor einem Produktiveinsatz müssen zwingend der **Datenschutzbeauftragte** und gegebenenfalls der **Personalrat** einbezogen werden.
