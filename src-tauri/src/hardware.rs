use crate::models::HardwareInfo;
use sysinfo::System;

/// Checks system RAM (>= 8 GB) and CPU generation/spec proxy (2020+ / Intel 10th gen+).
/// If the machine meets the spec, enables the fast local decision engine mode;
/// otherwise falls back gracefully to lightweight keyword/rule matching.
pub fn detect_hardware() -> HardwareInfo {
    let mut sys = System::new_all();
    sys.refresh_memory();
    sys.refresh_cpu_all();

    let total_ram_bytes = sys.total_memory();
    let total_ram_gb = (total_ram_bytes as f64) / (1024.0 * 1024.0 * 1024.0);
    let rounded_ram = (total_ram_gb * 10.0).round() / 10.0;

    let cpu_cores = sys.cpus().len();
    let cpu_brand = sys
        .cpus()
        .first()
        .map(|c| c.brand().to_string())
        .unwrap_or_else(|| "Unknown CPU".to_string());

    let modern_cpu = is_likely_2020_or_newer(&cpu_brand, cpu_cores);
    let enough_ram = rounded_ram >= 8.0;
    let meets_spec = modern_cpu && enough_ram;

    let (recommended_mode, notes) = if meets_spec {
        (
            "decision_model".to_string(),
            format!(
                "System meets spec ({} GB RAM, {} logical cores). Fast local decision engine enabled.",
                rounded_ram, cpu_cores
            ),
        )
    } else {
        (
            "keyword_fallback".to_string(),
            format!(
                "System below target spec ({} GB RAM, {} logical cores). Using ultra-light keyword matching.",
                rounded_ram, cpu_cores
            ),
        )
    };

    HardwareInfo {
        total_ram_gb: rounded_ram,
        cpu_brand,
        cpu_cores,
        meets_decision_model_spec: meets_spec,
        recommended_mode,
        notes,
    }
}

fn is_likely_2020_or_newer(brand: &str, cores: usize) -> bool {
    let lower = brand.to_lowercase();
    // Intel 10th gen+ (e.g., i5-10xxx, i7-12xxx, Core Ultra)
    if lower.contains("intel") {
        for gen in [
            "10", "11", "12", "13", "14", "15", "ultra", "i3-10", "i5-10", "i7-10", "i9-10",
            "i3-11", "i5-11", "i7-11", "i9-11", "i3-12", "i5-12", "i7-12", "i9-12", "i3-13",
            "i5-13", "i7-13", "i9-13", "i3-14", "i5-14", "i7-14", "i9-14",
        ] {
            if lower.contains(gen) {
                return true;
            }
        }
    }
    // AMD Ryzen 4000+ series (2020+)
    if lower.contains("ryzen") {
        for series in ["4", "5", "6", "7", "8", "9"] {
            if lower.contains(&format!("{}0", series))
                || lower.contains(&format!("{}5", series))
                || lower.contains(&format!("{}6", series))
                || lower.contains(&format!("{}7", series))
                || lower.contains(&format!("{}8", series))
                || lower.contains(&format!("{}9", series))
            {
                return true;
            }
        }
    }
    // Fallback heuristic: >= 6 logical cores
    cores >= 6
}
