# Browserquellen auf Rust Browser umstellen

## Mit einer Alert-Quelle beginnen

1. Die Szenensammlung in OBS duplizieren. Nur die Kopie ändern. Vor dem Test den Stream stoppen. Die Originalquellen in der bisherigen Sammlung behalten.
2. In der Kopie zunächst eine Quelle mit bekannten Test-Alerts umstellen. Den alten Browser mit derselben URL für den Test entladen, damit er keinen zweiten Ton erzeugt. Eine unsichtbare Browserquelle kann weiterlaufen.
3. In **Rust Browser → Eigenschaften** die Option **Audio über OBS steuern** einschalten. Die Quelle verwendet dann einen eigenen Prozess und ein eigenes Browserprofil. Bei Bedarf Cookies speichern und über **Interagieren** neu anmelden.
4. Die Quelle im Programm anzeigen. In **Erweiterte Audioeigenschaften** die für Stream und Aufnahme verwendeten Spuren der Quelle anhaken. Die richtige Spur steht in **Einstellungen → Ausgabe**. Wenn alle Häkchen fehlen, kann der Mixer ausschlagen, während die Aufnahme stumm bleibt.
5. Für den Stream reicht **Monitoring aus**. Zum Mithören bei gleichzeitiger Ausgabe **Monitoring und Ausgabe** wählen und darauf achten, dass das Ausgabegerät nicht noch einmal über Desktop-Audio erfasst wird. **Nur Monitoring (Ausgabe stummschalten)** entfernt die Quelle aus der regulären Ausgabe.
6. Einen Test-Alert des Dienstes auslösen, eine kurze Aufnahme mit der Stream-Spur abspielen und Bild, Ton und Wiederholung prüfen. Erst danach weitere Quellen derselben Art umstellen. Bei Problemen zur gesicherten Sammlung wechseln.

**Ton lokal prüfen.** Die Datei [audio.html](../tests/pages/audio.html) in einem eigenen Ordner speichern und als lokale HTML-Datei in einer aktiven Rust-Browser-Testquelle auswählen. Audio aktivieren. Nach **Seite aktualisieren** sind zwei kurze Impulse links über HTML Audio und dann einer rechts über Web Audio zu erwarten. Die Seite arbeitet offline. Ein erfolgreicher Test bestätigt die lokale Tonübertragung. Der echte Anbieter muss zusätzlich mit einem Test-Alert geprüft werden.

## Zuordnung bei einer exportierten Szenensammlung

Die Datei kann geheime Overlay-URLs und lokale Pfade enthalten. Nur lokal und ausschließlich auf einer Kopie bearbeiten. In OBS unter einem neuen Namen importieren. Keine Quell-UUIDs ändern, damit Gruppen und Szenenelemente weiterhin dieselben Quellen referenzieren. Filter, Position, Transformationsdaten, Lautstärke, Stummschaltung, Audioverzögerung, Monitoring und Hotkeys zunächst übernehmen. Die Tastenkürzel einzelner Browserfunktionen anschließend prüfen.

| OBS-Browser | Rust Browser 0.2 | Hinweise |
| --- | --- | --- |
| `id` und `versioned_id` mit Wert `browser_source` | `obs_rust_page` | Nur die gewählten Eingabequellen ändern |
| `settings.url` | `settings.url` | URL inklusive Parameter exakt übernehmen, geheim halten |
| `settings.is_local_file`, `settings.local_file` | `settings.local`, `settings.file` | Absoluten Dateipfad auf dem Zielrechner prüfen |
| `width`, `height`, `css` | gleiche Schlüssel in `settings` | Fehlende Browser-Standardgröße mit 800 × 600 ergänzen. Rust Browser unterstützt maximal 4096 je Achse |
| `fps_custom`, `fps` | `fps`, `custom_fps` | Bei festgelegter Rate `fps = -2` und `custom_fps` auf die alte Rate setzen. Für OBS-Bildrate `fps = -1` |
| `shutdown` | `unload` | Unsichtbare Seite entladen |
| `restart_when_active` | `refresh` | Seite beim Aktivieren neu laden |
| `reroute_audio` oder Ton über den Desktop | `settings.audio = true` | Für alle Quellen mit benötigtem Ton explizit setzen. Die alte Einstellung kann selbst bei hörbaren Quellen aus sein |
| `mixers` auf Quellenebene | `mixers` auf Quellenebene | Bitmaske unverändert übernehmen und mit OBS abgleichen. 0 bedeutet keine Spur, 1 nur Spur 1, 2 nur Spur 2, 3 beide. Keine weiteren Spuren ungefragt zuschalten |
| `webpage_control_level` | Keine gleichwertige Freigabe | `events` meldet nur Status und Sichtbarkeit. Quellen mit OBS-Steuerbefehlen einzeln prüfen |

Video-Overlays, WebM/Opus-Alerts, durchgängige Medienstreams und Seiten mit erweiterten OBS-Steuerrechten vorläufig auf der bisherigen Browserquelle lassen. Bei einem Dienst mit umstellbarem Soundformat zuerst einen kurzen MP3- oder WAV-Alert testen.
