#![forbid(unsafe_code)]
//! SigmaOS-thermal-zones — thermal monitoring CLI.
//!
//! Commands:
//!   thermal zones                 List thermal zones + temps
//!   thermal trips [ZONE_TYPE]     Show trip points
//!   thermal cooling               List cooling devices
//!   thermal hottest               Hottest zone
//!
//! Reads /sys/class/thermal (SIGMAOS_SYSFS_ROOT override).

use std::process::ExitCode;

use thermal_zones::ThermalZones;

fn fail(msg: impl std::fmt::Display) -> ExitCode {
    eprintln!("sigmaos-thermal-zones: {msg}");
    ExitCode::FAILURE
}

const USAGE: &str = "usage: sigmaos-thermal-zones <command>\n\
         \n\
         commands:\n\
         \x20 zones\n\
         \x20 trips [ZONE_TYPE]\n\
         \x20 cooling\n\
         \x20 hottest";

fn usage() -> ! {
    eprintln!("{USAGE}");
    std::process::exit(2);
}

fn help() -> ! {
    println!("{USAGE}");
    std::process::exit(0);
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args[0] == "-h" || args[0] == "--help" {
        help();
    }
    let tz = ThermalZones::new();
    match args[0].as_str() {
        "zones" => match tz.zones() {
            Ok(zones) => {
                for z in zones {
                    let temp = z
                        .temp_c
                        .map(|c| format!("{c}C"))
                        .unwrap_or_else(|| "n/a".into());
                    println!("{} {:<16} {}", z.name, z.kind, temp);
                }
                ExitCode::SUCCESS
            }
            Err(e) => fail(e),
        },
        "trips" => {
            let filter = args.get(1).cloned();
            match tz.zones() {
                Ok(zones) => {
                    for z in zones {
                        if let Some(f) = &filter {
                            if &z.kind != f && &z.name != f {
                                continue;
                            }
                        }
                        println!("{} ({})", z.name, z.kind);
                        for tp in &z.trip_points {
                            println!("  {:<10} {}C", tp.kind, tp.temp_mc / 1000);
                        }
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => fail(e),
            }
        }
        "cooling" => match tz.cooling_devices() {
            Ok(devs) => {
                for d in devs {
                    println!(
                        "{} state {}/{}",
                        d.name,
                        d.cur_state
                            .map(|v| v.to_string())
                            .unwrap_or_else(|| "?".into()),
                        d.max_state
                            .map(|v| v.to_string())
                            .unwrap_or_else(|| "?".into())
                    );
                }
                ExitCode::SUCCESS
            }
            Err(e) => fail(e),
        },
        "hottest" => match tz.hottest() {
            Ok(Some(z)) => {
                println!(
                    "{} ({}) {:.1}C",
                    z.name,
                    z.kind,
                    z.temp_mc.unwrap_or(0) as f64 / 1000.0
                );
                ExitCode::SUCCESS
            }
            Ok(None) => {
                println!("no thermal zones reporting");
                ExitCode::SUCCESS
            }
            Err(e) => fail(e),
        },
        _ => usage(),
    }
}
