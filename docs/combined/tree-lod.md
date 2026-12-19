# Baum-Detaildistanz: Spieltest

Der Tree LOD aus PengVIn lässt Bäume ihr volles 3D-Modell weiter in die Ferne behalten, statt früh zu flachen Billboards zu werden. Die Wirkung ist auf 500 m begrenzt, mit derselben 20-m-Überblendung wie im Original.

## Einschalten

- Im Spiel: **F10 → Graphics → Detail → Tree detail distance**, Werte von 1 (Original) bis 10.
- Per Kommandozeile: Vor dem Start `LARP_TREE_LOD_DISTANCE=4` setzen.

**Wichtig:** Die Hooks werden nur eingebaut, wenn beim Start ein Wert über 1 eingestellt ist. Willst du von 1 auf mehr wechseln, musst du einmal neu starten. Danach kannst du live zwischen 2 und 10 wechseln. Zurück auf 1 verhält sich das Spiel wie das Original.

## Ist es aktiv?

Im Log von `vodka.exe`:

- `tree LOD       x4`: Die Hooks sitzen.
- Sobald Bäume in Sicht sind: `tree LOD: drawable scale`, `tree LOD: group activation`, `tree LOD: mesh map requests`.

Erscheint stattdessen `hook: tree LOD: title+0x… is not what the table names`, passt die Spiel-Exe nicht. Dann bleibt alles beim Original.

## Worauf achten

Am besten an einem erhöhten Punkt mit Blick über Wald oder bewaldete Hügel testen:

1. **Weite:** Bäume in 100 bis 500 m sollten als 3D-Modelle statt Billboards erscheinen, mit weniger sichtbarem Wechsel beim Heranfahren.
2. **Lücken:** Achte auf fehlende Bäume oder Löcher im Wald in mittlerer Entfernung, besonders beim schnellen Fahren und beim Drehen der Kamera.
3. **Flackern:** Achte auf Bäume, die zwischen Modell und Billboard hin- und herspringen.
4. **Leistung:** Vergleiche FPS und Frametime im F9-Overlay an derselben Stelle mit 1, 4 und 10. Höhere Werte kosten CPU- und GPU-Zeit.

## Small Objects

Die Grenze, ab der kleine Objekte nicht mehr gezeichnet werden, hat VODKA schon. Du findest sie unter **F10 → Advanced → Textures and distance → Small object cutoff** (Feld `small_cull_threshold`). Kleinere Werte zeichnen mehr kleine Objekte.
