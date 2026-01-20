mod config;
mod cpu_spec;

use clap::Parser;
use config::Config;
use std::io::{self, Write};
use std::path::PathBuf;
use sysinfo::System;

#[cfg(windows)]
use windows::Win32::System::Threading::{
    OpenProcess, SetProcessAffinityMask, PROCESS_QUERY_INFORMATION, PROCESS_SET_INFORMATION,
};

const DEFAULT_CONFIG: &str = r#"# WSL CPU Affinity Configuration
# Pin WSL processes to specific CPU cores

# CPU specification (taskset-like syntax)
# Examples: "0-3", "0,2,4", "0-3,8,10-12"
cpus: "0-3"

# Process names to pin
process_names:
  - vmmemWSL.exe
  - vmmem
"#;

const CONFIG_FILENAME: &str = "config.yaml";

#[derive(Parser)]
#[command(name = "wsl-cpu-affinity")]
#[command(about = "Pin WSL process to specific CPU cores")]
struct Args {
    /// Path to the YAML config file (default: config.yaml beside the exe)
    #[arg(short, long)]
    config: Option<String>,
}

fn get_default_config_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
        .join(CONFIG_FILENAME)
}

fn ensure_config_exists(path: &PathBuf) -> std::io::Result<bool> {
    if path.exists() {
        return Ok(false);
    }
    std::fs::write(path, DEFAULT_CONFIG)?;
    Ok(true)
}

fn wait_for_enter() {
    println!();
    print!("Press Enter to exit...");
    io::stdout().flush().unwrap();
    let _ = io::stdin().read_line(&mut String::new());
}

fn main() {
    let args = Args::parse();

    let config_path = args
        .config
        .map(PathBuf::from)
        .unwrap_or_else(get_default_config_path);

    match ensure_config_exists(&config_path) {
        Ok(true) => {
            println!("Created default config at: {}", config_path.display());
            println!("Please edit the config file and run again.");
            wait_for_enter();
            return;
        }
        Ok(false) => {}
        Err(e) => {
            eprintln!("Error creating config file: {}", e);
            wait_for_enter();
            std::process::exit(1);
        }
    }

    let config = match Config::load(&config_path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error: {}", e);
            wait_for_enter();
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
        wait_for_enter();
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

    wait_for_enter();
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
