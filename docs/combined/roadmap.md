# Roadmap: Was am kombinierten Runner noch zu tun ist

Stand: `main` bei `53b442b`. Zielsystem: Windows 11, RTX 5070 (12 GB), Ryzen 5 5600X (6 Kerne / 12 Threads), 32 GB RAM.

Alles unten ist nach Reihenfolge sortiert. Was **Spieltest** braucht, kannst nur du im Spiel prüfen. Was **Code** heißt, kann ich ohne Spiel bauen und mit Unit-Tests absichern.

---

## Stand heute

| Bereich | Was drin ist | Im Spiel getestet? |
| --- | --- | --- |
| Sonnenschatten Hoch (Stufe A) | `sun_shadows = high` | nein |
| Colour Filter | `colour_filter` | nein |
| Baum-Detaildistanz | `tree_lod_distance` | nein |
| Fast CPU jobs (4 AVX2-Funktionen) | `fast_cpu_jobs` | nein |
| Load boost | `load_boost` | nein |
| Streaming lookahead | `stream_lookahead` | nein |
| Streaming reach | `stream_reach` | nein |
| Glas unter Wasser | `underwater_glass` | nein |
| Sichtweite bis 300 % | `draw_scale` | nein |
| Read-ahead (Linux `fadvise` → Windows) | `read_ahead` | nein |
| Sechs Teile aus larp-more-better ([lmb.md](lmb.md)) | `crash_guards`, `join_wake`, `spin_fixes`, `shadow_bias_fix`, `water_order`, `varied_weather` | nein |
| VRAM-Wachstum auswerten | `scripts/vram_growth.py` | Werkzeug, braucht Logs |

Alle neuen Optionen sind standardmäßig **aus**. So schreibt es die Projektregel vor: Ein Standard ändert sich erst, wenn Messung und Bildvergleich vorliegen.

---

## Phase 0a: Den Runner in den Americas Launcher bringen (Voraussetzung für alles)

Du startest das Spiel über den **Americas Launcher**. Der startet heute das **originale VODKA** aus seinem eigenen Quellordner, mit dem Stand von skuza-oss/vodka. **Keins der Features oben läuft dort.** Bevor irgendetwas getestet werden kann, muss der Launcher unseren Runner starten.

So bindet der Launcher Runner ein (aus seiner `Data/runners.json`):
- Er klont ein Git-Repository, baut es und startet die Exe mit `run "{gameExe}" --execute`.
- Der Vodka-Eintrag baut mit `set "RUSTFLAGS=-C target-cpu=x86-64-v3"` und `cargo build --release --locked -p larp`, Exe `target\release\vodka.exe`. Unser Repo baut genauso. Der 5600X unterstützt x86-64-v3 (AVX2), und `Cargo.lock` ist aktuell.
- Umgebungsvariablen pro Runner stehen in den Startoptionen des Launchers. Dort kommen auch unsere `LARP_*`-Schalter hin.

**Entschieden: Weg C.** Das Repository ist öffentlich, und der Platz „Custom Runner 1“ baut es. Dafür gibt es `victory.exe`: Es startet `vodka.exe` daneben, denn der Custom-Platz startet `target\release\victory.exe`. Der Build mit dem Befehl des Custom-Platzes (`cargo +stable … --workspace`) ist aus einem frischen Klon von GitHub geprüft.

**Schritt für Schritt:** [americas-launcher.md](americas-launcher.md). Wichtig dabei: Die DLSS-, FSR- und XeSS-Dateien kommen über den Runtime-Download des Launchers. Sie liegen im Ordner des normalen Vodka-Eintrags, und die Startoptionen des Custom-Platzes zeigen dorthin.

### Wichtig: deine Startoptionen beißen sich mit zwei Features

In deinen Startoptionen für Vodka steht `LARP_DSTORAGE_WORKERS=6`. Das hat zwei Folgen:

- **Load boost** schaltet sich ab, sobald `LARP_DSTORAGE_WORKERS` gesetzt ist. So ist es gebaut: Wer die Worker selbst festlegt, behält seine Zahl. Für den Load-boost-Test die Variable entfernen.
- **Read-ahead** las anfangs fest den 4. wartenden Auftrag voraus. Mit 6 Workern kam der Hinweis zu spät. **Behoben (1.4):** Der Abstand folgt jetzt der Zahl laufender Worker.

---

## Phase 0: Erst testen, dann weiterbauen (Spieltest, höchste Priorität)

Neun Features sind gebaut, keins ist im Spiel bestätigt. Bevor neue dazukommen, sollte feststehen, dass die vorhandenen laufen. Jeder Fehler, der jetzt auffällt, ist billiger als einer unter fünf weiteren Features.

### 0.1 Grundtest: startet alles?
1. `vodka.exe` aus `target/release` mit allen neuen Optionen auf `off` starten. Es soll sich genau wie VODKA 0.8.1 verhalten.
2. Dann jede Option **einzeln** einschalten, kurz spielen, Log prüfen:

| Option | Logzeile, die zeigt, dass sie aktiv ist |
| --- | --- |
| `sun_shadows = high` | siehe `sun-shadows.md` |
| `tree_lod_distance` > 1 | siehe `tree-lod.md` |
| `fast_cpu_jobs = on` | `fast CPU jobs  index_lookup, sphere_select, …` |
| `underwater_glass = on` | `glass under water it keeps the scene copy …` |
| `stream_lookahead` | `streaming lookahead: the camera is followed` |
| `stream_reach` > 1x | `streaming reach factor=…` |
| `load_boost = on` | dstorage-Startzeile mit `load=` |
| `read_ahead = on` | keine eigene Zeile, nur die Wirkung (siehe 0.3) |

**Stimmt eine Zeile nicht, mir das Log schicken.** Persönliche Pfade vorher entfernen.

### 0.2 Bildqualität
- Sonnenschatten: tief stehende Sonne, nah und mittelweit. Keine schwarzen Kacheln, kein Flackern an Kaskadengrenzen.
- Colour Filter: gleiche Szene, Screenshot mit und ohne.
- Glas unter Wasser: tauchen, durch Autofenster schauen.
- Sichtweite 150 % / 200 % / 300 %: von einem Hochhaus über die Stadt schauen, FPS notieren.

### 0.3 Texturen beim schnellen Fahren (dein Hauptproblem)
Gleiche Autobahnstrecke, gleiche Tageszeit, Vollgas, nach jedem Durchgang neu starten:

| Lauf | Load boost | Read-ahead | Streaming lookahead |
| --- | --- | --- | --- |
| A | off | off | off |
| B | on | on | off |
| C | on | on | 1.5 s |
| D | on | on | 2 s |

Notieren: Wie oft sind Straßen einfarbig, und wie schnell werden sie scharf? VRAM im F9-Overlay. Bringt C oder D sichtbar etwas, wird das der Kandidat für einen neuen Standard.

### 0.4 Leistung
Nach `performance.md`: gleiche Stelle, gleiche Einstellungen, einmal `fast_cpu_jobs` off, einmal on. FPS, 1%-Lows und Frametime aus F9. Ohne Aufnahme-Tools im Hintergrund.

### 0.5 Speicherleck
Eine lange Sitzung (1 h oder mehr) mit viel Fahren spielen, danach:

```powershell
python -I -B scripts/vram_growth.py <Pfad zum Log>
```

Das Skript nennt die Speicherpools, die stetig wachsen. Mit dieser Liste kann ich das Leck gezielt suchen. Die Code-Analyse allein hat kein Leck gefunden.

---

## Phase 1: Aufräumen, was schon da ist (Code, klein)

### 1.1 Einstellen ohne Launcher-Oberfläche
Du nutzt den Americas Launcher, nicht VODKAs eigenen. Dessen Oberfläche kennt unsere Optionen nicht, und das ist auch nicht nötig:
- **Im Spiel:** F10, alle neuen Optionen stehen dort.
- **Dauerhaft:** `settings.ini` neben `vodka.exe` oder die Umgebungsvariablen in den Startoptionen des Americas Launchers, z. B. `LARP_STREAM_LOOKAHEAD=1.5`, `LARP_READ_AHEAD=on`, `LARP_FAST_CPU_JOBS=1`.
- VODKAs eigener Launcher (`launcher/`) bleibt unverändert. Er ist für dich nicht relevant.

### 1.2 Hook-Bytes gegen die Exe testen — erledigt
`crates/larp-game/tests/exe_bytes.rs` prüft 25 Stellen gegen die Exe, die `LARP_TEST_EXE` nennt: Sonnenschatten, Baum-LOD, Glas und die vier Job-Funktionen. Ohne die Variable wird der Test übersprungen. Gegen deine Exe ist er grün. Gegen eine falsche Datei schlägt er fehl, wie er soll.

### 1.3 Unabhängiges Review — erledigt
Ein unabhängiger Reviewer hat alle eigenen Änderungen seit dem VODKA-Import geprüft. Kritische Funde gab es keine. Behoben, jeweils mit einem Test, der vorher fehlschlug:
- **Load boost:** Die Load-Worker teilten sich ein Datei-Handle, sobald ein normaler Worker eine Datei zuerst las. Damit war der Gewinn des Load boost größtenteils weg. Jetzt hat jeder Worker sein eigenes Handle.
- **Load boost:** Ohne platzierten Tick-Hook galt das ganze Spiel als Ladebildschirm. Jetzt startet der Load boost nur mit Tick-Hook und meldet sonst im Log, warum er aus bleibt.
- **Sonnenschatten:** Qualität und Schatten-Shader änderten sich auch dann, wenn der Code-Patch nicht saß. Jetzt nur noch mit platziertem Patch.
- **Streaming lookahead:** Nach dem Ausschalten konnte ein letzter Wert hängen bleiben. Jetzt liest er ausgeschaltet nichts mehr.
- **victory.exe:** Absturzcodes wie 0xC0000005 kommen jetzt unverändert beim Launcher an. Vorher kam nur 1 an.

Verschoben, weil klein:
- Startet der Read-ahead-Thread nicht, bleiben bis zu 8 Dateien offen.
- Der Read-ahead-Abstand zählt schlafende Load-Worker mit.
- Schlägt das Platzieren von Baum-LOD oder Sonnenschatten nach der Byteprüfung fehl, bricht der Start ab, statt zu warnen.

**Shader-Cache:** Seit den Sonnenschatten enthält der Schlüssel der Post-Effekt-Shader ein zusätzliches Byte. Shader mit entfernter Vignette, Verlauf, Tiefenunschärfe oder Hitzeflimmern werden nach dem Update einmal neu übersetzt. Die Behebungen oben ändern keine Shader.

### 1.4 Read-ahead verfeinern — erledigt
- Der Abstand folgt der Zahl laufender Worker: Primär-, Burst- und Load-Worker, auch mit `LARP_DSTORAGE_WORKERS`. Bei 4 Workern ist es der 4. wartende Auftrag, bei 6 der 6.
- Die Dateizuordnung (`CreateFileMappingW`) entsteht einmal pro Datei, beim ersten Hinweis, und lebt so lange wie die Datei.

### 1.5 Streaming lookahead absichern
- Prüfen, ob die Entfernungen des Spiels wirklich in Metern sind. Eine Testfahrt mit Logausgabe der Geschwindigkeit reicht.
- Eine zweite Kameraquelle, falls kein Upscaler läuft. Heute folgt der Lookahead der Kamera nur mit DLSS/FSR/XeSS.

---

## Phase 2: Grafik, nach Aufwand (Code)

### 2.1 Long Shadows (Sonnenschatten Stufe B) — nächstes großes Feature
**Was:** Die vierte Kaskade reicht bis 2000 m, wie bei PengVIn. Ferne Berge und Gebäude werfen Schatten.

**CPU-Teil** (Hooks, übertragbar wie Stufe A):
- `restriction`: hebt die Sperre der vierten Kaskade auf.
- `depth` für C3: streckt die Tiefe ×6.
- `fit`: verschiebt die C3-Grenze ×5, höchstens 2000 m.
- `publish`: korrigiert den Cutoff für kleine Schattenwerfer auch für C3. Die Logik dafür ist in `sun_shadows.rs` schon vorbereitet (`C3_REACH`).

**GPU-Teil** (neu zu bauen):
- Die Resolve-, Mask- und Caster-Shader brauchen Tiefen-Skalierung und Inset als zwei zusätzliche Konstanten. PengVIn schreibt sie in seine Push-Konstanten (`SUN_BIAS_WORD`).
- In VODKA müssen dieselben Programme beim Übersetzen nach DXIL zwei Root-Konstanten lesen. Programm-IDs aus PengVIn: Resolve `0x9de7f4ae`, `0x8d128a5b`, `0x4b86febb`, `0x795ca349`, dazu die Mask- und Caster-Programme.
- Konservative Rasterung für dünne Objekte in C3, etwa Stromleitungen. Die RTX 5070 kann das in D3D12.

**Cache-Auswirkung:** Die betroffenen Shader werden neu übersetzt, ihr Cache-Teil also ungültig.

**Test:** Sonnenuntergang, weite Sicht, Schatten der Berge und Hochhäuser.

### 2.2 Private Schattenziele „Mixed“ (Leistung für Stufe A)
PengVIn zeichnet C0 und C1 in eigene 1024er- und 2048er-Ziele statt in den 4096er-Atlas. Das spart GPU-Zeit bei `sun_shadows = high`. Dafür braucht es eine Umleitung der Render-Ziele im D3D12-Teil (`larp-gpu`).

### 2.3 Sonnenschatten Ultra (Stufe C)
Ein privates 8192er-Ziel. Beim Resolve wird der Deskriptor getauscht. Erst nach 2.1 und 2.2, und nur wenn die 12 GB VRAM reichen. Die Karte kostet rund 128 MB.

### 2.4 RT Custom
**Was:** Reflexionen, Licht und Schatten des Raytracings einzeln ein- und ausschalten, wie bei PengVIn.

**Wie PengVIn es macht:** Jedes Ray-Query-Programm liest vor dem Tracen ein Bit. Ist es gesetzt, sieht es keine TLAS, und seine Strahlen treffen nichts. Das wirkt sofort und baut nichts neu.

**Für VODKA:** Die RT-Programme beim Übersetzen erkennen und vor dem `RayQuery` eine Prüfung auf eine Root-Konstante einsetzen. **Nutzen für dich:** Du kannst die teuren RT-Teile (meist Reflexionen) abschalten und den Rest behalten. Das ist ein FPS-Hebel.

### 2.5 Radiance Cache
PengVIn hängt hinter das Spiel-Programm `0x86e50f87` (`EVALUATE`) einen eigenen Compute-Shader. Er verwendet Lichtproben in der Nähe innerhalb eines Frames wieder. Das ergibt ruhigeres, weniger verrauschtes indirektes Licht. Für VODKA muss der SPIR-V-Shader als HLSL/DXIL neu geschrieben und nach dem Dispatch des Spiels eingefügt werden. Aufwändig, aber gut abgegrenzt.

### 2.6 RT Local Shadows Fix
Du hattest ihn übersprungen. Er steht hier nur, damit er nicht verloren geht: der Unpack- und Composite-Pass, GLSL nach HLSL.

---

## Phase 3: Leistung (Code + Messung)

### 3.1 Shader-Optimierung (der echte Ersatz für PengVINs Treiber-Patch)
Ein eigener NVIDIA-Treiber ist kein gangbarer Weg (siehe `linux-vorteile.md`). Den Gewinn, den PengVIn im Treiber holt, kann VODKA nur in seinem eigenen Übersetzer holen: Konsolen-Code → DXIL (`crates/larp-shader/src/gfx10`).
1. **Messen:** Welche Shader kosten im Spiel am meisten GPU-Zeit? Das braucht eine Messung von dir an festen Stellen: Stadt, Autobahn, Nacht.
2. **Gezielt verbessern:** Für die teuersten Shader besseren DXIL erzeugen, etwa bei Wellenbreite, LDS-Zugriffen und Registerdruck.
3. **Prüfen:** Bildvergleich, gleiche Stelle, gleiche Kamera.

**Cache-Auswirkung:** Jeder geänderte Shader wird neu übersetzt.

### 3.2 Profil für deinen PC
Stand 24.12.2026: erste Fassung eingetragen, **im Spiel noch nicht gemessen**. Grundlage ist das Log vom 23.12. (VODKA 0.9.1, 1440p, DLSS Quality, 5600X): im Median 30 FPS ohne Frame Generation, keine Wartezeit auf die GPU, 9,6 von 10,9 GB VRAM belegt. Die CPU bremst, die Karte hat Luft.

| `settings.ini` | vorher | jetzt | Grund |
| --- | --- | --- | --- |
| `draw_scale` | `default` (100 %) | `70%` | stärkster CPU-Hebel laut VODKA. Passt zu 50 % Fußgängern und Verkehr |
| `bvh_quality` | `ultra` | `default` (high) | PS5-Pro-Zusatz, vermutlich CPU-Last |
| `rt_lod_light_shadows` | `on` | `default` (aus) | wie oben |
| `shadow_long_shadows` | `on` | `default` (aus) | wie oben |
| `shadow_grass_shadows` | `high` | `default` (medium) | wie oben |
| `hdr_peak_brightness` | `1000` | `400` | Der Monitor meldet 460 Nits. Bei 400 erreicht das Bild gemessen rund 450 |
| `neural_rendering` | `on` | `default` (aus) | Laufzeit nicht installiert, war wirkungslos |

- DLSS Quality, Ray Reconstruction, Frame Generation 2x und volle Texturen bleiben: Sie kosten GPU und VRAM, nicht CPU.
- VODKA und 20kVI teilen sich diese Datei. Startet der Americas Launcher VODKA als „PS5 Pro“, schreibt er seine Pro-Werte wieder hinein, also die vier Zeilen mit PS5-Pro-Zusatz.
- Nach dem Wechsel auf den Ryzen 7 5800X3D neu messen und `draw_scale` schrittweise anheben: 80 %, 90 %, 100 %.

### 3.3 Engine-Felder aus „untested“ übernehmen
VODKA kennt viele Engine-Einstellungen, führt sie aber als ungetestet. Kandidaten, die zu deinen Problemen passen:
- `max_tex_upgrades_per_frame`: Texturen werden schneller scharf.
- `tex_lod_scale_global` und `tex_lod_scale_lod`: Textur-Detaildistanz.
- `vehicle_hd_count`: Autos länger in hoher Detailstufe.

Was sich im Spiel bewährt, bekommt eine richtige Option mit Beschreibung in F10.

### 3.4 Slot 2 bei Bedarf (VRAM)
PengVIn hält einen 2,2-GB-Speicherpool des Spiels nur reserviert und belegt ihn stückweise. Das bringt keine FPS, spart aber VRAM. Lohnt sich nur, wenn Phase 0 zeigt, dass die 12 GB knapp werden.

---

## Phase 4: Was wir nicht machen, und warum

| Idee | Grund |
| --- | --- |
| Eigener NVIDIA-Treiber | NVIDIA-GPUs können den AMD-Code der Konsole nicht ausführen. Der Treiber ist geschlossen. Ein veränderter Kerneltreiber braucht abgeschaltete Signaturprüfung |
| PengVINs „Fast Shaders“ (SPIR-V) | nur für Vulkan/AMD. VODKA ersetzt Shader auf eigenem Weg (3.1) |
| Linux-/AMD-Pfade von PengVIn | gehören nicht zum Ziel (Windows + NVIDIA) |
| Undokumentierte Treiber-IDs schreiben | ohne offizielle ID nicht prüfbar. Die Shader-Cache-Größe stellst du selbst in der NVIDIA-Systemsteuerung ein |

---

## Empfohlene Reihenfolge

1. **Phase 0a** (du): Custom Runner 1 nach [americas-launcher.md](americas-launcher.md) einrichten. Ohne das läuft nichts von dem, was gebaut ist.
2. **Phase 0** (du): Grundtest, Texturtest beim Fahren, lange Sitzung für das Leck.
3. ~~1.2 Exe-Bytetest, 1.3 Review, 1.4 Read-ahead~~ erledigt.
4. **1.5** (ich, braucht deine Testfahrt mit Log): Lookahead-Einheiten bestätigen.
5. **Auswertung** deiner Ergebnisse, Fehler beheben, bewährte Optionen als Standard vorschlagen.
6. **2.1 Long Shadows**: der größte sichtbare Gewinn, der noch fehlt.
7. **2.4 RT Custom**: großer FPS-Hebel bei überschaubarem Aufwand.
8. **3.1 Shader-Optimierung**: braucht deine Messung.
9. **3.2 Profil** mit allen bewährten Werten, als Startoptionen für den Americas Launcher.
10. Danach 2.2, 2.5, 2.3 und 3.4 nach Bedarf.

## Für jeden Schritt gilt

- Neue Optionen sind standardmäßig aus, bis Messung und Bildvergleich vorliegen.
- Hooks prüfen die Original-Bytes vor dem Patchen und fallen sonst auf das Original zurück.
- Spieldateien, Logs mit persönlichen Pfaden, Saves und Caches kommen nie ins Repository.
- Bei Shader-Änderungen steht die Cache-Auswirkung in der Anleitung.
- Gemergt wird nach deiner Freigabe.
