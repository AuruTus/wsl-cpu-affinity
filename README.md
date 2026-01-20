# WSL CPU Affinity

A Windows CLI tool that pins WSL (Windows Subsystem for Linux) virtual machine processes to specific CPU cores using Windows process affinity APIs.

## Why?

WSL2 runs as a lightweight VM that can use all available CPU cores by default. This tool allows you to restrict WSL to specific cores, which can be useful for:

- Reserving CPU cores for other applications
- Reducing power consumption on laptops
- Testing performance with limited cores
- Isolating WSL workloads to specific NUMA nodes

## Features

- **Taskset-like CPU specification**: Use familiar syntax like `"0-3"`, `"0,2,4"`, or `"0-3,8,10-12"`
- **Auto-config creation**: Just double-click the exe - creates a default config on first run
- **Validation**: Checks CPU IDs against system limits with clear error messages
- **Multiple process support**: Pins all matching processes (vmmemWSL.exe, vmmem, etc.)

## Installation

### From Source

```bash
# Clone the repository
git clone https://github.com/user/wsl-cpu-affinity.git
cd wsl-cpu-affinity

# Build release binary
cargo build --release

# Binary will be at target/release/wsl-cpu-affinity.exe
```

## Usage

### Quick Start

1. Copy `wsl-cpu-affinity.exe` to any folder
2. Double-click to run - a `config.yaml` will be created
3. Edit `config.yaml` to set your desired CPU cores
4. Run again to apply the affinity

### Command Line

```bash
# Use default config (config.yaml beside the exe)
wsl-cpu-affinity

# Use custom config path
wsl-cpu-affinity --config /path/to/config.yaml
```

**Note:** Must be run on Windows (not inside WSL) with administrator privileges.

> **Why Administrator?** The `vmmem` processes run as SYSTEM with high integrity level. The tool automatically enables `SeDebugPrivilege` to access these protected processes, which requires admin rights. Right-click the exe → "Run as administrator".

## Configuration

The config file uses YAML format:

```yaml
# CPU specification (taskset-like syntax)
cpus: "0-3"

# Process names to pin
process_names:
  - vmmemWSL.exe
  - vmmem
```

### CPU Specification Formats

| Format | Description | Resulting Cores |
|--------|-------------|-----------------|
| `"0"` | Single core | Core 0 |
| `"0,2,4"` | Multiple cores | Cores 0, 2, 4 |
| `"0-3"` | Range | Cores 0, 1, 2, 3 |
| `"0-3,8,10-12"` | Mixed | Cores 0-3, 8, 10-12 |

### Examples

Pin WSL to first 4 cores:
```yaml
cpus: "0-3"
process_names:
  - vmmemWSL.exe
  - vmmem
```

Pin to specific cores on a dual-socket system (two NUMA nodes):
```yaml
cpus: "0-7,16-23"
process_names:
  - vmmemWSL.exe
  - vmmem
```

Pin to efficiency cores only (Intel 12th gen hybrid example):
```yaml
cpus: "8-15"
process_names:
  - vmmemWSL.exe
  - vmmem
```

## Error Messages

| Error | Meaning |
|-------|---------|
| `Invalid CPU specification 'abc'` | The cpus value is not valid syntax |
| `CPU 64 is out of range. System has 16 CPUs (0-15)` | Specified CPU ID exceeds system limit |
| `Missing 'cpus' field` | Config file doesn't have the required cpus field |

## How It Works

1. Reads the config file (creates default if missing)
2. Parses the CPU specification into a bitmask
3. Enumerates running processes using `sysinfo`
4. Finds processes matching the configured names
5. Calls Windows `SetProcessAffinityMask` API for each match

## Building

Requirements:
- Rust 1.70+

```bash
# On Windows (native build)
cargo build --release
# Output: target/release/wsl-cpu-affinity.exe

# Cross-compile from Linux
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
# Output: target/x86_64-pc-windows-gnu/release/wsl-cpu-affinity.exe
```

## License

MIT
