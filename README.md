# obs-rust-page

**Rust Browser** ist eine native OBS-Videoquelle mit Servo 0.9.0. In OBS unter **Quellen → + → Rust Browser** eine URL eintragen oder eine lokale HTML-Datei auswählen. Rechtsklick → **Interagieren** leitet Eingaben weiter. Der Renderer startet automatisch. Die bisherige Quelle „Browser“ und bestehende Szenen bleiben unverändert.

**Stand des Prototyps** · Unter Linux mit libobs 32.2.2, X11 und Mesa llvmpipe getestet. CPU-Transfer ist Standard. Der experimentelle Windows-Pfad mit D3D11 braucht noch einen nativen Build- und Hardwaretest. Audio, Video und vollständige OBS-JavaScript-Steuerung fehlen. Für einen produktiven Wechsel gibt es noch keinen belastbaren Performancevergleich.

## Installation

OBS beenden. Beide Dateien immer aus demselben Build installieren. Eine alte Version zuvor sichern.

### Windows 11 x64 und Portable Mode

Im Repository steht ein manuell auslösbarer GitHub-Actions-Workflow **Build portable Windows plugin** bereit. Er soll das ZIP als Artefakt ausgeben. Der Workflow ist hier noch nicht gelaufen. Alternativ lokal mit Visual Studio 2026, C++ x64, Windows SDK 10.0.26100.0, ATL, CMake mit VS-2026-Unterstützung, LLVM/Clang, Python, Git und Rust/MSVC 1.92 bauen. Für abweichende SDK-Versionen das passende OBS-Buildverzeichnis angeben.

In Developer PowerShell im Projektordner ausführen. Der Klon ist nur das SDK für den Build.

```powershell
git clone --branch 32.2.2 --depth 1 https://github.com/obsproject/obs-studio.git ../obs-sdk
Push-Location ../obs-sdk
cmake --preset windows-x64 -DENABLE_FRONTEND=OFF -DENABLE_PLUGINS=OFF -DENABLE_SCRIPTING=OFF -DENABLE_BROWSER=OFF
cmake --build build_x64 --config Release --target libobs
Pop-Location
./scripts/windows.ps1 -ObsSource ../obs-sdk
```

Den Inhalt von `target/obs-rust-page-win64.zip` in den OBS-Stammordner kopieren. Für den portablen Betrieb dieselbe portable OBS-Installation starten.

```text
obs-plugins/64bit/obs-rust-page.dll
data/obs-plugins/obs-rust-page/rust-page-renderer.exe
```

Die Datei `obs-browser-page.exe` gehört zur CEF-Quelle. Sie darf weder entfernt noch umbenannt werden.

### Linux x86_64

Erforderlich sind Rust 1.92, C/C++, pkg-config, CMake, Clang/libclang, die Servo-Buildabhängigkeiten und libobs 32.2.2 mit Entwicklungsdateien und SIMDe. Für die X11-Tests sind zusätzlich X11-Header, Xvfb und xauth nötig. Die Debian-13-Standardpakete für OBS 30 erfüllen diese Versionsvorgabe nicht. In der Cloud zuerst `. /workspace/rust-page-env.sh` laden.

```bash
pkg-config --modversion libobs
scripts/linux.sh release
```

Das Archiv `target/obs-rust-page-linux-x86_64.tar.gz` in den persönlichen Plugin-Ordner entpacken. Der Standard bei einer regulären Linux-Installation ist `~/.config/obs-studio/plugins/`. Die endgültigen relativen Pfade sind `obs-rust-page/bin/64bit/obs-rust-page.so` und `obs-rust-page/data/rust-page-renderer`. Ausführungsrecht des Renderers erhalten. Flatpak und Wayland sind ungetestet. Mit `scripts/linux.sh debug` entsteht am gleichen Ort ein Entwicklungspaket.

## Einstellungen und Datenschutz

- Die URL darf HTTP oder HTTPS verwenden. Für lokale Inhalte einen eigenen Ordner mit HTML und zugehörigen Assets auswählen. Nur vertrauenswürdige lokale Overlays einsetzen. Die Ordnerprüfung im Embedder ersetzt keine Betriebssystem-Sandbox.
- Standardmäßig sind Transparenz, maximal 60 FPS passend zur OBS-Bildrate, Rendering bei Änderungen und Pausieren bei Unsichtbarkeit aktiv. Die CSS-Vorgabe setzt den Seitenhintergrund transparent, Seitenränder auf null und blendet Scrollbalken aus. CSS kann das Layout beliebiger Webseiten beeinflussen.
- Sichtbarkeit gilt auch für die OBS-Vorschau. Pausieren lässt die Seite geladen. Entladen beendet die WebView einschließlich ihres JavaScripts und ihrer Verbindungen. Beim nächsten Anzeigen wird die Seite neu geladen.
- Kompatible Quellen teilen ein Profil. Für getrennte Anmeldungen **Isoliertes Profil** wählen. Änderungen an User-Agent, Speicheroptionen oder Software-Kontext können einen Profilwechsel auslösen. Cache- und Cookie-Aktionen betreffen das ganze aktuelle Profil.
- Dauerhafte Daten sind opt-in. Profile und temporäre Sitzungen liegen unter dem von OBS gelieferten Modul-Konfigurationspfad. Nach normalem Beenden werden temporäre Sitzungen entfernt. Bei einem harten OBS-Abbruch können Reste verbleiben. URLs sind im Eingabefeld maskiert, können aber in Szenendateien stehen. Profile können Cookies und Authentifizierungsdaten im Klartext enthalten. Sicherungen vertraulich behandeln. Absolute Pfade zu lokalen HTML-Dateien nach einem Umzug prüfen.
- Der optionale JS-Zugriff meldet Sichtbarkeit und Aktivität. Er erteilt keine Steuerrechte. Es gibt keinen Twitch-Login im Plugin.
- Über **Diagnose** im OBS-Protokoll den tatsächlich benutzten Transfer prüfen. Bei leerem Bild zuerst den Datenordner, den Renderer, die Adresse und unter Linux den freien Platz in `/dev/shm` prüfen.

## Entwicklung

```bash
cargo build --locked --workspace
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
xvfb-run -a scripts/smoke.sh
TEST_SOFTWARE=1 xvfb-run -a scripts/smoke.sh
```

Der Smoke-Test startet echtes libobs und prüft das geladene Modul einschließlich Pixelwerten. Kein laufendes OBS erforderlich. Weitere Hinweise in [Analyse und Architektur](docs/ARCHITEKTUR.md), [Kompatibilität](docs/KOMPATIBILITAET.md) und [Messprotokoll](docs/TESTS.md).
