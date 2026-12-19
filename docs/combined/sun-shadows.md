# Sonnenschatten Hoch: Spieltest

Stufe A der erweiterten Sonnenschatten, portiert aus PengVIn. Mit `high` bekommt der Titel einen 4096er-Schatten-Atlas statt 2048 pro Kaskade, und die nahen Kaskaden C1 und C2 reichen weiter (C1 ×2, C2 ×3,1). Long Shadows und Ultra folgen in späteren Stufen.

## Getrennt vom normalen VODKA aufsetzen

1. Kopiere deinen VODKA-Ordner (mit `vodka.exe`, `vodka-launcher.exe` und den Runtimes) in einen neuen Ordner, zum Beispiel `VODKA-Combined`.
2. Lege in diesem Ordner leere Ordner `data` und `cache` an. Dann nutzt diese Kopie eigene Einstellungen und einen eigenen Shader-Cache. Dein normales VODKA bleibt unberührt.
3. Ersetze in der Kopie `vodka.exe` und den Ordner `shader-replace` durch die aus `GTA6-Runner-Combined\target\release\`.
4. Starte für den Test am sichersten direkt `vodka.exe` per Kommandozeile (siehe unten). Ob der Launcher einen Core aus einem anderen Build ohne Rückfrage verwendet, ist nicht geprüft.

**Erster Start:** Der Shader-Übersetzer hat sich geändert. Deshalb bereitet VODKA beim ersten Start alle Shader neu vor, das dauert spürbar länger. Danach geht es wieder normal schnell.

## Einschalten

- Im Spiel: **F10 → Advanced → Shadows and ray tracing → Sun shadows (extended) → high**. Danach das Spiel neu starten, die Änderung wirkt erst beim nächsten Start.
- Oder per Kommandozeile: Vor dem Start `LARP_SUN_SHADOWS=1` setzen.

```powershell
$env:LARP_SUN_SHADOWS = "1"; .\vodka.exe run 'PFAD\ZUM\SPIEL\game_scarlett_master.exe' --execute
```

Mit `high` wird die Sonnenschatten-Qualität des Spiels automatisch auf High gesetzt. Ausnahme: Du hast sie ausdrücklich auf Low gestellt.

## Ist es aktiv?

In der Konsolenausgabe bzw. im Log von `vodka.exe` sollten diese Zeilen erscheinen:

- `sun shadows    high (4096 atlas, C1/C2 fit)`: Die Hooks sitzen.
- `sun shadow atlas requested … width=4096`: Das Spiel hat den großen Atlas angelegt.
- `sun tiles: shadow tile classifier patched`: Der Shader-Patch ist aktiv. Die Zeile erscheint nur, wenn das Programm neu übersetzt wurde, also beim ersten Start.

Erscheint statt der ersten Zeile `hook: sun shadows: title+0x… is not the code the table names`, passt die Spiel-Exe nicht. Dann bleibt alles beim Original.

## Worauf achten

Teste am besten bei tief stehender Sonne (morgens oder abends) und vergleiche einmal mit `native` und einmal mit `high`:

1. **Schärfe:** Schatten von Zäunen, Laternen und Ästen in etwa 10, 30 und 100 m Entfernung. Mit `high` sollten sie in 10 bis 100 m deutlich schärfer sein.
2. **Kaskaden-Übergänge:** Drehe die Kamera langsam. Achte auf Linien oder Sprünge, an denen die Schattenschärfe wechselt, und auf Schatten, die aufploppen oder verschwinden.
3. **Fehler:** Schwarze Kacheln oder Quadrate im Sonnenlicht, flackernde Schatten, fehlende Schatten kleiner Objekte (Mülleimer, Schilder) in mittlerer Entfernung.
4. **Leistung:** FPS und Frametime im F9-Overlay an derselben Stelle, mit und ohne `high`. Rechne mit etwas mehr GPU-Last und rund 100 MB mehr VRAM.

## Zurückschalten

F10 → Sun shadows (extended) → **native** und das Spiel neu starten. Oder `LARP_SUN_SHADOWS=0` setzen. Das Spiel läuft dann wieder exakt mit dem Code von VODKA 0.8.1.

## Bekannte Grenzen von Stufe A

- PengVIn rendert die beiden nahen Kaskaden in kleinere Zwischenziele und spart damit GPU-Zeit. Das fehlt hier noch: Alle Kaskaden zeichnen direkt in den 4096er-Atlas.
- Der Classifier besteht aus zwei Shader-Hälften. Falls VODKA für eine davon schon eine eigene Regel hat, bleibt sie unverändert. Mögliche Folge sind Kachelfehler (Punkt 3 oben). Dann bitte melden.
