//! Machine check (FR-03): RAM, GPU memory and free disk, and what they mean for each model.

use std::path::Path;

use sysinfo::{Disks, System};

// PRD 15 proposed thresholds, to be replaced by the benchmark (Q7). Keep them here as constants.
pub const QUICK_MIN_RAM_GB: f64 = 4.0;
pub const BALANCED_MIN_RAM_GB: f64 = 8.0;
pub const BEST_MIN_VRAM_GB: f64 = 8.0;
pub const BEST_MIN_RAM_GB: f64 = 16.0;
/// Download needs the model size plus about 10 % (FR-11).
const HEADROOM: f64 = 1.10;
const GIB: f64 = 1024.0 * 1024.0 * 1024.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Machine {
    pub ram_gb: f64,
    pub vram_gb: f64,
    pub free_disk_bytes: u64,
}

/// Reads this computer. `folder` picks the drive whose free space is reported.
pub fn read(folder: &Path) -> Machine {
    let mut system = System::new();
    system.refresh_memory();
    Machine {
        ram_gb: system.total_memory() as f64 / GIB,
        vram_gb: dedicated_vram_bytes() as f64 / GIB,
        free_disk_bytes: free_space(folder),
    }
}

/// Free bytes on the disk that holds `folder` (longest matching mount point).
fn free_space(folder: &Path) -> u64 {
    Disks::new_with_refreshed_list()
        .iter()
        .filter(|disk| folder.starts_with(disk.mount_point()))
        .max_by_key(|disk| disk.mount_point().as_os_str().len())
        .map_or(0, |disk| disk.available_space())
}

#[cfg(windows)]
fn dedicated_vram_bytes() -> u64 {
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIFactory1,
    };
    // SAFETY: plain COM calls on a factory we own; every failure path returns 0 (no GPU memory known).
    unsafe {
        let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() else {
            return 0;
        };
        let mut best = 0u64;
        let mut index = 0;
        while let Ok(adapter) = factory.EnumAdapters1(index) {
            if let Ok(desc) = adapter.GetDesc1()
                && desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0
            {
                best = best.max(desc.DedicatedVideoMemory as u64);
            }
            index += 1;
        }
        best
    }
}

#[cfg(not(windows))]
fn dedicated_vram_bytes() -> u64 {
    0
}

/// True when the machine meets the proposed minimum for this model id. Unknown ids never pass.
pub fn meets_minimum(machine: &Machine, model_id: &str) -> bool {
    match model_id {
        "quick" => machine.ram_gb >= QUICK_MIN_RAM_GB,
        "balanced" => machine.ram_gb >= BALANCED_MIN_RAM_GB,
        "best" => machine.vram_gb >= BEST_MIN_VRAM_GB || machine.ram_gb >= BEST_MIN_RAM_GB,
        _ => false,
    }
}

/// The "Recommended for your computer" badge: Balanced when the machine can run it, otherwise Quick.
pub fn recommended(machine: &Machine) -> &'static str {
    if meets_minimum(machine, "balanced") {
        "balanced"
    } else {
        "quick"
    }
}

/// FR-11: Download stays disabled while free space is below the model size plus headroom.
pub fn download_allowed(free_bytes: u64, model_size_bytes: u64) -> bool {
    free_bytes as f64 >= model_size_bytes as f64 * HEADROOM
}

#[cfg(all(test, windows))] // reads the D: drive and Windows memory numbers
mod tests {
    use super::*;

    fn machine(ram_gb: f64, vram_gb: f64) -> Machine {
        Machine {
            ram_gb,
            vram_gb,
            free_disk_bytes: 0,
        }
    }

    #[test]
    fn thresholds_follow_the_prd_values() {
        assert!(meets_minimum(&machine(4.0, 0.0), "quick"));
        assert!(!meets_minimum(&machine(3.9, 0.0), "quick"));
        assert!(meets_minimum(&machine(8.0, 0.0), "balanced"));
        assert!(!meets_minimum(&machine(7.9, 0.0), "balanced"));
    }

    #[test]
    fn best_quality_needs_enough_gpu_memory_or_enough_ram() {
        assert!(meets_minimum(&machine(8.0, 8.0), "best"));
        assert!(meets_minimum(&machine(16.0, 0.0), "best"));
        assert!(!meets_minimum(&machine(12.0, 4.0), "best"));
    }

    #[test]
    fn unknown_models_never_meet_the_minimum() {
        assert!(!meets_minimum(&machine(64.0, 24.0), "mystery"));
    }

    #[test]
    fn badge_is_balanced_on_a_capable_machine_and_quick_otherwise() {
        assert_eq!(recommended(&machine(16.0, 0.0)), "balanced");
        assert_eq!(recommended(&machine(6.0, 0.0)), "quick");
    }

    #[test]
    fn download_needs_the_model_size_plus_ten_percent() {
        let size = 2_000_000_000u64;
        assert!(!download_allowed(2_199_999_999, size));
        assert!(download_allowed(2_200_000_000, size));
    }

    #[test]
    fn reading_this_computer_gives_plausible_numbers() {
        let found = read(Path::new(r"D:\Project Agent\Qaebo\data\models"));
        assert!(found.ram_gb > 0.5, "ram {}", found.ram_gb);
        assert!(
            found.free_disk_bytes > 0,
            "free disk should be found for the D: drive"
        );
    }
}
