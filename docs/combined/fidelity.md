# Mehr Bildqualität: weitere Ports von PengVIn

Stand: Branch `fidelity`. Gebaut und mit Unit-Tests geprüft, im Spiel noch nicht getestet.

## Was PengVIn noch besser macht

| PengVIn | Im kombinierten Runner |
| --- | --- |
| Sonnenschatten Hoch | übernommen (Stufe A) |
| Colour Filter | übernommen |
| Baum-Detaildistanz | übernommen |
| Glas unter Wasser | **neu**, siehe unten |
| Objekt-LOD bis 300 %, Gras bis 200 % | **neu**, siehe unten (VODKA endete bei 150 %) |
| Small Objects | war schon da: `small_cull_threshold` unter `[untested]`. Bringt nur Leistung, keine Qualität |
| Long Shadows (Sonnenschatten bis 2000 m) | noch offen: braucht Änderungen an übersetzten Shadern |
| Sonnenschatten Ultra (8192er-Karte) | noch offen: braucht Long Shadows zuerst |
| Radiance Cache, RT Custom | noch offen: GPU-Code nur für Vulkan/AMD, muss für D3D12 neu gebaut werden |

Den größten Teil von PengVINs FPS-Vorsprung bringt sein gepatchter AMD-Treiber. Den gibt es für Nvidia nicht (siehe `performance.md`).

## 1. Glas unter Wasser

Unter Wasser zeichnet das Spiel Glas ein zweites Mal und bindet dabei statt der Szenenkopie eine schwarze Textur. Fenster wirken unter Wasser deshalb schwarz.

Der Fix ersetzt 8 Bytes im Spielcode. Die Original-Bytes habe ich gegen deine Spiel-Exe geprüft, sie stimmen. Ein Unit-Test führt den alten und den neuen Code wirklich aus und vergleicht für alle Pass-Typen, welcher die Szenenkopie behält.

- Einschalten: **F10 → Graphics → Effects → Underwater glass fix → on**, dann neu starten. Oder `LARP_UNDERWATER_GLASS=on`.
- Ist es aktiv, steht in der Konsole beim Start: `glass under water it keeps the scene copy the title makes for it`.
- Test: Unter Wasser zu einem Auto oder Gebäude mit Fenstern tauchen. Mit `on` sieht man durch das Glas, mit `off` ist es schwarz.

## 2. Sichtweite über 150 %

**F10 → Graphics → Detail → Draw distance** geht jetzt bis **300 %**. Objekt-LOD folgt bis 3,0, Gras bis 2,0, genau PengVINs Grenzen. Unter 100 % ändert sich nichts.

- Kosten: mehr Draw Calls auf der CPU. Der 5600X ist in der Stadt eher CPU-limitiert, also schrittweise testen: 150 % → 200 % → 300 %.
- Gut kombinierbar mit **Fast CPU jobs** und **Tree detail distance**.
- Test: von einem Hügel oder Hochhaus über die Stadt schauen und vergleichen, ab wann Objekte und Gras erscheinen. FPS im F9-Overlay vergleichen.

## 3. Texturen schneller scharf

Gegen verwaschene Straßen beim Fahren gibt es zwei Hebel. Sie ergänzen den **Streaming lookahead**:

1. **Load boost** und **Streaming lookahead** (Branch `stream-lookahead`).
2. Engine-Felder des Spiels, die VODKA schon kennt, aber als "untested" führt. Sie stehen in `settings.ini` neben `vodka.exe` im Abschnitt `[untested]`. Zum Ausprobieren, jeweils einzeln:

   ```ini
   [untested]
   ; Wie viele Texturen der Streamer pro Frame schärfer machen darf.
   max_tex_upgrades_per_frame = 10
   ; Textur-Detaildistanz für alle Texturen.
   tex_lod_scale_global = 1.5
   ```

   Danach `default` eintragen, um zum Wert des Spiels zurückzukehren. Welche Werte das Spiel selbst nutzt, steht beim ersten Anwenden im Log.

**Vorsicht:** Höhere Werte kosten Grafikspeicher und Bandbreite. Mit 12 GB VRAM im F9-Overlay auf den Speicher achten. Wird er knapp, nimmt VODKA selbst wieder Details zurück.

## Cache-Auswirkung

Keine. Der Glas-Fix ändert CPU-Code des Spiels, keine Shader. Die Sichtweite schreibt nur Einstellungswerte. Shader-Caches bleiben gültig.

## Noch nicht geprüft

- Alles hier ist im Spiel ungetestet.
- Ob 300 % Objekt-LOD auf dem 5600X spielbar bleibt.
- Ob `max_tex_upgrades_per_frame` die Straßen sichtbar schneller scharf macht. Das Feld ist im Spiel vorhanden, seine Wirkung auf diesem Host aber nicht gemessen.
