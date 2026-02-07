use clap::{Parser, Subcommand};
use std::path::PathBuf;
use tracing::level_filters::LevelFilter;
use tracing_subscriber::EnvFilter;

#[derive(Debug, Parser)]
#[command(name = "flydigi-tools")]
#[command(author, version, about, long_about = None)]
struct Args {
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

        #[arg(short, long, help = "Probe feature reports 0x01-0x05")]
        probe: bool,
    },
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::builder()
                .with_default_directive(LevelFilter::INFO.into())
                .from_env_lossy(),
        )
        .init();

    let args = Args::parse();

    match args.command {
        Commands::List => {
            if let Err(e) = run_list() {
                eprintln!("Error: {e}");
                std::process::exit(1);
            }
        }
        Commands::Info { path, index, probe } => {
            if let Err(e) = run_info(path, index, probe) {
                eprintln!("Error: {e}");
                std::process::exit(1);
            }
        }
    }
}

fn run_list() -> Result<(), core::CoreError> {
    let devices = core::list_hid_devices()?;

    if devices.is_empty() {
        println!("No HID devices found.");
        return Ok(());
    }

    println!(
        "{:<6} | {:<6} | {:<30} | {:<30} | Path",
        "VID", "PID", "Manufacturer", "Product"
    );
    println!(
        "-------+--------+--------------------------------+--------------------------------+--------------"
    );

    for dev in &devices {
        println!(
            "{:>4} | {:>4} | {:<30} | {:<30} | {}",
            format!("0x{:04x}", dev.vendor_id),
            format!("0x{:04x}", dev.product_id),
            dev.manufacturer_string.as_deref().unwrap_or("N/A"),
            dev.product_string.as_deref().unwrap_or("N/A"),
            dev.path.display()
        );
    }

    Ok(())
}

fn run_info(
    path: Option<PathBuf>,
    index: Option<usize>,
    probe: bool,
) -> Result<(), core::CoreError> {
    let devices = core::list_hid_devices()?;

    if devices.is_empty() {
        return Err(core::CoreError::InvalidArgument {
            message: "No HID devices found".to_string(),
        });
    }

    let device_path = match (path, index) {
        (Some(p), _) => p,
        (None, Some(i)) if i < devices.len() => devices[i].path.clone(),
        (None, Some(_)) => {
            return Err(core::CoreError::InvalidArgument {
                message: "Device index out of range".to_string(),
            });
        }
        (None, None) => {
            return Err(core::CoreError::InvalidArgument {
                message: "Provide --path or --index".to_string(),
            });
        }
    };

    let handle = core::open_device_by_path(&device_path)?;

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
