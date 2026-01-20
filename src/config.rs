use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;

use crate::cpu_spec;

pub const CONFIG_FILENAME: &str = "config.yaml";

pub const DEFAULT_CONFIG: &str = r#"# WSL CPU Affinity Configuration
# Pin WSL processes to specific CPU cores

# CPU specification (taskset-like syntax)
# Examples: "0-3", "0,2,4", "0-3,8,10-12"
cpus: "0-3"

# Process names to pin
process_names:
  - vmmemWSL.exe
  - vmmem
"#;

/// Result of ensuring config exists.
#[derive(Debug, PartialEq)]
pub enum ConfigFileStatus {
    /// Config file already existed.
    Existed,
    /// Config file was created with defaults.
    Created,
}

/// Get the default config path (beside the executable).
pub fn default_config_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
        .join(CONFIG_FILENAME)
}

/// Create default config file if it doesn't exist.
pub fn ensure_config_exists(path: &Path) -> std::io::Result<ConfigFileStatus> {
    if path.exists() {
        return Ok(ConfigFileStatus::Existed);
    }
    fs::write(path, DEFAULT_CONFIG)?;
    Ok(ConfigFileStatus::Created)
}

/// Error types for config parsing and validation.
#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("Failed to read config file: {0}")]
    IoError(#[from] std::io::Error),

    #[error("Invalid YAML syntax: {0}")]
    YamlError(#[from] serde_yaml::Error),

    #[error("Invalid CPU specification '{0}'. Expected format like '0-3,8,10-12'")]
    InvalidCpuSpec(String),

    #[error("CPU {cpu} is out of range. System has {max} CPUs (0-{max_idx})", max_idx = max - 1)]
    CpuOutOfRange { cpu: u32, max: u32 },

    #[error("Process names cannot be empty")]
    EmptyProcessName,

    #[error("At least one process name is required")]
    NoProcessNames,

    #[error("Missing 'cpus' field. Expected format like '0-3,8,10-12'")]
    MissingCpus,
}

/// Raw deserialization struct (intermediate).
#[derive(Debug, Deserialize)]
struct RawConfig {
    cpus: Option<String>,
    process_names: Vec<String>,
}

/// Validated config ready for use.
#[derive(Debug)]
pub struct Config {
    pub affinity_mask: usize,
    pub process_names: Vec<String>,
}

impl Config {
    pub fn load<P: AsRef<Path>>(path: P) -> Result<Self, ConfigError> {
        // 1. Read file
        let content = fs::read_to_string(&path)?;

        // 2. Parse YAML into intermediate struct
        let raw: RawConfig = serde_yaml::from_str(&content)?;

        // 3. Determine affinity mask (handle both formats)
        let affinity_mask = Self::resolve_affinity(&raw)?;

        // 4. Validate CPU IDs are within system limits
        Self::validate_cpu_range(affinity_mask)?;

        // 5. Validate process names
        Self::validate_process_names(&raw.process_names)?;

        Ok(Config {
            affinity_mask,
            process_names: raw.process_names,
        })
    }

    fn resolve_affinity(raw: &RawConfig) -> Result<usize, ConfigError> {
        match &raw.cpus {
            Some(spec) => cpu_spec::parse_cpu_spec(spec),
            None => Err(ConfigError::MissingCpus),
        }
    }

    fn validate_cpu_range(mask: usize) -> Result<(), ConfigError> {
        let num_cpus = num_cpus::get() as u32;

        for cpu in cpu_spec::mask_to_cpus(mask) {
            if cpu >= num_cpus {
                return Err(ConfigError::CpuOutOfRange { cpu, max: num_cpus });
            }
        }
        Ok(())
    }

    fn validate_process_names(names: &[String]) -> Result<(), ConfigError> {
        if names.is_empty() {
            return Err(ConfigError::NoProcessNames);
        }

        for name in names {
            if name.trim().is_empty() {
                return Err(ConfigError::EmptyProcessName);
            }
        }
        Ok(())
    }
}
