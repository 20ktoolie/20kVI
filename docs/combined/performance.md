# Warum PengVIn mehr FPS hat, und was davon übertragbar ist

Die Analyse stützt sich nur auf den Code beider Runner. Gemessen ist nichts, die Zahlen im Spiel musst du selbst erheben.

## 1. Der Hauptgrund: ein eigener AMD-Grafiktreiber (nicht übertragbar)

PengVIn bringt einen gepatchten Mesa-Treiber mit (`patches/mesa.patch`, über 13.000 Zeilen in RADV und dem Shader-Compiler ACO). Damit läuft der Shadercode der Konsole fast unverändert auf RDNA-Karten. Die Konsole hat selbst eine AMD-GPU, die Befehle passen also direkt.

VODKA muss jeden Shader von AMD-Maschinencode nach DXIL übersetzen, damit Nvidia ihn ausführen kann. Dabei geht Optimierung verloren: Wellenbreite, LDS-Zugriffe und Registernutzung passen nicht 1:1. Außerdem gibt es Übersetzungs- und Kompilierzeit.

Für eine RTX 5070 gibt es keinen solchen Weg. Nvidia lässt keinen eigenen Treiber für fremden Maschinencode zu. Das ist der größte Teil des Abstands, und er bleibt.

## 2. Schnellere CPU-Funktionen (übertragen: `fast_cpu_jobs`)

PengVIn ersetzt vier der am häufigsten laufenden CPU-Funktionen des Spiels durch eigene AVX2-Versionen, die dieselbe Arbeit tun:

| Funktion | Was sie macht |
|---|---|
| `index_lookup` | Schlüssel → Index in den Tabellen des Spiels |
| `sphere_select` | Welche Kugeln (Objekte) liegen um einen Punkt, 8 auf einmal |
| `recycle_buckets` | Leert eine Bucket-Tabelle in ihre Freiliste |
| `release_dependencies` | Gibt im Job-System die Folge-Jobs eines fertigen Jobs frei |

Dieselbe Exe und dieselbe x86-CPU-Architektur, also direkt übertragbar. Dein Ryzen 5 5600X hat AVX2, FMA und POPCNT.

- **Einschalten:** F10 → Graphics → Detail → **Fast CPU jobs → on**, dann neu starten. Oder vor dem Start `LARP_FAST_CPU_JOBS=1` setzen.
- **Prüfen:** Im Log steht `fast CPU jobs  index_lookup, sphere_select, recycle_buckets, release_dependencies`.
- **Wann es hilft:** Wenn die CPU limitiert, etwa in dichten Stadtteilen, beim schnellen Fahren und mit hohen Sichtweiten. Bist du GPU-limitiert, ändert sich wenig.
- **Standard ist aus,** bis Messungen zeigen, dass es stabil und schneller ist.

## 3. Weitere übertragbare Punkte (noch nicht gebaut)

- **Kleinere Zwischenziele für die Sonnenschatten (Modus „Mixed“):** PengVIn zeichnet die nahen Kaskaden C0 und C1 in eigene 1024er- und 2048er-Ziele statt in den 4096er-Atlas. Das spart GPU-Zeit bei `sun_shadows = high`. Stufe A hat das weggelassen. Es braucht eine Umleitung im D3D12-Teil von VODKA.
- **Slot 2 bei Bedarf:** PengVIn hält einen 2,2-GB-GPU-Speicherpool des Spiels nur reserviert und belegt ihn stückweise. Das spart VRAM, ändert aber kaum die FPS. Interessant nur, falls die 12 GB der RTX 5070 knapp werden.

## Was VODKA schon hat

Vieles, was PengVIn an Leistung holt, hat VODKA auf eigenem Weg:

- vorbereitete Shader-Caches (`prepare-shaders`)
- DLSS 4 mit Frame Generation und Multi Frame Generation
- Reflex
- eigene Korrekturen für langsame Shader (Wellenbreite, LDS)
- Streaming-Hooks

Diese Teile auszutauschen bringt nichts.

## So misst du fair

1. Dieselbe Stelle, dieselbe Uhrzeit im Spiel, dieselben Einstellungen.
2. Einmal mit `fast_cpu_jobs` off und einmal mit on, jeweils nach einem normalen Warm-up.
3. FPS, 1%-Lows und Frametime aus dem F9-Overlay notieren, ohne Aufnahme-Tools nebenbei.
