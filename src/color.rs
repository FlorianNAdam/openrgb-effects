use std::{fmt, str::FromStr};

use anyhow::{bail, Result};
use openrgb2::Color;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::spec::Blend;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HexColor(pub Color);

impl HexColor {
    pub fn parse(input: &str) -> Result<Self> {
        parse_hex(input).map(Self)
    }
}

impl FromStr for HexColor {
    type Err = anyhow::Error;

    fn from_str(input: &str) -> Result<Self> {
        Self::parse(input)
    }
}

impl fmt::Display for HexColor {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str(&to_hex(self.0))
    }
}

impl Serialize for HexColor {
    fn serialize<S>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&to_hex(self.0))
    }
}

impl<'de> Deserialize<'de> for HexColor {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        Self::parse(&value).map_err(serde::de::Error::custom)
    }
}

pub fn parse_hex(input: &str) -> Result<Color> {
    let value = input.strip_prefix('#').unwrap_or(input);
    if value.len() != 6 {
        bail!("expected #RRGGBB color, got {input:?}");
    }
    if !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        bail!("expected #RRGGBB color, got {input:?}");
    }
    Ok(Color {
        r: u8::from_str_radix(&value[0..2], 16)?,
        g: u8::from_str_radix(&value[2..4], 16)?,
        b: u8::from_str_radix(&value[4..6], 16)?,
    })
}

pub fn to_hex(color: Color) -> String {
    format!("#{:02X}{:02X}{:02X}", color.r, color.g, color.b)
}

pub fn mix(a: Color, b: Color, t: f64, blend: Blend) -> Color {
    let t = t.clamp(0.0, 1.0);
    match blend {
        Blend::Rgb => mix_rgb(a, b, t),
        Blend::Hsv => mix_hsv(a, b, t),
        Blend::Oklab => mix_oklab(a, b, t),
    }
}

pub fn scale(color: Color, factor: f64) -> Color {
    let factor = factor.clamp(0.0, 1.0);
    Color {
        r: (f64::from(color.r) * factor).round() as u8,
        g: (f64::from(color.g) * factor).round() as u8,
        b: (f64::from(color.b) * factor).round() as u8,
    }
}

fn mix_rgb(a: Color, b: Color, t: f64) -> Color {
    Color {
        r: lerp_u8(a.r, b.r, t),
        g: lerp_u8(a.g, b.g, t),
        b: lerp_u8(a.b, b.b, t),
    }
}

fn mix_hsv(a: Color, b: Color, t: f64) -> Color {
    let (h1, s1, v1) = rgb_to_hsv(a);
    let (h2, s2, v2) = rgb_to_hsv(b);
    let delta = ((h2 - h1 + 540.0) % 360.0) - 180.0;
    let hue = (h1 + delta * t).rem_euclid(360.0);
    hsv(hue, s1 + (s2 - s1) * t, v1 + (v2 - v1) * t)
}

fn mix_oklab(a: Color, b: Color, t: f64) -> Color {
    let (l1, a1, b1) = linear_srgb_to_oklab(color_to_linear(a));
    let (l2, a2, b2) = linear_srgb_to_oklab(color_to_linear(b));
    let linear = oklab_to_linear_srgb((l1 + (l2 - l1) * t, a1 + (a2 - a1) * t, b1 + (b2 - b1) * t));
    linear_to_color(linear)
}

fn lerp_u8(a: u8, b: u8, t: f64) -> u8 {
    (f64::from(a) + (f64::from(b) - f64::from(a)) * t).round() as u8
}

fn color_to_linear(color: Color) -> (f64, f64, f64) {
    (
        srgb_to_linear(f64::from(color.r) / 255.0),
        srgb_to_linear(f64::from(color.g) / 255.0),
        srgb_to_linear(f64::from(color.b) / 255.0),
    )
}

fn linear_to_color((r, g, b): (f64, f64, f64)) -> Color {
    Color {
        r: (linear_to_srgb(r) * 255.0).round().clamp(0.0, 255.0) as u8,
        g: (linear_to_srgb(g) * 255.0).round().clamp(0.0, 255.0) as u8,
        b: (linear_to_srgb(b) * 255.0).round().clamp(0.0, 255.0) as u8,
    }
}

fn srgb_to_linear(value: f64) -> f64 {
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(value: f64) -> f64 {
    if value <= 0.0031308 {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    }
}

fn linear_srgb_to_oklab((r, g, b): (f64, f64, f64)) -> (f64, f64, f64) {
    let l = 0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b;
    let m = 0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b;
    let s = 0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b;
    let (l, m, s) = (l.cbrt(), m.cbrt(), s.cbrt());
    (
        0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
        1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
        0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
    )
}

fn oklab_to_linear_srgb((l, a, b): (f64, f64, f64)) -> (f64, f64, f64) {
    let l_ = l + 0.3963377774 * a + 0.2158037573 * b;
    let m_ = l - 0.1055613458 * a - 0.0638541728 * b;
    let s_ = l - 0.0894841775 * a - 1.2914855480 * b;
    let (l_, m_, s_) = (l_.powi(3), m_.powi(3), s_.powi(3));
    (
        4.0767416621 * l_ - 3.3077115913 * m_ + 0.2309699292 * s_,
        -1.2684380046 * l_ + 2.6097574011 * m_ - 0.3413193965 * s_,
        -0.0041960863 * l_ - 0.7034186147 * m_ + 1.7076147010 * s_,
    )
}

fn rgb_to_hsv(color: Color) -> (f64, f64, f64) {
    let r = f64::from(color.r) / 255.0;
    let g = f64::from(color.g) / 255.0;
    let b = f64::from(color.b) / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let hue = if delta == 0.0 {
        0.0
    } else if max == r {
        60.0 * ((g - b) / delta).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / delta + 2.0)
    } else {
        60.0 * ((r - g) / delta + 4.0)
    };
    let saturation = if max == 0.0 { 0.0 } else { delta / max };
    (hue, saturation, max)
}

pub fn hsv(hue: f64, saturation: f64, value: f64) -> Color {
    let hue = hue.rem_euclid(360.0) / 60.0;
    let chroma = value * saturation;
    let x = chroma * (1.0 - (hue % 2.0 - 1.0).abs());
    let m = value - chroma;
    let (r, g, b) = match hue.floor() as u8 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    Color {
        r: ((r + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        g: ((g + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        b: ((b + m) * 255.0).round().clamp(0.0, 255.0) as u8,
    }
}
