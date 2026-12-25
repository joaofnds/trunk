//! The colours the GUI's stylesheet declares, as sRGB.

use ratatui::style::Color;

const TOKENS_CSS: &str = include_str!("../../../src/tokens.css");

/// The colour `token`, such as `--color-success`, resolves to in the stylesheet.
pub(crate) fn token(token: &str) -> Color {
    let value = declared(token);

    var_name(value).map_or_else(|| oklch(value), self::token)
}

/// The colour a `var(--token)` in the GUI's code names.
pub(crate) fn css_var(value: &str) -> Color {
    token(var_name(value).unwrap_or_else(|| panic!("{value} is not a var()")))
}

/// The colours of the graph's lanes, in the order the stylesheet declares them.
pub(crate) fn lanes() -> Vec<Color> {
    TOKENS_CSS
        .lines()
        .filter_map(|line| line.strip_prefix("\t--lane-")?.split_once(':'))
        .map(|(index, _)| token(&format!("--lane-{index}")))
        .collect()
}

fn var_name(value: &str) -> Option<&str> {
    value.strip_prefix("var(")?.strip_suffix(')')
}

fn declared(token: &str) -> &'static str {
    let declaration = format!("\n\t{token}:");
    let start = TOKENS_CSS
        .find(&declaration)
        .unwrap_or_else(|| panic!("tokens.css declares no {token}"))
        + declaration.len();
    let value = &TOKENS_CSS[start..];

    value[..value.find(';').expect("a declaration ends")].trim()
}

/// `oklch(L C H)` in sRGB, each channel cut to its range, by the matrices of Björn
/// Ottosson's Oklab: <https://bottosson.github.io/posts/oklab/>.
fn oklch(value: &str) -> Color {
    let parts: Vec<f64> = value
        .strip_prefix("oklch(")
        .and_then(|rest| rest.strip_suffix(')'))
        .unwrap_or_else(|| panic!("{value} is not an opaque oklch()"))
        .split_whitespace()
        .map(|part| part.parse().unwrap())
        .collect();
    let [lightness, chroma, hue] = parts[..] else {
        panic!("{value} does not hold three numbers");
    };
    let (sin, cos) = hue.to_radians().sin_cos();
    let (a, b) = (chroma * cos, chroma * sin);

    let long = (0.215_803_757_3f64.mul_add(b, 0.396_337_777_4f64.mul_add(a, lightness))).powi(3);
    let medium = (-0.063_854_172_8f64)
        .mul_add(b, (-0.105_561_345_8f64).mul_add(a, lightness))
        .powi(3);
    let short = (-1.291_485_548f64)
        .mul_add(b, (-0.089_484_177_5f64).mul_add(a, lightness))
        .powi(3);

    Color::Rgb(
        channel(
            [4.076_741_662_1, -3.307_711_591_3, 0.230_969_929_2],
            [long, medium, short],
        ),
        channel(
            [-1.268_438_004_6, 2.609_757_401_1, -0.341_319_396_5],
            [long, medium, short],
        ),
        channel(
            [-0.004_196_086_3, -0.703_418_614_7, 1.707_614_701],
            [long, medium, short],
        ),
    )
}

fn channel(weights: [f64; 3], cones: [f64; 3]) -> u8 {
    let linear: f64 = weights
        .iter()
        .zip(cones)
        .map(|(weight, cone)| weight * cone)
        .sum::<f64>()
        .clamp(0.0, 1.0);
    let encoded = if linear <= 0.003_130_8 {
        12.92 * linear
    } else {
        1.055f64.mul_add(linear.powf(1.0 / 2.4), -0.055)
    };

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a channel in 0 to 1 scales to a byte"
    )]
    let byte = (encoded * 255.0).round() as u8;
    byte
}
