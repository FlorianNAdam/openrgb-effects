use std::{
    fs,
    net::SocketAddr,
    path::PathBuf,
    time::{Duration, Instant},
};

use anyhow::{bail, Result};
use clap::{Parser, Subcommand};
use humantime::Duration as HumanDuration;
use openrgb2::{ControllerModeKind, OpenRgbClient};

mod color;
mod engine;
mod preset;
mod spec;

use color::{scale, HexColor};
use engine::Engine;
use spec::{Blend, Easing, EffectSpec};

#[derive(Debug, Parser)]
#[command(
    author,
    version,
    about = "Minimal OpenRGB SDK client driven by a generic scene state machine"
)]
struct Args {
    /// OpenRGB SDK server address.
    #[arg(long, default_value = "127.0.0.1:6742")]
    server: SocketAddr,

    /// How long to wait for the OpenRGB server before exiting.
    #[arg(long, default_value = "30s")]
    connect_timeout: HumanDuration,

    /// Client name shown by the OpenRGB server.
    #[arg(long, default_value = "openrgb-effects")]
    name: String,

    /// Frames per second.
    #[arg(long, default_value_t = 10)]
    fps: u32,

    /// Number of frames to send before exiting; omit to run forever.
    #[arg(long)]
    frames: Option<u64>,

    /// Brightness percentage from 0 to 100.
    #[arg(long, default_value_t = 100)]
    brightness: u8,

    /// Seed for weighted branch selection and generated presets.
    #[arg(long)]
    seed: Option<u64>,

    /// How often to refresh the OpenRGB controller list.
    #[arg(long, default_value = "5s")]
    refresh: HumanDuration,

    /// Print the color being sent once per second.
    #[arg(short, long)]
    verbose: bool,

    /// Generic static-scene effect specification.
    #[arg(long, value_name = "FILE")]
    spec: Option<PathBuf>,

    #[command(subcommand)]
    preset: Option<Preset>,
}

#[derive(Debug, Subcommand)]
enum Preset {
    /// Display one fixed color.
    Static {
        #[arg(long)]
        color: String,
    },
    /// Fade one color in and out.
    Breathing {
        #[arg(long)]
        color: String,
        #[arg(long, default_value = "2s")]
        period: HumanDuration,
    },
    /// Cycle uniformly through hues or a custom palette.
    SpectrumCycling {
        #[arg(long, default_value = "90s")]
        period: HumanDuration,
        #[arg(long, default_value_t = 255)]
        saturation: u8,
        #[arg(long, value_delimiter = ',')]
        colors: Vec<String>,
        #[arg(long, default_value_t = 90)]
        steps: usize,
        #[arg(long, value_enum, default_value = "linear")]
        easing: Easing,
        #[arg(long, value_enum, default_value = "hsv")]
        blend: Blend,
    },
    /// Move a spectrum gradient along each controller.
    Rainbow {
        #[arg(long, default_value = "12s")]
        period: HumanDuration,
        #[arg(long, default_value_t = 255)]
        saturation: u8,
        #[arg(long, default_value_t = 24.0)]
        wavelength: f64,
        #[arg(long, value_delimiter = ',')]
        colors: Vec<String>,
        #[arg(long, default_value_t = 60)]
        steps: usize,
        #[arg(long, value_enum, default_value = "linear")]
        easing: Easing,
        #[arg(long, value_enum, default_value = "hsv")]
        blend: Blend,
    },
    /// Move a brightness wave along each controller.
    Wave {
        #[arg(long)]
        color: String,
        #[arg(long, default_value = "2s")]
        period: HumanDuration,
        #[arg(long, default_value_t = 24.0)]
        wavelength: f64,
        #[arg(long, default_value_t = 60)]
        steps: usize,
    },
    /// Fade seeded random LEDs in and out.
    Starlight {
        #[arg(long)]
        color: String,
        #[arg(long, default_value_t = 20.0)]
        density: f64,
        #[arg(long, default_value = "2s")]
        period: HumanDuration,
        #[arg(long, default_value_t = 30)]
        steps: usize,
    },
}

async fn connect_once(server: SocketAddr) -> Result<OpenRgbClient> {
    match OpenRgbClient::connect_to(server, 6).await {
        Ok(client) => Ok(client),
        Err(err6) => match OpenRgbClient::connect_to(server, 5).await {
            Ok(client) => {
                eprintln!("SDK protocol v6 handshake failed ({err6}); retrying v5");
                Ok(client)
            }
            Err(err5) => bail!("OpenRGB SDK handshake failed: v6: {err6}; v5: {err5}"),
        },
    }
}

async fn connect(server: SocketAddr, timeout: Duration) -> Result<OpenRgbClient> {
    let started = Instant::now();
    let mut delay = Duration::from_millis(250);
    let mut logged = false;
    loop {
        match connect_once(server).await {
            Ok(client) => return Ok(client),
            Err(err) => {
                if started.elapsed() >= timeout {
                    bail!("timed out waiting for OpenRGB server at {server}: {err}");
                }
                if !logged {
                    eprintln!("waiting for OpenRGB server at {server}: {err}");
                    logged = true;
                }
                tokio::time::sleep(delay).await;
                delay = (delay * 2).min(Duration::from_secs(5));
            }
        }
    }
}

fn build_spec(args: &Args) -> Result<EffectSpec> {
    if let Some(path) = &args.spec {
        let contents = fs::read_to_string(path)?;
        return Ok(serde_json::from_str(&contents)?);
    }

    let seed = args.seed.unwrap_or_else(rand::random);
    match &args.preset {
        Some(Preset::Static { color }) => Ok(preset::static_effect(HexColor::parse(color)?)),
        Some(Preset::Breathing { color, period }) => {
            preset::breathing_effect(HexColor::parse(color)?, (*period).into())
        }
        Some(Preset::SpectrumCycling {
            period,
            saturation,
            colors,
            steps,
            easing,
            blend,
        }) => preset::spectrum_effect(
            (*period).into(),
            *saturation,
            parse_colors(colors)?,
            *steps,
            *easing,
            *blend,
        ),
        Some(Preset::Rainbow {
            period,
            saturation,
            wavelength,
            colors,
            steps,
            easing,
            blend,
        }) => preset::rainbow_effect(
            (*period).into(),
            *saturation,
            *wavelength,
            parse_colors(colors)?,
            *steps,
            *easing,
            *blend,
        ),
        Some(Preset::Wave {
            color,
            period,
            wavelength,
            steps,
        }) => preset::wave_effect(
            HexColor::parse(color)?,
            (*period).into(),
            *wavelength,
            *steps,
        ),
        Some(Preset::Starlight {
            color,
            density,
            period,
            steps,
        }) => preset::starlight_effect(
            HexColor::parse(color)?,
            *density,
            (*period).into(),
            *steps,
            seed,
        ),
        None => preset::spectrum_effect(
            Duration::from_secs(90),
            255,
            Vec::new(),
            90,
            Easing::Linear,
            Blend::Hsv,
        ),
    }
}

fn parse_colors(values: &[String]) -> Result<Vec<HexColor>> {
    values.iter().map(|value| HexColor::parse(value)).collect()
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();

    if args.fps == 0 {
        bail!("--fps must be greater than zero");
    }
    if args.brightness > 100 {
        bail!("--brightness must be between 0 and 100");
    }
    if args.frames == Some(0) {
        bail!("--frames must be greater than zero");
    }
    let connect_timeout: Duration = args.connect_timeout.into();
    if connect_timeout.is_zero() {
        bail!("--connect-timeout must be greater than zero");
    }
    let refresh_interval: Duration = args.refresh.into();
    if refresh_interval.is_zero() {
        bail!("--refresh must be greater than zero");
    }
    if args.spec.is_some() && args.preset.is_some() {
        bail!("--spec cannot be combined with a preset");
    }

    let resolved = build_spec(&args)?.resolve()?;
    let mut engine = Engine::new(resolved, args.seed);

    let mut client = connect(args.server, connect_timeout).await?;
    eprintln!(
        "connected to {} using OpenRGB SDK protocol v{}",
        args.server,
        client.get_protocol_version()
    );
    client.set_name(args.name.clone()).await?;

    let mut controllers = client.get_all_controllers().await?;
    for controller in controllers.iter() {
        if controller
            .mode_iter()
            .any(|mode| mode.kind() == ControllerModeKind::Direct)
        {
            controller.set_controllable_mode().await?;
        } else {
            eprintln!("using current mode for {}", controller.name());
        }
    }

    eprintln!(
        "cycling {} controllers at {} FPS; refreshing every {:?}",
        controllers.iter().count(),
        args.fps,
        refresh_interval
    );

    let frame_time = Duration::from_secs_f64(1.0 / f64::from(args.fps));
    let brightness = f64::from(args.brightness) / 100.0;
    let mut next_refresh = Instant::now() + refresh_interval;
    let mut frame = 0_u64;

    loop {
        let now = Instant::now();
        if now >= next_refresh {
            let previous = controllers
                .iter()
                .map(|controller| (controller.name().to_owned(), controller.num_leds()))
                .collect::<Vec<_>>();
            match client.get_all_controllers().await {
                Ok(fresh) => {
                    let current = fresh
                        .iter()
                        .map(|controller| (controller.name().to_owned(), controller.num_leds()))
                        .collect::<Vec<_>>();
                    if current != previous {
                        controllers = fresh;
                        for controller in controllers.iter() {
                            if controller
                                .mode_iter()
                                .any(|mode| mode.kind() == ControllerModeKind::Direct)
                            {
                                controller.set_controllable_mode().await?;
                            } else {
                                eprintln!("using current mode for {}", controller.name());
                            }
                        }
                        eprintln!(
                            "controller list changed: {} controllers",
                            controllers.iter().count()
                        );
                    }
                }
                Err(err) => {
                    eprintln!("controller refresh failed ({err}); keeping previous list");
                }
            }
            next_refresh = now + refresh_interval;
        }

        let mut first_color = None;
        for controller in controllers.iter() {
            let mut colors = Vec::with_capacity(controller.num_leds());
            for led in 0..controller.num_leds() {
                let color = scale(engine.render(led, now)?, brightness);
                if first_color.is_none() {
                    first_color = Some(color);
                }
                colors.push(color);
            }
            controller.set_leds(colors).await?;
        }

        if args.verbose && frame % u64::from(args.fps) == 0 {
            if let Some(color) = first_color {
                eprintln!("frame {frame}: rgb {} {} {}", color.r, color.g, color.b);
            }
        }
        frame += 1;
        if let Some(limit) = args.frames {
            if frame >= limit {
                break Ok(());
            }
        }
        tokio::time::sleep(frame_time).await;
    }
}
