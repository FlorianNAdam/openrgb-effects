use anyhow::{bail, Result};
use clap::Parser;
use openrgb2::{Color, ControllerModeKind, OpenRgbClient};
use std::{net::SocketAddr, time::Duration};

#[derive(Debug, Parser)]
#[command(
    author,
    version,
    about = "Minimal OpenRGB SDK client that cycles all LEDs through the spectrum"
)]
struct Args {
    /// OpenRGB SDK server address.
    #[arg(long, default_value = "127.0.0.1:6742")]
    server: SocketAddr,

    /// Client name shown by the OpenRGB server.
    #[arg(long, default_value = "openrgb-effects-demo")]
    name: String,

    /// Frames per second.
    #[arg(long, default_value_t = 10)]
    fps: u32,

    /// Hue degrees advanced per second.
    #[arg(long, default_value_t = 4.0)]
    speed: f64,

    /// HSV saturation from 0 to 255.
    #[arg(long, default_value_t = 255)]
    saturation: u8,

    /// Brightness percentage from 0 to 100.
    #[arg(long, default_value_t = 100)]
    brightness: u8,

    /// Print the color being sent once per second.
    #[arg(short, long)]
    verbose: bool,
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

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();

    if args.fps == 0 {
        bail!("--fps must be greater than zero");
    }
    if args.brightness > 100 {
        bail!("--brightness must be between 0 and 100");
    }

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
        "cycling {} controllers at {} FPS, {} deg/s",
        controllers.iter().count(),
        args.fps,
        args.speed
    );

    let frame_time = Duration::from_secs_f64(1.0 / args.fps as f64);
    let mut hue = 0.0;
    let mut frame = 0_u64;

    loop {
        let color = hsv_to_rgb(hue, args.saturation, args.brightness);
        if args.verbose && frame % u64::from(args.fps) == 0 {
            eprintln!(
                "frame {frame}: hue {hue:.1}, rgb {} {} {}",
                color.r, color.g, color.b
            );
        }
        for controller in controllers.iter() {
            controller
                .set_leds(vec![color; controller.num_leds()])
                .await?;
        }
        frame += 1;

        hue = (hue + args.speed / args.fps as f64).rem_euclid(360.0);
        tokio::time::sleep(frame_time).await;
    }
}

fn hsv_to_rgb(hue: f64, saturation: u8, brightness: u8) -> Color {
    let hue = hue.rem_euclid(360.0) / 60.0;
    let saturation = f64::from(saturation) / 255.0;
    let brightness = f64::from(brightness) / 100.0;

    let sector = hue as u8;
    let fraction = hue - f64::from(sector);
    let p = brightness * (1.0 - saturation);
    let q = brightness * (1.0 - fraction * saturation);
    let t = brightness * (1.0 - (1.0 - fraction) * saturation);

    let (red, green, blue) = match sector {
        0 => (brightness, t, p),
        1 => (q, brightness, p),
        2 => (p, brightness, t),
        3 => (p, q, brightness),
        4 => (t, p, brightness),
        _ => (brightness, p, q),
    };

    Color::new(to_byte(red), to_byte(green), to_byte(blue))
}

fn to_byte(value: f64) -> u8 {
    (value * 255.0).round().clamp(0.0, 255.0) as u8
}
