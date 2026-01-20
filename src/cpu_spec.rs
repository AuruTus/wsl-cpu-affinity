//! CPU specification parser for taskset-like syntax.
//!
//! Supports formats like:
//! - Single CPU: "4"
//! - Multiple CPUs: "0,2,4"
//! - Range: "0-3"
//! - Mixed: "0-3,8,10-12"

use crate::config::ConfigError;

/// Parse a taskset-like CPU specification string into a bitmask.
///
/// # Examples
/// - "0" -> 0b1
/// - "0,2,4" -> 0b10101
/// - "0-3" -> 0b1111
/// - "0-3,8" -> 0b100001111
pub fn parse_cpu_spec(spec: &str) -> Result<usize, ConfigError> {
    let spec = spec.trim();
    if spec.is_empty() {
        return Err(ConfigError::InvalidCpuSpec(spec.to_string()));
    }

    let mut mask: usize = 0;

    for part in spec.split(',') {
        let part = part.trim();
        if part.is_empty() {
            return Err(ConfigError::InvalidCpuSpec(spec.to_string()));
        }

        if part.contains('-') {
            // Range: "0-3"
            let (start, end) = parse_range(part, spec)?;
            for cpu in start..=end {
                if cpu >= usize::BITS {
                    return Err(ConfigError::CpuOutOfRange {
                        cpu,
                        max: usize::BITS - 1,
                    });
                }
                mask |= 1usize << cpu;
            }
        } else {
            // Single CPU: "4"
            let cpu = parse_single_cpu(part, spec)?;
            if cpu >= usize::BITS {
                return Err(ConfigError::CpuOutOfRange {
                    cpu,
                    max: usize::BITS - 1,
                });
            }
            mask |= 1usize << cpu;
        }
    }

    if mask == 0 {
        return Err(ConfigError::InvalidCpuSpec(spec.to_string()));
    }

    Ok(mask)
}

fn parse_single_cpu(s: &str, full_spec: &str) -> Result<u32, ConfigError> {
    s.trim()
        .parse::<u32>()
        .map_err(|_| ConfigError::InvalidCpuSpec(full_spec.to_string()))
}

fn parse_range(s: &str, full_spec: &str) -> Result<(u32, u32), ConfigError> {
    let parts: Vec<&str> = s.split('-').collect();

    if parts.len() != 2 {
        return Err(ConfigError::InvalidCpuSpec(full_spec.to_string()));
    }

    let start = parse_single_cpu(parts[0], full_spec)?;
    let end = parse_single_cpu(parts[1], full_spec)?;

    if start > end {
        return Err(ConfigError::InvalidCpuSpec(full_spec.to_string()));
    }

    Ok((start, end))
}

/// Extract individual CPU IDs from a bitmask (for validation).
pub fn mask_to_cpus(mask: usize) -> Vec<u32> {
    let mut cpus = Vec::new();
    let mut m = mask;
    let mut cpu = 0u32;

    while m != 0 {
        if m & 1 != 0 {
            cpus.push(cpu);
        }
        m >>= 1;
        cpu += 1;
    }

    cpus
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_single_cpu() {
        assert_eq!(parse_cpu_spec("0").unwrap(), 0b1);
        assert_eq!(parse_cpu_spec("3").unwrap(), 0b1000);
        assert_eq!(parse_cpu_spec("7").unwrap(), 0b10000000);
    }

    #[test]
    fn test_multiple_cpus() {
        assert_eq!(parse_cpu_spec("0,2,4").unwrap(), 0b10101);
        assert_eq!(parse_cpu_spec("1,3").unwrap(), 0b1010);
    }

    #[test]
    fn test_range() {
        assert_eq!(parse_cpu_spec("0-3").unwrap(), 0b1111);
        assert_eq!(parse_cpu_spec("4-7").unwrap(), 0b11110000);
        assert_eq!(parse_cpu_spec("0-0").unwrap(), 0b1); // single CPU as range
    }

    #[test]
    fn test_mixed() {
        assert_eq!(parse_cpu_spec("0-3,8").unwrap(), 0b100001111);
        assert_eq!(parse_cpu_spec("0,4-6,10").unwrap(), 0b10001110001);
    }

    #[test]
    fn test_whitespace() {
        assert_eq!(parse_cpu_spec(" 0 - 3 , 8 ").unwrap(), 0b100001111);
        assert_eq!(parse_cpu_spec("  0  ").unwrap(), 0b1);
    }

    #[test]
    fn test_invalid_empty() {
        assert!(parse_cpu_spec("").is_err());
        assert!(parse_cpu_spec("   ").is_err());
    }

    #[test]
    fn test_invalid_non_numeric() {
        assert!(parse_cpu_spec("abc").is_err());
        assert!(parse_cpu_spec("0-abc").is_err());
        assert!(parse_cpu_spec("abc-3").is_err());
    }

    #[test]
    fn test_invalid_reversed_range() {
        assert!(parse_cpu_spec("3-1").is_err());
    }

    #[test]
    fn test_invalid_empty_parts() {
        assert!(parse_cpu_spec("0,,2").is_err());
        assert!(parse_cpu_spec(",0").is_err());
        assert!(parse_cpu_spec("0,").is_err());
    }

    #[test]
    fn test_mask_to_cpus() {
        assert_eq!(mask_to_cpus(0b1), vec![0]);
        assert_eq!(mask_to_cpus(0b1111), vec![0, 1, 2, 3]);
        assert_eq!(mask_to_cpus(0b10101), vec![0, 2, 4]);
        assert_eq!(mask_to_cpus(0b100001111), vec![0, 1, 2, 3, 8]);
        assert_eq!(mask_to_cpus(0), Vec::<u32>::new());
    }

    #[test]
    fn test_cpu_out_of_range() {
        // CPU numbers >= 64 should return CpuOutOfRange error (on 64-bit systems)
        assert!(parse_cpu_spec("64").is_err());
        assert!(parse_cpu_spec("999").is_err());
        assert!(parse_cpu_spec("0-100").is_err());
    }
}
