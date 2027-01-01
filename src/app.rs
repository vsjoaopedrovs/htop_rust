use std::time::{Duration, Instant};

use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::widgets::TableState;
use sysinfo::{LoadAvg, Pid, ProcessesToUpdate, Signal, System};

use crate::collector::cpu::CpuData;
use crate::collector::process::{ProcessData, ProcessInfo, SortBy, sortProcesses};
use crate::collector::ram::RamData;
use crate::collector::temp::TempData;
use crate::ui;

const UPDATE_INTERVAL: Duration = Duration::from_millis(1500);
const PAGE_SIZE: isize = 10;

pub enum Mode {
    Normal,
    Filter,
    // Guarda o processo escolhido: a lista pode mudar enquanto a pergunta está aberta.
    ConfirmKill(ProcessInfo),
}

pub struct App {
    system: System,
    pub cpu: CpuData,
    pub ram: RamData,
    pub temp: TempData,
    processes: ProcessData,

    pub hostName: String,
    pub kernel: String,
    pub uptime: u64,
    pub load: Option<LoadAvg>,

    pub visible: Vec<ProcessInfo>, // processos já filtrados e ordenados
    pub totalProcesses: usize,
    pub runningProcesses: usize,
    pub table: TableState,
    selectedPid: Option<Pid>,

    pub sortBy: SortBy,
    pub descending: bool,
    pub filter: String,
    pub mode: Mode,
    pub message: Option<String>,
    quit: bool,
}

impl App {
    pub fn new() -> Result<Self, sysinfo::Error> {
        let mut app = App {
            system: System::new()?,
            cpu: CpuData::new(),
            ram: RamData::new(),
            temp: TempData::new(),
            processes: ProcessData::new()?,
            hostName: System::host_name().unwrap_or_else(|_| "?".into()),
            kernel: System::kernel_version().unwrap_or_else(|_| "?".into()),
            uptime: 0,
            load: None,
            visible: Vec::new(),
            totalProcesses: 0,
            runningProcesses: 0,
            table: TableState::new(),
            selectedPid: None,
            sortBy: SortBy::Cpu,
            descending: true,
            filter: String::new(),
            mode: Mode::Normal,
            message: None,
            quit: false,
        };

        // O uso de CPU compara duas leituras, então a primeira tela precisa de ambas.
        app.update();
        std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
        app.update();
        Ok(app)
    }

    pub fn run(&mut self, terminal: &mut DefaultTerminal) -> std::io::Result<()> {
        let mut lastUpdate = Instant::now();

        while !self.quit {
            terminal.draw(|frame| ui::draw(frame, self))?;

            // Espera uma tecla, mas só até a hora da próxima atualização.
            let timeout = UPDATE_INTERVAL.saturating_sub(lastUpdate.elapsed());
            if event::poll(timeout)?
                && let Event::Key(key) = event::read()?
                && key.kind == KeyEventKind::Press
            {
                self.handleKey(key);
            }

            if lastUpdate.elapsed() >= UPDATE_INTERVAL {
                self.update();
                lastUpdate = Instant::now();
            }
        }
        Ok(())
    }

    fn update(&mut self) {
        self.cpu.compute(&mut self.system);
        self.ram.compute(&mut self.system);
        // Sem sensor, tempCpuMean fica None e a tela mostra N/A.
        let _ = self.temp.compute();
        self.processes.compute(&mut self.system);
        self.uptime = System::uptime().unwrap_or(0);
        self.load = System::load_average().ok();

        self.totalProcesses = self.processes.list.len();
        self.runningProcesses = self
            .processes
            .list
            .iter()
            .filter(|p| p.status == 'R')
            .count();
        self.rebuildVisible();
    }

    fn rebuildVisible(&mut self) {
        let filter = self.filter.to_lowercase();
        self.visible = self
            .processes
            .list
            .iter()
            .filter(|p| p.matches(&filter))
            .cloned()
            .collect();
        sortProcesses(&mut self.visible, self.sortBy, self.descending);

        // A seleção acompanha o processo, não a posição na tela.
        let index = self
            .selectedPid
            .and_then(|pid| self.visible.iter().position(|p| p.pid == pid));
        if index.is_none() {
            self.clearSelection();
        }
        self.table.select(index);
    }

    fn handleKey(&mut self, key: KeyEvent) {
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            self.quit = true;
            return;
        }
        self.message = None;

        match &self.mode {
            Mode::Normal => self.handleNormalKey(key.code),
            Mode::Filter => self.handleFilterKey(key.code),
            Mode::ConfirmKill(process) => {
                let process = process.clone();
                self.mode = Mode::Normal;
                if matches!(key.code, KeyCode::Char('y' | 'Y' | 's' | 'S')) {
                    self.killProcess(&process);
                }
            }
        }
    }

    fn handleNormalKey(&mut self, code: KeyCode) {
        match code {
            KeyCode::Char('q') | KeyCode::F(10) => self.quit = true,
            KeyCode::Down | KeyCode::Char('j') => self.moveSelection(1),
            KeyCode::Up => self.moveSelection(-1),
            KeyCode::PageDown => self.moveSelection(PAGE_SIZE),
            KeyCode::PageUp => self.moveSelection(-PAGE_SIZE),
            KeyCode::Home => self.selectIndex(0),
            KeyCode::End => self.selectIndex(self.visible.len().saturating_sub(1)),
            KeyCode::Esc => {
                self.filter.clear();
                self.clearSelection();
                self.rebuildVisible();
            }
            KeyCode::Char('/') | KeyCode::F(4) => self.mode = Mode::Filter,
            KeyCode::Char('s') | KeyCode::F(6) => self.setSort(self.sortBy.next()),
            KeyCode::Char('c') => self.setSort(SortBy::Cpu),
            KeyCode::Char('m') => self.setSort(SortBy::Mem),
            KeyCode::Char('p') => self.setSort(SortBy::Pid),
            KeyCode::Char('t') => self.setSort(SortBy::Time),
            KeyCode::Char('n') => self.setSort(SortBy::Name),
            KeyCode::Char('r') => {
                self.descending = !self.descending;
                self.rebuildVisible();
            }
            KeyCode::Char('k') | KeyCode::F(9) => {
                match self.table.selected().and_then(|i| self.visible.get(i)) {
                    Some(process) => self.mode = Mode::ConfirmKill(process.clone()),
                    None => self.message = Some("Selecione um processo com as setas".into()),
                }
            }
            _ => {}
        }
    }

    fn handleFilterKey(&mut self, code: KeyCode) {
        match code {
            KeyCode::Enter => self.mode = Mode::Normal,
            KeyCode::Esc => {
                self.filter.clear();
                self.mode = Mode::Normal;
            }
            KeyCode::Backspace => {
                self.filter.pop();
            }
            KeyCode::Char(c) => self.filter.push(c),
            _ => return,
        }
        self.rebuildVisible();
    }

    fn setSort(&mut self, sortBy: SortBy) {
        self.sortBy = sortBy;
        self.descending = sortBy.defaultDescending();
        self.rebuildVisible();
    }

    fn moveSelection(&mut self, amount: isize) {
        match self.table.selected() {
            Some(index) => self.selectIndex(index.saturating_add_signed(amount)),
            None => self.selectIndex(0),
        }
    }

    fn selectIndex(&mut self, index: usize) {
        if self.visible.is_empty() {
            return;
        }
        let index = index.min(self.visible.len() - 1);
        self.selectedPid = Some(self.visible[index].pid);
        self.table.select(Some(index));
    }

    fn clearSelection(&mut self) {
        self.selectedPid = None;
        self.table.select(None);
        *self.table.offset_mut() = 0;
    }

    fn killProcess(&mut self, target: &ProcessInfo) {
        // O processo pode ter morrido e o PID ter sido reutilizado: relê e compara o início.
        self.system
            .refresh_processes(ProcessesToUpdate::Some(&[target.pid]), true);

        let (pid, name) = (target.pid, &target.name);
        let message = match self.system.process(pid) {
            Some(process) if process.start_time() == target.startTime => {
                match process.kill_with(Signal::Term) {
                    Some(true) => format!("SIGTERM enviado para {name} ({pid})"),
                    _ => format!("Não foi possível encerrar {name} ({pid}): sem permissão?"),
                }
            }
            _ => format!("{name} ({pid}) já tinha terminado"),
        };
        self.message = Some(message);
    }
}
