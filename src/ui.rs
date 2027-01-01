use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Cell, Clear, Paragraph, Row, Table};

use crate::app::{App, Mode};
use crate::collector::process::{ProcessInfo, SortBy};

pub fn draw(frame: &mut Frame, app: &mut App) {
    let cpuColumns = if frame.area().width >= 80 { 4 } else { 2 };
    let cpuRows = app.cpu.percentCpu.len().div_ceil(cpuColumns) as u16;

    let [cpuArea, infoArea, tableArea, footerArea] = Layout::vertical([
        Constraint::Length(cpuRows),
        Constraint::Length(4),
        Constraint::Min(3),
        Constraint::Length(1),
    ])
    .areas(frame.area());

    drawCpus(frame, app, cpuArea, cpuColumns);
    drawInfo(frame, app, infoArea);
    drawTable(frame, app, tableArea);
    drawFooter(frame, app, footerArea);

    if let Mode::ConfirmKill(process) = &app.mode {
        drawConfirm(frame, process);
    }
}

fn drawCpus(frame: &mut Frame, app: &App, area: Rect, columns: usize) {
    let rows = (area.height as usize).max(1);
    let areas = Layout::horizontal(vec![Constraint::Fill(1); columns])
        .spacing(1)
        .split(area);

    for (column, cpus) in app.cpu.percentCpu.chunks(rows).take(columns).enumerate() {
        let width = areas[column].width;
        let lines: Vec<Line> = cpus
            .iter()
            .enumerate()
            .map(|(row, usage)| {
                let label = format!("{:>3}", column * rows + row);
                bar(&label, *usage as f64, &format!("{usage:.1}%"), width)
            })
            .collect();
        frame.render_widget(Paragraph::new(lines), areas[column]);
    }
}

fn drawInfo(frame: &mut Frame, app: &App, area: Rect) {
    let [left, right] = Layout::horizontal([Constraint::Fill(1); 2])
        .spacing(2)
        .areas(area);

    let ram = &app.ram;
    let cpu = app.cpu.meanCpuUsage;
    let bars = vec![
        bar("CPU", cpu as f64, &format!("{cpu:.1}%"), left.width),
        bar(
            "Mem",
            ram.percentRam,
            &format!("{:.2}/{:.2}G", ram.ram_usage, ram.total_ram),
            left.width,
        ),
        bar(
            "Swp",
            ram.percentSwap,
            &format!("{:.2}/{:.2}G", ram.swap_usage, ram.total_swap),
            left.width,
        ),
    ];
    frame.render_widget(Paragraph::new(bars), left);

    let temperature = match app.temp.tempCpuMean {
        Some(temp) => Span::styled(format!("{temp:.1} °C"), levelColor(temp as f64)),
        None => Span::raw("N/A"),
    };
    let load = match &app.load {
        Some(load) => format!("{:.2} {:.2} {:.2}", load.one, load.five, load.fifteen),
        None => "N/A".to_string(),
    };
    let info = vec![
        Line::from(vec![
            "Host: ".cyan(),
            format!("{} ({})", app.hostName, app.kernel).into(),
        ]),
        Line::from(vec![
            "Processos: ".cyan(),
            format!("{}, {} rodando", app.totalProcesses, app.runningProcesses).into(),
        ]),
        Line::from(vec![
            "Carga: ".cyan(),
            load.into(),
            "  Temp: ".cyan(),
            temperature,
        ]),
        Line::from(vec!["Ligado há: ".cyan(), formatUptime(app.uptime).into()]),
    ];
    frame.render_widget(Paragraph::new(info), right);
}

fn drawTable(frame: &mut Frame, app: &mut App, area: Rect) {
    // width > 0 alinha o título à direita, junto com os números da coluna.
    let title = |text: &str, width: usize, sortBy: SortBy| {
        if app.sortBy == sortBy {
            let arrow = if app.descending { "▼" } else { "▲" };
            Cell::from(format!("{:>width$}", format!("{text}{arrow}"))).bold()
        } else {
            Cell::from(format!("{text:>width$}"))
        }
    };
    let header = Row::new(vec![
        title("PID", 7, SortBy::Pid),
        title("USER", 0, SortBy::User),
        Cell::from("S"),
        title("CPU%", 5, SortBy::Cpu),
        title("MEM%", 5, SortBy::Mem),
        Cell::from("   RES"),
        title("TIME+", 9, SortBy::Time),
        title("COMMAND", 0, SortBy::Name),
    ])
    .style(Style::new().fg(Color::Black).bg(Color::Green));

    let rows = app.visible.iter().map(|p| {
        let status = match p.status {
            'R' => Cell::from("R").green(),
            'D' | 'Z' => Cell::from(p.status.to_string()).red(),
            other => Cell::from(other.to_string()),
        };
        Row::new(vec![
            Cell::from(format!("{:>7}", p.pid.as_u32())),
            Cell::from(p.user.as_str()),
            status,
            Cell::from(format!("{:>5.1}", p.cpuUsage)),
            Cell::from(format!("{:>5.1}", p.percentMem)),
            Cell::from(format!("{:>6}", formatBytes(p.memory))),
            Cell::from(format!("{:>9}", formatCpuTime(p.cpuTime))),
            Cell::from(p.command.as_str()),
        ])
    });

    let table = Table::new(
        rows,
        [
            Constraint::Length(7),
            Constraint::Length(10),
            Constraint::Length(1),
            Constraint::Length(5),
            Constraint::Length(5),
            Constraint::Length(6),
            Constraint::Length(9),
            Constraint::Min(10),
        ],
    )
    .header(header)
    .row_highlight_style(Style::new().fg(Color::Black).bg(Color::Cyan));

    frame.render_stateful_widget(table, area, &mut app.table);
}

fn drawFooter(frame: &mut Frame, app: &App, area: Rect) {
    let line = if let Mode::Filter = app.mode {
        Line::from(format!(
            "Filtro: {}█  (Enter confirma, Esc limpa)",
            app.filter
        ))
        .yellow()
    } else if let Some(message) = &app.message {
        Line::from(message.as_str()).yellow()
    } else {
        let mut spans = Vec::new();
        for (key, action) in [
            ("↑↓", "Mover"),
            ("/", "Filtrar"),
            ("s", "Ordenar"),
            ("r", "Inverter"),
            ("k", "Encerrar"),
            ("Esc", "Limpar"),
            ("q", "Sair"),
        ] {
            spans.push(Span::raw(format!(" {key} ")).bold());
            spans.push(Span::styled(
                action,
                Style::new().fg(Color::Black).bg(Color::Cyan),
            ));
        }
        if !app.filter.is_empty() {
            spans.push(format!("  Filtro: {}", app.filter).yellow());
        }
        Line::from(spans)
    };
    frame.render_widget(Paragraph::new(line), area);
}

fn drawConfirm(frame: &mut Frame, process: &ProcessInfo) {
    let text = vec![
        Line::from(format!("{} (PID {})", process.name, process.pid)).bold(),
        Line::from(""),
        Line::from("s = sim    qualquer outra tecla = não"),
    ];
    let area = frame
        .area()
        .centered(Constraint::Length(46), Constraint::Length(5));
    let block = Block::bordered()
        .title(" Encerrar processo? ")
        .border_style(Style::new().fg(Color::Red));
    frame.render_widget(Clear, area);
    frame.render_widget(Paragraph::new(text).centered().block(block), area);
}

// Barra no estilo do htop:  0[|||||||      35.0%]
fn bar(label: &str, percent: f64, text: &str, width: u16) -> Line<'static> {
    let inner = (width as usize).saturating_sub(label.len() + 2);
    let space = inner.saturating_sub(text.len());
    let filled = ((percent.clamp(0.0, 100.0) / 100.0) * space as f64).round() as usize;

    Line::from(vec![
        label.to_string().cyan(),
        Span::raw("[").bold(),
        Span::styled("|".repeat(filled), levelColor(percent)),
        Span::raw(" ".repeat(space - filled)),
        Span::styled(text.to_string(), Modifier::DIM),
        Span::raw("]").bold(),
    ])
}

fn levelColor(value: f64) -> Color {
    if value >= 85.0 {
        Color::Red
    } else if value >= 60.0 {
        Color::Yellow
    } else {
        Color::Green
    }
}

fn formatBytes(bytes: u64) -> String {
    let mib = bytes as f64 / 1024.0 / 1024.0;
    if mib >= 1024.0 {
        format!("{:.2}G", mib / 1024.0)
    } else if mib >= 1.0 {
        format!("{mib:.0}M")
    } else {
        format!("{}K", bytes / 1024)
    }
}

fn formatCpuTime(milliseconds: u64) -> String {
    let seconds = milliseconds / 1000;
    if seconds >= 3600 {
        format!(
            "{}h{:02}:{:02}",
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60
        )
    } else {
        format!(
            "{}:{:02}.{:02}",
            seconds / 60,
            seconds % 60,
            milliseconds % 1000 / 10
        )
    }
}

fn formatUptime(seconds: u64) -> String {
    let (days, hours, minutes) = (seconds / 86400, seconds / 3600 % 24, seconds / 60 % 60);
    if days > 0 {
        format!("{days}d {hours:02}h {minutes:02}min")
    } else {
        format!("{hours:02}h {minutes:02}min")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formataValores() {
        assert_eq!(formatBytes(512 * 1024), "512K");
        assert_eq!(formatBytes(3 * 1024 * 1024 * 1024), "3.00G");
        assert_eq!(formatCpuTime(61_230), "1:01.23");
        assert_eq!(formatCpuTime(3_661_000), "1h01:01");
        assert_eq!(formatUptime(90_060), "1d 01h 01min");
    }

    #[test]
    fn barraOcupaALarguraPedida() {
        assert_eq!(bar("CPU", 50.0, "50.0%", 30).width(), 30);
        assert_eq!(bar("CPU", 150.0, "150.0%", 30).width(), 30);
        bar("CPU", 50.0, "50.0%", 3); // largura minúscula não pode causar panic
    }
}
