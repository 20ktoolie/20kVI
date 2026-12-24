# Teile aus larp-more-better (LMB) 0.8.1: Design

Stand: 2026-12-24

## Absicht

LMB 0.8.1 ist wie dieser Runner aus larp entstanden und zielt auf dieselbe Spiel-Exe (BLAKE3 `b99f876b…239e93`). Einige seiner Host-Hooks fehlen hier: Schutz vor bekannten Abstürzen, zwei CPU-Eingriffe und drei Bildkorrekturen. Sie werden einzeln übernommen.

## Ansätze

1. **Modul für Modul portieren** (gewählt). Jeder Teil bekommt einen eigenen Commit und einen eigenen Schalter; das Risiko bleibt pro Teil begrenzt.
2. LMB ganz einmischen. Verworfen: rund 800.000 Zeilen, allein in `larp-gpu` über 100 abweichende Dateien, dazu ein eigener Shader-Übersetzer.
3. Auf LMB als Basis wechseln und die PengVIn-Ports dort neu bauen. Verworfen: Alle bisherigen Messungen und Bildvergleiche gelten für VODKA 0.8.1.

## Regeln

- Jeder Teil ist **standardmäßig aus**. Ohne Schalter bleibt jedes Byte des Titels so wie bisher. LMB hat dieselben Teile standardmäßig an; das wird bewusst nicht übernommen.
- Vor jedem Patch werden die Original-Bytes geprüft. Weicht etwas ab, bleibt der Code des Titels, und das Log sagt es.
- Kein Teil liest oder schreibt Dateien des Titels.
- Quelle und Lizenz (GPL-3.0-or-later) stehen im Dateikopf.

## Teile

| Teil | Schalter | Wirkung |
|---|---|---|
| Schutz (fünf Stück) | `crash_guards` / `LARP_CRASH_GUARDS=1` | Job-Pool ×4, voller Element-Pool gibt „nichts“ statt `int3`, Freiliste der Fahrzeugpuffer gegen Schleifen, 16-Bit-Überlauf der Record-Sets, Kind-Objekt ohne vtable |
| Join-Wake | `join_wake` / `LARP_JOIN_WAKE=1` | Weckt vor dem Warten des Hauptthreads so viele Job-Arbeiter, wie Jobs anstehen |
| Spinlock | `spin_fixes` / `LARP_TTAS_SPINFIX=1` | Sperre liest erst und tauscht dann, `PAUSE` bei Konkurrenz, Frame-Heap ohne Division |
| Schatten-Bias | `shadow_bias_fix` / `LARP_D16_BIAS=1` | Depth-Bias auf D16-Zielen ×256 (Einheit der Konsole ist 24 Bit) |
| Wasser | `water_order` / `LARP_WATER_DISTURBER_ORDER=1` | Reihenfolge der Wasserstörungen gegen ihre Rotation |
| Wetter | `varied_weather` / `LARP_WEATHER=varied` | Wechselndes Wetter über die Skriptbefehle des Titels |

Die fünf Schutzfunktionen teilen sich einen F10-Schalter; die Einzelvariablen aus LMB (`LARP_JOBPOOL_SCALE`, `LARP_VEH_FREELIST_GUARD`, `LARP_VEH_REALLOC_FREE`, `LARP_VEH_LOCK`, `LARP_RECSET_GUARD`, `LARP_CHILD_GUARD`) schalten einzelne davon ab, damit man einen Fehler eingrenzen kann.

## Nicht übernommen

Shader-Übersetzer, Launcher, F10-Oberfläche, nachgebaute Titel-Funktionen (`LARP_RECOMP`; LMB hat dafür selbst +0,39 ms gemessen). LPT-Scheduler, Record-Pool, Range-Allocator und Fence-Wait sind hier schon vorhanden.

## Offen

LMB nennt keine Messwerte für Join-Wake und die Spinlock-Änderung. Ob sie auf einer CPU mit 11 von 12 ausgelasteten Threads helfen, zeigt erst ein A/B-Lauf im Spiel. Beide bleiben bis dahin aus.

## Shader-Cache

Nur der Schatten-Bias ändert Pipeline-Zustand: Beim ersten Start mit dem Schalter baut der Treiber die Pipelines mit D16-Ziel und Bias neu. Übersetzte Shader bleiben gültig.
