# Kombinierter GTA-6-Runner: Design

Stand: 2026-12-19

## Absicht

Ein Runner für den eigenen PC (Windows 11, RTX 5070 mit 12 GB, Ryzen 5 5600X, 32 GB RAM), der die Stabilität und Nvidia-Unterstützung von VODKA mit den grafischen Verbesserungen von PengVIn verbindet. Das Spiel kommt aus dem eigenen Xbox-Backup. Weder Spieldateien noch Spielcode landen im Repository.

## Ziele

- Basis ist VODKA 0.8.1 (D3D12, Windows, DLSS, Reflex, Launcher). Der Ordner `GTA6-Runner-Combined` ist eine Kopie davon mit eigener Git-Historie.
- Die PengVIn-Features werden einzeln portiert, jedes als eigener Commit und mit eigenem Schalter.
- Neue Features sind standardmäßig aus, bis sie im Spiel getestet sind.
- Ein Profil mit Voreinstellungen für RTX 5070 und Ryzen 5600X.

## Nicht-Ziele

- Linux- und AMD-spezifische Pfade von PengVIn (Vulkan-Backend, RDNA-Patches).
- Die PengVIn-Mods (native Linux-Bibliotheken).
- PengVIns „Fast Shaders“ (SPIR-V-Rewrites). VODKA hat einen eigenen Weg für Shader-Ersatz.

## Anti-Ziele

- Ein Feature, das VODKAs Stabilität verschlechtert, wenn es ausgeschaltet ist. Ausgeschaltet muss jeder Port exakt das Verhalten von VODKA 0.8.1 haben.
- Stille Grafikfehler. Jede Hook-Stelle prüft vor dem Patchen die erwarteten Bytes und fällt bei Abweichung sauber auf das Original zurück.

## Rahmenbedingungen

- Beide Runner zielen auf dieselbe Spiel-Exe (BLAKE3 `b99f876b…239e93`), und `larp_loader::detour::call_site` hat dieselbe Signatur wie `pengvin_loader::detour::call_site`. CPU-seitige Hooks lassen sich darum mit denselben RVAs übernehmen.
- PengVIn führt Konsolen-Shader auf AMD-Hardware teils nativ aus (Gfx11/Gfx12) und patcht AMD-ISA. VODKA übersetzt die Konsolen-ISA (`larp-shader/src/gfx10`) nach DXIL. GPU-seitige PengVIn-Änderungen müssen deshalb neu gebaut werden: als ISA-Patch vor der Übersetzung, als Änderung am übersetzten Shader oder als D3D12-Aufzeichnungslogik in `larp-gpu`.
- Ob es im Spiel funktioniert, lässt sich nur am echten Spiel prüfen. Automatisch prüfbar sind Build, Unit-Tests und Byte-Prüfungen der Hook-Tabelle.
- Shader-Änderungen invalidieren Teile des Shader-Caches. Das wird pro Feature angegeben.

## Ansätze

1. **VODKA als Basis, Features einzeln portieren** (gewählt). Nvidia und Windows funktionieren von Anfang an, und das Risiko bleibt pro Feature begrenzt.
2. PengVIn auf Windows/D3D12/Nvidia umbauen. Verworfen: Das Vulkan-Backend und die Linux-Plattformschicht umfassen rund 250.000 Zeilen, und die Mitwirkenden schließen Windows aus.
3. Beide Runner nebeneinander starten. Verworfen: Das ist keine Kombination.

## Feature-Reihenfolge

1. Sonnenschatten (siehe unten, in Stufen)
2. Colour Filter (Gelb-Grün-Stich entfernen, SDR)
3. Fix für RT Local Shadows (Unpack- und Composite-Pass, GLSL nach HLSL)
4. Baum-LOD-Distanz und Small-Objects-Faktor
5. RT „Custom“ (Reflexionen, Licht und Schatten einzeln)
6. Radiance Cache
7. Glas-Fix unter Wasser

## Feature 1: Sonnenschatten

### Wie PengVIn es macht

- **CPU** (`apps/pengvin/src/shadows.rs`, Hook-Tabelle `pengvin-game/src/hooks/table.rs`, Gruppe `shadows`):
  - `sizing` (4 Aufrufstellen): Die Shadow-Atlas-Kachel wächst von 2048 auf 4096 (Atlas 4096×16384, D16).
  - `fit`: Die Kaskaden-Grenzen werden verschoben, C1 ×2 und C2 ×3,1. Bei Long Shadows reicht C3 ×5 weiter (bis 2000 m).
  - `depth`: Die C2-Box wird zur Blickrichtung hin beschnitten. Bei Long Shadows wird die C3-Tiefe gestreckt (×6).
  - `restriction`: Die Sperre für die vierte Kaskade wird aufgehoben (Long Shadows).
  - `publish`: Der Cutoff für kleine Schattenwerfer wird pro vergrößerter Kaskade ausgeglichen.
  - Die Titel-Settings werden umgeschrieben: `directionalShadowQuality` auf High (Series-X-Basis), `shadowLongShadows` aus, weil PengVIn die Long Shadows selbst übernimmt.
- **GPU** (`pengvin-gpu/src/d3d12x/c2.rs`, `c2_draw.rs`, `pengvin-shader/src/spirv/c2.rs`):
  - Der Tile-Classifier (2 Compute-Programme) wird per ISA-Patch auf „volle Kacheln“ umgestellt.
  - Modus „Mixed“ (High): C0 und C1 werden in private 1024er- und 2048er-Tiefenziele gezeichnet und dann in den Atlas übertragen.
  - Modus „Ultra“: Das private 8192er-Ziel wird beim Resolve gelesen (Deskriptor-Tausch).
  - Long Shadows: Die Resolve-, Mask- und Caster-Shader bekommen Tiefen-Skalierung und Inset als zusätzliche Konstanten.

### Stufen im kombinierten Runner

- **Stufe A, „Sonnenschatten Hoch“:** CPU-Hooks `sizing`, `fit`, `depth` (nur C2-Trim) und `publish`. Dazu der Classifier-Patch als ISA-Patch vor der Übersetzung in `larp-shader`. Die privaten Mixed-Ziele kommen nicht mit: Alle Kaskaden zeichnen direkt in den 4096er-Atlas. Das kostet etwas mehr GPU-Zeit, erspart aber die D3D12-Umleitung. **Annahme, die im Spiel zu prüfen ist:** Der Titel zeichnet alle Kaskaden korrekt in die größere Kachel, und PengVIn braucht die privaten Ziele nur zur Leistungsoptimierung. Falls nicht, kommen die privaten Ziele in Stufe A dazu. Schalter: `sun_shadow_quality` = Native (Standard) oder Hoch.
- **Stufe B, „Long Shadows“:** Hooks `restriction` und `depth` (C3) plus Tiefen-Skalierung in den betroffenen übersetzten Shadern.
- **Stufe C, „Ultra“:** Privates 8192er-Ziel und Deskriptor-Tausch beim Resolve. Kommt erst, wenn A und B im Spiel bestätigt sind.

### Prüfung

- Unit-Tests aus `shadows.rs` übernehmen (Plane-Fit, Trim, Cutoffs).
- Ein Test, der die Hook-Bytes gegen die Tabelle prüft. Er läuft nur, wenn eine Exe vorhanden ist, wie in PengVIn.
- `cargo build --release` und `cargo test` für die betroffenen Crates.
- Im Spiel (durch den Nutzer): Schatten nah und mittelweit bei tief stehender Sonne. Keine schwarzen Kacheln, kein Flackern an Kaskadengrenzen. FPS mit dem F9-Overlay vergleichen.

## Dem Umsetzenden überlassen

- Wo genau in VODKAs Startpfad (`apps/larp`, `larp-loader`) die Shadow-Hooks installiert werden. Muss vor dem Start des Titels passieren, neben den vorhandenen Hooks.
- An welcher Stelle der Classifier-Patch vor der ISA-Übersetzung sitzt und wie er die Cache-Identität beeinflusst.
- Benennung und Platzierung des Schalters in F10-Katalog, Launcher und Lokalisierung.
