mod config;

use clap::Parser;
use config::Config;
use sysinfo::System;

#[cfg(windows)]
use windows::Win32::System::Threading::{
    OpenProcess, SetProcessAffinityMask, PROCESS_QUERY_INFORMATION, PROCESS_SET_INFORMATION,
};

#[derive(Parser)]
#[command(name = "wsl-cpu-affinity")]
#[command(about = "Pin WSL process to specific CPU cores")]
struct Args {
    /// Path to the YAML config file
    #[arg(short, long)]
    config: String,
}

fn main() {
    let args = Args::parse();

    let config = match Config::load(&args.config) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Failed to load config '{}': {}", args.config, e);
            std::process::exit(1);
        }
    };

    let sys = System::new_all();

    let process = sys.processes().values().find(|p| {
        let name = p.name().to_string_lossy();
        config.process_names.iter().any(|n| name == *n)
    });

    if let Some(p) = process {
        let pid = p.pid().as_u32();
        let name = p.name().to_string_lossy();
        println!("Found WSL process '{}' with PID: {}", name, pid);

        #[cfg(windows)]
        set_affinity(pid, config.affinity_mask);

        #[cfg(not(windows))]
        {
            eprintln!("Setting CPU affinity is only supported on Windows.");
            eprintln!("Would set PID {} to affinity mask: {}", pid, config.affinity_mask);
        }
    } else {
        println!("No process found matching: {:?}", config.process_names);
    }
}

#[cfg(windows)]
fn set_affinity(pid: u32, mask: usize) {
    unsafe {
        let handle_res = OpenProcess(
            PROCESS_SET_INFORMATION | PROCESS_QUERY_INFORMATION,
            false,
            pid,
        );

        match handle_res {
            Ok(handle) => {
                if SetProcessAffinityMask(handle, mask).is_ok() {
                    println!(
                        "Successfully pinned to CPU mask: {} (binary: {:b})",
                        mask, mask
                    );
                } else {
                    eprintln!("Failed to set affinity mask.");
                }
            }
            Err(e) => eprintln!("Could not open process: {:?}", e),
        }
    }
}
