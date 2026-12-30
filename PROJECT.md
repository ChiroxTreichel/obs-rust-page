# obs-rust-page

## Projektziel

Entwickle ein eigenständiges, leistungsoptimiertes OBS-Studio-Plugin namens `obs-rust-page` in Rust.

Das Plugin soll eine ressourcenschonende Alternative zur bestehenden OBS-Browserquelle und deren `obs-browser-page.exe` bereitstellen.

Das Hauptproblem der bisherigen Browserquelle ist der Ressourcenverbrauch beim Rendern von Webseiten, insbesondere bei mehreren gleichzeitig aktiven Browserquellen.

Ziel ist es, den CPU-, GPU- und Arbeitsspeicherverbrauch erheblich zu reduzieren und gleichzeitig bestehende HTML-, CSS- und JavaScript-basierte Stream-Overlays möglichst unverändert weiterverwenden zu können.

Die Rendering-Engine soll bevorzugt auf Servo basieren.

## 1. Grundlegende Anforderungen

- Programmiersprache Rust
- Eigenständiges natives OBS-Studio-Plugin
- Keine Abhängigkeit von Chromium
- Keine Abhängigkeit von CEF
- Keine Abhängigkeit von Electron
- Keine Abhängigkeit von WebView2
- Keine externen Browserinstallationen erforderlich
- Keine Bildschirm- oder Fensteraufnahme als Rendering-Verfahren
- Keine Auslagerung des Renderings auf einen anderen Rechner
- Keine erforderlichen Änderungen am OBS-Studio-Quellcode
- Keine erforderlichen Änderungen an bestehenden Webseiten
- Parallele Installation zur originalen Browserquelle
- Unterstützung des Portable Mode von OBS Studio

## 2. Zielplattform

Primäre Entwicklungsplattform

- Windows 11
- x86_64
- OBS Studio 32.2.2 oder kompatible neuere Version
- Direct3D 11
- NVIDIA RTX 3060 mit 12 GB VRAM als Referenzhardware

Die Architektur soll eine spätere Unterstützung von Linux und weiteren Grafik-Backends ermöglichen.

Die Windows-Unterstützung hat zunächst absolute Priorität.

## 3. Analyse vor der Implementierung

Analysiere zunächst den vorhandenen Projektstand und die relevanten Upstream-Projekte.

Insbesondere:

- https://github.com/obsproject/obs-studio
- https://github.com/obsproject/obs-browser
- https://github.com/servo/servo

Recherchiere zusätzlich bestehende Projekte wie `obs-browser-servo` und vergleichbare Rust-basierte Browserimplementierungen.

Untersuche insbesondere:

- OBS Plugin API
- OBS Source API
- OBS Graphics API
- Initialisierung und Lebenszyklus von Browserquellen
- Funktionsweise von obs-browser-page.exe
- Zusammenspiel zwischen obs-browser und CEF
- Offscreen-Rendering
- GPU-Texture-Sharing
- Transparenz und Alpha-Blending
- Audioübertragung
- Threading
- Speicherverwaltung
- Browserinstanzen und Prozessverwaltung
- Servo Embedding API
- Servo WebRender
- Windows-Kompatibilität von Servo

Verwende aktuelle, tatsächlich verfügbare APIs.

Erfinde keine Funktionen, Bibliotheken, Schnittstellen oder Build-Optionen.

Prüfe insbesondere frühzeitig, ob Servo unter Windows mit der gewählten Architektur eingebettet werden kann.

Falls technische Einschränkungen bestehen, dokumentiere diese und entwickle innerhalb der Projektziele eine geeignete Lösung.

## 4. OBS-Integration

Registriere einen neuen OBS-Quellentyp.

Anzeigename:

    Rust Browser

Interne Source-ID:

    obs_rust_page

Das Plugin soll unabhängig von der originalen Browserquelle funktionieren.

Die originale Browserquelle darf nicht überschrieben, deaktiviert oder verändert werden.

Das langfristige Ziel besteht darin, die bisherige Browserquelle funktional vollständig ersetzen zu können.

Ein Austausch der originalen obs-browser-page.exe durch bloßes Umbenennen einer neuen ausführbaren Datei ist keine geeignete Lösung, solange die tatsächlichen Schnittstellen und Abhängigkeiten nicht vollständig kompatibel sind.

Implementiere die benötigten OBS-Callbacks für:

- Plugin-Initialisierung
- Plugin-Deinitialisierung
- Quellenregistrierung
- Erstellung einer Quelle
- Zerstörung einer Quelle
- Aktualisierung der Einstellungen
- Standardwerte
- Eigenschaften
- Breite und Höhe
- Video-Tick
- Video-Rendering
- Aktivierung und Deaktivierung
- Sichtbarkeit und Unsichtbarkeit
- Mausinteraktionen
- Tastatureingaben
- Fokusänderungen

Verwende die offiziellen OBS-Schnittstellen.

## 5. Rendering-Engine

Verwende bevorzugt Servo als Browser- und Rendering-Engine.

Die Engine soll echte Webseiten verarbeiten können.

Dazu gehören, soweit von Servo unterstützt:

- HTML5
- CSS
- JavaScript
- DOM
- CSS-Animationen
- CSS-Transitions
- CSS-Transformationen
- CSS-Variablen
- Flexbox
- Grid
- SVG
- Canvas 2D
- WebGL
- WebAssembly
- WebSockets
- Fetch API
- EventSource
- LocalStorage
- SessionStorage
- IndexedDB
- Cookies
- Web Fonts
- Transparente Hintergründe
- HTML-Audio
- HTML-Video
- GIF
- APNG
- WebP
- AVIF

Erstelle eine Kompatibilitätsmatrix mit dem tatsächlichen Implementierungs- und Teststatus.

Gehe nicht davon aus, dass sämtliche Chromium-Funktionen automatisch von Servo unterstützt werden.

Implementiere keinen eingeschränkten eigenen HTML-Parser oder einen speziell auf einzelne Alerts zugeschnittenen Renderer.

Das Plugin soll eine allgemeine Browserquelle sein.

## 6. Architektur und Ressourcenverwaltung

Vermeide die Initialisierung einer vollständigen unabhängigen Browser-Engine für jede einzelne OBS-Quelle.

Bevorzugte Architektur:

    OBS Studio
        |
        +-- obs-rust-page.dll
                |
                +-- Runtime Manager
                |
                +-- Browser Engine
                |       |
                |       +-- WebView A
                |       +-- WebView B
                |       +-- WebView C
                |       +-- WebView N
                |
                +-- Render Scheduler
                |
                +-- GPU Resource Manager
                |
                +-- Audio Manager
                |
                +-- Storage Manager

Verwende nach Möglichkeit:

- Eine gemeinsam genutzte Servo-Runtime
- Mehrere voneinander getrennte WebViews
- Gemeinsam genutzte kompatible GPU-Ressourcen
- Gemeinsam genutzte Font-Caches
- Gemeinsam genutzte Asset-Caches
- Zentralisierte Ressourcenverwaltung
- Zentralisierte Renderplanung
- Begrenzte Warteschlangen
- Wiederverwendbare Speicherbereiche
- Wiederverwendbare Texturen

Die Architektur muss mit vielen gleichzeitig vorhandenen Browserquellen skalieren.

Berücksichtige insbesondere Szenarien mit:

- 1 Browserquelle
- 5 Browserquellen
- 10 Browserquellen
- 20 Browserquellen
- 50 Browserquellen

Browserquellen müssen unabhängig voneinander konfigurierbar sein.

Eine einzelne fehlerhafte Webseite darf möglichst nicht alle anderen Browserquellen oder OBS Studio zum Absturz bringen.

Prüfe dafür auch eine Architektur mit einem gemeinsam genutzten Rust-Renderer-Prozess und effizienter IPC.

Ein separater Prozess ist zulässig, sofern dieser einen nachweisbaren Vorteil bezüglich Stabilität, Isolation oder Performance bietet.

Eine reine Prozessauslagerung löst das Rendering-Problem nicht.

## 7. GPU-Rendering

Die Rendering-Performance hat höchste Priorität.

Verwende hardwarebeschleunigtes Offscreen-Rendering.

Die Ausgabe soll möglichst direkt über GPU-Texturen an OBS Studio übergeben werden.

Bevorzugte Rendering-Pipeline:

    Webseite
        |
        v
    Servo / WebRender
        |
        v
    GPU Render Target
        |
        v
    Shared GPU Texture
        |
        v
    OBS Graphics API
        |
        v
    OBS Compositor

Untersuche insbesondere:

- Direct3D 11 Shared Textures
- DXGI Shared Handles
- GPU-Synchronisierung
- Keyed Mutex, sofern geeignet
- OpenGL-Direct3D-Interoperabilität
- ANGLE, sofern technisch sinnvoll und kompatibel
- Alternative GPU-Interop-Verfahren

Prüfe die tatsächlichen Möglichkeiten der verwendeten Servo-Version.

Vermeide im produktiven Rendering-Pfad:

- GPU-Readbacks pro Frame
- GPU-zu-CPU-zu-GPU-Kopien
- Unnötige memcpy-Aufrufe
- Permanente Neuanlage von Texturen
- Permanente Neuanlage von Framebuffern
- Blockierende GPU-Synchronisierung
- Unnötige Farbformatkonvertierungen
- Übertragung vollständiger Frames über gewöhnliche IPC-Nachrichten
- Unnötige Speicherallokationen pro Frame

Ein CPU-basierter Fallback darf für den ersten funktionsfähigen Prototyp und für inkompatible Hardware implementiert werden.

Dieser muss eindeutig als Fallback erkennbar sein.

Dokumentiere, welcher Rendering-Pfad tatsächlich verwendet wird.

Bezeichne einen Rendering-Pfad nur dann als Zero-Copy, wenn dies technisch nachgewiesen wurde.

## 8. Intelligente Renderplanung

Eine Browserquelle mit statischem Inhalt soll nicht permanent neu gerendert werden.

Implementiere ein ereignisbasiertes Rendering-System.

Eine Neuberechnung soll insbesondere dann stattfinden, wenn:

- Sichtbare DOM-Inhalte geändert wurden
- CSS-Animationen aktiv sind
- JavaScript sichtbare Änderungen verursacht
- Canvas-Inhalte aktualisiert wurden
- WebGL-Inhalte aktualisiert wurden
- Ein neuer Videoframe verfügbar ist
- Die Fenstergröße geändert wurde
- Eine Benutzerinteraktion stattgefunden hat
- Die Browser-Engine einen neuen Frame signalisiert

Verwende bevorzugt die entsprechenden Signale der Rendering-Engine.

Vermeide künstliches JavaScript-Polling zur Erkennung von Änderungen.

Wenn keine Änderung vorliegt, soll OBS die zuletzt erfolgreich gerenderte Textur weiterverwenden.

Statische Webseiten sollen nach dem initialen Laden möglichst wenig CPU- und GPU-Ressourcen verbrauchen.

### 8.1 Adaptive Framerate

Jede Quelle erhält ein eigenes konfigurierbares FPS-Limit.

Unterstütze mindestens:

- Automatisch
- 1 FPS
- 5 FPS
- 10 FPS
- 15 FPS
- 24 FPS
- 30 FPS
- 50 FPS
- 60 FPS
- 120 FPS
- Benutzerdefinierter Wert
- An OBS-Framerate anpassen

Ein FPS-Limit stellt eine Obergrenze dar.

Eine statische Webseite mit einem Limit von 60 FPS soll nicht zwangsläufig 60 Frames pro Sekunde neu rendern.

Unterscheide zwischen:

- JavaScript-Ausführung
- Browsertimern
- Layout-Berechnung
- Rendering
- Compositing
- Übergabe an OBS

Reduziere die Renderlast möglichst unabhängig von notwendigen Netzwerkverbindungen und Hintergrundaufgaben.

### 8.2 Dirty Regions

Prüfe, ob die Rendering-Engine Informationen über geänderte Bildbereiche bereitstellt.

Wenn technisch sinnvoll, aktualisiere ausschließlich geänderte Bereiche.

Verhindere dabei Darstellungsfehler durch nicht aktualisierte transparente Pixel, Filtereffekte oder bewegte Inhalte.

## 9. Sichtbarkeit und Szenenverwaltung

Implementiere unterschiedliche Betriebszustände für Browserquellen.

### Aktiv und sichtbar

- Normale Ausführung
- Rendering entsprechend dem FPS-Limit
- Audio entsprechend der Konfiguration
- Normale Netzwerkaktivität

### Aktiv, aber unsichtbar

- Rendering nach Möglichkeit pausieren
- Netzwerkverbindungen optional aufrechterhalten
- WebSockets optional aufrechterhalten
- JavaScript optional weiter ausführen
- Audio unabhängig konfigurierbar

### Inaktiv

- Rendering pausieren
- Ressourcenverbrauch reduzieren
- Optional Browserinstanz entladen
- Optional Netzwerkverbindungen beenden

### Vollständig entladen

- WebView zerstören
- Zugeordnete GPU-Ressourcen freigeben
- Nicht mehr benötigten Speicher freigeben
- Persistente Daten erhalten

Berücksichtige OBS-Szenenwechsel, verschachtelte Szenen, Studio Mode, Vorschau, Programm-Ausgabe und mehrfach verwendete Quellen.

Eine Quelle, die in mehreren Szenen referenziert wird, darf nicht unnötig mehrfach gerendert werden.

## 10. Stream-Overlay-Kompatibilität

Das Plugin soll insbesondere für allgemeine Streaming-Overlays geeignet sein.

Typische Anwendungsfälle:

- Twitch Alerts
- Twitch Chat
- Follower Goals
- Subscription Goals
- Donation Goals
- Tip Jars
- Kanalpunkte
- StreamElements
- Streamlabs
- Eigene HTML-Overlays
- Lokale HTML-Dateien
- WebSocket-basierte Anwendungen
- Dynamische Animationen
- Interaktive Overlays
- Echtzeit-Dashboards

Bestehende Overlays sollen möglichst ohne Anpassungen funktionieren.

Unterstütze die für Twitch EventSub benötigten Browserfunktionen, insbesondere WebSockets, HTTPS, JSON-Verarbeitung und JavaScript.

Bestehende Webhook-Backends müssen weiterhin mit den eingebetteten Webseiten kommunizieren können.

Das Plugin soll keinen fest eingebauten Twitch-Account und keine verpflichtende Twitch-Authentifizierung benötigen.

Es soll keine Abhängigkeit von einem bestimmten Streaming-Dienst geben.

## 11. OBS-JavaScript-Integration

Untersuche die JavaScript-Schnittstellen der originalen OBS-Browserquelle.

Implementiere nach Möglichkeit eine kompatible Schnittstelle unter:

    window.obsstudio

Berücksichtige unter anderem:

- Informationen über OBS Studio
- Aktuelle Szene
- Verfügbare Szenen
- Szenenwechsel
- Streaming-Status
- Aufnahme-Status
- Sichtbarkeit der Quelle
- Aktivität der Quelle
- OBS-spezifische JavaScript-Events
- Benutzerdefinierte Browser-Events

Orientiere dich an den tatsächlich vorhandenen APIs der originalen Browserquelle.

Beachte die konfigurierten OBS-Steuerungsberechtigungen.

Webseiten dürfen ohne entsprechende Berechtigung keine privilegierten OBS-Aktionen auslösen.

## 12. Transparenz und Bildqualität

Transparenz ist zwingend erforderlich.

Unterstütze:

- Vollständig transparente Hintergründe
- Teiltransparenz
- CSS opacity
- RGBA-Farben
- Transparente PNG-Dateien
- Transparente WebP-Dateien
- Transparente Canvas-Inhalte
- Transparente SVG-Dateien
- CSS-Schatten
- Alpha-Blending
- Kantenglättung

Berücksichtige die korrekte Behandlung von Premultiplied Alpha und Straight Alpha.

Verhindere insbesondere:

- Schwarze Hintergründe
- Weiße Hintergründe
- Schwarze Ränder
- Weiße Ränder
- Fehlerhafte Transparenz
- Farbabweichungen
- Fehlerhafte Gamma-Konvertierung
- Flackernde Texturen
- Verzerrte Seitenverhältnisse

Die Browserquelle muss pixelgenau in der konfigurierten Auflösung rendern können.

## 13. Audio und Video

Implementiere nach Möglichkeit die Medienwiedergabe innerhalb der Browserquelle.

Audio soll direkt an OBS Studio übergeben werden können.

Unterstütze perspektivisch:

- OBS-Audiomixer
- Separate Lautstärkeregelung pro Quelle
- Stummschaltung
- Audio-Monitoring über OBS
- Stereo
- Synchronisierung von Audio und Video
- Anpassung an die OBS-Samplerate

Untersuche die Unterstützung folgender Medienformate:

- WAV
- MP3
- OGG
- Opus
- AAC
- WebM
- VP8
- VP9
- H.264
- AV1

Prüfe unter Windows die Verwendung hardwarebeschleunigter Videodekodierung.

Berücksichtige Lizenzbedingungen und tatsächliche Unterstützung durch Servo und dessen Medien-Backend.

Vermeide eine doppelte Audiowiedergabe über Windows und OBS.

## 14. Eigenschaften der Browserquelle

Implementiere eine native OBS-Eigenschaftenoberfläche.

### Allgemein

- Lokale Datei verwenden
- Dateiauswahl
- URL
- Breite
- Höhe
- Benutzerdefinierte Framerate
- FPS-Limit
- Benutzerdefiniertes CSS
- Benutzerdefinierter User-Agent
- Zoom-Faktor
- Hintergrundfarbe
- Transparenter Hintergrund

### Verhalten

- Quelle herunterfahren, wenn sie nicht sichtbar ist
- Browser aktualisieren, wenn Szene aktiv wird
- Rendering pausieren, wenn unsichtbar
- JavaScript im Hintergrund weiter ausführen
- Netzwerkverbindungen im Hintergrund aufrechterhalten
- Audio über OBS steuern
- Automatische Wiederherstellung nach Fehlern

### Performance

- Hardwarebeschleunigung
- Adaptives Rendering
- Rendering nur bei Änderungen
- Render-Backend
- Hintergrund-FPS
- Optionales Speicherlimit, sofern zuverlässig umsetzbar
- Diagnoseinformationen aktivieren

### Datenschutz und Sicherheit

- Cookie-Speicherung
- Persistenter Browser-Cache
- Isoliertes Browserprofil
- Gemeinsames Browserprofil
- OBS-Steuerungsberechtigungen
- Berechtigungen für lokale Dateien

### Aktionen

- Seite aktualisieren
- Cache leeren und aktualisieren
- Cookies löschen
- Browserinstanz neu starten
- Interaktion öffnen
- Diagnoseinformationen anzeigen

Orientiere dich bei der Bedienung an der originalen OBS-Browserquelle.

## 15. Benutzerinteraktion

Unterstütze das native OBS-Interaktionsfenster.

Implementiere:

- Mausbewegungen
- Linksklick
- Rechtsklick
- Doppelklick
- Mausrad
- Tastatureingaben
- Sondertasten
- Unicode
- Fokus
- Texteingaben
- Zwischenablage, soweit sicher und unterstützt

Berücksichtige die korrekte Umrechnung zwischen OBS-Koordinaten und Browserkoordinaten.

## 16. Speicherverwaltung

Das Plugin soll für einen dauerhaften Streaming-Betrieb ausgelegt sein.

Vermeide:

- Memory Leaks
- VRAM Leaks
- Verwaiste Threads
- Verwaiste Prozesse
- Nicht freigegebene GPU-Handles
- Unbegrenzte Frame-Queues
- Unbegrenzte Event-Queues
- Unbegrenzte Caches
- Unnötige Kopien von Bilddaten

Verwende Rust Ownership, RAII und geeignete Synchronisierungsmechanismen.

GPU-Ressourcen müssen im jeweils erforderlichen Grafik- und Thread-Kontext freigegeben werden.

Beim Entfernen einer Quelle müssen deren Ressourcen zuverlässig freigegeben werden.

Beim Beenden von OBS müssen sämtliche eigenen Threads und gegebenenfalls gestarteten Prozesse kontrolliert beendet werden.

## 17. Threading und Stabilität

Der OBS-Renderthread darf nicht durch Browseroperationen blockiert werden.

Insbesondere dürfen folgende Operationen nicht synchron im OBS-Renderthread ausgeführt werden:

- Webseiten laden
- DNS-Auflösung
- HTTP-Anfragen
- JavaScript-Ausführung
- HTML-Parsing
- CSS-Parsing
- Dateioperationen
- Medieninitialisierung
- Warten auf neue Browserframes

Verwende geeignete getrennte Ausführungskontexte unter Berücksichtigung der Thread-Anforderungen von Servo und OBS.

Der OBS-Renderthread soll möglichst ausschließlich die zuletzt verfügbare fertige Textur darstellen.

Verwende begrenzte Queues und eine Latest-Frame-Strategie.

Wenn mehrere fertige Frames vorliegen, dürfen veraltete Frames verworfen werden.

Verhindere Deadlocks und unkontrolliertes Busy-Waiting.

Rust-Panics dürfen keine ungeschützten FFI-Grenzen überschreiten.

## 18. Sicherheit

Browserquellen können beliebige externe Inhalte laden.

Berücksichtige daher:

- Same-Origin Policy
- CORS
- TLS-Zertifikatsprüfung
- Sichere Cookie-Verarbeitung
- Isolation unterschiedlicher Browserprofile
- Kontrollierten Zugriff auf lokale Dateien
- Kontrollierte OBS-Berechtigungen
- Sichere IPC-Kommunikation
- Validierung externer Eingaben
- Begrenzung von Ressourcen
- Prozessisolation, soweit verfügbar

Deaktiviere keine grundlegenden Browser-Sicherheitsmechanismen, um Kompatibilitätsprobleme zu umgehen.

Schreibe keine Zugangsdaten, OAuth-Tokens, geheimen Alert-URLs oder vollständigen sensiblen Query-Parameter in Logdateien.

## 19. Portable Mode

Die Unterstützung des OBS Portable Mode ist zwingend erforderlich.

Das Plugin muss vollständig innerhalb einer portablen OBS-Installation betrieben werden können.

Verwende die von OBS bereitgestellten Konfigurationspfade.

Vermeide fest codierte Pfade.

Vermeide insbesondere verpflichtende Speicherorte unter:

- AppData
- ProgramData
- Benutzerprofil
- Windows Registry

Alle vom Plugin verwalteten persistenten Daten sollen im Portable Mode innerhalb der portablen OBS-Installation liegen.

Dazu gehören:

- Konfiguration
- Browserprofile
- Cookies
- Cache
- LocalStorage
- IndexedDB
- Diagnoseinformationen

Eine portable OBS-Installation muss inklusive des Plugins durch einfaches Kopieren des OBS-Verzeichnisses gesichert und wiederhergestellt werden können.

## 20. Performance-Messung

Implementiere reproduzierbare Performance-Tests.

Vergleiche das Plugin mit der originalen OBS-Browserquelle unter identischen Bedingungen.

Erfasse mindestens:

- CPU-Auslastung
- GPU-Auslastung
- RAM-Verbrauch
- VRAM-Verbrauch
- Anzahl der Prozesse
- Anzahl der Threads
- Renderzeit
- Frametimes
- Tatsächlich gerenderte Frames
- Wiederverwendete Frames
- Verworfene Frames
- Ladezeit
- Zeit bis zum ersten sichtbaren Frame
- Ressourcenverbrauch unsichtbarer Quellen

Erstelle lokale Testseiten für folgende Szenarien:

1. Vollständig statische HTML-Seite
2. Transparente HTML-Seite
3. CSS-Animation
4. JavaScript-Animation
5. Canvas-Animation
6. WebGL-Animation
7. SVG-Animation
8. WebSocket-basierter Alert
9. Chat mit dynamischen Nachrichten
10. Videowiedergabe
11. Viele transparente Bilddateien
12. Komplexes Stream-Overlay
13. Unsichtbare Browserquellen
14. Häufige Szenenwechsel
15. Wiederholtes Erstellen und Entfernen von Q
