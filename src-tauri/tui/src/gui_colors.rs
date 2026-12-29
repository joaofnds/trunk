use ratatui::style::Color;

const TOKENS_CSS: &str = include_str!("../../../src/tokens.css");

pub(crate) fn token(token: &str) -> Color {
    match resolved(token) {
        Paint::Solid(shade) => shade.srgb(),
        Paint::Tint { shade, percent } => {
            composited(shade.srgb(), self::token("--color-surface"), percent)
        }
    }
}

pub(crate) fn css_var(value: &str) -> Color {
    token(var_name(value).unwrap_or_else(|| panic!("{value} is not a var()")))
}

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

enum Paint {
    Solid(Oklch),
    Tint { shade: Oklch, percent: f64 },
}

fn resolved(token: &str) -> Paint {
    let value = declared(token);

    if let Some(name) = var_name(value) {
        return resolved(name);
    }

    let Some(mix) = value
        .strip_prefix("color-mix(in oklch, ")
        .and_then(|rest| rest.strip_suffix(')'))
    else {
        return Paint::Solid(Oklch::parsed(value));
    };

    let (color, base) = mix.split_once(", ").expect("a mix holds two colours");
    let (color, percent) = color.split_once(' ').expect("a mix weighs its colour");
    let shade = solid(color);
    let percent = percent.strip_suffix('%').unwrap().parse().unwrap();
    if base == "transparent" {
        return Paint::Tint { shade, percent };
    }

    Paint::Solid(shade.mixed_into(&solid(base), percent))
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

fn solid(var: &str) -> Oklch {
    match resolved(var_name(var).unwrap_or_else(|| panic!("{var} is not a var()"))) {
        Paint::Solid(shade) => shade,
        Paint::Tint { .. } => panic!("{var} is translucent"),
    }
}

fn composited(color: Color, base: Color, percent: f64) -> Color {
    let (Color::Rgb(red, green, blue), Color::Rgb(base_r, base_g, base_b)) = (color, base) else {
        panic!("a token is not an rgb colour");
    };

    let over =
        |color: u8, base: u8| byte(weighed(f64::from(color), f64::from(base), percent) / 255.0);

    Color::Rgb(over(red, base_r), over(green, base_g), over(blue, base_b))
}

fn weighed(color: f64, base: f64, percent: f64) -> f64 {
    percent.mul_add(color, (100.0 - percent) * base) / 100.0
}

struct Oklch {
    lightness: f64,
    chroma: f64,
    hue: f64,
}

impl Oklch {
    fn parsed(value: &str) -> Self {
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

        Self {
            lightness,
            chroma,
            hue,
        }
    }

    /// The hue takes the straight way between the two, which is the shorter one CSS takes
    /// as long as they are less than half a turn apart.
    fn mixed_into(&self, base: &Self, percent: f64) -> Self {
        assert!((self.hue - base.hue).abs() < 180.0);

        Self {
            lightness: weighed(self.lightness, base.lightness, percent),
            chroma: weighed(self.chroma, base.chroma, percent),
            hue: weighed(self.hue, base.hue, percent),
        }
    }

    /// By the matrices of Björn Ottosson's Oklab,
    /// <https://bottosson.github.io/posts/oklab/>, each channel cut to its range.
    fn srgb(&self) -> Color {
        let (sin, cos) = self.hue.to_radians().sin_cos();
        let (green_red, blue_yellow) = (self.chroma * cos, self.chroma * sin);
        let lightness = self.lightness;

        let long = (0.215_803_757_3f64.mul_add(
            blue_yellow,
            0.396_337_777_4f64.mul_add(green_red, lightness),
        ))
        .powi(3);
        let medium = (-0.063_854_172_8f64)
            .mul_add(
                blue_yellow,
                (-0.105_561_345_8f64).mul_add(green_red, lightness),
            )
            .powi(3);
        let short = (-1.291_485_548f64)
            .mul_add(
                blue_yellow,
                (-0.089_484_177_5f64).mul_add(green_red, lightness),
            )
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

    byte(encoded)
}

fn byte(share: f64) -> u8 {
    #[expect(
        clippy::as_conversions,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a channel in 0 to 1 scales to a byte"
    )]
    let byte = (share * 255.0).round() as u8;
    byte
}
