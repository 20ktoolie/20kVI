# 20kVI im Americas Launcher

So startet der Americas Launcher diesen Runner statt des originalen VODKA. Der normale Vodka-Eintrag bleibt dabei unverändert. Du kannst jederzeit zurückwechseln.

## 1. Custom Runner 1 einrichten

1. Im Launcher **Custom Runner 1** öffnen.
2. Als Git-URL `https://github.com/20ktoolie/20kVI` eintragen.
3. **Build** drücken. Der Launcher klont das Repository und baut es mit `cargo +stable … build --release --workspace`. Der erste Build dauert einige Minuten.
   Viele Warnungen `use of deprecated method … fetch_update` sind normal. Rust 1.100 hat die Funktion umbenannt, am Ergebnis ändert das nichts. Die Warnung `Cannot locate the profile folder` darf dagegen nicht mehr erscheinen: Sie bedeutet, dass die Ersatz-Shader fehlen (behoben seit Commit „build: find the profile folder in Cargo's new build layout“).
4. Nach dem Build liegen in `target\release` zwei Programme:
   - `vodka.exe` ist der Runner.
   - `victory.exe` ist der Name, den der Custom-Platz startet. Es startet `vodka.exe` daneben mit denselben Argumenten. Beendet der Launcher es, endet das Spiel mit.
   - Daneben liegt der Ordner `shader-replace` mit rund 200 Dateien. Fehlt er, fehlen Sonnenschatten, Farbfilter und die anderen Ersatz-Shader.

## 2. Startoptionen für Custom Runner 1

Die Laufzeitdateien für DLSS, Streamline, FSR, XeSS und den MFG-Unlocker kommen über den **Runtime**-Download des Launchers. Sie liegen im Ordner des normalen Vodka-Eintrags, nicht im Build. Die Startoptionen zeigen deshalb dorthin.

| Variable | Wert |
| --- | --- |
| `LARP_DLSS_PATH` | `%LOCALAPPDATA%\AmericasLauncher\sources\vodka\target\release\dlss` |
| `LARP_STREAMLINE_DIR` | `%LOCALAPPDATA%\AmericasLauncher\sources\vodka\target\release\streamline` |
| `LARP_FSR_PATH` | `%LOCALAPPDATA%\AmericasLauncher\sources\vodka\target\release\fsr` |
| `LARP_XESS_PATH` | `%LOCALAPPDATA%\AmericasLauncher\sources\vodka\target\release\xess` |
| `LARP_MFG_UNLOCKER` | `%LOCALAPPDATA%\AmericasLauncher\sources\vodka\target\release\mfg\MFGUnlocker.dll` |
| `LARP_NO_MODS` | `0` |

Falls der Launcher `%LOCALAPPDATA%` nicht auflöst (DLSS fehlt dann im F10-Menü), den Pfad ausgeschrieben eintragen.

**Übernehmen** aus deinen Vodka-Startoptionen: `LARP_WEATHER_FIX`, `LARP_RAIN_FIX`, `LARP_RT`, `LARP_OWNED` und das Zusatzargument `-skipToIIS`.

**Nicht übernehmen:** `LARP_DSTORAGE_WORKERS`. Ist es gesetzt, bleibt der Load boost aus. Der Read-ahead passt sich inzwischen an jede Worker-Zahl an. Für den Vergleich der Ladezeiten aber erst ohne diese Variable testen.

**Neue Schalter** (alle standardmäßig aus, alle auch im Spiel unter F10 einstellbar):

| Variable | Wirkung | F10 |
| --- | --- | --- |
| `LARP_READ_AHEAD=on` | Liest die nächsten DirectStorage-Daten in den Windows-Cache vor | Graphics → Detail |
| `LARP_STREAM_LOOKAHEAD=1.5` | Lädt Texturen dort, wo du in 1,5 s sein wirst | Graphics → Detail |
| `LARP_STREAM_REACH=1.5` | Fordert feine Texturstufen auf 1,5-facher Entfernung an, auch im Stand | Graphics → Detail |
| `LARP_LOAD_BOOST=on` | Mehr Lade-Worker, solange das Spiel lädt | Graphics → Detail |
| `LARP_FAST_CPU_JOBS=1` | AVX2-Versionen von vier Job-Funktionen des Spiels | Graphics → Detail |
| `LARP_UNDERWATER_GLASS=on` | Glas unter Wasser zeigt die Szene statt Schwarz | Graphics → Effects |

Dazu kommen sechs Teile aus larp-more-better, siehe [lmb.md](lmb.md).

Sonnenschatten, Farbfilter, Baum-LOD und Sichtweite bis 300 % stellst du im F10-Menü ein. Die Werte landen in `settings.ini` neben `vodka.exe`.

## 3. Prüfen, ob es unser Runner ist

- Im Log stehen beim Start eigene Zeilen, z. B. `glass … under water it keeps the scene copy …`, sobald der Glas-Fix an ist.
- Im F10-Menü gibt es unter Graphics → Detail die Einträge **Read-ahead** und **Streaming lookahead**. Draw distance geht bis 300 %.

## 4. Zurück zum originalen VODKA

Im Launcher wieder **Vodka** auswählen. Dessen Ordner und Startoptionen hat 20kVI nicht verändert.

## 5. Updates

Neue Commits auf `main` holt der Launcher beim nächsten Update des Custom-Platzes. Shader-Änderungen bauen den Shader-Cache beim ersten Start neu auf. Der erste Start nach so einem Update dauert länger.

## 6. Hook-Bytes vor einem Test prüfen (optional)

Ein Test vergleicht die Stellen, an denen 20kVI das Spiel patcht, mit deiner Exe. Er braucht das Repository und Rust:

```powershell
$env:LARP_TEST_EXE = '<Pfad zur Exe des Spiels>'
cargo test -p larp-game --test exe_bytes -- --nocapture
```

Grün bedeutet, dass alle 25 Stellen zur Exe passen. Rot nennt jede Stelle, die abweicht. Dann den Patch nicht testen.

Ein zweiter Test setzt fast alle Hooks auf eine Kopie der Exe im Speicher und prüft, dass sich keine überschneiden. Siehe [lmb.md](lmb.md#geprüft).

## Ungeprüft

- Ob der Launcher `%LOCALAPPDATA%` in Startoptionen auflöst.
- Ob der Custom-Platz einen eigenen Runtime-Download anbietet. Wenn ja, kannst du stattdessen den nehmen und die Pfade auf `{sourceDir}\target\release\…` setzen wie beim Vodka-Eintrag.
- Das Verhalten im Spiel. Dafür gilt Phase 0 in [roadmap.md](roadmap.md).
