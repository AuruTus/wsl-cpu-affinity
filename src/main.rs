mod config;
mod cpu_spec;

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
            eprintln!("Error: {}", e);
            std::process::exit(1);
        }
    };

    let sys = System::new_all();

    let processes: Vec<_> = sys
        .processes()
        .values()
        .filter(|p| {
            let name = p.name().to_string_lossy();
            config.process_names.iter().any(|n| name == *n)
        })
        .collect();

    if processes.is_empty() {
        println!("No process found matching: {:?}", config.process_names);
        return;
    }

    println!("Found {} matching process(es):", processes.len());
    for p in &processes {
        let pid = p.pid().as_u32();
        let name = p.name().to_string_lossy();
        println!("  - '{}' (PID: {})", name, pid);

        #[cfg(windows)]
        set_affinity(pid, config.affinity_mask);

        #[cfg(not(windows))]
        {
            eprintln!("    Setting CPU affinity is only supported on Windows.");
            eprintln!("    Would set PID {} to affinity mask: {}", pid, config.affinity_mask);
        }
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
