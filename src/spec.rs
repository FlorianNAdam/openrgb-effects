use std::{collections::HashMap, f64::consts::PI, fmt, time::Duration};

use anyhow::{bail, Result};
use openrgb2::Color;
use serde::de::Visitor;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::color::HexColor;

#[derive(Debug, Clone, Copy, Default, clap::ValueEnum, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum Easing {
    #[default]
    Linear,
    SineInOut,
    CubicInOut,
    EaseIn,
    EaseOut,
}

impl Easing {
    pub fn apply(self, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::SineInOut => (1.0 - (PI * t).cos()) / 2.0,
            Self::CubicInOut => {
                if t < 0.5 {
                    4.0 * t * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
                }
            }
            Self::EaseIn => t * t,
            Self::EaseOut => 1.0 - (1.0 - t) * (1.0 - t),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, clap::ValueEnum, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum Blend {
    #[default]
    Oklab,
    Hsv,
    Rgb,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct EffectSpec {
    #[serde(default)]
    pub defaults: Defaults,
    pub initial: String,
    #[serde(default)]
    pub states: HashMap<String, StateSpec>,
    #[serde(default)]
    pub transitions: HashMap<String, Vec<TransitionSpec>>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Defaults {
    #[serde(default)]
    pub state: GlobalStateDefaults,
    #[serde(default)]
    pub transition: TransitionDefaults,
    #[serde(default)]
    pub gradient: GradientDefaults,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct GlobalStateDefaults {
    #[serde(default, skip_serializing_if = "HoldSpec::is_inherit")]
    pub hold: HoldSpec,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct TransitionDefaults {
    #[serde(default, with = "humantime_serde::option")]
    pub duration: Option<Duration>,
    pub easing: Option<Easing>,
    pub blend: Option<Blend>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct GradientDefaults {
    pub blend: Option<Blend>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct LocalStateDefaults {
    #[serde(default)]
    pub transition: TransitionDefaults,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct StateSpec {
    #[serde(default, skip_serializing_if = "HoldSpec::is_inherit")]
    pub hold: HoldSpec,
    #[serde(default)]
    pub defaults: LocalStateDefaults,
    pub scene: SceneSpec,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TransitionSpec {
    pub to: String,
    #[serde(default, with = "humantime_serde::option")]
    pub duration: Option<Duration>,
    pub easing: Option<Easing>,
    pub blend: Option<Blend>,
    pub weight: Option<f64>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SceneSpec {
    Uniform {
        color: HexColor,
    },
    Gradient {
        colors: Vec<HexColor>,
        wavelength: f64,
        offset: Option<f64>,
        blend: Option<Blend>,
    },
    Wave {
        color: HexColor,
        wavelength: f64,
        offset: Option<f64>,
    },
    Noise {
        color: HexColor,
        density: f64,
        intensity: Option<f64>,
        seed: Option<u64>,
    },
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum HoldSpec {
    #[default]
    Inherit,
    Infinite,
    For(Duration),
}

impl HoldSpec {
    pub fn is_inherit(&self) -> bool {
        matches!(self, Self::Inherit)
    }

    fn or(self, fallback: HoldSpec) -> HoldSpec {
        if self == Self::Inherit {
            fallback
        } else {
            self
        }
    }
}

impl Serialize for HoldSpec {
    fn serialize<S>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            Self::Inherit => serializer.serialize_none(),
            Self::Infinite => serializer.serialize_str("infinite"),
            Self::For(duration) => humantime_serde::serialize(duration, serializer),
        }
    }
}

impl<'de> Deserialize<'de> for HoldSpec {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct HoldVisitor;

        impl<'de> Visitor<'de> for HoldVisitor {
            type Value = HoldSpec;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a human-readable duration, \"inf\", or \"infinite\"")
            }

            fn visit_str<E>(self, value: &str) -> std::result::Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                match value {
                    "inf" | "infinite" => Ok(HoldSpec::Infinite),
                    _ => humantime::parse_duration(value)
                        .map(HoldSpec::For)
                        .map_err(E::custom),
                }
            }

            fn visit_string<E>(self, value: String) -> std::result::Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                self.visit_str(&value)
            }
        }

        deserializer.deserialize_str(HoldVisitor)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hold {
    For(Duration),
    Infinite,
}

#[derive(Debug, Clone)]
pub struct ResolvedSpec {
    pub initial: String,
    pub states: HashMap<String, ResolvedState>,
}

#[derive(Debug, Clone)]
pub struct ResolvedState {
    pub hold: Hold,
    pub scene: Scene,
    pub transitions: Vec<ResolvedTransition>,
}

#[derive(Debug, Clone)]
pub struct ResolvedTransition {
    pub to: String,
    pub duration: Duration,
    pub easing: Easing,
    pub blend: Blend,
    pub weight: f64,
}

#[derive(Debug, Clone)]
pub enum Scene {
    Uniform {
        color: Color,
    },
    Gradient {
        colors: Vec<Color>,
        wavelength: f64,
        offset: f64,
        blend: Blend,
    },
    Wave {
        color: Color,
        wavelength: f64,
        offset: f64,
    },
    Noise {
        color: Color,
        density: f64,
        intensity: f64,
        seed: u64,
    },
}

impl EffectSpec {
    pub fn resolve(&self) -> Result<ResolvedSpec> {
        if !self.states.contains_key(&self.initial) {
            bail!("initial state {:?} is not defined", self.initial);
        }

        let mut states = HashMap::new();
        for (name, state) in &self.states {
            let hold = resolve_hold(state.hold.or(self.defaults.state.hold));
            let scene = resolve_scene(&state.scene, &self.defaults.gradient)?;
            let raw_transitions = self.transitions.get(name).cloned().unwrap_or_default();
            let multiple = raw_transitions.len() > 1;

            if matches!(hold, Hold::Infinite) && !raw_transitions.is_empty() {
                bail!("state {name:?} holds forever and cannot have transitions");
            }
            if matches!(hold, Hold::For(_)) && raw_transitions.is_empty() {
                bail!("state {name:?} has a finite hold but no transitions");
            }

            let mut transitions = Vec::new();
            for transition in raw_transitions {
                if !self.states.contains_key(&transition.to) {
                    bail!(
                        "transition from {name:?} targets unknown state {:?}",
                        transition.to
                    );
                }
                let weight = match transition.weight {
                    Some(weight) => positive_finite(weight, "weight")?,
                    None if multiple => bail!(
                        "transition from {name:?} must specify weight when multiple branches exist"
                    ),
                    None => 1.0,
                };
                let duration = transition
                    .duration
                    .or(self.defaults.transition.duration)
                    .unwrap_or_else(|| Duration::from_secs(1));
                let easing = transition
                    .easing
                    .or(state.defaults.transition.easing)
                    .or(self.defaults.transition.easing)
                    .unwrap_or_default();
                let blend = transition
                    .blend
                    .or(state.defaults.transition.blend)
                    .or(self.defaults.transition.blend)
                    .unwrap_or_default();
                transitions.push(ResolvedTransition {
                    to: transition.to,
                    duration,
                    easing,
                    blend,
                    weight,
                });
            }

            states.insert(
                name.clone(),
                ResolvedState {
                    hold,
                    scene,
                    transitions,
                },
            );
        }

        Ok(ResolvedSpec {
            initial: self.initial.clone(),
            states,
        })
    }
}

fn resolve_hold(hold: HoldSpec) -> Hold {
    match hold {
        HoldSpec::Inherit => Hold::For(Duration::ZERO),
        HoldSpec::Infinite => Hold::Infinite,
        HoldSpec::For(duration) => Hold::For(duration),
    }
}

fn resolve_scene(scene: &SceneSpec, gradient_defaults: &GradientDefaults) -> Result<Scene> {
    match scene {
        SceneSpec::Uniform { color } => Ok(Scene::Uniform { color: color.0 }),
        SceneSpec::Gradient {
            colors,
            wavelength,
            offset,
            blend,
        } => {
            if colors.is_empty() {
                bail!("gradient must contain at least one color");
            }
            Ok(Scene::Gradient {
                colors: colors.iter().map(|color| color.0).collect(),
                wavelength: positive_finite(*wavelength, "wavelength")?,
                offset: resolve_offset(*offset)?,
                blend: blend.unwrap_or(gradient_defaults.blend.unwrap_or_default()),
            })
        }
        SceneSpec::Wave {
            color,
            wavelength,
            offset,
        } => Ok(Scene::Wave {
            color: color.0,
            wavelength: positive_finite(*wavelength, "wavelength")?,
            offset: resolve_offset(*offset)?,
        }),
        SceneSpec::Noise {
            color,
            density,
            intensity,
            seed,
        } => {
            if !(0.0..=100.0).contains(density) {
                bail!("density must be between 0 and 100");
            }
            let intensity = intensity.unwrap_or(100.0);
            if !(0.0..=100.0).contains(&intensity) {
                bail!("intensity must be between 0 and 100");
            }
            Ok(Scene::Noise {
                color: color.0,
                density: *density,
                intensity,
                seed: seed.unwrap_or(0),
            })
        }
    }
}

fn resolve_offset(offset: Option<f64>) -> Result<f64> {
    let offset = offset.unwrap_or(0.0);
    if !offset.is_finite() || !(0.0..=1.0).contains(&offset) {
        bail!("offset must be a finite number between 0 and 1");
    }
    Ok(offset)
}

fn positive_finite(value: f64, name: &str) -> Result<f64> {
    if !value.is_finite() || value <= 0.0 {
        bail!("{name} must be a positive finite number");
    }
    Ok(value)
}
