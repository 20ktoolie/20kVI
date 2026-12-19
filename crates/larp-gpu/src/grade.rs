//! The Colour Filter: a natural-light colour correction of the scene that takes the title's warm yellow-green tint
//! out. Ported from PengVIn `crates/pengvin-vk/src/vk/compose/grade.rs` (GPL-3.0), its defaults unchanged; the
//! file of values (`colour.toml`) is not ported.
//!
//! Applied to the scene only, on an SDR output, as the present draws it into the window's back buffer
//! (`planes::record` with its grade bit); the title's interface plane is drawn over it as the title made it.
//! Switched live ([`ask`]).
//!
//! Per pixel, in linear light: a luminance-keeping white balance that fades out toward white, then saturation and
//! vibrance (muted colours lifted more than vivid ones). Then, on the sRGB-encoded value, a contrast S-curve that keeps
//! black, middle grey and white in place.

use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_R10G10B10A2_UNORM,
};

/// Rec. 709 luminance weights.
const LUMA: [f32; 3] = [0.2126, 0.7152, 0.0722];
/// Stops a channel moves per unit of `temperature` (red, green, blue).
const WARMTH: [f32; 3] = [-0.396, 0.0, 0.465];
/// Stops green moves per unit of `tint`.
const TINT: f32 = -0.4;
/// Encoded luminance where the white balance starts to fade, and over how much it fades.
const FADE_FROM: f32 = 0.6;
const FADE_OVER: f32 = 0.4;
const FADE_GAMMA: f32 = 1.0 / 2.2;
/// Keeps the saturation measure finite for black.
const TINY: f32 = 1.0e-6;

static ASKED: AtomicBool = AtomicBool::new(false);

/// Switches the filter; takes effect from the next present.
pub fn ask(on: bool) {
    ASKED.store(on, Ordering::Relaxed);
}

/// Whether the scene is drawn corrected into a back buffer of `format`: asked for, an SDR output, and a format
/// that holds sRGB-encoded values.
pub(crate) fn applies(format: DXGI_FORMAT) -> bool {
    ASKED.load(Ordering::Relaxed) && encoded(format) && !crate::hdr::hdr_active()
}

/// The format to read a scene of `scene` as, drawn into a back buffer of `back`: the back buffer's, where the
/// scene holds the same encoded values (the same format or its typeless one); None where a read would decode them
/// (a typed sRGB scene): the scene is copied then, ungraded.
pub(crate) fn scene_view(scene: DXGI_FORMAT, back: DXGI_FORMAT) -> Option<DXGI_FORMAT> {
    use windows::Win32::Graphics::Dxgi::Common::{
        DXGI_FORMAT_B8G8R8A8_TYPELESS, DXGI_FORMAT_R8G8B8A8_TYPELESS, DXGI_FORMAT_R10G10B10A2_TYPELESS,
    };
    let typeless = match back {
        DXGI_FORMAT_R8G8B8A8_UNORM => DXGI_FORMAT_R8G8B8A8_TYPELESS,
        DXGI_FORMAT_B8G8R8A8_UNORM => DXGI_FORMAT_B8G8R8A8_TYPELESS,
        DXGI_FORMAT_R10G10B10A2_UNORM => DXGI_FORMAT_R10G10B10A2_TYPELESS,
        _ => return None,
    };
    (scene == back || scene == typeless).then_some(back)
}

fn encoded(format: DXGI_FORMAT) -> bool {
    [DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R10G10B10A2_UNORM].contains(&format)
}

/// What the filter asks for (PengVIn's `Asked`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Asked {
    pub temperature: f32,
    pub tint: f32,
    pub saturation: f32,
    pub vibrance: f32,
    pub contrast: f32,
    pub highlights: f32,
}

impl Asked {
    /// PengVIn's values, chosen from the measured asphalt, road paint and sky of a gameplay recording.
    pub const DEFAULT: Self =
        Self { temperature: 1.0, tint: 0.0, saturation: 1.0, vibrance: 0.35, contrast: 1.12, highlights: 0.7 };
}

/// The correction, ready to emit or apply.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Grade {
    /// White-balance gains with luminance 1.
    gains: [f32; 3],
    highlights: f32,
    saturation: f32,
    vibrance: f32,
    contrast: f32,
}

impl Grade {
    /// None when the settings change nothing.
    pub(crate) fn new(asked: Asked) -> Option<Self> {
        let stops = [0, 1, 2].map(|k| asked.temperature * WARMTH[k] + if k == 1 { asked.tint * TINT } else { 0.0 });
        let raw = stops.map(f32::exp2);
        let luma: f32 = (0..3).map(|k| raw[k] * LUMA[k]).sum();
        let gains = raw.map(|g| g / luma);
        let grade = Self {
            gains,
            highlights: asked.highlights,
            saturation: asked.saturation,
            vibrance: asked.vibrance,
            contrast: asked.contrast,
        };
        let neutral = gains.iter().all(|g| (g - 1.0).abs() < 1.0e-6)
            && asked.saturation == 1.0
            && asked.vibrance == 0.0
            && asked.contrast == 1.0;
        (!neutral).then_some(grade)
    }

    /// The correction on the CPU, sRGB-encoded in and out: the reference the shader follows.
    #[cfg_attr(not(test), allow(dead_code))] // the reference the shader follows
    pub(crate) fn apply(&self, encoded: [f32; 3]) -> [f32; 3] {
        let linear = encoded.map(decode);
        let graded = self.linear(linear);
        graded.map(|v| self.curve(encode(v)))
    }

    #[cfg_attr(not(test), allow(dead_code))] // the reference the shader follows
    fn linear(&self, c: [f32; 3]) -> [f32; 3] {
        let luma = |c: [f32; 3]| (0..3).map(|k| c[k] * LUMA[k]).sum::<f32>();
        let l = luma(c).max(0.0);
        let fade = ((l.powf(FADE_GAMMA) - FADE_FROM) / FADE_OVER).clamp(0.0, 1.0);
        let kept = 1.0 - self.highlights * fade;
        let c = [0, 1, 2].map(|k| c[k] * (1.0 + (self.gains[k] - 1.0) * kept));
        let l = luma(c);
        let (max, min) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
        let s = (max - min) / max.max(TINY);
        let factor = self.saturation * (1.0 + self.vibrance * (1.0 - s));
        c.map(|v| (l + (v - l) * factor).clamp(0.0, 1.0))
    }

    #[cfg_attr(not(test), allow(dead_code))] // the reference the shader follows
    fn curve(&self, e: f32) -> f32 {
        let e = e.clamp(0.0, 1.0);
        let a = e.powf(self.contrast);
        let b = (1.0 - e).powf(self.contrast);
        a / (a + b)
    }

    /// HLSL of `float3 grade_scene(float3 encoded)`, [`Grade::apply`] with the values baked in.
    pub(crate) fn hlsl(&self) -> String {
        let v3 = |v: [f32; 3]| format!("float3({:?}, {:?}, {:?})", v[0], v[1], v[2]);
        format!(
            r#"
static const float3 GRADE_LUMA = {luma};
static const float3 GRADE_GAINS = {gains};
float3 grade_decode(float3 e) {{
    e = saturate(e);
    return (e > 0.04045) ? pow((e + 0.055) / 1.055, 2.4) : e / 12.92;
}}
float3 grade_encode(float3 l) {{
    l = max(l, 0.0);
    return (l > 0.0031308) ? 1.055 * pow(l, 1.0 / 2.4) - 0.055 : l * 12.92;
}}
float3 grade_scene(float3 encoded) {{
    float3 c = grade_decode(encoded);
    float l = max(dot(c, GRADE_LUMA), 0.0);
    float fade = saturate((pow(l, {fade_gamma:?}) - {fade_from:?}) * {per_fade:?});
    float kept = 1.0 - {highlights:?} * fade;
    c *= lerp(float3(1.0, 1.0, 1.0), GRADE_GAINS, kept);
    l = dot(c, GRADE_LUMA);
    float hi = max(max(c.r, c.g), c.b);
    float lo = min(min(c.r, c.g), c.b);
    float s = (hi - lo) / max(hi, {tiny:?});
    float factor = {saturation:?} * (1.0 + {vibrance:?} * (1.0 - s));
    c = saturate(l + (c - l) * factor);
    float3 e = saturate(grade_encode(c));
    float3 a = pow(e, {contrast:?});
    float3 b = pow(1.0 - e, {contrast:?});
    return a / (a + b);
}}
"#,
            luma = v3(LUMA),
            gains = v3(self.gains),
            fade_gamma = FADE_GAMMA,
            fade_from = FADE_FROM,
            per_fade = 1.0 / FADE_OVER,
            highlights = self.highlights,
            tiny = TINY,
            saturation = self.saturation,
            vibrance = self.vibrance,
            contrast = self.contrast,
        )
    }
}

#[cfg_attr(not(test), allow(dead_code))] // the reference the shader follows
fn decode(e: f32) -> f32 {
    let e = e.clamp(0.0, 1.0);
    if e > 0.040_45 { ((e + 0.055) / 1.055).powf(2.4) } else { e / 12.92 }
}

#[cfg_attr(not(test), allow(dead_code))] // the reference the shader follows
fn encode(l: f32) -> f32 {
    if l > 0.003_130_8 { 1.055 * l.powf(1.0 / 2.4) - 0.055 } else { l * 12.92 }
}

/// The HLSL of the default grade (`grade_scene`), for the planes pass.
pub(crate) fn default_hlsl() -> String {
    Grade::new(Asked::DEFAULT).expect("the defaults change the picture").hlsl()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ratios(c: [f32; 3]) -> (f32, f32) {
        (c[0] / c[1], c[2] / c[1])
    }

    #[test]
    fn no_op_settings_ask_for_nothing() {
        let none = Asked { temperature: 0.0, tint: 0.0, saturation: 1.0, vibrance: 0.0, contrast: 1.0, highlights: 0.5 };
        assert!(Grade::new(none).is_none());
        assert!(Grade::new(Asked::DEFAULT).is_some());
    }

    #[test]
    fn the_white_balance_keeps_luminance_and_neutralises_the_asphalt() {
        let grade = Grade::new(Asked::DEFAULT).unwrap();
        let luma: f32 = (0..3).map(|k| grade.gains[k] * LUMA[k]).sum();
        assert!((luma - 1.0).abs() < 1.0e-5);
        let (r, b) = ratios(grade.gains);
        assert!((r - 0.76).abs() < 0.01 && (b - 1.38).abs() < 0.01, "{r} {b}");
        // The title's asphalt in sun, linear: red 1.35 and blue 0.70 of green.
        let only_balance = Grade { saturation: 1.0, vibrance: 0.0, ..grade };
        let asphalt = only_balance.linear([0.135, 0.1, 0.07]);
        let (r, b) = ratios(asphalt);
        assert!((r - 1.03).abs() < 0.03 && (b - 0.96).abs() < 0.03, "{r} {b}");
    }

    #[test]
    fn white_stays_white() {
        let grade = Grade::new(Asked::DEFAULT).unwrap();
        // `highlights` 0.7 spares 70% of the shift at white: what is left is about 7/255 off.
        let white = grade.apply([1.0; 3]);
        assert!(white.iter().all(|v| (v - 1.0).abs() < 0.03), "{white:?}");
        let unspared = Grade { highlights: 0.0, ..grade }.apply([1.0; 3]);
        assert!(unspared[0] < white[0] - 0.02, "{unspared:?} {white:?}");
    }

    #[test]
    fn contrast_keeps_black_middle_and_white() {
        let grade = Grade::new(Asked::DEFAULT).unwrap();
        assert_eq!(grade.curve(0.0), 0.0);
        assert!((grade.curve(0.5) - 0.5).abs() < 1.0e-6);
        assert!((grade.curve(1.0) - 1.0).abs() < 1.0e-6);
        assert!(grade.curve(0.25) < 0.25 && grade.curve(0.75) > 0.75);
    }

    #[test]
    fn vibrance_favours_muted_colours() {
        let grade = Grade::new(Asked { temperature: 0.0, contrast: 1.0, ..Asked::DEFAULT }).unwrap();
        let spread = |c: [f32; 3]| c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2]);
        let muted = [0.30, 0.35, 0.40];
        let vivid = [0.60, 0.10, 0.05];
        let muted_gain = spread(grade.linear(muted)) / spread(muted);
        let vivid_gain = spread(grade.linear(vivid)) / spread(vivid);
        assert!(muted_gain > vivid_gain, "{muted_gain} {vivid_gain}");
    }

    #[test]
    fn zero_saturation_gives_grey() {
        let grade = Grade::new(Asked { saturation: 0.0, ..Asked::DEFAULT }).unwrap();
        let c = grade.linear([0.5, 0.2, 0.1]);
        assert!((c[0] - c[1]).abs() < 1.0e-6 && (c[1] - c[2]).abs() < 1.0e-6);
    }

    #[test]
    fn the_shader_bakes_every_value() {
        let grade = Grade::new(Asked::DEFAULT).unwrap();
        let hlsl = grade.hlsl();
        assert!(hlsl.contains("float3 grade_scene(float3 encoded)"));
        for v in grade.gains.into_iter().chain([grade.highlights, grade.saturation, grade.vibrance, grade.contrast]) {
            assert!(hlsl.contains(&format!("{v:?}")), "{v} missing from\n{hlsl}");
        }
    }

    #[test]
    fn the_scene_is_read_as_the_back_buffer_holds_it() {
        use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R8G8B8A8_TYPELESS, DXGI_FORMAT_R8G8B8A8_UNORM_SRGB};
        let back = DXGI_FORMAT_R8G8B8A8_UNORM;
        assert_eq!(scene_view(DXGI_FORMAT_R8G8B8A8_UNORM, back), Some(back));
        assert_eq!(scene_view(DXGI_FORMAT_R8G8B8A8_TYPELESS, back), Some(back));
        // A typed sRGB scene would be read decoded: copied as it is instead.
        assert_eq!(scene_view(DXGI_FORMAT_R8G8B8A8_UNORM_SRGB, back), None);
    }

    #[test]
    fn only_encoded_sdr_formats_are_graded() {
        use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R16G16B16A16_FLOAT;
        assert!(encoded(DXGI_FORMAT_R8G8B8A8_UNORM) && encoded(DXGI_FORMAT_R10G10B10A2_UNORM));
        assert!(!encoded(DXGI_FORMAT_R16G16B16A16_FLOAT));
    }
}
