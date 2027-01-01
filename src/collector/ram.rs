use sysinfo::System;

pub struct RamData {
    pub ram_usage: f64,
    pub total_ram: f64,
    pub swap_usage: f64,
    pub total_swap: f64,
    pub percentRam: f64,
    pub percentSwap: f64,
}

impl RamData {
    pub fn new() -> Self {
        RamData {
            ram_usage: 0.0,
            total_ram: 0.0,
            swap_usage: 0.0,
            total_swap: 0.0,
            percentRam: 0.0,
            percentSwap: 0.0,
        }
    }

    pub fn compute(&mut self, system: &mut System) {
        system.refresh_memory();

        self.ram_usage = (system.used_memory() as f64) / 1024.0 / 1024.0 / 1024.0;
        self.total_ram = (system.total_memory() as f64) / 1024.0 / 1024.0 / 1024.0;
        self.swap_usage = (system.used_swap() as f64) / 1024.0 / 1024.0 / 1024.0;
        self.total_swap = (system.total_swap() as f64) / 1024.0 / 1024.0 / 1024.0;

        if self.total_swap > 0.0 {
            self.percentSwap = (self.swap_usage / self.total_swap) * 100.0;
        } else {
            self.percentSwap = 0.0;
        }

        if self.total_ram > 0.0 {
            self.percentRam = (self.ram_usage / self.total_ram) * 100.0;
        } else {
            self.percentRam = 0.0;
        }
    }
}
