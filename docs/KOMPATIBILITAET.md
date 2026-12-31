# Kompatibilität des Prototyps

Die Webtests liefen unter Debian 13 x86_64 mit X11/Xvfb, Mesa llvmpipe und Servo 0.9.0. „Geprüft“ bezeichnet die genannte Einzelprobe. Es ist keine Aussage über vollständige Standardkonformität.

| Bereich | Ergebnis |
| --- | --- |
| OBS 32.2.2 | Modul geladen, zwei Quellen erstellt, Eigenschaften, Breite, Höhe, Vorschau, Aktivierung, Entladen, Wiederanzeigen, Änderung der Breite und Zerstörung mit libobs geprüft |
| Windows 11 / MSVC | Nativ mit MSVC gebaut, Shared Memory getestet, entpackte DLL mit OBS 32.2.2 geladen und Renderer mit leerer Eingabe gestartet. Audiobackend separat ohne Grafikfenster geprüft. Browser mit OBS-Tonausgabe, Portable-Profile und D3D11 auf Windows 11 offen |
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
| HTML Audio und Web Audio | Getrennte Stereotests mit `new Audio()`, `decodeAudioData` und `AudioBufferSourceNode`. Ausgabe in libobs mit 44,1 und 48 kHz getestet. Anbieter, komplexe Effekte und dauerhafte A/V-Synchronität offen |
| WAV, MP3, Ogg/Vorbis, FLAC, M4A/AAC | Kurze, lokal per HTTP geladene Stereodateien über beide Pfade auf Linux getestet. Andere Container oder Profile desselben Codecs können abweichen |
| WebM, VP9, Opus | Eingebettete Stereospur, transparente Bildhälfte und Farbwechsel in der Linux-OBS-Ausgabe geprüft |
| MP4, H.264, AAC | Eingebettete Stereospur und Farbwechsel in der Linux-OBS-Ausgabe geprüft |
| VP8, AV1, HEVC | WebM mit VP8/Vorbis im Linux-Renderer geprüft. AV1 und HEVC werden abgewiesen. Keine hardwarebeschleunigte Videodekodierung |

## Windows-Grafiktreiber

Die WGL-Implementierung von Surfman 0.14 verwendet für den [Software-Adapter](https://docs.rs/crate/surfman/0.14.0/source/src/wgl/connection.rs) den energiesparenden Adapter. Beim [Erstellen des Geräts](https://docs.rs/crate/surfman/0.14.0/source/src/wgl/device.rs) braucht sie `WGL_NV_DX_interop` und ein D3D11-Hardwaregerät. Der CPU-Transfer des Plugins betrifft nur die Weitergabe des fertigen Bilds an OBS. Er ersetzt diese Treibervoraussetzungen für den Browser nicht.

## Medienentscheidung

Der Renderer verwendet ein eigenes [ServoMedia-Backend](https://docs.rs/servo-media/0.9.0/servo_media/trait.Backend.html). [Symphonia](https://docs.rs/symphonia/0.5.5/symphonia/) dekodiert kurze Audiodateien. Der zusätzliche FFmpeg-Adapter dekodiert WebM und MP4 mit Ton sowie Audiospuren in unterstützten Containern. Der Renderer öffnet kein Audiogerät. Stummschaltung, Spurwahl, Lautstärke und Monitoring übernimmt OBS.

Ein Clip muss vollständig vorliegen, darf höchstens 16 MiB Eingabedaten und 120 Sekunden mit maximal 5,76 Millionen Sampleframes bei 48 kHz enthalten. Der Adapter begrenzt Bilder auf 2.073.600 Pixel und 4096 je Achse, mit maximal 16.384 Videopaketen und 32.768 Paketen insgesamt. Er verwendet die ausgewählte Audio- und Videospur und mischt Ton auf Stereo. Die Grenzen gelten je Clip. Mehrere gleichzeitig geöffnete Videos können viel Speicher belegen. Für lange Dateien, Medienstreams, MediaStream und DRM ist dieser Pfad ungeeignet. `createMediaElementSource`, das Kombinieren mehrerer Audiokontexte, stark abweichende Abspielraten und der Umgang mit langen Pausen benötigen weitere Kompatibilitätstests.
