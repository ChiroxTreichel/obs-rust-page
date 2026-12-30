# Kompatibilität des Prototyps

Die Webtests liefen unter Debian 13 x86_64 mit X11/Xvfb, Mesa llvmpipe und Servo 0.9.0. „Geprüft“ bezeichnet die genannte Einzelprobe. Es ist keine Aussage über vollständige Standardkonformität.

| Bereich | Ergebnis |
| --- | --- |
| OBS 32.2.2 | Modul geladen, zwei Quellen erstellt, Eigenschaften, Breite, Höhe, Vorschau, Aktivierung, Entladen, Wiederanzeigen, Änderung der Breite und Zerstörung mit libobs geprüft |
| Windows 11 / MSVC | Nativ mit MSVC gebaut, Shared Memory getestet, entpackte DLL mit OBS 32.2.2 geladen und Renderer mit leerer Eingabe gestartet. Bildausgabe, Portable-Profile und D3D11 auf Windows 11 offen |
| Linux | Release-Archiv auf Ubuntu 24.04 und Debian 13 mit OpenGL-Offscreen und Software-Kontext über libobs geprüft. OBS-Desktop, Wayland und echte GPU offen |
| HTML, CSS, DOM, JavaScript | Lokales HTML, HTTP, DOM-Änderung per Klick und Tastatur sowie benutzerdefiniertes CSS geprüft |
| Grid, Flexbox, Variablen | Position der Grid-Testfelder, berechnetes display und CSS-Variable geprüft |
| Animation | requestAnimationFrame und laufende JS-Transformation mit Framezähler geprüft. CSS-Animation, Transition, SVG-Animation und komplexes Timing offen |
| Transparenz | Halbtransparentes Rot und vollständig transparente Pixel durch OBS geprüft. CSS opacity, Schatten, Antialiasing und Farbtreue über verschiedenen Hintergründen offen |
| PNG, SVG | Erfolgreiches Laden im Image-Element geprüft. Keine pixelgenaue Prüfung aller Alphakanäle |
| GIF, APNG, WebP, AVIF, Web Fonts | Kein eigener Decoder. Unterstützung durch den aktuellen Servo-Build ungeprüft |
| Canvas 2D | fillRect und Alpha-Rücklesen geprüft |
| WebGL | WebGL-1-Kontext angelegt. Shader, Langzeitbetrieb, WebGL 2 und GPU-Treiber offen |
| WebAssembly | Leeres gültiges Modul instanziiert |
| WebSocket, Fetch, JSON | Lokalen Alert empfangen, JSON dekodiert und HTTP-Abruf geprüft. EventSource, HTTPS/WSS und Reconnect gegen echte Dienste offen |
| LocalStorage, SessionStorage, Cookies | Schreiben und Lesen im selben Durchlauf geprüft |
| IndexedDB | In Servo explizit aktiviert, Öffnen und Schließen geprüft. Dauerhaftigkeit, Migration und komplexe Transaktionen offen |
| Interaktion | Linksklick, Fokusaufruf und Unicode-Keydown „ö“ mit sichtbarer Reaktion geprüft. Mausbewegung, weitere Tasten, Spezialtasten und Rad weitergeleitet. Doppelklick hängt von Servos Klickerkennung ab. IME und Zwischenablage fehlen |
| window.obsstudio | Optionales Objekt mit pluginVersion, getControlLevel, visible und active. Initialer Aktivwert geprüft. obsSourceVisibleChanged und obsSourceActiveChanged implementiert. Szenenlisten, Statusabfragen, Szenenwechsel, Aufnahme, Streamsteuerung und beliebige Frontend-Events fehlen |
| StreamElements, Streamlabs, Twitch Chat, EventSub, eigene Webhook-Backends | Keine fest verdrahteten Anbieter. Lokale Grundlagen geprüft. Keine Anmeldung oder End-to-End-Prüfung mit Live-Diensten |
| Medien | Der gewählte Servo-Build verwendet DummyBackend. Keine nutzbare HTML-Audio- oder Videowiedergabe, kein OBS-Audiomixer, Monitoring, A/V-Sync oder Hardware-Decoding |
| WAV, MP3, OGG, Opus, AAC, WebM, VP8, VP9, H.264, AV1 | Im aktuellen Backend keine Wiedergabe zugesichert. Die WebM-Testdatei enthält stummes VP9. Codec-Proben stehen aus |

## Medienentscheidung

[Servos Medieninitialisierung](https://docs.rs/crate/servo/0.9.0/source/servo.rs) sieht für Desktop das optionale Feature media-gstreamer vor. Unter Windows muss die Distribution passende Plugins bereitstellen. Container, Demuxer, Decoder, Lizenzbedingungen und tatsächlich genutzte Hardwarebeschleunigung sind pro Plattform zu prüfen. Das Aktivieren des Features allein stellt keine pro WebView getrennten Samples für OBS bereit. Die Originalquelle nutzt CEF-Audio-Callbacks. Für Servo braucht es einen Sample-Abgriff vor der Systemausgabe, eindeutige Quellzuordnung, Zeitstempel und Übergabe an obs_source_output_audio. Bis dahin meldet sich die Quelle ausschließlich als Videoquelle.
