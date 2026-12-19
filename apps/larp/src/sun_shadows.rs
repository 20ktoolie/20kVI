//! Extended sun shadows (`sun_shadows = high`): a 4096 texel shadow atlas
//! tile and further-reaching near cascades C1 and C2, with the caster
//! cutoffs compensated. Ported from PengVIn `apps/pengvin/src/shadows.rs`
//! (GPL-3.0); the hook sites are `larp_game::hooks::SunShadows`.
#![allow(dead_code)]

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

#[cfg(test)]
mod tests {
    use super::*;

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
