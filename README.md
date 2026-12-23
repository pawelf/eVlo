## eVlo
Fachanwendung für Verfahrenslotsen (§ 10b SGB VIII): Fallsteuerung, CRM-Kontaktdokumentation und Statistik.
Windows-Programm (Rust, egui). Die Daten liegen in einer gemeinsamen Excel-Datei
auf einem Netzlaufwerk, mehrere Lotsen und die Teamleitung arbeiten gleichzeitig damit.
Anmeldung über das Windows-Konto, Schreibrechte auf das Laufwerk kommen von Windows
Lotsen sehen und bearbeiten nur ihre eigenen Fälle, die Teamleitung sieht alle
1 bis 8 Lotsen, Verwaltung der Personen durch die Teamleitung
Einrichtung im Betrieb: Weitere Informationen findest du in der [Installationsanleitung](/docs/INSTALLATION_LOTSEN.md) und Linux-Tests.

<img width="1278" height="885" alt="image" src="https://github.com/user-attachments/assets/4c8cdf87-c56e-4a6a-9405-dd182b6f1880" />


# Bitte beachten!
Das Programm ist noch nicht auf einem Netzlaufwerk getestet. Für einen Produktiveinsatz in einer Stadtverwaltung muss zwingend der Datenschutzbeauftragte und ggfls. auch die Personalvertretung einbezogen werden. Sie können aber den Quellcode nutzen und das Programm weiterentwickeln.

Eine unsignierte Datei kann hier heruntergeladen werden: 👉 **[Download latest release for Windows](../../releases/latest)**

Windows wird diese als Sicherheitsrisiko darstellen. Später ist die Signierung mit Certum Open Source Code Signing  vorgesehen, 
damit diese Sicherheitsmeldungen unterbleiben.

