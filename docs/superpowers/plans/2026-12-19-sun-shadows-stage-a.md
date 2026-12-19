# Sonnenschatten Hoch (Stufe A): Umsetzungsplan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Eine neue Option `sun_shadows = high` gibt dem Titel einen 4096er-Sonnenschatten-Atlas mit weiter reichenden Kaskaden C1/C2, portiert aus PengVIn.

**Architecture:** Die CPU-Seite kommt aus PengVIns `apps/pengvin/src/shadows.rs`: dieselben Call-Site-Hooks, dieselben RVAs (gleiche Exe, BLAKE3 `b99f876b…239e93`), installiert in `apps/larp` neben den übrigen Hooks. Der Tile-Classifier-Patch (PengVIn `c2::classify`) wird zu einem weiteren `Strips`-Eintrag in `larp-shader/src/emit/postfx.rs`. Damit landet er automatisch im Shader-Cache-Key. Die Option ist eine eigene Layer-Einstellung (`Target::SunShadows`), standardmäßig `native` = Verhalten von VODKA 0.8.1.

**Tech Stack:** Rust 1.98.1 (rust-toolchain.toml), Windows x64, `core::arch::naked_asm!`.

**Spec:** `docs/superpowers/specs/2026-12-19-combined-runner-design.md`, Abschnitt „Feature 1: Sonnenschatten“, Stufe A.

## Global Constraints

- Mit `sun_shadows = native` (Standard) ändert sich nichts gegenüber VODKA 0.8.1: kein Hook, kein Shader-Patch, gleiche Cache-Keys.
- Nur für die Exe mit BLAKE3 `b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93`. Für andere Builds gibt es eine Warnung und kein Patch.
- Alle Hook-Bytes werden geprüft, bevor auch nur eine Stelle gepatcht wird: alles oder nichts.
- Nicht in Stufe A: Long Shadows (`restriction`-Hook, C3-Tiefe), Ultra (8192er-Ziel), PengVIns private Mixed-Ziele, Launcher-UI. Die Option ist per F10, Settings-Datei und `LARP_SUN_SHADOWS` erreichbar.
- Herkunft im Modulkopf vermerken: „Ported from PengVIn `apps/pengvin/src/shadows.rs` (GPL-3.0)“.

## Review Focus

1. **Titel-Schattenqualität auf Low oder Medium:** Der Sizing-Hook greift nur bei Preset 2 (High). Mit `sun_shadows = high` muss `directional_shadow_quality` deshalb auf High gezwungen werden, außer der Nutzer hat ausdrücklich Low gewählt. Test in Task 3.
2. **Hook-Byte stimmt an einer Stelle nicht:** Dann wird nichts gepatcht und eine Warnung geloggt, kein Teilzustand. Test in Task 4 (`verify_all` mit manipuliertem Byte).
3. **Classifier-Programm hat schon eine VODKA-Code-Regel** (`ruled`): Dann gibt es keinen Patch und genau eine Info-Zeile im Log. Das ist gewollt, aber nur im Spiel sichtbar. Wird im Test-Checkliste-Abschnitt von Task 5 vermerkt.
4. **Option während des Spiels umgeschaltet:** `When::Start`. F10 zeigt „nach Neustart“, und erst ab dem nächsten Start wird gepatcht. Test in Task 3 (Setting ist `When::Start`).
5. **Kamera mit ungewöhnlichen Kaskaden-Ebenen** (nicht aufsteigend, nicht endlich, Überlappung): `fit_planes` lässt sie unverändert. Test in Task 2 (portiert).

---

### Task 1: Hook-Tabelle `SunShadows`

**Files:**
- Modify: `crates/larp-game/src/mips.rs` (an `CallSite` die Methode `target()`)
- Modify: `crates/larp-game/src/hooks.rs` (Struct, Feld in `Hooks`, Eintrag in `HOOKS`, Tests)

**Interfaces:**
- Produces: `larp_game::hooks::SunShadows { sizing: [CallSite; 4], levels: CallSite, depth: CallSite, fit: CallSite, publish: CallSite }`, das Feld `Hooks::sun_shadows: Option<SunShadows>` und `CallSite::target(&self) -> usize` (RVA des Aufgerufenen).

- [ ] **Step 1: Failing test** in `hooks.rs` `mod tests`:

```rust
#[test]
fn sun_shadow_sites_call_the_pengvin_targets() {
    let s = hooks("b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93")
        .and_then(|h| h.sun_shadows).unwrap();
    assert!(s.sizing.iter().all(|c| c.target() == 0x1CE_8BB0));
    assert_eq!(s.levels.target(), 0x328_F680);
    assert_eq!(s.depth.target(), 0x98_0150);
    assert_eq!(s.fit.target(), 0x98_05C0);
    assert_eq!(s.publish.target(), 0x53D_0280);
}
```

- [ ] **Step 2:** `cargo test -p larp-game sun_shadow_sites` schlägt fehl (Feld fehlt).
- [ ] **Step 3:** Implementieren. `CallSite::target` = `rva + 5 + i32::from_le_bytes(bytes[1..5])`. Die Tabellenwerte werden wörtlich aus PengVIn `crates/pengvin-game/src/hooks/table.rs` übernommen (Gruppe `shadows`, ohne `restriction`): sizing `0xCC_38E6 [E8 C5 52 02 01]`, `0xCC_39E2 [E8 C9 51 02 01]`, `0x5A4_0F85 [E8 26 7C 2A FC]`, `0x5AD_0AAE [E8 FD 80 21 FC]`; levels `0x1CE_8C0B [E8 70 6A 5A 01]`; depth `0x97_E579 [E8 D2 1B 00 00]`; fit `0x97_E023 [E8 98 25 00 00]`; publish `0x97_F542 [E8 39 0D A5 04]`. Mit Doc-Kommentaren wie die übrigen Gruppen.
- [ ] **Step 4:** Der Test läuft durch, ebenso `cargo test -p larp-game`.
- [ ] **Step 5:** Commit `game: sun shadow hook sites (from PengVIn)`.

### Task 2: Reine Schatten-Logik `sun_shadows.rs`

**Files:**
- Create: `apps/larp/src/sun_shadows.rs` (Modul in `main.rs` eintragen)

**Interfaces:**
- Produces (Modul-intern, `pub(crate)`):
  - `const WIDTH: u32 = 4096`, `const TRIM: f32 = 0.13`
  - `struct Fit { middle: bool, outer: bool }`
  - `fn sized(out: [u32; 2], preset: u32, alternate: u32, slot: u8) -> Option<[u32; 2]>`: `Some([WIDTH, 4*WIDTH])` nur bei `preset == 2 && alternate == 0 && slot <= 1 && out == [2048>>slot, 4*(2048>>slot)]`
  - `fn fit_planes(planes: &mut [[f32; 4]; 4], high: bool) -> Fit`: wie PengVIn mit `long = false`, also `outer` immer false
  - `fn trim_bounds(lo, hi, previous: [f32; 2], sphere)` und `fn centre`: wörtlich aus PengVIn
  - `unsafe fn adjust(record: *mut u8, selector: *mut i32, fit: Fit)`: wörtlich aus PengVIn

- [ ] **Step 1: Failing tests** aus PengVIn `shadows.rs` übernehmen und anpassen: `quality_and_long_distance_move_independent_planes` (nur `long = false`: planes `[3.5, 22, 124, 159]` bei high, unverändert bei native), `reject_invalid_or_overlapping_cameras`, `caster_cutoffs_and_fourth_selector_follow_only_their_own_fit`, `fit_keeps_the_forward_edge_and_light_depth`, `caster_fit_tracks_diagonal_and_untrimmed_projections`, `invalid_caster_radius_leaves_both_inputs_alone`. Neu dazu:

```rust
#[test]
fn only_the_series_x_two_to_one_atlas_grows() {
    assert_eq!(sized([2048, 8192], 2, 0, 0), Some([4096, 16384]));
    assert_eq!(sized([1024, 4096], 2, 0, 1), Some([4096, 16384]));
    assert_eq!(sized([2048, 8192], 1, 0, 0), None);
    assert_eq!(sized([2048, 8192], 2, 1, 0), None);
    assert_eq!(sized([2048, 8192], 2, 0, 2), None);
    assert_eq!(sized([2048, 4096], 2, 0, 0), None);
}
```

- [ ] **Step 2:** `cargo test -p larp sun_shadows` schlägt fehl.
- [ ] **Step 3:** Implementieren (Bodies aus PengVIn übernehmen).
- [ ] **Step 4:** Alle Tests in `sun_shadows` laufen durch.
- [ ] **Step 5:** Commit `larp: sun shadow fit logic (from PengVIn)`.

### Task 3: Einstellung `sun_shadows`

**Files:**
- Modify: `crates/larp-game/src/settings.rs` (Variante `Target::SunShadows`, `layer_default` → `"native"`, `in_block` → false, neuer `Setting`)
- Modify: `crates/larp-hle/src/settings.rs` (`ours`: Wert speichern; Getter; Erzwingen von `directional_shadow_quality`)
- Modify: `crates/larp-hle/src/settings/menu/catalog.rs` (Zeile „Sun shadows (extended)“)

**Interfaces:**
- Produces: `larp_hle::settings::sun_shadows_high() -> bool` (false, solange die Einstellungen nicht geladen sind), `larp_hle::settings::sun_shadow_quality(title: Option<f64>, high: bool) -> Option<f64>` (rein, für den Test). Ruft `larp_gpu::shader_cache::ask_sun_tiles(bool)` aus Task 5 auf.

Setting: `key: "sun_shadows"`, `page: Page::Picture`, `label: "Sun shadows (extended)"`, `about: "Experimental, game build 1.0.2.1 only. High: four times the sun shadow map and further-reaching near cascades (from PengVIn). Costs GPU time and about 100 MB VRAM."`, `choices: &[c("native", 0.0), c("high", 1.0)]`, `when: When::Start("the title's code is patched for it once, before it runs")`, `env: Some("LARP_SUN_SHADOWS")`.

- [ ] **Step 1: Failing tests** in `larp-hle/src/settings.rs`:

```rust
#[test]
fn extended_sun_shadows_raise_the_title_quality_unless_low() {
    assert_eq!(sun_shadow_quality(Some(1.0), true), Some(2.0));
    assert_eq!(sun_shadow_quality(Some(3.0), true), Some(2.0));
    assert_eq!(sun_shadow_quality(None, true), Some(2.0));
    assert_eq!(sun_shadow_quality(Some(0.0), true), Some(0.0));
    assert_eq!(sun_shadow_quality(Some(1.0), false), Some(1.0));
    assert_eq!(sun_shadow_quality(None, false), None);
}
```

Dazu in `larp-game` ein Test: Das Setting `sun_shadows` existiert, ist `When::Start`, `!target.in_block()` und hat den Default „native“.

- [ ] **Step 2:** Beide schlagen fehl.
- [ ] **Step 3:** Implementieren. Ultra wird auf High gesenkt, wie PengVIns `map_fields`, weil PengVIn Ultra nie an die ungeprüfte Sizing-Policy durchreicht. Das Erzwingen sitzt dort, wo der Block geschrieben wird (`settings.rs` um Zeile 1331, nach `apply_draw_scale`): Bei `sun_shadows_high()` wird der Wert von `directional_shadow_quality` durch `sun_shadow_quality(...)` geschickt, und der Block wird geschrieben, auch wenn sonst nichts geändert wurde. Beim ersten Apply muss das passieren, bevor der Titel den Atlas anlegt.
- [ ] **Step 4:** `cargo test -p larp-hle -p larp-game` läuft durch.
- [ ] **Step 5:** Commit `settings: sun_shadows option`.

### Task 4: Hooks installieren

**Files:**
- Modify: `apps/larp/src/sun_shadows.rs` (Shims, `verify_all`, `place`)
- Modify: `apps/larp/src/hooks.rs` (`pub fn sun_shadows(blake3_hex: &str, base: usize)`)
- Modify: `apps/larp/src/run.rs` (Aufruf direkt nach `crate::hooks::settings(&hash, image.base())`)

**Interfaces:**
- Consumes: `larp_game::hooks::SunShadows` (Task 1), `fit_planes`/`trim_bounds`/`adjust`/`sized` (Task 2), `larp_hle::settings::sun_shadows_high()` (Task 3), `larp_loader::call_site`.
- Produces: `fn verify_all(read: impl Fn(usize) -> [u8; 5], s: &SunShadows) -> Result<(), usize>` (Err = erste RVA, die abweicht), `unsafe fn place(base: usize, s: &SunShadows)`.

- [ ] **Step 1: Failing test** `verify_all` mit einem Leser aus der Tabelle: Ok. Ist ein Byte bei `fit` verändert, kommt `Err(0x97_E023)` zurück.
- [ ] **Step 2:** Schlägt fehl.
- [ ] **Step 3:** Implementieren. Shims wie in PengVIn: `size` (über `sized`), `before_depth` (naked, unverändert; `DEEP` bleibt false), `before_fit`/`fit` (ruft `fit_planes(planes, true)` nur, wenn der Original-Getter `WIDTH` liefert), `before_publish`/`publish` (über `adjust`). `after_count` und `FLAGS` gibt es nicht (Stufe B). `PengVIn d3d12x::set_sun_fit` und `configure_sun_maps` entfallen: In Stufe A sind sie ohne Wirkung (Skala 1, Inset 0). `hooks::sun_shadows` bricht ohne Patch ab bei `!sun_shadows_high()`, fehlender Tabelle oder `verify_all`-Fehler, jeweils mit `tracing::warn!`. Danach kommt `place`; ein `call_site`-Fehler nach erfolgreicher Prüfung ist ein `panic!` wie bei `rain_height_range`. Bei Erfolg folgt `tracing::info!("sun shadows: high (4096 atlas, C1/C2 fit)")`.
- [ ] **Step 4:** `cargo test -p larp` läuft durch, und `cargo build --release -p larp` ist fehlerfrei.
- [ ] **Step 5:** Commit `larp: install sun shadow hooks`.

### Task 5: Tile-Classifier-Patch als Strip

**Files:**
- Modify: `crates/larp-shader/src/emit/postfx.rs` (`Strips.sun_tiles`, thread-local Default, `patches`, `postfx_strips_for`)
- Modify: `crates/larp-gpu/src/shader_cache.rs` (`KEEP`-Atomic, `pub fn ask_sun_tiles(on: bool)`, `strips_of`, `postfx_key` hasht `sun_tiles` mit, Log-Zeile)

**Interfaces:**
- Produces: `larp_gpu::shader_cache::ask_sun_tiles(on: bool)`, `fn sun_tile_patch(code: &[u8], table: &[(usize, u32, u32)]) -> Option<(usize, u32)>` (Tabelle: Länge, ID vorher, ID nachher), `const SUN_TILE_PROGRAMS: [(usize, u32, u32); 2] = [(9152, 0x2f60_4610, 0xcdaa_7624), (14528, 0x3ae2_6685, 0x07b3_96f9)]`, `fn program_id(code: &[u8]) -> u32` (FNV-1a 32, wie PengVIn `spirv::program_id`).

Patch: Offset `0x140`. Erwartet wird `0x8aea_0a6a` (`s_andn2_b64 vcc, vcc, s[10:11]`), ersetzt durch `0xbeea_0480` (`s_mov_b64 vcc, 0`). Nur wenn Länge und ID stimmen und die ID nach dem Patch der erwarteten entspricht.

- [ ] **Step 1: Failing tests**: Eine Fixture mit 9152 Bytes und dem Originalwort bei 0x140. Die IDs vorher und nachher werden im Test berechnet und als Tabelle übergeben. Erwartet `Some((0x140, 0xbeea_0480))`. Weitere Fälle: falsche Länge → `None`; falsches Wort → `None`; falsche Ziel-ID → `None`. Dazu `program_id(b"")` = `0x811c_9dc5`, und `postfx_key` unterscheidet sich, wenn nur `sun_tiles` gesetzt ist.
- [ ] **Step 2:** Schlagen fehl.
- [ ] **Step 3:** Implementieren. `ask_sun_tiles` wird aus `larp_hle::settings::ours` für `Target::SunShadows` aufgerufen. In `postfx_strips_for` wird bei `asked.sun_tiles` geparst, auch ohne die Namens-Vorfilter. Beim ersten Treffer pro Programm gibt es `tracing::info!` mit der ID. Ist ein Programm schon `ruled`, gibt es einmalig `tracing::info!("sun tiles: program has a code rule, left as it is")`.
- [ ] **Step 4:** `cargo test -p larp-shader -p larp-gpu` läuft durch.
- [ ] **Step 5:** Commit `shader: sun shadow tile classifier strip (from PengVIn)`.

### Task 6: Gesamtprüfung und Testanleitung

**Files:**
- Create: `docs/combined/sun-shadows.md` (Testanleitung für den Spieltest)

- [ ] **Step 1:** `cargo test -p larp -p larp-game -p larp-hle -p larp-shader -p larp-gpu`: alle grün.
- [ ] **Step 2:** `cargo build --release -p larp`: fehlerfrei, `target/release/vodka.exe` existiert.
- [ ] **Step 3:** Testanleitung schreiben, auf Deutsch. Inhalt: wie man es einschaltet (F10 → Picture → „Sun shadows (extended)“ → high, Neustart, oder `LARP_SUN_SHADOWS=1`). Welche Log-Zeilen zeigen, dass es aktiv ist („sun shadows: high“, „sun shadow atlas requested“, „sun tiles“). Was man sich ansieht: Schatten bei tief stehender Sonne in 10, 30 und 100 m; Übergänge zwischen den Kaskaden beim Drehen der Kamera; schwarze Kacheln; FPS im F9-Overlay mit und ohne Option. Und wie man zurückschaltet.
- [ ] **Step 4:** Commit `docs: sun shadows play test`.
