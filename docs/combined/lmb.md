# Teile aus larp-more-better (LMB)

Stand: Branch `lmb-ports`. Gebaut, mit Unit-Tests und gegen deine Spiel-Exe geprüft. **Im Spiel noch nicht getestet.**

Quelle ist [larp-more-better](https://github.com/larp-more-better/larp-more-better) 0.8.1 (GPL-3.0-or-later). Dort sind diese Teile meist von Haus aus an. Hier ist jeder für sich schaltbar und **aus**. Sind alle aus, schreibt keiner etwas in den Spielcode.

## Übersicht

| Teil | F10 / `settings.ini` | Variable | Setup-Skript |
| --- | --- | --- | --- |
| Fünf Schutzfunktionen gegen Abstürze und Hänger | `crash_guards` | `LARP_CRASH_GUARDS=1` | `-Lmb schutz` |
| Join-Wake: schlafende Job-Threads wecken | `join_wake` | `LARP_JOIN_WAKE=1` | `-Lmb joinwake` |
| Leichtere Sperren zwischen den Kernen | `spin_fixes` | `LARP_TTAS_SPINFIX=1` | `-Lmb spinfix` |
| Wellen in Scheinwerfer-Schatten | `shadow_bias_fix` | `LARP_D16_BIAS=1` | `-Lmb schatten` |
| Flackern von Pools und Whirlpools | `water_order` | `LARP_WATER_DISTURBER_ORDER=1` | `-Lmb wasser` |
| Abwechslungsreiches Wetter | `varied_weather` | `LARP_WEATHER=varied` | `-Lmb wetter` |

Jede Änderung wirkt erst nach einem Neustart des Spiels. Ist die Variable gesetzt, gilt sie vor F10. `-Lmb alle` schaltet alles ein. Das Skript ohne `-Lmb` nimmt die Variablen wieder heraus, dann gilt F10.

## Was sie tun

**Schutzfunktionen.** Fünf bekannte Stellen, an denen das Spiel sich selbst beendet oder hängen bleibt:
- Mehr Job-Kontexte (4-fach), damit der Vorrat nicht ausgeht. Kleinerer Faktor: `LARP_JOBPOOL_SCALE`.
- Ein voller Element-Vorrat liefert „leer“, statt das Spiel anzuhalten.
- Die Listen des Fahrzeug-Puffers können nicht mehr endlos im Kreis laufen.
- Datensätze mit 16-Bit-Zähler laufen nicht mehr über.
- Kind-Objekte, die es nicht mehr gibt, werden übersprungen.

Einzeln abschalten: `LARP_VEH_FREELIST_GUARD`, `LARP_VEH_LOCK`, `LARP_RECSET_GUARD`, `LARP_CHILD_GUARD`, jeweils `=0`.

**Join-Wake.** Wartet der Haupt-Thread auf Jobs, die noch in der Schlange stehen, weckt er dafür schlafende Arbeiter. `LARP_JOIN_WAKE=report` zählt nur und ändert nichts. LMB hebt zusätzlich die Priorität des Haupt-Threads an. Das ist hier weggelassen, `LARP_MAIN_PRIO=1` holt es zurück.

**Leichtere Sperren.** Drei kleine Spielfunktionen, die jeder Job-Thread ständig aufruft, machen dasselbe mit weniger Verkehr zwischen den Kernen.

LMB nennt für beide CPU-Teile **keine Messwerte**. Ob sie auf deinem PC etwas bringen, zeigt nur der Vergleich.

**Scheinwerfer-Schatten.** Das Spiel nutzt hier 16-Bit-Tiefe, auf dem PC stehen dafür 24 Bit. Der Tiefenversatz wurde dadurch 256-mal zu klein, und es entstehen Wellen.

**Wasser.** Wellen und Schaum bleiben in dem Bild, für das sie berechnet wurden.

**Wetter.** Zwischen dem Wetter des Story-Kapitels kommen Phasen mit Wolken, Regen und Sturm, je 4 bis 48 Spielstunden. Etwa 40 % der Zeit bleibt das normale Wetter. Missionen behalten ihr eigenes.
- `LARP_WEATHER_VARIANCE`: `low`, `medium`, `high` (Standard) oder `extreme`.
- Es ersetzt `LARP_WEATHER_FIX=1`, denn beide steuern dasselbe Wetter. Die Variable darf stehen bleiben. Kann das Wetter nicht starten, gilt sie wieder.
- `LARP_RAIN_FIX=1` läuft weiter mit.

## Shader-Cache

- **Schatten-Fix:** Beim ersten Start baut der Treiber nur die betroffenen Schatten-Pipelines einmal neu. Übersetzte Shader bleiben. Nach dem Ausschalten gelten wieder die alten Pipelines.
- **Alle anderen:** keine Auswirkung.

## So testest du

Immer nur einen Teil einschalten, sonst weißt du nicht, welcher geholfen oder geschadet hat.

1. **Bild:** erst `schatten` (nachts im Auto, Schatten im Scheinwerferlicht ansehen), dann `wasser` (Pool oder Whirlpool).
2. **Wetter:** `wetter`, eine Weile frei herumfahren, dann eine Mission starten.
3. **CPU:** `joinwake`, danach `spinfix`. Gleiche Stelle in der Stadt, gleiche Uhrzeit, je zwei Läufe mit und ohne. FPS, 1%-Lows und Frametime aus F9 vergleichen, wie in [performance.md](performance.md). Beide Läufe mit derselben CPU machen.
4. **Schutz:** einschalten, wenn das Spiel abstürzt oder hängt. Ohne solche Fälle bemerkst du nichts.

| Teil | Logzeile, wenn er aktiv ist |
| --- | --- |
| Schutz | `crash guards   placed; …` |
| Join-Wake | `join wake: active on TaskGraph_WaitAndReset` |
| Sperren | `hook: LARP_TTAS_SPINFIX active` |
| Schatten | `shadow bias (shadow_bias_fix, LARP_D16_BIAS): …` |
| Wasser | `water order: on for build 1.0.2.1` |
| Wetter | `weather: varied weather on, variance high` |

## Geprüft

Ein Test lädt eine Kopie der Spiel-Exe in den Speicher, setzt alle Hooks in der Reihenfolge des Runners und vergleicht jedes Byte des Spielcodes. Spielcode läuft dabei nicht.

```powershell
$env:LARP_TEST_EXE = '<Pfad zur Exe des Spiels>'
cargo test -p larp --bin vodka hook_sites -- --ignored --nocapture
```

Ergebnis gegen deine Exe:
- Alle Stellen passen: Schutz 9, Join-Wake 3, Sperren 3, Wasser 16, Wetter 1.
- Keine zwei Hooks schreiben auf dieselben Bytes.
- Sind die Teile aus (`LARP_TEST_PARTS=off`), schreiben sie nichts.

Nicht dabei sind die Stellen der Upscaler (DLSS, FSR, XeSS), die Tasten-Symbole und alles, was erst im laufenden Spiel passiert.

## Weggelassen

- LMBs Shader-Übersetzer, Launcher und F10-Menü: ersetzen große Teile von VODKA statt sie zu ergänzen.
- Neu übersetzte Spielfunktionen (`LARP_RECOMP=1`): auch dort nicht von Haus aus an.
- Zusätzliches Warten an Sperren, die keins verlangen (`spin_floor`): kostet CPU-Zeit, und deine CPU ist schon voll ausgelastet.

## Herkunft

Wetter: Beer 0.13.0 von Foxhound, über LMB. Schatten-Korrektur: aus Beer, über LMB. Reihenfolge des Wassers: @Phantom (LMB #217).
