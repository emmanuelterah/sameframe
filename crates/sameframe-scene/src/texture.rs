//! Image textures: colour and cut-out masks, sampled the same way on every
//! platform.
//!
//! Textures are stored as they were decoded, 8 bits per channel, and
//! converted to linear values only when sampled. Colour channels are sRGB
//! encoded, and the usual conversion raises a value to the power 2.4. `pow`
//! comes from each platform's maths library and does not give the same bits
//! everywhere, so this module uses a table instead: [`SRGB_TO_LINEAR`] holds
//! the correctly rounded linear value of each of the 256 possible bytes,
//! computed once with arbitrary-precision arithmetic and written into the
//! source. Masks (alpha) are already linear and are simply divided by 255.
//!
//! Sampling is bilinear, with the texture repeating outside `[0, 1)`. Every
//! step uses only `+ − × ÷` and `floor`, which IEEE 754 defines exactly, and
//! the four texels are combined in a fixed order.

pub use sameframe_image::io::png::Rgba8;

use crate::math::Vec3;

/// A decoded texture and where it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Texture {
    /// The file it was read from, as named in the scene, for messages.
    pub source: String,
    pub image: Rgba8,
}

impl Texture {
    /// Linear RGB at texture coordinates `(u, v)`, with `v = 0` at the
    /// bottom of the image, as OBJ and most tools define it.
    #[must_use]
    pub fn rgb(&self, u: f32, v: f32) -> Vec3 {
        let [r, g, b] = [0, 1, 2].map(|c| self.bilinear(u, v, |t| SRGB_TO_LINEAR[t[c] as usize]));
        Vec3::new(r, g, b)
    }

    /// Coverage in `[0, 1]` at `(u, v)` for cut-outs: the alpha channel if
    /// the image has one, otherwise its red channel (greyscale masks).
    #[must_use]
    pub fn mask(&self, u: f32, v: f32) -> f32 {
        let c = if self.image.has_alpha { 3 } else { 0 };
        self.bilinear(u, v, |t| f32::from(t[c]) / 255.0)
    }

    fn bilinear(&self, u: f32, v: f32, value: impl Fn(&[u8; 4]) -> f32) -> f32 {
        let (w, h) = (self.image.width, self.image.height);
        if w == 0 || h == 0 {
            return 0.0;
        }
        #[allow(clippy::cast_precision_loss)]
        let (wf, hf) = (w as f32, h as f32);
        // Texel centres sit at half-integers; repeat outside [0, 1).
        let x = (u - u.floor()) * wf - 0.5;
        let y = ((1.0 - v) - (1.0 - v).floor()) * hf - 0.5;
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let at = |xi: f32, yi: f32| {
            #[allow(clippy::cast_possible_truncation)]
            let (xi, yi) = (xi as i64, yi as i64);
            let xi = xi.rem_euclid(i64::from(w));
            let yi = yi.rem_euclid(i64::from(h));
            #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
            let i = (yi as usize) * (w as usize) + xi as usize;
            value(&self.image.texels[i])
        };
        // `a + (b − a)·f` rather than `a(1 − f) + b·f`: where neighbouring
        // texels are equal it returns them exactly, so a plain white texture
        // changes nothing.
        let lerp = |a: f32, b: f32, f: f32| a + (b - a) * f;
        let top = lerp(at(x0, y0), at(x0 + 1.0, y0), fx);
        let bottom = lerp(at(x0, y0 + 1.0), at(x0 + 1.0, y0 + 1.0), fx);
        lerp(top, bottom, fy)
    }
}

/// The linear value of each sRGB-encoded byte, `i / 255` decoded with the
/// sRGB transfer function and rounded correctly to `f32`. Generated with
/// 60-digit decimal arithmetic; see the test below for the formula.
#[rustfmt::skip]
pub(crate) const SRGB_TO_LINEAR: [f32; 256] = [
    0.0, 0.000303527, 0.000607054, 0.000910581, 0.001214108, 0.001517635,
    0.001821162, 0.0021246888, 0.002428216, 0.0027317428, 0.00303527, 0.0033465358,
    0.0036765074, 0.004024717, 0.004391442, 0.0047769533, 0.0051815165, 0.0056053917,
    0.006048833, 0.0065120906, 0.00699541, 0.007499032, 0.008023193, 0.008568126,
    0.009134059, 0.009721218, 0.010329823, 0.010960094, 0.011612245, 0.012286488,
    0.0129830325, 0.013702083, 0.014443844, 0.015208514, 0.015996294, 0.016807375,
    0.017641954, 0.01850022, 0.019382361, 0.020288562, 0.02121901, 0.022173885,
    0.023153367, 0.024157632, 0.02518686, 0.026241222, 0.027320892, 0.02842604,
    0.029556835, 0.030713445, 0.031896032, 0.033104766, 0.034339808, 0.035601314,
    0.03688945, 0.038204372, 0.039546236, 0.0409152, 0.04231141, 0.04373503,
    0.045186203, 0.046665087, 0.048171826, 0.049706567, 0.051269457, 0.052860647,
    0.054480277, 0.05612849, 0.05780543, 0.059511237, 0.061246052, 0.063010015,
    0.064803265, 0.06662594, 0.06847817, 0.070360094, 0.07227185, 0.07421357,
    0.07618538, 0.07818742, 0.08021982, 0.08228271, 0.08437621, 0.08650046,
    0.08865558, 0.09084171, 0.093058966, 0.09530747, 0.09758735, 0.099898726,
    0.10224173, 0.104616486, 0.107023105, 0.10946171, 0.11193243, 0.114435375,
    0.116970666, 0.11953843, 0.122138776, 0.12477182, 0.12743768, 0.13013647,
    0.13286832, 0.13563333, 0.13843161, 0.14126329, 0.14412847, 0.14702727,
    0.14995979, 0.15292615, 0.15592647, 0.15896083, 0.16202937, 0.1651322,
    0.1682694, 0.17144111, 0.1746474, 0.17788842, 0.18116425, 0.18447499,
    0.18782078, 0.19120169, 0.19461784, 0.19806932, 0.20155625, 0.20507874,
    0.20863687, 0.21223076, 0.2158605, 0.2195262, 0.22322796, 0.22696587,
    0.23074006, 0.23455058, 0.23839757, 0.24228112, 0.24620132, 0.25015828,
    0.2541521, 0.25818285, 0.26225066, 0.2663556, 0.2704978, 0.2746773,
    0.27889428, 0.28314874, 0.28744084, 0.29177064, 0.29613826, 0.30054379,
    0.3049873, 0.30946892, 0.31398872, 0.31854677, 0.3231432, 0.3277781,
    0.33245152, 0.33716363, 0.34191442, 0.34670407, 0.3515326, 0.35640013,
    0.3613068, 0.3662526, 0.3712377, 0.37626213, 0.38132602, 0.38642943,
    0.39157248, 0.39675522, 0.40197778, 0.4072402, 0.4125426, 0.41788507,
    0.42326766, 0.4286905, 0.43415365, 0.43965718, 0.4452012, 0.4507858,
    0.45641103, 0.462077, 0.4677838, 0.47353148, 0.47932017, 0.48514995,
    0.49102086, 0.49693298, 0.5028865, 0.50888133, 0.5149177, 0.52099556,
    0.5271151, 0.5332764, 0.5394795, 0.54572445, 0.55201143, 0.5583404,
    0.5647115, 0.57112485, 0.57758045, 0.58407843, 0.59061885, 0.59720176,
    0.60382736, 0.61049557, 0.6172066, 0.6239604, 0.63075715, 0.63759685,
    0.6444797, 0.65140563, 0.65837485, 0.6653873, 0.67244315, 0.6795425,
    0.6866853, 0.69387174, 0.7011019, 0.70837575, 0.7156935, 0.7230551,
    0.73046076, 0.7379104, 0.7454042, 0.7529422, 0.7605245, 0.76815116,
    0.7758222, 0.7835378, 0.7912979, 0.7991027, 0.80695224, 0.8148466,
    0.82278574, 0.8307699, 0.838799, 0.8468732, 0.8549926, 0.8631572,
    0.8713671, 0.8796224, 0.8879231, 0.8962694, 0.9046612, 0.91309863,
    0.92158186, 0.9301109, 0.9386857, 0.9473065, 0.9559733, 0.9646863,
    0.9734453, 0.9822506, 0.9911021, 1.0,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_follows_the_srgb_formula() {
        // Within a hair of the formula computed in f64 (whose `powf` may
        // differ by an ulp between platforms, which is why it isn't used).
        for (i, &t) in SRGB_TO_LINEAR.iter().enumerate() {
            let c = f64::from(u8::try_from(i).expect("256 entries")) / 255.0;
            let exact = if c <= 0.040_45 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            };
            assert!(
                (f64::from(t) - exact).abs() <= f64::from(f32::EPSILON) * exact.max(1e-3),
                "{i}"
            );
        }
        assert_eq!(SRGB_TO_LINEAR[0], 0.0);
        assert_eq!(SRGB_TO_LINEAR[255], 1.0);
        assert!(
            SRGB_TO_LINEAR.windows(2).all(|w| w[0] < w[1]),
            "strictly increasing"
        );
    }

    fn texture(width: u32, height: u32, texels: Vec<[u8; 4]>, has_alpha: bool) -> Texture {
        Texture {
            source: "test".into(),
            image: Rgba8 {
                width,
                height,
                texels,
                has_alpha,
            },
        }
    }

    #[test]
    fn texel_centres_return_the_texel() {
        // 2×2: top row black, white; bottom row red, green.
        let t = texture(
            2,
            2,
            vec![
                [0, 0, 0, 255],
                [255, 255, 255, 255],
                [255, 0, 0, 255],
                [0, 255, 0, 255],
            ],
            false,
        );
        assert_eq!(t.rgb(0.25, 0.75), Vec3::ZERO); // top-left
        assert_eq!(t.rgb(0.75, 0.75), Vec3::ONE); // top-right
        assert_eq!(t.rgb(0.25, 0.25), Vec3::new(1.0, 0.0, 0.0)); // bottom-left
        assert_eq!(t.rgb(1.25, -0.75), t.rgb(0.25, 0.25), "repeats");
    }

    #[test]
    fn bilinear_halfway_is_the_average_in_linear_space() {
        let t = texture(2, 1, vec![[0, 0, 0, 255], [255, 255, 255, 255]], false);
        assert_eq!(t.rgb(0.5, 0.5), Vec3::new(0.5, 0.5, 0.5));
    }

    #[test]
    fn a_uniform_texture_returns_its_value_exactly_everywhere() {
        let t = texture(3, 2, vec![[255, 255, 255, 128]; 6], true);
        for i in 0..1000u16 {
            let (u, v) = (f32::from(i) * 0.013_7 - 3.0, f32::from(i) * 0.007_1 + 0.5);
            assert_eq!(t.rgb(u, v), Vec3::ONE, "({u}, {v})");
            assert_eq!(t.mask(u, v), 128.0 / 255.0, "({u}, {v})");
        }
    }

    #[test]
    fn masks_read_alpha_or_else_red() {
        let with_alpha = texture(1, 1, vec![[255, 255, 255, 0]], true);
        assert_eq!(with_alpha.mask(0.5, 0.5), 0.0);
        let grey = texture(1, 1, vec![[51, 51, 51, 255]], false);
        assert_eq!(grey.mask(0.5, 0.5), 0.2);
    }
}
