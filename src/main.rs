mod config;
mod cpu_spec;
mod utils;

use clap::Parser;
use config::{default_config_path, ensure_config_exists, Config, ConfigFileStatus};
use std::path::PathBuf;
use sysinfo::System;
use utils::ExitGuard;

#[cfg(windows)]
use windows::Win32::{
    Foundation::CloseHandle,
    Security::{
        AdjustTokenPrivileges, LookupPrivilegeValueW, SE_DEBUG_NAME, SE_PRIVILEGE_ENABLED,
        TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
    },
    System::Threading::{
        GetCurrentProcess, OpenProcess, OpenProcessToken, SetProcessAffinityMask,
        PROCESS_QUERY_INFORMATION, PROCESS_SET_INFORMATION,
    },
};

#[derive(Parser)]
#[command(name = "wsl-cpu-affinity")]
#[command(about = "Pin WSL process to specific CPU cores")]
struct Args {
    /// Path to the YAML config file (default: config.yaml beside the exe)
    #[arg(short, long)]
    config: Option<String>,
}

fn main() {
    let _guard = ExitGuard::new();
    let args = Args::parse();

    let config_path = args
        .config
        .map(PathBuf::from)
        .unwrap_or_else(default_config_path);

    match ensure_config_exists(&config_path) {
        Ok(ConfigFileStatus::Created) => {
            println!("Created default config at: {}", config_path.display());
            println!("Using default settings (cpus: 0-3)...");
            println!();
        }
        Ok(ConfigFileStatus::Existed) => {}
        Err(e) => {
            eprintln!("Warning: Could not create config file: {}", e);
            println!("Using default settings (cpus: 0-3)...");
            println!();
        }
    }

    let config = match Config::load(&config_path) {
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

    #[cfg(windows)]
    if !enable_debug_privilege() {
        eprintln!("Warning: Could not enable SeDebugPrivilege. Access to system processes may fail.");
        eprintln!("         Make sure to run as Administrator.");
        println!();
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

/// Enable SeDebugPrivilege to allow access to system processes.
#[cfg(windows)]
fn enable_debug_privilege() -> bool {
    unsafe {
        let mut token = windows::Win32::Foundation::HANDLE::default();
        if OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &mut token,
        )
        .is_err()
        {
            return false;
        }

        let mut luid = windows::Win32::Foundation::LUID::default();
        if LookupPrivilegeValueW(None, SE_DEBUG_NAME, &mut luid).is_err() {
            let _ = CloseHandle(token);
            return false;
        }

        let mut tp = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [windows::Win32::Security::LUID_AND_ATTRIBUTES {
                Luid: luid,
                Attributes: SE_PRIVILEGE_ENABLED,
            }],
        };

        let result = AdjustTokenPrivileges(token, false, Some(&mut tp), 0, None, None).is_ok();
        let _ = CloseHandle(token);
        result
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
                let result = SetProcessAffinityMask(handle, mask);
                let _ = CloseHandle(handle);
                if result.is_ok() {
                    println!(
                        "    Successfully pinned to CPU mask: {} (binary: {:b})",
                        mask, mask
                    );
                } else {
                    eprintln!("    Failed to set affinity mask.");
                }
            }
            Err(e) => eprintln!("    Could not open process: {:?}", e),
        }
    }
}
