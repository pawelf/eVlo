# eVlo – Installations- und Startanweisung für Lotsen

Diese Anleitung richtet sich an **Verfahrenslotsen**, die `eVlo.exe` herunterladen und sofort im Alltag einsetzen möchten – egal ob **gemeinsam im Team (Netzlaufwerk)** oder **allein auf einem PC (lokal)**.

Die App benötigt **keine Installation**, keine Datenbank und kein zusätzliches Programm.

---

## Überblick: Wie Teamleitung und Lotsen zusammenspielen

```
1. Teamleitung lädt eVlo.exe herunter & richtet die Excel-Datei ein (Netzordner oder lokal)
2. Teamleitung trägt sich selbst + alle Lotsen (mit Windows-Kennung & Rechten) ein
3. Lotsen laden dieselbe eVlo.exe herunter und speichern sie lokal auf ihrem PC
4. App erkennt jeden Lotsen automatisch über das Windows-Konto und gleicht Daten ab
```

---

## Teil 1 – Einmalige Einrichtung durch die Teamleitung

*(Wird nur ein einziges Mal durchgeführt, bevor die Lotsen starten.)*

### 1.1 `eVlo.exe` herunterladen und lokal ablegen
1. `eVlo.exe` aus der bereitgestellten Quelle herunterladen (z. B. GitHub-Release oder interner Übergabeordner).
   - *Optional:* Prüfen, ob die Datei digital signiert ist (Rechtsklick → **Eigenschaften** → **Digitale Signaturen**) oder die SHA-256-Prüfsumme aus `eVlo.exe.sha256` per PowerShell (`Get-FileHash .\eVlo.exe`) abgleichen.
2. Die Datei **lokal** speichern, z. B. in `C:\Users\<IhrName>\AppData\Local\Verfahrenslotsen\eVlo.exe` (nicht direkt aus einem Netzlaufwerk starten).
3. Bei Bedarf eine Desktop-Verknüpfung anlegen (Rechtsklick → **Senden an** → **Desktop**).

### 1.2 Excel-Datenbank festlegen (Netzordner oder lokal)
Beim ersten Start erscheint oben rechts **„Einrichtungsmodus“**. Unten in der Fußzeile unter **„Gemeinsame Excel:“** wird der Speicherort der Daten eingetragen:

- **Option A – Gemeinsamer Netzordner (Standard für Teams):**
  1. Die IT/Teamleitung stellt einen Ordner bereit, in dem **alle Lotsen und die Teamleitung** die Berechtigung **„Ändern“** (Lesen, Schreiben, Anlegen, Löschen) haben – z. B.:
     `\\server\freigabe\Verfahrenslotsen\Datenerfassung_VL_Export.xlsx`
     *(Ein UNC-Pfad mit `\\server\...` ist zuverlässiger als ein Laufwerksbuchstabe wie `Z:\`.)*
  2. Diesen Pfad unten in **„Gemeinsame Excel:“** eintragen und **„Jetzt abgleichen“** klicken.
  3. Die App legt die Excel-Datei automatisch an. Danach leuchtet die Statuszeile **grün: „Excel abgeglichen um …“**.
- **Option B – Lokaler Einzel-PC (nur für einen Arbeitsplatz):**
  1. Unten auf **„Einzel-PC Standard“** klicken.
  2. Die App verwendet automatisch:
     `Dokumente\Verfahrenslotsen\Datenerfassung_VL_Export.xlsx`
  3. Auf **„Jetzt abgleichen“** klicken, bis der Status **grün** wird.

> Der funktionierende Pfad wird automatisch pro PC unter `%APPDATA%\Verfahrenslotsen\config.json` gespeichert.

### 1.3 Admin-Passwort ändern & Benutzerrechte vergeben
1. Oben den Reiter **„Rechteverwaltung“** öffnen.
2. Mit dem Startpasswort **`admin123`** auf **„Entsperren“** klicken.
3. **Sofort ein eigenes Passwort setzen:** unten bei **„Neues Admin-Passwort:“** eingeben → **„Passwort setzen“**.
4. **Zuerst sich selbst eintragen** (in der Zeile *„Admin Leitung“*):
   - **Anzeigename** ändern (z. B. `Teamleitung Muster`)
   - **Windows-Kennung** eintragen (Teil nach dem `\`, z. B. `m.muster` – Groß-/Kleinschreibung ist egal)
   - Rolle: **Teamleitung**
5. **Lotsen anlegen / anpassen** (1 bis 8 Lotsen möglich):
   - Vorhandene Zeile *„Lotse A“* anpassen oder über **„+ Person anlegen“** weitere Personen hinzufügen.
   - Je Person eintragen: **Anzeigename**, **Windows-Kennung**, Rolle **Lotse**.
   - Einzelrechte über die Häkchen festlegen:
     - **Fälle pflegen** – neue Fälle anlegen und Falldaten/Leistungsgruppen bearbeiten
     - **CRM-Kontakte** – Kontakte, Vermerke und Dokumente erfassen
     - **Rechte verwalten** – Zugriff auf die Rechteverwaltung (normalerweise nur Teamleitung)
6. **Hinweis zu Windows-Kennungen:** Jeder Lotse findet seine Kennung über `Windows-Taste + R` → `cmd` → `whoami` (z. B. `DOMAENE\v.nachname` → einzutragen ist `v.nachname`). Alternativ zeigt `eVlo.exe` beim ersten Start eines noch nicht eingetragenen Lotsen die Kennung direkt im Bildschirm **„Kein Zugriff“** an.
7. Kurz **„Jetzt abgleichen“** klicken (Status grün). Danach kann `eVlo.exe` an die Lotsen verteilt werden.

> **Wichtig:** Wenn Sie sich versehentlich aussperren, können Sie im Bildschirm **„Kein Zugriff“** über den **„Notzugang für die Teamleitung“** mit dem Admin-Passwort wieder hinein.

---

## Teil 2 – Installation und Start für Lotsen

### Schritt 1: `eVlo.exe` herunterladen
1. Die von der Teamleitung bereitgestellte **`eVlo.exe`** herunterladen.
2. In einen **lokalen Ordner** auf dem eigenen PC kopieren, z. B.:
   `C:\Users\<IhrName>\AppData\Local\Verfahrenslotsen\eVlo.exe`
   *(Bitte **nicht** direkt aus dem Download-Ordner oder vom Netzlaufwerk starten.)*
3. *Optional:* Verknüpfung auf dem Desktop anlegen (Rechtsklick → **Senden an** → **Desktop**).

### Schritt 2: Erster Start & SmartScreen-Hinweis
1. `eVlo.exe` per Doppelklick starten.
2. Falls Windows SmartScreen bei einer neuen oder unsignierten Testversion warnt:
   - **Weitere Informationen** → **Trotzdem ausführen** klicken.
   - *(Hinweis: Offizielle Releases sind digital signiert; Vorabversionen sind ggf. unsigniert und nur zum Testen gedacht.)*

### Schritt 3: Anmeldung über das Windows-Konto
Es gibt **kein eigenes Lotsen-Passwort** – die App erkennt Sie automatisch über Windows:

- **Fall A – Ihre Windows-Kennung wurde bereits eingetragen:**
  Die App öffnet direkt und zeigt oben rechts Ihren Namen mit Rolle **(Lotse)**. Sie können sofort arbeiten.
- **Fall B – Es erscheint „Kein Zugriff“:**
  Merken oder kopieren Sie die dort angezeigte Windows-Kennung und geben Sie diese an die Teamleitung weiter. Sobald die Teamleitung Ihre Kennung in der Rechteverwaltung eingetragen und abgeglichen hat, öffnet sich die App nach ca. **15 Sekunden automatisch** (ohne Neustart).

### Schritt 4: Verbindung zur Excel-Datei prüfen
Unten in der Statuszeile sehen Sie den aktuellen Zustand:

| Farbe | Meldung | Bedeutung |
|---|---|---|
| **Grün** | `Excel abgeglichen um …` | Alles bereit – Änderungen werden automatisch gespeichert. |
| **Gelb** | `Änderungen werden in die Excel übertragen…` | Kurze Zwischenphase (ca. 3 Sekunden nach einer Änderung). |
| **Rot** | `Excel nicht erreichbar: …` | Netzlaufwerk/VPN prüfen oder Pfad von der Teamleitung eintragen lassen (App versucht es alle 10 s erneut). |
| **Rot** | `Keine Schreibrechte für Ihr Windows-Konto …` | Ihnen fehlt das Recht **„Ändern“** auf dem Netzordner – bitte Teamleitung/IT kontaktieren. **Änderungen werden solange nicht gespeichert.** |

> **Hinweis für Lotsen beim ersten Start:** Das Feld **„Gemeinsame Excel:“** ist nur für die Teamleitung sichtbar. Falls bei einem Lotsen noch ein falscher oder lokaler Standardpfad hinterlegt ist, trägt die Teamleitung den gemeinsamen Netzpfad einmalig auf diesem PC ein (oder verteilt die vorbereitete `%APPDATA%\Verfahrenslotsen\config.json`).

---

## Teil 3 – Kurze Einführung für den Alltag

- **Fälle & Sichtbarkeit:**
  - Alle angemeldeten Personen sehen die **Fallübersicht**.
  - **Lotsen** können nur ihre **eigenen Fälle** per Doppelklick öffnen und bearbeiten.
  - Die **Teamleitung** kann **alle Fälle** öffnen, bearbeiten und bei Bedarf einen anderen **zuständigen Lotsen** zuweisen.
- **Neuen Fall anlegen:**
  Im Reiter **„Fälle & CRM“** den Bereich **„Neuen Fall anlegen“** aufklappen → **„Frei“** schlägt das nächste freie Aktenzeichen vor → **„+ Fall anlegen“**.
- **Kontakte & Dokumente:**
  Doppelklick auf einen eigenen Fall öffnet das Fenster *„Dokumentation & Kontakte“*. Über **„Datei wählen“** können Dateien (z. B. Schweigepflichtsentbindungen) angehängt werden – sie werden in den lokalen Fallordner `Verfahrenslotsen\<Familienname>\` neben `eVlo.exe` kopiert.
- **Einzel-Excel-Export:**
  Im Fallfenster speichert **„Als Excel exportieren“** ausschließlich diesen einen Fall und dessen Kontakte in `Verfahrenslotsen\<Familienname>\` (ohne fremde Fälle, Benutzerliste oder `_Sync`-Blatt).
- **Wichtig zur gemeinsamen Excel-Datei:**
  - Die Excel-Datei **nicht direkt in Excel bearbeiten** – Änderungen werden beim nächsten Abgleich überschrieben.
  - Zum **Lesen/Auswerten** darf sie geöffnet werden; schließen Sie sie danach wieder, damit die App weiter speichern kann.
  - Das versteckte Blatt **`_Sync`** darf **niemals verändert oder gelöscht** werden.
- **Lokale Sicherung:**
  Über **„JSON speichern“** in der Fußzeile können Berechtigte jederzeit eine zusätzliche lokale Kopie erstellen.

---

## Teil 4 – Kurz-Check bei Problemen

| Problem | Lösung |
|---|---|
| `Kein Zugriff` | Angezeigte Windows-Kennung an die Teamleitung senden; nach Eintragung ~15 s warten. |
| `Excel nicht erreichbar` | Netzlaufwerk/VPN prüfen, dann **„Jetzt abgleichen“** klicken. |
| `Keine Schreibrechte` | IT/Teamleitung um Ordnerrecht **„Ändern“** bitten. |
| `Excel wird gerade von einem anderen Nutzer gespeichert` | Kurz warten (ein anderer PC speichert). Hängende `.lock`-Dateien werden nach 60 s automatisch ignoriert. |
| `Die Datei enthält kein Blatt „_Sync“` | Es wurde eine falsche/alte Excel-Datei gewählt. Teamleitung informieren (die App überschreibt fremde Dateien bewusst nicht). |
| App zeigt falsche Datei / Einzel-PC statt Team-Ordner | Teamleitung korrigiert den Pfad in der Fußzeile (wird in `%APPDATA%\Verfahrenslotsen\config.json` gespeichert). |

*(Ausführliche technische Hinweise für Teamleitung und IT finden sich in [INSTALLATION.md](INSTALLATION.md).)*
