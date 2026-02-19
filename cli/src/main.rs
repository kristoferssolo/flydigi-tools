use clap::{ArgAction, Parser, Subcommand};
use miette::{Context, IntoDiagnostic};
use std::path::PathBuf;
use tracing::level_filters::LevelFilter;
use tracing_subscriber::EnvFilter;

#[derive(Debug, Parser)]
#[command(name = "flydigi-tools")]
#[command(author, version, about, long_about = None)]
#[command(propagate_version = true)]
struct Args {
    #[arg(short, long, global = true, action = ArgAction::Count, help = "Increase verbosity (-v, -vv, -vvv)")]
    verbose: u8,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    List,
    Info {
        #[arg(short, long, help = "Device path (e.g. /dev/hidraw0)")]
        path: Option<PathBuf>,

        #[arg(short, long, help = "Device index from list output")]
        index: Option<usize>,

        #[arg(short('P'), long, help = "Probe feature reports 0x01-0x05")]
        probe: bool,
    },
}

fn main() -> miette::Result<()> {
    miette::set_panic_hook();

    let args = Args::parse();

    let default_level = match args.verbose {
        0 => LevelFilter::WARN,
        1 => LevelFilter::INFO,
        2 => LevelFilter::DEBUG,
        _ => LevelFilter::TRACE,
    };

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::builder()
                .with_default_directive(default_level.into())
                .from_env_lossy(),
        )
        .init();

    match args.command {
        Commands::List => run_list()?,
        Commands::Info { path, index, probe } => run_info(path, index, probe)?,
    }

    Ok(())
}

fn run_list() -> miette::Result<()> {
    let devices = core::list_hid_devices()
        .into_diagnostic()
        .context("Failed to enumerate HID devices")?;

    if devices.is_empty() {
        println!("No HID devices found.");
        return Ok(());
    }

    println!(
        "{:<4} | {:<6} | {:<6} | {:<30} | {:<30}",
        "Idx", "VID", "PID", "Manufacturer", "Product"
    );
    println!("-----+--------+--------+--------------------------------+---------------");

    for (i, dev) in devices.iter().enumerate() {
        println!(
            "{:<4} | {:<6} | {:<6} | {:<30} | {:<30}",
            i,
            format!("0x{:04x}", dev.vendor_id),
            format!("0x{:04x}", dev.product_id),
            dev.manufacturer_string.as_deref().unwrap_or("N/A"),
            dev.product_string.as_deref().unwrap_or("N/A")
        );
    }

    Ok(())
}

fn run_info(path: Option<PathBuf>, index: Option<usize>, probe: bool) -> miette::Result<()> {
    let devices = core::list_hid_devices()
        .into_diagnostic()
        .context("Failed to enumerate HID devices")?;

    if devices.is_empty() {
        miette::bail!("No HID devices found");
    }

    let device_path = match (path, index) {
        (Some(p), _) => p,
        (None, Some(i)) if i < devices.len() => devices[i].path.clone(),
        (None, Some(i)) => {
            miette::bail!("Device index {i} out of range (0..{})", devices.len());
        }
        (None, None) => {
            miette::bail!("Provide --path or --index to specify which device to open");
        }
    };

    let handle = core::open_device_by_path(&device_path)
        .into_diagnostic()
        .with_context(|| {
            format!(
                "Failed to open device at {}\n\
                 Hint: Check permissions. You may need to add a udev rule or use sudo.",
                device_path.display()
            )
        })?;

    println!("Device: {}", device_path.display());
    println!("Opened successfully.");

    if probe {
        println!("\nProbing feature reports 0x01-0x05:");
        for report_id in 1..=5u8 {
            let mut buf = [0u8; 64];
            buf[0] = report_id;
            match handle.get_feature_report(&mut buf, report_id) {
                Ok(n) => {
                    let data = &buf[..n.min(64)];
                    println!("  Report 0x{report_id:02x}: {data:02x?}");
                }
                Err(e) => {
                    println!("  Report 0x{report_id:02x}: Error - {e}");
                }
            }
        }
    }

    Ok(())
}
