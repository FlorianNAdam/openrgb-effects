use anyhow::{bail, Result};

use crate::{
    color::{hsv, parse_hex, scale, to_hex},
    spec::{Blend, Easing, EffectSpec, LocalStateDefaults, SceneSpec, StateSpec, TransitionSpec},
};

pub fn static_effect(color: String) -> EffectSpec {
    infinite_effect(SceneSpec::Uniform { color })
}

pub fn breathing_effect(color: String, period: f64) -> Result<EffectSpec> {
    let color = parse_hex(&color)?;
    let scenes = vec![
        SceneSpec::Uniform {
            color: to_hex(scale(color, 0.05)),
        },
        SceneSpec::Uniform {
            color: to_hex(color),
        },
    ];
    cycle_effect(scenes, period, Easing::SineInOut, Blend::Rgb)
}

pub fn spectrum_effect(
    period: f64,
    saturation: u8,
    colors: Vec<String>,
    steps: usize,
    easing: Easing,
    blend: Blend,
) -> Result<EffectSpec> {
    let colors = if colors.is_empty() {
        hue_colors(steps, saturation)
    } else {
        colors
    };
    let scenes = colors
        .into_iter()
        .map(|color| SceneSpec::Uniform { color })
        .collect();
    cycle_effect(scenes, period, easing, blend)
}

pub fn rainbow_effect(
    period: f64,
    saturation: u8,
    wavelength: f64,
    colors: Vec<String>,
    steps: usize,
    easing: Easing,
    blend: Blend,
) -> Result<EffectSpec> {
    let colors = if colors.is_empty() {
        hue_colors(12, saturation)
    } else {
        colors
    };
    let scenes = (0..steps)
        .map(|index| SceneSpec::Gradient {
            colors: colors.clone(),
            wavelength,
            offset: Some(index as f64 / steps as f64),
            blend: Some(blend),
        })
        .collect();
    cycle_effect(scenes, period, easing, blend)
}

pub fn wave_effect(
    color: String,
    period: f64,
    wavelength: f64,
    steps: usize,
) -> Result<EffectSpec> {
    let scenes = (0..steps)
        .map(|index| SceneSpec::Wave {
            color: color.clone(),
            wavelength,
            offset: Some(index as f64 / steps as f64),
        })
        .collect();
    cycle_effect(scenes, period, Easing::Linear, Blend::Rgb)
}

pub fn starlight_effect(
    color: String,
    density: f64,
    period: f64,
    steps: usize,
    seed: u64,
) -> Result<EffectSpec> {
    let scenes = (0..steps)
        .map(|index| SceneSpec::Noise {
            color: color.clone(),
            density,
            intensity: Some(
                (1.0 - (std::f64::consts::TAU * index as f64 / steps as f64).cos()) / 2.0 * 100.0,
            ),
            seed: Some(seed.wrapping_add(index as u64)),
        })
        .collect();
    cycle_effect(scenes, period, Easing::Linear, Blend::Rgb)
}

fn hue_colors(count: usize, saturation: u8) -> Vec<String> {
    (0..count)
        .map(|index| {
            to_hex(hsv(
                index as f64 * 360.0 / count as f64,
                f64::from(saturation) / 255.0,
                1.0,
            ))
        })
        .collect()
}

fn cycle_effect(
    scenes: Vec<SceneSpec>,
    period: f64,
    easing: Easing,
    blend: Blend,
) -> Result<EffectSpec> {
    if scenes.len() < 2 {
        bail!("effect requires at least two keyframes");
    }
    if !period.is_finite() || period <= 0.0 {
        bail!("period must be a positive finite number");
    }

    let count = scenes.len();
    let duration = period / count as f64;
    let mut states = std::collections::HashMap::new();
    let mut transitions = std::collections::HashMap::new();

    for (index, scene) in scenes.into_iter().enumerate() {
        let name = format!("frame-{index:04}");
        let next = format!("frame-{:04}", (index + 1) % count);
        states.insert(
            name.clone(),
            StateSpec {
                hold: Some(Some(0.0)),
                defaults: LocalStateDefaults::default(),
                scene,
            },
        );
        transitions.insert(
            name,
            vec![TransitionSpec {
                to: next,
                duration: Some(duration),
                easing: Some(easing),
                blend: Some(blend),
                weight: None,
            }],
        );
    }

    Ok(EffectSpec {
        defaults: Default::default(),
        initial: "frame-0000".to_owned(),
        states,
        transitions,
    })
}

fn infinite_effect(scene: SceneSpec) -> EffectSpec {
    let mut states = std::collections::HashMap::new();
    states.insert(
        "effect".to_owned(),
        StateSpec {
            hold: Some(None),
            defaults: LocalStateDefaults::default(),
            scene,
        },
    );
    EffectSpec {
        defaults: Default::default(),
        initial: "effect".to_owned(),
        states,
        transitions: std::collections::HashMap::new(),
    }
}
