use std::time::{Duration, Instant};

use anyhow::Result;
use openrgb2::Color;
use rand::{rngs::StdRng, Rng, SeedableRng};

use crate::{
    color::{mix, scale},
    spec::{Hold, ResolvedSpec, ResolvedTransition, Scene},
};

const TAU: f64 = std::f64::consts::PI * 2.0;

#[derive(Clone)]
struct ActiveTransition {
    from: String,
    to: String,
    started: Instant,
    duration: Duration,
    easing: crate::spec::Easing,
    blend: crate::spec::Blend,
}

pub struct Engine {
    spec: ResolvedSpec,
    current: String,
    hold_started: Instant,
    transition: Option<ActiveTransition>,
    rng: StdRng,
}

impl Engine {
    pub fn new(spec: ResolvedSpec, seed: Option<u64>) -> Self {
        let current = spec.initial.clone();
        let rng = match seed {
            Some(seed) => StdRng::seed_from_u64(seed),
            None => StdRng::from_entropy(),
        };
        Self {
            spec,
            current,
            hold_started: Instant::now(),
            transition: None,
            rng,
        }
    }

    pub fn render(&mut self, led_index: usize, now: Instant) -> Result<Color> {
        if let Some(active) = self.transition.clone() {
            let elapsed = now.duration_since(active.started);
            let duration = active.duration.as_secs_f64();
            let progress = if duration <= 0.0 {
                1.0
            } else {
                elapsed.as_secs_f64() / duration
            };
            if progress >= 1.0 {
                self.current = active.to;
                self.hold_started = now;
                self.transition = None;
            } else {
                let from = self.spec.states[&active.from].scene.clone();
                let to = self.spec.states[&active.to].scene.clone();
                return Ok(mix(
                    from.render(led_index),
                    to.render(led_index),
                    active.easing.apply(progress),
                    active.blend,
                ));
            }
        }

        let state = self.spec.states[&self.current].clone();
        if let Hold::For(hold) = state.hold {
            let elapsed = now.duration_since(self.hold_started);
            if elapsed >= hold {
                let transition = self.choose_transition(&state.transitions);
                self.transition = Some(ActiveTransition {
                    from: self.current.clone(),
                    to: transition.to.clone(),
                    started: now,
                    duration: transition.duration,
                    easing: transition.easing,
                    blend: transition.blend,
                });
                let scene = self.spec.states[&self.current].scene.clone();
                return Ok(scene.render(led_index));
            }
        }

        Ok(state.scene.render(led_index))
    }

    fn choose_transition(&mut self, transitions: &[ResolvedTransition]) -> ResolvedTransition {
        if transitions.len() == 1 {
            return transitions[0].clone();
        }
        let total: f64 = transitions.iter().map(|transition| transition.weight).sum();
        let mut target = self.rng.gen_range(0.0..total);
        for transition in transitions {
            if target < transition.weight {
                return transition.clone();
            }
            target -= transition.weight;
        }
        transitions
            .last()
            .expect("transitions is not empty")
            .clone()
    }
}

impl Scene {
    fn render(&self, led_index: usize) -> Color {
        match self {
            Self::Uniform { color } => *color,
            Self::Gradient {
                colors,
                wavelength,
                offset,
                blend,
            } => {
                let len = colors.len();
                let position = (led_index as f64 / *wavelength + *offset) * len as f64;
                let index = position.floor() as usize % len;
                let next = (index + 1) % len;
                mix(colors[index], colors[next], position.fract(), *blend)
            }
            Self::Wave {
                color,
                wavelength,
                offset,
            } => {
                let phase = led_index as f64 / *wavelength + *offset;
                scale(*color, (1.0 + (TAU * phase).cos()) / 2.0)
            }
            Self::Noise {
                color,
                density,
                intensity,
                seed,
            } => {
                if random_unit(*seed, led_index) < *density / 100.0 {
                    scale(*color, *intensity / 100.0)
                } else {
                    Color { r: 0, g: 0, b: 0 }
                }
            }
        }
    }
}

fn random_unit(seed: u64, index: usize) -> f64 {
    let mut value = seed.wrapping_add((index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    value ^= value >> 30;
    value = value.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value ^= value >> 27;
    value = value.wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^= value >> 31;
    (value >> 11) as f64 / (1_u64 << 53) as f64
}
