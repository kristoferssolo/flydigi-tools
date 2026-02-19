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
    List {
        #[arg(long, help = "Filter by vendor ID (hex, e.g. 0x045e)")]
        vid: Option<String>,

        #[arg(short('P'), long, help = "Filter by product ID (hex, e.g. 0x028e)")]
        pid: Option<String>,
    },
    Evdev,
    Info {
        #[arg(short, long, help = "Device path (e.g. /dev/hidraw0)")]
        path: Option<PathBuf>,

        #[arg(short, long, help = "Device index from list output")]
        index: Option<usize>,

        #[arg(long, help = "Probe feature reports 0x01-0x05")]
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
        Commands::List { ref vid, ref pid } => run_list(vid.as_deref(), pid.as_deref())?,
        Commands::Evdev => run_evdev()?,
        Commands::Info { path, index, probe } => run_info(path, index, probe)?,
    }

    Ok(())
}

fn parse_hex_id(s: &str) -> Option<u16> {
    let s = s.strip_prefix("0x").unwrap_or(s);
    u16::from_str_radix(s, 16).ok()
}

fn run_list(vid_filter: Option<&str>, pid_filter: Option<&str>) -> miette::Result<()> {
    let vid_num = vid_filter.and_then(parse_hex_id);
    let pid_num = pid_filter.and_then(parse_hex_id);

    let devices = core::list_hid_devices()
        .into_diagnostic()
        .context("Failed to enumerate HID devices")?;

    let filtered = devices
        .into_iter()
        .filter(|d| {
            let vid_match = vid_num.is_none_or(|v| d.vendor_id == v);
            let pid_match = pid_num.is_none_or(|p| d.product_id == p);
            vid_match && pid_match
        })
        .collect::<Vec<_>>();

    if filtered.is_empty() {
        if vid_filter.is_some() || pid_filter.is_some() {
            println!("No HID devices matching filter.");
        } else {
            println!("No HID devices found.");
        }
        return Ok(());
    }

    println!(
        "{:<4} | {:<6} | {:<6} | {:<30} | {:<30}",
        "Idx", "VID", "PID", "Manufacturer", "Product"
    );
    println!("-----+--------+--------+--------------------------------+---------------");

    for (i, dev) in filtered.iter().enumerate() {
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

fn run_evdev() -> miette::Result<()> {
    let input_path = std::path::Path::new("/dev/input");
    let entries = std::fs::read_dir(input_path)
        .into_diagnostic()
        .context("Failed to read /dev/input. Try running with sudo.")?;

    let mut devices: Vec<(String, String, String, String)> = Vec::new();

    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with("event") {
            continue;
        }

        let devname = std::fs::read_to_string(format!("/sys/class/input/{name}/device/name"))
            .unwrap_or_default()
            .trim()
            .to_string();

        let props =
            std::fs::read(format!("/sys/class/input/{name}/device/uevent")).unwrap_or_default();
        let props_str = String::from_utf8_lossy(&props);

        let mut vid = String::from("N/A");
        let mut pid = String::from("N/A");

        for line in props_str.lines() {
            if line.starts_with("PRODUCT=") {
                let parts: Vec<&str> = line.split('=').nth(1).unwrap_or("").split('/').collect();
                if parts.len() >= 2 {
                    if let Ok(v) = u16::from_str_radix(parts[0], 16) {
                        vid = format!("0x{v:04x}");
                    }
                    if let Ok(p) = u16::from_str_radix(parts[1], 16) {
                        pid = format!("0x{p:04x}");
                    }
                }
            }
        }

        devices.push((name, vid, pid, devname));
    }

    devices.sort_by(|a, b| a.0.cmp(&b.0));

    if devices.is_empty() {
        println!("No evdev devices found.");
        return Ok(());
    }

    println!(
        "{:<20} | {:<6} | {:<6} | {:<40}",
        "Device", "VID", "PID", "Name"
    );
    println!("---------------------+--------+--------+-------------------------------------------");

    for (dev, vid, pid, name) in &devices {
        println!(
            "{:<20} | {vid:<6} | {pid:<6} | {name:<40}",
            format!("/dev/input/{}", dev)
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
