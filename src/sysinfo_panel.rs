use sysinfo::{Components, System};

/// Returns (cpu_per_core%, cpu_temp_opt, mem_used_gb, mem_total_gb)
pub fn get_stats() -> (Vec<f32>, Option<f32>, f32, f32) {
    let mut sys = System::new_all();
    sys.refresh_all();

    // Small sleep so CPU usage is measured over an interval
    std::thread::sleep(std::time::Duration::from_millis(200));
    sys.refresh_cpu_all();

    let cpu: Vec<f32> = sys.cpus().iter().map(|c| c.cpu_usage()).collect();

    let mem_used = sys.used_memory() as f32 / 1024.0 / 1024.0 / 1024.0;
    let mem_total = sys.total_memory() as f32 / 1024.0 / 1024.0 / 1024.0;

    // Try to get CPU temp from components
    let components = Components::new_with_refreshed_list();
    let temp = components
        .iter()
        .find(|c| {
            let label = c.label().to_lowercase();
            label.contains("cpu") || label.contains("tctl") || label.contains("core")
        })
        .and_then(|c| c.temperature());

    (cpu, temp, mem_used, mem_total)
}
