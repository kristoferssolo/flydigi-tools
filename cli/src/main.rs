use clap::{Parser, Subcommand};
use core::{CoreError, list_hid_devices};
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
    }
}

fn run_list() -> Result<(), CoreError> {
    let devices = list_hid_devices()?;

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
