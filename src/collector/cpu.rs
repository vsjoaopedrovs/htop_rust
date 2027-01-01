use sysinfo::System;

pub struct CpuData {
    pub percentCpu: Vec<f32>,
    pub meanCpuUsage: f32,
}

impl CpuData {
    pub fn new() -> Self {
        CpuData {
            percentCpu: Vec::new(),
            meanCpuUsage: 0.0,
        }
    }

    // O uso é calculado em relação à leitura anterior. Quem chama precisa deixar
    // passar pelo menos MINIMUM_CPU_UPDATE_INTERVAL entre uma chamada e outra.
    pub fn compute(&mut self, system: &mut System) {
        system.refresh_cpu_usage();

        self.percentCpu.clear();
        self.percentCpu
            .extend(system.cpus().iter().map(|cpu| cpu.usage()));

        if !self.percentCpu.is_empty() {
            self.meanCpuUsage = self.percentCpu.iter().sum::<f32>() / self.percentCpu.len() as f32;
        }
    }
}
