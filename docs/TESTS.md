# Tests und Messergebnisse

## Linux mit libobs

`scripts/smoke.sh` lädt das kompilierte Plugin mit obs_open_module und obs_init_module, richtet eine echte OpenGL-Ausgabe ein und liest die Testtextur über eine Staging Surface zurück. Diese zusätzliche Messkopie gehört nur zum Test. Erwartete Werte aus tests/pages/probe.html bei 256 × 128 waren oben RGBA (128, 0, 0, 128), unten Alpha 0. Ein Linksklick auf A ergab Grün, die Taste „ö“ Blau. B blieb rot. Nach Entladen und Anzeigen war A wieder rot. Neue Breite 320 und CSS-Override ergaben Blau. Beide GL-Kontextvarianten bestanden. Das als Plugin-Verzeichnis verpackte Debug-Modul wurde ebenfalls mit seinem beiliegenden Renderer geladen.

## Alert-Ton ab Version 0.2

`tests/pages/audio.html` erzeugt drei kurze Prüfimpulse. Links spielt dasselbe HTML-Audioelement nach dem ersten `ended`-Ereignis erneut über `play()` ab. Rechts folgt ein Impuls aus einem Web-Audio-Kontext mit `decodeAudioData`. Im Linux-Test verbindet `tests/smoke.c` die Quelle mit der Programmausgabe. Der Test misst die Eingangsdaten an der Quelle und die tatsächliche OBS-Ausgabe auf zwei Spuren. Nur die gewählte Spur darf Audio führen. Nach dem Wechsel von Spur 1 auf Spur 2 prüft der Test Stummschaltung, halbe und volle lineare Verstärkung anhand der Spitzenpegel beider Ausgaben. Bei erneutem Laden mit der Spurenmaske 0 müssen am Eingang wieder beide Kanäle ankommen, während die Ausgabe stumm bleibt. Die zweite Quelle muss durchgehend stumm bleiben.

Bei den lokalen Release-Tests mit libobs 32.2.2 bestanden beide Konfigurationen, OpenGL mit 48 kHz und Software-Kontext mit 44,1 kHz. Die Tests stellen keine Verbindung zu einem echten Streamingdienst her.

```bash
xvfb-run -a python3 tests/audio.py target/release/rust-page-renderer
PYTHONDONTWRITEBYTECODE=1 xvfb-run -a python3 tests/audio_formats.py target/release/rust-page-renderer
```

Der zweite Test braucht FFmpeg zum Erzeugen temporärer Testdateien. Er prüft beide Audiopfade für WAV, MP3, Ogg/Vorbis, FLAC und M4A/AAC über einen lokalen HTTP-Server. Er misst die Pakete vor der Übergabe an das Plugin. FFmpeg wird für den Betrieb des Plugins nicht benötigt.

## Installationspakete 0.2.0 Alpha 1

Das [Linux-Paket aus Commit 2e53f37](https://github.com/ChiroxTreichel/obs-rust-page/actions/runs/52822997109) hat den automatischen Test unter Ubuntu 24.04 bestanden. Nach dem Download erfolgte ein zweiter Test in einem Verzeichnis mit Leerzeichen unter Debian 13 mit libobs 32.2.2. Beide Grafikmodi und alle fünf Testformate bestanden. Die Rohdaten der OBS-Ausgabe ergaben folgende absolute Spitzenwerte auf Spur 2. Spur 1 blieb nach dem Wechsel auf Spur 2 stumm.

| Ausgabekonfiguration | Stummgeschaltet | Halbe Verstärkung | Volle Verstärkung | Keine Spur zugewiesen |
| --- | ---: | ---: | ---: | ---: |
| OpenGL, 48 kHz | 0 | 0,08390 | 0,16781 | 0 |
| Software-Kontext, 44,1 kHz | 0 | 0,08368 | 0,16737 | 0 |

Das [Windows-Paket aus Commit d66f581](https://github.com/ChiroxTreichel/obs-rust-page/actions/runs/52827639233) wurde mit MSVC für x64 gebaut. Der Test lud die entpackte DLL mit OBS 32.2.2, prüfte die Modulversion und startete den Renderer mit leerer Eingabe. In einem separaten Test dekodierte der HTML-Player ein WAV-Signal links und mischte es mit einem Web-Audio-Block rechts. Die Prüfung umfasst die Kanaltrennung, das Paketformat und das erneute Abspielen nach dem Zurücksetzen. Die heruntergeladene DLL importiert `obs_source_output_audio` und `obs_source_set_audio_active`.

Der erste Windows-Versuch mit der HTML-Seite lief in ein Zeitlimit. Die nachfolgende Treiberprüfung ergab OpenGL 1.1.0 ohne `WGL_NV_DX_interop`. Der Build-Rechner konnte damit keine Servo-WebView erstellen. Auf solchen Systemen meldet der Workflow die fehlende Voraussetzung und führt den unabhängigen Audiotest aus. Auf unterstützten Systemen bleibt der Test mit der HTML-Seite verpflichtend. Der vollständige Weg von der Seite bis zum OBS-Mixer unter Windows bleibt auf einem Desktop mit geeignetem Grafiktreiber zu prüfen. Dafür die [Anleitung zum Umstieg](UMSTIEG.md) verwenden.

## Installationspakete der ersten Alpha

- Linux x86_64. Der Ubuntu-24.04-Runner hat das entpackte Release-Archiv mit dem offiziellen OBS-Paket 32.2.2 in beiden Kontextvarianten geprüft. Dasselbe Archiv wurde nach dem Download unter Debian 13 mit libobs 32.2.2 in einem Pfad mit Leerzeichen erneut getestet. Beide Varianten bestanden.
- Windows x64. Der Windows-Server-2022-Runner hat die IPC-Tests ausgeführt, das ZIP in eine entpackte offizielle OBS-Distribution 32.2.2 extrahiert und die Plugin-DLL mit den OBS-Laufzeitbibliotheken geladen. Der Test prüft die Modulversion, den Namen und das Vorhandensein der Einstiegspunkte. Er startet den Renderer mit geschlossener Eingabe, um fehlende Laufzeitbibliotheken zu erkennen. Dabei werden weder das OBS-Frontend noch eine Webseite gestartet. Die Grafikabnahme auf Windows 11 bleibt offen.

## Renderer mit lokalen Testseiten

Nach `scripts/linux.sh debug` die Python-Pakete aus tests/requirements.txt in einer virtuellen Umgebung installieren. In der eingerichteten Cloud sind sie über `. /workspace/rust-page-env.sh` verfügbar.

```bash
python3 tests/serve.py
```

Der Server verwendet ausschließlich Loopback, Port 8951 für HTTP und 8952 für WebSocket. In einer zweiten Shell aus dem Repository ausführen.

```bash
cargo build --locked -p page-protocol --example live
xvfb-run -a python3 tests/scale.py
```

Das Beispiel startet pro Lauf einen echten Servo-Prozess. Die erste Seite setzt farbige Testfelder nach erfolgreichen Web-API-Aufrufen. Die zweite Seite animiert eine Transformation mit JavaScript. Alle weiteren Seiten sind statisch. Nach dem Aufwärmen liest der Test die Paint-Zähler über zwei Sekunden und prüft dann eine Sekunde Pause für die animierte View. Ohne Xvfb bei bestehendem Display einfach `python3 tests/scale.py` ausführen.

### Ein Durchlauf in der Cloud

Debug-Build, 256 × 128 pro View, maximal 10 FPS, Mesa llvmpipe, ein Rendererprozess, kein OBS-Compositor. Prozess-RSS und Threadzahl sind die jeweils höchsten beobachteten Werte in 100-ms-Stichproben inklusive Start. Der kurze Test überprüft Funktion und Skalierungsrisiken.

| Views mit erwarteter Ausgabe | RSS MiB | Threads | Paints animiert in 2 s | Weitere Paints statisch |
| --- | ---: | ---: | ---: | ---: |
| 1/1 | 252 | 52 | entfällt | 0 |
| 5/5 | 421 | 84 | 19 | 0 |
| 10/10 | 562 | 124 | 19 | 0 |
| 20/20 | 861 | 204 | 20 | 0 |
| 50/50 | 1768 | 444 | 20 | 0 |

Alle 16 Feature-Marker waren grün. Die große Threadzahl und der Speicherbedarf sind offene Optimierungsprobleme. Null Paints bedeuten weder null CPU-Last noch null Layoutarbeit. Die Werte sind kein Beleg für eine Einsparung gegenüber CEF.

## A/B-Protokoll für die Referenzmaschine

Nur in einer leeren Test-Szenensammlung ohne Livebetrieb ausführen. Das Skript wechselt die Programmszene, erstellt Testquellen und entfernt die Testszene anschließend. Nach einem Abbruch gegebenenfalls übrig gebliebene Testszenen prüfen. OBS-WebSocket auf lokalem Port 4455 aktivieren und das Passwort über die Umgebungsvariable OBS_WS_PASSWORD bereitstellen. In der Testinstanz Studio-Modus, Aufnahme und Stream deaktivieren. Nur eine OBS-Instanz verwenden. Die PID im Beispiel ersetzen.

```bash
python3 tests/benchmark.py 1234 browser_source static 5 --seconds 60 > cef.jsonl
python3 tests/benchmark.py 1234 obs_rust_page static 5 --seconds 60 > servo.jsonl
```

- Beide Quellentypen werden mit identischer Seite, 1280 × 720, 30 FPS und CSS getestet. OBS, Treiberversion, Ausgabeauflösung, OBS-FPS, Vorschau, Adapter und Hintergrundprogramme konstant halten. Vor jedem Lauf neu starten, kalte und warme Caches trennen, Reihenfolge abwechseln und mindestens drei Wiederholungen messen.
- Jeweils 1, 5, 10, 20 und 50 Quellen für static, alpha, css, js, canvas, webgl, svg, ws, chat, video, images, overlay, hidden, switch und churn. Die letzten drei Fälle verwenden die statische Seite und ändern Sichtbarkeit, Szene oder Quellbestand. Für switch eine leere Ausgangsszene und einen harten Schnitt wählen.
- Zehn Sekunden Aufwärmzeit. Pro Sekunde CPU in Prozent eines Kerns, RSS-Summe, Prozess- und Threadzahl im OBS-Prozessbaum sowie OBS-FPS, mittlere Renderzeit und globale Render-/Skip-Zähler. RSS-Summen können gemeinsame Seiten mehrfach zählen. nvidia-smi misst Auslastung und VRAM des gesamten Geräts 0. Ohne verfügbare Messung stehen dort null-Werte im JSON.
- Die Rust-Diagnose zählt Paints, überschriebene Frames, kumulierte Paint-Zeit und Ladezeit pro WebView sowie Übernahmen, Wiederverwendungen und Zeit bis zur ersten Übernahme pro OBS-Quelle. Zeiten in Mikrosekunden. Die erste Übernahme kann transparent sein. Für den ersten sichtbaren Frame sind zusätzliche zeitgestempelte Pixelmessungen nötig. OBS-Statistiken liefern keine äquivalenten CEF-internen Zähler oder vollständigen Frametime-Verteilungen.
- Fehlende oder anders dargestellte Inhalte als Kompatibilitätsfehler werten. Insbesondere das Video-Szenario darf in diesem Build keinen Performancegewinn begründen. Der A/B-Treiber wurde ohne laufendes OBS-Frontend nur aufrufseitig geprüft. Vergleichszahlen auf Windows 11 mit RTX 3060 und Langzeittests fehlen.

Für die Windows-Abnahme zusätzlich beide Transfermodi mit der Testseite gegen schwarze, weiße und farbige Hintergründe prüfen, im OBS-Protokoll backend=D3D11 bzw. backend=CPU-Transfer kontrollieren, den Renderer während des Betriebs beenden und Wiederanlauf prüfen. Danach Portable-Ordner bei beendetem OBS kopieren und Profile einschließlich der Einträge in LocalStorage und IndexedDB im zweiten Pfad testen.
