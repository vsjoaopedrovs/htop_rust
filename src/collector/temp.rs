use sysinfo::Components;

pub struct TempData {
    tempCpu: Vec<f32>,
    // None quando nenhum sensor da CPU foi encontrado (diferente de 0 °C).
    pub tempCpuMean: Option<f32>,
}

impl TempData {
    pub fn new() -> Self {
        TempData {
            tempCpu: Vec::new(),
            tempCpuMean: None,
        }
    }

    pub fn compute(&mut self) -> Result<(), sysinfo::Error> {
        self.tempCpu.clear();
        self.tempCpuMean = None;

        let tempList = Components::new_with_refreshed_list()?;
        self.tempCpu.extend(
            tempList
                .iter()
                .filter(|c| c.label().contains("coretemp Core"))
                .filter_map(|c| c.temperature()),
        );

        if !self.tempCpu.is_empty() {
            self.tempCpuMean = Some(self.tempCpu.iter().sum::<f32>() / self.tempCpu.len() as f32);
        }

        Ok(())
    }
}
