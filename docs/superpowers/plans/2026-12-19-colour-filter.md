# Colour Filter Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Port PengVIn's SDR Colour Filter (removes the title's warm yellow-green tint from the scene, not the HUD) to the D3D12 present path, switchable live.

**Architecture:** PengVIn bakes the grade into the composer's SPIR-V for the bottom (world) plane. VODKA presents by copying the scene into the back buffer (`host.rs`) or drawing it (`dlssfg.rs`), then drawing the HUD planes with `planes::record`. The grade goes into the `planes` pixel shader as a flag bit; the scene is drawn through it instead of copied while the filter is on and the output is SDR.

**Tech Stack:** Rust, D3D12 (`windows` crate), HLSL compiled at runtime (`host::compile`).

**Spec:** `docs/superpowers/specs/2026-12-19-combined-runner-design.md` (feature 2). Source: PengVIn `crates/pengvin-vk/src/vk/compose/grade.rs` (GPL-3.0).

## Global Constraints

- SDR only; with HDR active the scene is copied as before.
- The HUD and overlay stay ungraded wherever the title gives them as their own plane.
- Default off; off means exactly the old copy path.
- No shader-cache impact: the translator and `shader_cache.rs` are untouched; the pass is compiled at runtime.
- PengVIn's default values (`Asked::DEFAULT`): temperature 1.0, tint 0.0, saturation 1.0, vibrance 0.35, contrast 1.12, highlights 0.7.

## Review Focus

- A one-plane present (HUD inside the scene): the HUD is graded too. Accepted, noted in the play-test doc.
- Frame warp output as the copy source: not graded (kept on the copy path).
- Switching on and off while playing: no state leaks into the next frame.

---

### Task 1: Grade math

**Files:** Create `crates/larp-gpu/src/grade.rs`; register it in `crates/larp-gpu/src/lib.rs`.

- Port `Asked` (DEFAULT only, no file), `Grade::new`, `apply`, `linear`, `curve`, `decode`, `encode` and PengVIn's tests (except the file parser).
- `pub(crate) fn hlsl(&self) -> String`: an HLSL `float3 grade_scene(float3 encoded)` with the constants baked in, same steps as `apply`.
- Live switch: `pub fn ask(on: bool)`, `pub(crate) fn active() -> bool` (asked and `!hdr::hdr_active()`).
- Test: `the_shader_follows_the_reference` checks the HLSL text names every constant; `the_pass_compiles` compiles the planes source with the grade (Task 2).

### Task 2: Planes pass

**Files:** `crates/larp-gpu/src/planes.rs`.

- The source gets the grade function and `flags & 4` applies it to `col.rgb`.
- `record(..., grade: bool)`; all existing callers pass `false`.

### Task 3: Present paths

**Files:** `crates/larp-gpu/src/host.rs`, `crates/larp-gpu/src/dlssfg.rs`.

- `host.rs`: when `grade::active()` and the copy source is the scene itself (no frame warp), bracket the scene for shader reads and draw it with `planes::record(.., blend false, grade true)` instead of `CopyResource`.
- `dlssfg.rs` `show`: same for the shown picture (its rest state already allows pixel-shader reads).

### Task 4: Setting

**Files:** `crates/larp-game/src/settings.rs`, `crates/larp-hle/src/settings.rs`, `crates/larp-hle/src/settings/menu/catalog.rs`.

- `Target::ColourFilter`, key `colour_filter`, choices off/on, `When::Now`, env `LARP_COLOUR_FILTER`, default off.
- `ours` → `larp_gpu::grade::ask(on)`. F10 row in the effects section next to `heat_haze`.

### Task 5: Check and document

- `cargo test -p larp-gpu -p larp-game -p larp-hle -p larp`, `cargo build --release -p larp`.
- German play-test doc `docs/combined/colour-filter.md`.
