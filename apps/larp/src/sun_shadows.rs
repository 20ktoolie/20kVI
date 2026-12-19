//! Extended sun shadows (`sun_shadows = high`): a 4096 texel shadow atlas
//! tile and further-reaching near cascades C1 and C2, with the caster
//! cutoffs compensated. Ported from PengVIn `apps/pengvin/src/shadows.rs`
//! (GPL-3.0); the hook sites are `larp_game::hooks::SunShadows`.
//!
//! The shims below forward to the title's own functions first, and change
//! nothing until [`place`] has redirected every site (`AVAILABLE`).
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use larp_game::hooks::SunShadows;
use larp_loader::{DetourError, call_site};

/// The atlas tile's side with extended sun shadows (the title's Series X
/// tile is 2048).
pub(crate) const WIDTH: u32 = 4096;
const _: () = assert!(4 * WIDTH <= 1 << 14);
/// The share of C2's width taken off its sides, away from the camera.
pub(crate) const TRIM: f32 = 0.13;
/// C1 and C2's far planes are moved out by these factors.
const C1_REACH: f32 = 2.;
const C2_REACH: f32 = 3.10;
/// C3's far plane is moved out by this with long shadows (stage B).
const C3_REACH: f32 = 5.;

/// Which cascades this frame's fit enlarged: `middle` C1 and C2, `outer` C3
/// (long shadows, not in this stage).
#[derive(Default, Debug, PartialEq, Eq, Clone, Copy)]
pub(crate) struct Fit {
    pub middle: bool,
    pub outer: bool,
}

/// The atlas size the title's sizing helper gives back, enlarged: only for
/// the verified 2:1 Series X policy (preset 2, no alternate, slot 0 or 1)
/// and only when the title's own answer is that policy's.
pub(crate) fn sized(out: [u32; 2], preset: u32, alternate: u32, slot: u8) -> Option<[u32; 2]> {
    if preset != 2 || alternate != 0 || slot > 1 {
        return None;
    }
    let w = 2048 >> slot;
    (out == [w, 4 * w]).then_some([WIDTH, 4 * WIDTH])
}

/// Moves C1 and C2's far planes out when `high`. The four planes are
/// broadcast float4s; anything else (not finite, not increasing, not
/// broadcast) is left alone, as is a camera whose C2 would cross C3.
pub(crate) fn fit_planes(planes: &mut [[f32; 4]; 4], high: bool) -> Fit {
    let v = planes.map(|p| p[0]);
    if !v.iter().all(|x| x.is_finite() && *x > 0.)
        || !v.windows(2).all(|p| p[0] < p[1])
        || *planes != v.map(|d| [d; 4])
    {
        return Fit::default();
    }
    // Never let a transition cross the next cascade on a shorter or unusual camera.
    let middle = high && v[2] * C2_REACH < planes[3][0];
    if middle {
        planes[2] = [v[2] * C2_REACH; 4];
        planes[1] = [v[1] * C1_REACH; 4];
    }
    Fit { middle, outer: false }
}

pub(crate) fn centre(lo: &[f32; 4], hi: &[f32; 4]) -> [f32; 2] {
    [(lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5]
}

/// Trims C2's light-space box toward the camera (`previous`: C1's centre),
/// keeping the forward edge and the native ratio of caster radius to width.
pub(crate) fn trim_bounds(lo: &mut [f32; 4], hi: &mut [f32; 4], previous: [f32; 2], sphere: &mut [f32; 4]) {
    let span = [hi[0] - lo[0], hi[1] - lo[1]];
    let mid = centre(lo, hi);
    let distance = (mid[0] - previous[0]).hypot(mid[1] - previous[1]);
    if !span.iter().all(|d| d.is_finite() && *d > 0.) || !(0.1..500.).contains(&distance) {
        return;
    }
    // The title builds its light-space containment box from the sphere, apart from the
    // copies given to the projection builder: keep the native ratio of caster radius to
    // padded projection width, else C3 drops objects in a region C2 cannot rasterize.
    if !sphere.iter().all(|v| v.is_finite()) || sphere[3] <= 0. {
        return;
    }
    // Keep the forward edge; never take off more than a quarter of the width.
    let trim = (1.0 - 155.412 / span[0].min(span[1])).clamp(0.0, 0.25);
    let shift = span[0].min(span[1]) * trim * 0.5 / distance;
    for i in 0..2 {
        let inset = span[i] * (trim * 0.5);
        let bias = (mid[i] - previous[i]) * shift;
        sphere[i] += bias;
        lo[i] += inset + bias;
        hi[i] += bias - inset;
    }
    sphere[3] *= 1. - trim;
}

/// The title rejects small casters by squared projected size: compensates
/// each enlarged cascade.
///
/// # Safety
/// `record` is aligned and valid through +0x2EB8; `selector` is valid.
pub(crate) unsafe fn adjust(record: *mut u8, selector: *mut i32, fit: Fit) {
    // SAFETY: by the caller's contract.
    unsafe {
        if !matches!(*selector, 3 | 4) {
            return;
        }
        let inner = record.add(0x2EB0).cast::<f32>();
        if fit.middle {
            let effective = C2_REACH * (1. - TRIM);
            *inner /= effective * effective;
        }
        if fit.outer {
            let outer = record.add(0x2EB4).cast::<f32>();
            let w2 = *record.add(0x2DAC).cast::<f32>();
            let w3 = *record.add(0x2DBC).cast::<f32>();
            if (*outer).is_finite() && *outer > 0. {
                *outer /= C3_REACH * C3_REACH;
                // Match distant detail to C2.
                if w2 > 0. && w3 > w2 && w2.is_finite() && w3.is_finite() {
                    let target = *inner * (w3 / w2).powi(2);
                    if target > 0. && target < *outer {
                        *outer = target;
                    }
                }
            }
            *selector = 4;
        }
    }
}

/// Checks every site's five bytes (`read` gives the image's bytes at an
/// offset) before any is changed: the first offset that differs.
pub(crate) fn verify_all(read: impl Fn(usize) -> [u8; 5], s: &SunShadows) -> Result<(), usize> {
    s.sizing
        .iter()
        .chain([&s.levels, &s.depth, &s.fit, &s.publish])
        .find(|c| read(c.rva) != c.bytes)
        .map_or(Ok(()), |c| Err(c.rva))
}

static AVAILABLE: AtomicBool = AtomicBool::new(false);
/// The title functions the shims forward to (absolute addresses).
static RESOLUTION: AtomicUsize = AtomicUsize::new(0);
static DISABLED: AtomicUsize = AtomicUsize::new(0);
static SIZE: AtomicUsize = AtomicUsize::new(0);
static LEVELS: AtomicUsize = AtomicUsize::new(0);
static DEPTH: AtomicUsize = AtomicUsize::new(0);
/// This frame's fit: C1/C2 enlarged, C3 enlarged (long shadows, stage B:
/// never set here).
static FIT_ACTIVE: AtomicBool = AtomicBool::new(false);
static DEEP: AtomicBool = AtomicBool::new(false);
/// C3's light depth stretch with long shadows (stage B; read by
/// [`before_depth`] only while `DEEP`).
static DEPTH_FACTOR: f32 = 6.;

type Size = unsafe extern "win64" fn(*mut [u32; 2], u32, u32, u8, *mut u32);
type Levels = unsafe extern "win64" fn(u32) -> u32;
type Resolution = extern "win64" fn() -> u32;
type Disabled = extern "win64" fn(u32) -> u8;

// Only the four mapped callers share the verified 2:1 Series X sizing policy.
// The title's helper initializes both outputs before they are inspected.
unsafe extern "win64" fn size(out: *mut [u32; 2], preset: u32, alternate: u32, slot: u8, aux: *mut u32) {
    // SAFETY: all four mapped call sites use this verified signature.
    unsafe {
        let original = std::mem::transmute::<usize, Size>(SIZE.load(Ordering::Acquire));
        original(out, preset, alternate, slot, aux);
        if !AVAILABLE.load(Ordering::Acquire) {
            return;
        }
        let Some(enlarged) = sized(*out, preset, alternate, slot) else {
            return;
        };
        if !aux.is_null() {
            // The primary keeps its fixed 7; the secondary uses the title's own width helper.
            if slot == 1 {
                let levels = std::mem::transmute::<usize, Levels>(LEVELS.load(Ordering::Acquire));
                *aux = levels(WIDTH);
            }
            tracing::info!(slot, width = WIDTH, height = WIDTH * 4, auxiliary = *aux, "sun shadow atlas requested");
        }
        *out = enlarged;
    }
}

// The fit's inputs are world-space boxes: the horizontal view direction comes
// from this builder's preceding box, independent of world position and yaw.
thread_local! {
    static PREVIOUS: std::cell::Cell<Option<[f32; 2]>> = const { std::cell::Cell::new(None) };
}

extern "win64" fn fit_middle(lo: &mut [f32; 4], hi: &mut [f32; 4], index: usize, sphere: &mut [f32; 4]) {
    if index == 1 {
        PREVIOUS.set(Some(centre(lo, hi)));
        return;
    }
    let Some(previous) = PREVIOUS.take() else {
        return;
    };
    trim_bounds(lo, hi, previous, sphere);
}

// Keeps every original argument, the stack ones too; the ninth is the address
// of the fit's broadcast half-depth, of which only lane zero feeds the fit.
// Verbatim from PengVIn (same image): at +97e579 the two by-reference inputs
// are distinct local float4s. Observes C1, adjusts C2 only, keeps the integer
// arguments, reserves Win64 home space and keeps 16-byte call alignment.
#[unsafe(naked)]
unsafe extern "win64" fn before_depth() {
    core::arch::naked_asm!(
        "cmp r12, 1", "jne 4f", "cmp r13, 4", "jne 2f", "jmp 5f",
        "4:", "cmp r12, 2", "jne 3f", "cmp r13, 8", "jne 2f", "5:",
        "cmp byte ptr [rip + {fit_active}], 0", "je 2f",
        "lea r10, [rsp + 0x3c8]", "cmp r8, r10", "jne 2f",
        "lea r10, [rsp + 0x3b8]", "cmp r9, r10", "jne 2f",
        "push rcx", "push rdx", "push r8", "push r9",
        // The fit sphere lives at the caller's RSP+0x290: count the return
        // address and the four saved registers. +0x97e657 reads it after the fit.
        "mov rcx, r8", "mov rdx, r9", "mov r8, r12", "lea r9, [rsp + 0x2b8]",
        "sub rsp, 40", "call {middle}",
        "add rsp, 40", "pop r9", "pop r8", "pop rdx", "pop rcx", "jmp 2f",
        "3:", "cmp r12, 3", "jne 2f", "cmp r13, 12", "jne 2f",
        "cmp byte ptr [rip + {active}], 0", "je 2f",
        "lea r10, [rsp + 0x388]", "cmp [rsp + 0x48], r10", "jne 2f",
        "vmovss xmm4, dword ptr [r10]",
        "vmulss xmm4, xmm4, dword ptr [rip + {factor}]",
        "vmovss dword ptr [r10], xmm4",
        "2:", "jmp qword ptr [rip + {next}]",
        middle = sym fit_middle, fit_active = sym FIT_ACTIVE, active = sym DEEP, factor = sym DEPTH_FACTOR,
        next = sym DEPTH
    );
}

// Tail jumps keep the title's return address and Win64 home space; the +8 in
// each stack offset is the call's return address.
#[unsafe(naked)]
unsafe extern "win64" fn before_fit() -> u32 {
    core::arch::naked_asm!("lea rcx, [rsp + 0x188]", "jmp {}", sym fit);
}

unsafe extern "win64" fn fit(planes: *mut [[f32; 4]; 4]) -> u32 {
    // SAFETY: `place` publishes the verified no-argument getter first.
    let original = unsafe { std::mem::transmute::<usize, Resolution>(RESOLUTION.load(Ordering::Acquire)) };
    let result = original();
    // SAFETY: the frame's +180 through +1bf hold the four far split planes.
    let planes = unsafe { &mut *planes };
    // Only once the title's atlas really is the enlarged one.
    let applied = if AVAILABLE.load(Ordering::Acquire) && result == WIDTH {
        fit_planes(planes, true)
    } else {
        Fit::default()
    };
    FIT_ACTIVE.store(applied.middle, Ordering::Release);
    DEEP.store(applied.outer, Ordering::Release);
    result
}

#[unsafe(naked)]
unsafe extern "win64" fn before_publish(_mode: u32) -> u8 {
    core::arch::naked_asm!("mov rdx, rsi", "lea r8, [rsp + 0xe8]", "jmp {}", sym publish);
}

unsafe extern "win64" fn publish(mode: u32, record: *mut u8, selector: *mut i32) -> u8 {
    // SAFETY: the title's mode predicate takes ECX and returns AL.
    let original = unsafe { std::mem::transmute::<usize, Disabled>(DISABLED.load(Ordering::Acquire)) };
    let disabled = original(mode);
    if AVAILABLE.load(Ordering::Acquire) && disabled == 0 {
        let fit = Fit { middle: FIT_ACTIVE.load(Ordering::Acquire), outer: DEEP.load(Ordering::Acquire) };
        // SAFETY: the title owns the aligned record through the outer cutoff.
        unsafe { adjust(record, selector, fit) };
    }
    disabled
}

/// Redirects every site to its shim, then turns the shims on.
///
/// # Safety
/// The image at `base` is the one `s` is for, every site passed
/// [`verify_all`], and no title thread runs yet.
pub(crate) unsafe fn place(base: usize, s: &SunShadows) -> Result<(), DetourError> {
    RESOLUTION.store(base + s.fit.target(), Ordering::Release);
    DISABLED.store(base + s.publish.target(), Ordering::Release);
    SIZE.store(base + s.sizing[0].target(), Ordering::Release);
    LEVELS.store(base + s.levels.target(), Ordering::Release);
    DEPTH.store(base + s.depth.target(), Ordering::Release);
    // SAFETY: the caller's; until every call is redirected, each shim forwards the original.
    unsafe {
        for site in s.sizing {
            call_site(base + site.rva, &site.bytes, size as *const () as usize)?;
        }
        call_site(base + s.depth.rva, &s.depth.bytes, before_depth as *const () as usize)?;
        call_site(base + s.fit.rva, &s.fit.bytes, before_fit as *const () as usize)?;
        call_site(base + s.publish.rva, &s.publish.bytes, before_publish as *const () as usize)?;
    }
    AVAILABLE.store(true, Ordering::Release);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn retail() -> larp_game::hooks::SunShadows {
        larp_game::hooks::hooks("b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93")
            .and_then(|h| h.sun_shadows)
            .unwrap()
    }

    #[test]
    fn every_site_is_compared_before_any_change() {
        let s = retail();
        let all = [s.sizing.as_slice(), &[s.levels, s.depth, s.fit, s.publish]].concat();
        let image = |rva: usize| all.iter().find(|c| c.rva == rva).map(|c| c.bytes).unwrap_or([0; 5]);
        assert_eq!(verify_all(image, &s), Ok(()));
        let changed = |rva: usize| if rva == 0x97_E023 { [0xE8, 0, 0, 0, 0] } else { image(rva) };
        assert_eq!(verify_all(changed, &s), Err(0x97_E023));
    }

    #[test]
    fn only_the_series_x_two_to_one_atlas_grows() {
        assert_eq!(sized([2048, 8192], 2, 0, 0), Some([4096, 16384]));
        assert_eq!(sized([1024, 4096], 2, 0, 1), Some([4096, 16384]));
        assert_eq!(sized([2048, 8192], 1, 0, 0), None);
        assert_eq!(sized([2048, 8192], 2, 1, 0), None);
        assert_eq!(sized([2048, 8192], 2, 0, 2), None);
        assert_eq!(sized([2048, 4096], 2, 0, 0), None);
    }

    #[test]
    fn high_moves_only_the_middle_planes() {
        for high in [false, true] {
            let mut planes = [3.5, 11., 40., 159.].map(|v| [v; 4]);
            let applied = fit_planes(&mut planes, high);
            assert_eq!(applied, Fit { middle: high, outer: false });
            assert_eq!(planes[0], [3.5; 4]);
            assert_eq!(planes[1], [if high { 22. } else { 11. }; 4]);
            assert_eq!(planes[2], [if high { 124. } else { 40. }; 4]);
            assert_eq!(planes[3], [159.; 4]);
        }
    }

    #[test]
    fn reject_invalid_or_overlapping_cameras() {
        let mut planes = [3., 10., 50., 120.].map(|v| [v; 4]);
        let original = planes;
        assert_eq!(fit_planes(&mut planes, true), Fit::default());
        assert_eq!(planes, original);
        for far in [[50.; 4], [159., 159., 159., 158.], [f32::INFINITY; 4]] {
            planes[3] = far;
            let original = planes;
            assert_eq!(fit_planes(&mut planes, true), Fit::default());
            assert_eq!(planes, original);
        }
    }

    #[test]
    fn caster_cutoffs_and_fourth_selector_follow_only_their_own_fit() {
        for start in [2, 3, 4] {
            for middle in [false, true] {
                for outer in [false, true] {
                    let mut record = [0f32; 0x2EB8 / 4];
                    record[0x2DAC / 4] = 40.;
                    record[0x2DBC / 4] = 200.;
                    record[0x2EB0 / 4] = 0.01;
                    record[0x2EB4 / 4] = 50.;
                    let mut count = start;
                    // SAFETY: local aligned storage through the last cutoff.
                    unsafe { adjust(record.as_mut_ptr().cast(), &mut count, Fit { middle, outer }) };
                    let c2 = record[0x2EB0 / 4];
                    let c3 = record[0x2EB4 / 4];
                    assert_eq!(c2 < 0.01, middle && start >= 3);
                    assert_eq!(count, if outer && start >= 3 { 4 } else { start });
                    assert_eq!(c3, if outer && start >= 3 { c2 * 25. } else { 50. });
                }
            }
        }
    }

    #[test]
    fn fit_keeps_the_forward_edge_and_light_depth() {
        let mut lo = [-100., -100., -90., 1.];
        let mut hi = [100., 100., 110., 2.];
        let mut sphere = [0., 0., 10., 98.];
        trim_bounds(&mut lo, &mut hi, [-40., 0.], &mut sphere);
        assert!((centre(&lo, &hi)[0] - sphere[0]).abs() < 1e-5);
        assert!((sphere[3] / (hi[0] - lo[0]) - 0.49).abs() < 1e-6);
        assert_eq!(sphere[2], 10.);
        assert_eq!(hi[0], 100.);
        assert!((hi[0] - lo[0] - 155.412).abs() < 0.001);
        assert_eq!(lo[1], -hi[1]);
        assert_eq!(lo[2..], [-90., 1.]);
        assert_eq!(hi[2..], [110., 2.]);
    }

    #[test]
    fn caster_fit_tracks_diagonal_and_untrimmed_projections() {
        for width in [151.957, 175.7215, 264.] {
            let r = width * 0.5;
            let mut lo = [-2050. - r, -5300. - r, -50., 0.];
            let mut hi = [-2050. + r, -5300. + r, 100., width];
            let mut sphere = [-2050., -5300., 25., r * 0.98855];
            let original = (lo, hi, sphere);
            trim_bounds(&mut lo, &mut hi, [-2080., -5340.], &mut sphere);
            if width < 155.412 {
                assert_eq!((lo, hi, sphere), original);
            }
            for (i, mid) in centre(&lo, &hi).into_iter().enumerate() {
                assert!((mid - sphere[i]).abs() < 0.001);
                assert!(sphere[i] - sphere[3] > lo[i]);
                assert!(sphere[i] + sphere[3] < hi[i]);
                assert!((sphere[3] / (hi[i] - lo[i]) - 0.494275).abs() < 1e-5);
            }
            assert_eq!(sphere[2], 25.);
        }
    }

    #[test]
    fn invalid_caster_radius_leaves_both_inputs_alone() {
        let mut lo = [-100., -100., -90., 1.];
        let mut hi = [100., 100., 110., 2.];
        let mut sphere = [0., 0., 10., 0.];
        let original = (lo, hi, sphere);
        trim_bounds(&mut lo, &mut hi, [-40., 0.], &mut sphere);
        assert_eq!((lo, hi, sphere), original);
    }
}
