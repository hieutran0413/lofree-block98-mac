use std::env;
use std::process;

use block98_hid::{check_permissions, enumerate_devices, Block98Session};
use block98_protocol::FKeyMode;

fn print_usage() {
    eprintln!(
        "Lofree Block98 CLI\n\
         Usage:\n\
           block98-cli list\n\
           block98-cli info [--device <id>]\n\
           block98-cli probe [--device <id>]\n\
           block98-cli fkey <media|standard> [--device <id>]\n\
           block98-cli clear-remaps [--device <id>]\n\
           block98-cli permissions"
    );
}

fn find_flag_value(args: &[String], flag: &str) -> Option<String> {
    args.windows(2)
        .find(|w| w[0] == flag)
        .map(|w| w[1].clone())
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(cmd) = args.first().map(String::as_str) else {
        print_usage();
        process::exit(1);
    };

    let device_arg = find_flag_value(&args, "--device");

    match cmd {
        "list" => {
            let devs = enumerate_devices();
            println!("{}", serde_json::to_string_pretty(&devs).unwrap());
        }
        "permissions" => {
            let p = check_permissions();
            println!("{}", serde_json::to_string_pretty(&p).unwrap());
        }
        "info" => match Block98Session::connect(device_arg.as_deref()) {
            Ok(session) => {
                let out = serde_json::json!({
                    "device": session.device,
                    "telemetry": session.telemetry(),
                });
                println!("{}", serde_json::to_string_pretty(&out).unwrap());
            }
            Err(e) => {
                eprintln!("Error: {e}");
                process::exit(2);
            }
        },
        "probe" => match Block98Session::connect(device_arg.as_deref()) {
            Ok(session) => {
                let probe = session.probe_hardware();
                println!("{}", serde_json::to_string_pretty(&probe).unwrap());
            }
            Err(e) => {
                eprintln!("Error: {e}");
                process::exit(2);
            }
        },
        "fkey" => {
            let Some(mode_str) = args.get(1).map(String::as_str) else {
                print_usage();
                process::exit(1);
            };
            let mode = match mode_str {
                "media" => FKeyMode::MediaFirst,
                "standard" => FKeyMode::StandardFKeys,
                _ => {
                    eprintln!("Unknown mode '{mode_str}', use 'media' or 'standard'");
                    process::exit(1);
                }
            };
            match Block98Session::connect(device_arg.as_deref()) {
                Ok(mut session) => {
                    if let Err(e) = session.set_fkey_mode(mode) {
                        eprintln!("Failed to set FKeyMode: {e}");
                        process::exit(2);
                    }
                    println!("{}", serde_json::to_string_pretty(&session.telemetry()).unwrap());
                }
                Err(e) => {
                    eprintln!("Error: {e}");
                    process::exit(2);
                }
            }
        }
        "clear-remaps" => match Block98Session::connect(device_arg.as_deref()) {
            Ok(mut session) => {
                if let Err(e) = session.clear_kernel_remaps() {
                    eprintln!("Failed to clear remaps: {e}");
                    process::exit(2);
                }
                println!("Cleared kernel remaps for {}", session.device.id);
            }
            Err(e) => {
                eprintln!("Error: {e}");
                process::exit(2);
            }
        },
        _ => {
            print_usage();
            process::exit(1);
        }
    }
}
