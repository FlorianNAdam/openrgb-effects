use std::time::Duration;

use anyhow::{bail, Result};

use crate::{
    color::{hsv, scale, HexColor},
    spec::{
        Blend, Easing, EffectSpec, HoldSpec, LocalStateDefaults, SceneSpec, StateSpec,
        TransitionSpec,
    },
};

pub fn static_effect(color: HexColor) -> EffectSpec {
    infinite_effect(SceneSpec::Uniform { color })
}

pub fn breathing_effect(color: HexColor, period: Duration) -> Result<EffectSpec> {
    let scenes = vec![
        SceneSpec::Uniform {
            color: HexColor(scale(color.0, 0.05)),
        },
        SceneSpec::Uniform { color },
    ];
    cycle_effect(scenes, period, Easing::SineInOut, Blend::Rgb)
}

pub fn spectrum_effect(
    period: Duration,
    saturation: u8,
    colors: Vec<HexColor>,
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
    period: Duration,
    saturation: u8,
    wavelength: f64,
    colors: Vec<HexColor>,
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
    color: HexColor,
    period: Duration,
    wavelength: f64,
    steps: usize,
) -> Result<EffectSpec> {
    let scenes = (0..steps)
        .map(|index| SceneSpec::Wave {
            color,
            wavelength,
            offset: Some(index as f64 / steps as f64),
        })
        .collect();
    cycle_effect(scenes, period, Easing::Linear, Blend::Rgb)
}

pub fn starlight_effect(
    color: HexColor,
    density: f64,
    period: Duration,
    steps: usize,
    seed: u64,
) -> Result<EffectSpec> {
    let scenes = (0..steps)
        .map(|index| SceneSpec::Noise {
            color,
            density,
            intensity: Some(
                (1.0 - (std::f64::consts::TAU * index as f64 / steps as f64).cos()) / 2.0 * 100.0,
            ),
            seed: Some(seed.wrapping_add(index as u64)),
        })
        .collect();
    cycle_effect(scenes, period, Easing::Linear, Blend::Rgb)
}

fn hue_colors(count: usize, saturation: u8) -> Vec<HexColor> {
    (0..count)
        .map(|index| {
            HexColor(hsv(
                index as f64 * 360.0 / count as f64,
                f64::from(saturation) / 255.0,
                1.0,
            ))
        })
        .collect()
}

fn cycle_effect(
    scenes: Vec<SceneSpec>,
    period: Duration,
    easing: Easing,
    blend: Blend,
) -> Result<EffectSpec> {
    if scenes.len() < 2 {
        bail!("effect requires at least two keyframes");
    }
    if period.is_zero() {
        bail!("period must be a positive duration");
    }

    let count = scenes.len();
    let duration = period / u32::try_from(count)?;
    let mut states = std::collections::HashMap::new();
    let mut transitions = std::collections::HashMap::new();

    for (index, scene) in scenes.into_iter().enumerate() {
        let name = format!("frame-{index:04}");
        let next = format!("frame-{:04}", (index + 1) % count);
        states.insert(
            name.clone(),
            StateSpec {
                hold: HoldSpec::For(Duration::ZERO),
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
            hold: HoldSpec::Infinite,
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
