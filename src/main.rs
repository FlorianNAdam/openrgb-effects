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

    /// Client name shown by the OpenRGB server.
    #[arg(long, default_value = "openrgb-effects")]
    name: String,

    /// Frames per second.
    #[arg(long, default_value_t = 10)]
    fps: u32,

    /// Brightness percentage from 0 to 100.
    #[arg(long, default_value_t = 100)]
    brightness: u8,

    /// Seed for weighted branch selection and generated presets.
    #[arg(long)]
    seed: Option<u64>,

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

async fn connect(server: SocketAddr) -> Result<OpenRgbClient> {
    match OpenRgbClient::connect_to(server, 6).await {
        Ok(client) => Ok(client),
        Err(err6) => {
            eprintln!("SDK protocol v6 handshake failed ({err6}); retrying v5");
            match OpenRgbClient::connect_to(server, 5).await {
                Ok(client) => Ok(client),
                Err(err5) => bail!("OpenRGB SDK handshake failed: v6: {err6}; v5: {err5}"),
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
    if args.spec.is_some() && args.preset.is_some() {
        bail!("--spec cannot be combined with a preset");
    }

    let resolved = build_spec(&args)?.resolve()?;
    let mut engine = Engine::new(resolved, args.seed);

    let mut client = connect(args.server).await?;
    eprintln!(
        "connected to {} using OpenRGB SDK protocol v{}",
        args.server,
        client.get_protocol_version()
    );
    client.set_name(args.name.clone()).await?;

    let controllers = client.get_all_controllers().await?;
    if controllers.iter().count() == 0 {
        bail!("OpenRGB server reported no controllers");
    }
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
        "cycling {} controllers at {} FPS",
        controllers.iter().count(),
        args.fps
    );

    let frame_time = Duration::from_secs_f64(1.0 / f64::from(args.fps));
    let brightness = f64::from(args.brightness) / 100.0;
    let mut frame = 0_u64;

    loop {
        let now = Instant::now();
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
        tokio::time::sleep(frame_time).await;
    }
}
