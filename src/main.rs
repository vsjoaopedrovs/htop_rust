#![allow(non_snake_case)]

mod app;
mod collector;
mod ui;

use app::App;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new()?;
    // ratatui::run prepara o terminal e o restaura ao sair, mesmo com erro.
    ratatui::run(|terminal| app.run(terminal))?;
    Ok(())
}
