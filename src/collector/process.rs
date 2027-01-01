use std::cmp::Ordering;

use sysinfo::{
    Pid, ProcessRefreshKind, ProcessStatus, ProcessesToUpdate, System, UpdateKind, Users,
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SortBy {
    Pid,
    User,
    Cpu,
    Mem,
    Time,
    Name,
}

impl SortBy {
    pub fn next(self) -> Self {
        match self {
            SortBy::Pid => SortBy::User,
            SortBy::User => SortBy::Cpu,
            SortBy::Cpu => SortBy::Mem,
            SortBy::Mem => SortBy::Time,
            SortBy::Time => SortBy::Name,
            SortBy::Name => SortBy::Pid,
        }
    }

    // Números fazem mais sentido do maior para o menor; textos e PID, o contrário.
    pub fn defaultDescending(self) -> bool {
        matches!(self, SortBy::Cpu | SortBy::Mem | SortBy::Time)
    }
}

#[derive(Clone)]
pub struct ProcessInfo {
    pub pid: Pid,
    pub user: String,
    pub name: String,
    pub command: String,
    pub status: char,
    pub cpuUsage: f32, // 100% = uma thread inteira, como no htop
    pub memory: u64,   // bytes
    pub percentMem: f64,
    pub cpuTime: u64,   // milissegundos
    pub startTime: u64, // junto com o PID, identifica o processo
}

pub struct ProcessData {
    pub list: Vec<ProcessInfo>,
    users: Users,
}

impl ProcessData {
    pub fn new() -> Result<Self, sysinfo::Error> {
        Ok(ProcessData {
            list: Vec::new(),
            users: Users::new_with_refreshed_list()?,
        })
    }

    pub fn compute(&mut self, system: &mut System) {
        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing()
                .without_tasks() // sem isso, cada thread apareceria como um processo
                .with_cpu()
                .with_memory()
                .with_user(UpdateKind::OnlyIfNotSet)
                .with_cmd(UpdateKind::OnlyIfNotSet),
        );

        let totalMemory = system.total_memory().max(1) as f64;

        self.list.clear();
        for process in system.processes().values() {
            let name = process.name().to_string_lossy().into_owned();
            let args: Vec<_> = process.cmd().iter().map(|a| a.to_string_lossy()).collect();
            let command = if args.is_empty() {
                format!("[{name}]") // threads do kernel não têm linha de comando
            } else {
                args.join(" ").replace(char::is_control, " ")
            };
            let user = match process.user_id() {
                Some(uid) => match self.users.get_user_by_id(uid) {
                    Some(user) => user.name().to_string(),
                    None => uid.to_string(),
                },
                None => "?".to_string(),
            };

            self.list.push(ProcessInfo {
                pid: process.pid(),
                user,
                name,
                command,
                status: statusLetter(process.status()),
                cpuUsage: process.cpu_usage(),
                memory: process.memory(),
                percentMem: process.memory() as f64 / totalMemory * 100.0,
                cpuTime: process.accumulated_cpu_time(),
                startTime: process.start_time(),
            });
        }
    }
}

impl ProcessInfo {
    // `filter` já deve vir em minúsculas.
    pub fn matches(&self, filter: &str) -> bool {
        filter.is_empty()
            || self.name.to_lowercase().contains(filter)
            || self.command.to_lowercase().contains(filter)
            || self.user.to_lowercase().contains(filter)
            || self.pid.to_string().contains(filter)
    }
}

pub fn sortProcesses(list: &mut [ProcessInfo], sortBy: SortBy, descending: bool) {
    list.sort_by(|a, b| {
        let order: Ordering = match sortBy {
            SortBy::Pid => a.pid.cmp(&b.pid),
            SortBy::User => a.user.cmp(&b.user),
            SortBy::Cpu => a.cpuUsage.total_cmp(&b.cpuUsage),
            SortBy::Mem => a.memory.cmp(&b.memory),
            SortBy::Time => a.cpuTime.cmp(&b.cpuTime),
            SortBy::Name => a.command.to_lowercase().cmp(&b.command.to_lowercase()),
        };
        let order = if descending { order.reverse() } else { order };
        // Desempate pelo PID, para as linhas empatadas não trocarem de lugar.
        order.then(a.pid.cmp(&b.pid))
    });
}

fn statusLetter(status: ProcessStatus) -> char {
    match status {
        ProcessStatus::Run => 'R',
        ProcessStatus::Sleep => 'S',
        ProcessStatus::Idle => 'I',
        ProcessStatus::Stop => 'T',
        ProcessStatus::Tracing => 't',
        ProcessStatus::Zombie => 'Z',
        ProcessStatus::Dead => 'X',
        ProcessStatus::UninterruptibleDiskSleep => 'D',
        _ => '?',
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn process(pid: u32, name: &str, cpuUsage: f32) -> ProcessInfo {
        ProcessInfo {
            pid: Pid::from_u32(pid),
            user: "joao".into(),
            name: name.into(),
            command: format!("/usr/bin/{name}"),
            status: 'S',
            cpuUsage,
            memory: 0,
            percentMem: 0.0,
            cpuTime: 0,
            startTime: 0,
        }
    }

    #[test]
    fn ordenaPorCpuEDesempataPorPid() {
        let mut list = vec![
            process(3, "a", 1.0),
            process(2, "b", 1.0),
            process(9, "c", 50.0),
        ];
        sortProcesses(&mut list, SortBy::Cpu, true);
        let pids: Vec<u32> = list.iter().map(|p| p.pid.as_u32()).collect();
        assert_eq!(pids, [9, 2, 3]);
    }

    #[test]
    fn filtraPorNomeEPid() {
        let p = process(1234, "Firefox", 0.0);
        assert!(p.matches(""));
        assert!(p.matches("firef"));
        assert!(p.matches("123"));
        assert!(!p.matches("chrome"));
    }
}
