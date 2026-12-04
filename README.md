# PureSport

Deine persönliche Sport-App in **Rust (Tauri v2)** — komplett ohne News, Artikel, Klickköder oder Werbung.
Läuft auf **PC** (Linux / Windows / macOS), **iPhone** (`.ipa` + Auto-Update über AltStore/SideStore `source.json`) und **Meta Quest** (`.apk` im 2D-Panel).

## Funktionen
- **Mein Tag:** Nur Live-Spiele, heutige Partien, nächste Spiele deiner Favoriten-Teams und das nächste Formel-1-Wochenende.
- **Fußball:** Bundesliga, 2. Bundesliga, 3. Liga, DFB-Pokal (OpenLigaDB) & Champions League (ESPN) inkl. Spielplänen, Live-Scores, Torschützen & Tabellen.
- **Formel 1:** Saisonkalender mit Session-Zeiten in deiner lokalen Zeitzone, Fahrer-WM, Konstrukteurs-WM & letztes Rennergebnis (Jolpica F1 API).
- **Erinnerungen:** Konfigurierbare Benachrichtigung vor Spiel-/Rennbeginn.

## Installation & Auto-Updates

### iPhone (`.ipa` + Auto-Update Source)
1. Pushe dieses Repo auf GitHub (`main`).
2. GitHub Actions (`.github/workflows/build-all.yml`) baut automatisch `PureSport.ipa` und aktualisiert `source.json`.
3. Füge die Raw-URL deiner `source.json` einmalig in **AltStore** oder **SideStore** hinzu:
   `https://raw.githubusercontent.com/<DEIN_USER>/PureSport/main/source.json`
4. Jede neue Version erscheint danach automatisch als Update in AltStore/SideStore.

### Meta Quest (`.apk`)
1. Lade `PureSport-quest.apk` aus den GitHub Releases (oder CI-Artifacts) herunter.
2. Installiere die APK via **SideQuest** oder `adb install PureSport-quest.apk`.
3. Starte **PureSport** unter *Unbekannte Quellen* als 2D-Fenster in Horizon OS.

### PC (Linux / Windows / macOS)
```bash
cargo install tauri-cli --version "^2"
cargo tauri dev
```
