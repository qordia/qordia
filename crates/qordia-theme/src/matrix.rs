//! The conversions of CSS Color 4 between colour spaces, by way of CIE XYZ: each space's
//! transfer function and matrix, from the sample code of that specification.

/// Three components.
pub(crate) type Triple = [f64; 3];
/// A 3 by 3 matrix, by rows.
pub(crate) type Matrix = [Triple; 3];

/// `matrix` times `vector`.
pub(crate) fn mul(matrix: &Matrix, vector: Triple) -> Triple {
    matrix.map(|[a, b, c]| {
        let [x, y, z] = vector;
        a * x + b * y + c * z
    })
}

/// Linear-light sRGB to XYZ, D65.
pub(crate) const SRGB_TO_XYZ: Matrix = [
    [
        506_752.0 / 1_228_815.0,
        87_881.0 / 245_763.0,
        12_673.0 / 70_218.0,
    ],
    [
        87_098.0 / 409_605.0,
        175_762.0 / 245_763.0,
        12_673.0 / 175_545.0,
    ],
    [
        7_918.0 / 409_605.0,
        87_881.0 / 737_289.0,
        1_001_167.0 / 1_053_270.0,
    ],
];

const XYZ_TO_SRGB: Matrix = [
    [12_831.0 / 3_959.0, -329.0 / 214.0, -1_974.0 / 3_959.0],
    [
        -851_781.0 / 878_810.0,
        1_648_619.0 / 878_810.0,
        36_519.0 / 878_810.0,
    ],
    [705.0 / 12_673.0, -2_585.0 / 12_673.0, 705.0 / 667.0],
];

/// Linear-light Display P3 to XYZ, D65.
pub(crate) const P3_TO_XYZ: Matrix = [
    [
        608_311.0 / 1_250_200.0,
        189_793.0 / 714_400.0,
        198_249.0 / 1_000_160.0,
    ],
    [
        35_783.0 / 156_275.0,
        247_089.0 / 357_200.0,
        198_249.0 / 2_500_400.0,
    ],
    [0.0, 32_229.0 / 714_400.0, 5_220_557.0 / 5_000_800.0],
];

/// Linear-light A98 RGB to XYZ, D65.
pub(crate) const A98_TO_XYZ: Matrix = [
    [
        573_536.0 / 994_567.0,
        263_643.0 / 1_420_810.0,
        187_206.0 / 994_567.0,
    ],
    [
        591_459.0 / 1_989_134.0,
        6_239_551.0 / 9_945_670.0,
        374_412.0 / 4_972_835.0,
    ],
    [
        53_769.0 / 1_989_134.0,
        351_524.0 / 4_972_835.0,
        4_929_758.0 / 4_972_835.0,
    ],
];

/// Linear-light Rec. 2020 to XYZ, D65.
pub(crate) const REC2020_TO_XYZ: Matrix = [
    [
        63_426_534.0 / 99_577_255.0,
        20_160_776.0 / 139_408_157.0,
        47_086_771.0 / 278_816_314.0,
    ],
    [
        26_158_966.0 / 99_577_255.0,
        472_592_308.0 / 697_040_785.0,
        8_267_143.0 / 139_408_157.0,
    ],
    [
        0.0,
        19_567_812.0 / 697_040_785.0,
        295_819_943.0 / 278_816_314.0,
    ],
];

/// Linear-light `ProPhoto` RGB to XYZ, D50.
pub(crate) const PROPHOTO_TO_XYZ50: Matrix = [
    [
        0.797_766_644_900_642_3,
        0.135_181_297_400_533_08,
        0.031_347_734_128_392_2,
    ],
    [
        0.288_074_828_819_401_3,
        0.711_835_234_241_873,
        0.000_089_936_938_725_64,
    ],
    [0.0, 0.0, 0.825_104_602_510_460_2],
];

/// XYZ from the D50 white point to D65, by the Bradford transform.
pub(crate) const D50_TO_D65: Matrix = [
    [
        0.955_473_421_488_075,
        -0.023_098_454_948_764_71,
        0.063_259_243_200_570_72,
    ],
    [
        -0.028_369_709_333_863_7,
        1.009_995_398_081_304_1,
        0.021_041_441_191_917_323,
    ],
    [
        0.012_314_014_864_481_998,
        -0.020_507_649_298_898_964,
        1.330_365_926_242_124,
    ],
];

/// The D50 white point, in XYZ.
const D50: Triple = [0.3457 / 0.3585, 1.0, (1.0 - 0.3457 - 0.3585) / 0.3585];

const OKLAB_TO_LMS: Matrix = [
    [1.0, 0.396_337_777_376_174_9, 0.215_803_757_309_913_6],
    [1.0, -0.105_561_345_815_658_6, -0.063_854_172_825_813_3],
    [1.0, -0.089_484_177_529_811_9, -1.291_485_548_019_409_2],
];

const LMS_TO_XYZ: Matrix = [
    [
        1.226_879_875_845_924_3,
        -0.557_814_994_460_217_1,
        0.281_391_045_665_964_7,
    ],
    [
        -0.040_575_745_214_800_8,
        1.112_286_803_280_317,
        -0.071_711_058_065_516_4,
    ],
    [
        -0.076_372_936_674_660_1,
        -0.421_493_332_402_243_2,
        1.586_924_019_836_781_6,
    ],
];

/// XYZ, D65, to sRGB, linear-light.
pub(crate) fn from_xyz(xyz: Triple) -> Triple {
    mul(&XYZ_TO_SRGB, xyz)
}

/// The sRGB transfer function, also Display P3's: encoded to linear-light.
pub(crate) fn decode(rgb: Triple) -> Triple {
    rgb.map(|c| {
        let size = c.abs();
        if size <= 0.040_45 {
            c / 12.92
        } else {
            ((size + 0.055) / 1.055).powf(2.4).copysign(c)
        }
    })
}

/// Linear-light to sRGB's encoding.
pub(crate) fn encode(rgb: Triple) -> Triple {
    rgb.map(|c| {
        let size = c.abs();
        if size > 0.003_130_8 {
            (1.055 * size.powf(1.0 / 2.4) - 0.055).copysign(c)
        } else {
            12.92 * c
        }
    })
}

/// A98 RGB's transfer function.
pub(crate) fn decode_a98(c: f64) -> f64 {
    c.abs().powf(563.0 / 256.0).copysign(c)
}

/// `ProPhoto` RGB's transfer function.
pub(crate) fn decode_prophoto(c: f64) -> f64 {
    let size = c.abs();
    if size <= 16.0 / 512.0 {
        c / 16.0
    } else {
        size.powf(1.8).copysign(c)
    }
}

/// Rec. 2020's transfer function.
pub(crate) fn decode_2020(c: f64) -> f64 {
    const ALPHA: f64 = 1.099_296_826_809_44;
    const BETA: f64 = 0.018_053_968_510_807;
    let size = c.abs();
    if size < BETA * 4.5 {
        c / 4.5
    } else {
        ((size + ALPHA - 1.0) / ALPHA).powf(1.0 / 0.45).copysign(c)
    }
}

/// CIE Lab to XYZ, both D50.
pub(crate) fn lab_to_xyz50([lightness, a, b]: Triple) -> Triple {
    const KAPPA: f64 = 24_389.0 / 27.0;
    const EPSILON: f64 = 216.0 / 24_389.0;
    let f1 = (lightness + 16.0) / 116.0;
    let f0 = a / 500.0 + f1;
    let f2 = f1 - b / 200.0;
    let axis = |f: f64| {
        let cube = f * f * f;
        if cube > EPSILON {
            cube
        } else {
            (116.0 * f - 16.0) / KAPPA
        }
    };
    let y = if lightness > KAPPA * EPSILON {
        f1 * f1 * f1
    } else {
        lightness / KAPPA
    };
    let [wx, wy, wz] = D50;
    [axis(f0) * wx, y * wy, axis(f2) * wz]
}

/// `OKLab` to XYZ, D65.
pub(crate) fn oklab_to_xyz(lab: Triple) -> Triple {
    let lms = mul(&OKLAB_TO_LMS, lab).map(|c| c * c * c);
    mul(&LMS_TO_XYZ, lms)
}
