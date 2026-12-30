# obs-rust-page

**Rust Browser** ist eine native OBS-Quelle mit Servo 0.9.0. In OBS unter **Quellen → + → Rust Browser** eine URL eintragen oder eine lokale HTML-Datei auswählen. Rechtsklick → **Interagieren** leitet Eingaben weiter. Der Renderer startet automatisch. Die bisherige Quelle „Browser“ und bestehende Szenen bleiben unverändert.

**Stand des Prototyps** · Unter Linux mit libobs 32.2.2, X11 und Mesa llvmpipe getestet. CPU-Transfer ist Standard. Unter Windows wurden die DLL mit den OBS-Bibliotheken geladen und der Renderer gestartet. Das Bild in OBS unter Windows und der experimentelle D3D11-Pfad sind noch ungeprüft. Version 0.2 gibt kurze Alert-Töne optional an den OBS-Mixer aus. Video und vollständige OBS-JavaScript-Steuerung fehlen. Für einen produktiven Wechsel gibt es noch keinen belastbaren Performancevergleich.

## Download und Installation

Fertige Pakete sind für berechtigte Konten in [GitHub Releases](https://github.com/ChiroxTreichel/obs-rust-page/releases) unter **Assets** zu finden. Entwürfe sehen nur angemeldete Personen mit Schreibzugriff. **Code → Download ZIP** enthält ausschließlich den Quellcode. Für die fertigen Pakete werden weder Rust noch Visual Studio benötigt.

Vor der Installation OBS schließen und eine vorhandene Plugin-Version sichern. Immer Modul und Renderer aus demselben Paket verwenden.

### Windows 11 x64 und Portable Mode

**`obs-rust-page-win64.zip`** entpacken. Die Ordner `obs-plugins` und `data` mit dem OBS-Stammordner zusammenführen. Dort liegt auch der Unterordner `bin`. Bei einer Standardinstallation ist das meist `C:\Program Files\obs-studio`, bei Portable OBS der entpackte OBS-Ordner. Die beiden Dateien müssen anschließend hier liegen.

```text
obs-plugins/64bit/obs-rust-page.dll
data/obs-plugins/obs-rust-page/rust-page-renderer.exe
```

Die Windows-Alpha ist unsigniert. Falls Windows eine fehlende Datei wie `VCRUNTIME140_1.dll` meldet, das [Microsoft Visual C++ Redistributable x64](https://aka.ms/vs/17/release/vc_redist.x64.exe) installieren. Die Datei `obs-browser-page.exe` gehört zur CEF-Quelle. Sie darf weder entfernt noch umbenannt werden.

Die Windows-Version braucht einen Grafiktreiber mit `WGL_NV_DX_interop`. Das gilt bei Servo 0.9 auch für den Software-Kontext. Wenn Version 0.1 bereits ein Bild liefert, für den ersten Test denselben Grafikmodus verwenden. [Details zum Windows-Test](docs/TESTS.md)

### Linux x86_64

**`obs-rust-page-linux-x86_64.tar.gz`** herunterladen. Bei einer nativen OBS-Installation im Downloadverzeichnis ausführen.

```bash
plugins="${XDG_CONFIG_HOME:-$HOME/.config}/obs-studio/plugins"
mkdir -p "$plugins"
tar -xzf obs-rust-page-linux-x86_64.tar.gz -C "$plugins"
```

Im persönlichen Plugin-Verzeichnis liegen anschließend `obs-rust-page/bin/64bit/obs-rust-page.so` und `obs-rust-page/data/rust-page-renderer`. Das Ausführungsrecht des Renderers erhalten. Flatpak und Wayland sind ungetestet.

## Alert-Ton ab Version 0.2

In den Eigenschaften der Quelle **Audio über OBS steuern** aktivieren. Für bestehende und neue Quellen ist die Option zunächst aus. Bei aktivierter Option verwendet jede Audioquelle einen eigenen Prozess und ein eigenes Profil. Das erfordert mehr Speicher und eventuell eine erneute Anmeldung. Stumme Overlays können weiterhin einen Renderer teilen.

Unter **Erweiterte Audioeigenschaften** die verwendete Stream- oder Aufnahmespur prüfen. Alte Quellen können mit **null Spuren** gespeichert sein. Das Plugin ändert vorhandene Spurzuweisungen und Stummschaltungen nicht. Nur die aktive Programmausgabe liefert Ton. Zum Mithören zusätzlich das OBS-Monitoring konfigurieren.

Kurze WAV-, MP3-, Ogg/Vorbis-, FLAC- und M4A/AAC-Testdateien wurden unter Linux wiedergegeben. Der Renderer lädt jeden Clip vollständig. Pro Clip gelten maximal 16 MiB Eingabedaten, 120 Sekunden und 5,76 Millionen Sampleframes. WebM, Opus, Video und Livestreams werden nicht unterstützt. [Anleitung zum Umstieg, Test-Alert und Einstellungszuordnung](docs/UMSTIEG.md)

## Einstellungen und Datenschutz

- Die URL darf HTTP oder HTTPS verwenden. Für lokale Inhalte einen eigenen Ordner mit HTML und zugehörigen Assets auswählen. Nur vertrauenswürdige lokale Overlays einsetzen. Die Ordnerprüfung im Embedder ersetzt keine Betriebssystem-Sandbox.
- Standardmäßig sind Transparenz, maximal 60 FPS passend zur OBS-Bildrate, Rendering bei Änderungen und Pausieren bei Unsichtbarkeit aktiv. Die CSS-Vorgabe setzt den Seitenhintergrund transparent, Seitenränder auf null und blendet Scrollbalken aus. CSS kann das Layout beliebiger Webseiten beeinflussen.
- Sichtbarkeit gilt auch für die OBS-Vorschau. Pausieren lässt die Seite geladen. Entladen beendet die WebView einschließlich ihres JavaScripts und ihrer Verbindungen. Beim nächsten Anzeigen wird die Seite neu geladen.
- Kompatible Quellen teilen ein Profil. Für getrennte Anmeldungen **Isoliertes Profil** wählen. Änderungen an User-Agent, Speicheroptionen oder Software-Kontext können einen Profilwechsel auslösen. Cache- und Cookie-Aktionen betreffen das ganze aktuelle Profil.
- Dauerhafte Daten sind opt-in. Profile und temporäre Sitzungen liegen unter dem von OBS gelieferten Modul-Konfigurationspfad. Nach normalem Beenden werden temporäre Sitzungen entfernt. Bei einem harten OBS-Abbruch können Reste verbleiben. URLs sind im Eingabefeld maskiert, können aber in Szenendateien stehen. Profile können Cookies und Authentifizierungsdaten im Klartext enthalten. Sicherungen vertraulich behandeln. Absolute Pfade zu lokalen HTML-Dateien nach einem Umzug prüfen.
- Der optionale JS-Zugriff meldet Sichtbarkeit und Aktivität. Er erteilt keine Steuerrechte. Es gibt keinen Twitch-Login im Plugin.
- Über **Diagnose** im OBS-Protokoll den tatsächlich benutzten Transfer prüfen. Bei leerem Bild zuerst den Datenordner, den Renderer, die Adresse und unter Linux den freien Platz in `/dev/shm` prüfen.

## Entwicklung

### Pakete für einen Release-Entwurf

Der Workflow [Build OBS plugin for a release draft](.github/workflows/windows.yml) erstellt ein Paket pro manuellem Lauf. Er erwartet die Plattform und die numerische ID eines bereits angelegten Release-Entwurfs im Repository. Die ID steht in der GitHub-API unter `repos/{owner}/{repo}/releases`. Der Workflow prüft den Entwurfsstatus vor dem Hochladen. Er veröffentlicht den Entwurf nicht und erzeugt keine separaten Actions-Artefakte. Gleichnamige Dateien werden nicht überschrieben.

### Lokal bauen

Unter Windows mit Visual Studio 2022, C++ x64, Windows SDK, CMake, LLVM/Clang, Python, Git und Rust/MSVC 1.92 in PowerShell im Projektordner ausführen. Die SDK-Vorbereitung lädt den OBS-Quellcode und die offizielle Windows-Version 32.2.2, prüft Commit und SHA-256 und erzeugt die Importbibliothek aus den Exporten von `obs.dll`. Als Ziel ein neues temporäres Verzeichnis verwenden.

```powershell
$sdk = Join-Path $env:TEMP ("rust-page-" + [guid]::NewGuid())
./scripts/obs-sdk.ps1 -Root $sdk
./scripts/windows.ps1 -ObsSource "$sdk/obs"
```

Unter Linux sind Python 3.8 oder neuer, Rust 1.92, C/C++, pkg-config, CMake, Clang/libclang, die Servo-Buildabhängigkeiten und libobs 32.2.2 mit Entwicklungsdateien und SIMDe erforderlich. Für X11-Tests zusätzlich X11-Header, Xvfb und xauth installieren. In der eingerichteten Cloud zuerst `. /workspace/rust-page-env.sh` laden.

```bash
pkg-config --modversion libobs
scripts/linux.sh release
```

Beide Skripte legen die Pakete in `target/` ab. [prepare-servo.py](scripts/prepare-servo.py) korrigiert die Wiedergabebereitschaft beim erneuten Abspielen desselben HTML-Audioelements in einer lokalen Kopie von [servo-script 0.9.0](https://crates.io/crates/servo-script/0.9.0) unter [MPL 2.0](https://mozilla.org/MPL/2.0/). Die Cargo-Registry bleibt unverändert. Ein direktes `cargo build` ohne `--config scripts/servo.toml` verwendet Servo ohne diese Korrektur. Der CI-Build verwendet das Release-Profil mit Optimierungsstufe 1 und 64 Codegen-Units.

### Tests

```bash
scripts/linux.sh debug
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
xvfb-run -a scripts/smoke.sh
TEST_SOFTWARE=1 xvfb-run -a scripts/smoke.sh
```

Der Smoke-Test startet echtes libobs und prüft das geladene Modul einschließlich Pixelwerten. Kein laufendes OBS erforderlich. Weitere Hinweise in [Analyse und Architektur](docs/ARCHITEKTUR.md), [Kompatibilität](docs/KOMPATIBILITAET.md) und [Messprotokoll](docs/TESTS.md).
