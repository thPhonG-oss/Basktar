#![cfg_attr(not(test), windows_subsystem = "windows")]
mod app;
#[allow(dead_code)] // until task 9 saves the first answer
mod config;
mod home;
mod model;
mod platform;
#[allow(dead_code)] // until task 5 draws the bar
mod ui;

use platform::window;
use std::process::ExitCode;
use ui::scene::gfx;

fn main() -> ExitCode {
    // Without a folder or a log there is nowhere to report to, so only the exit code tells.
    let Ok(home) = home::Home::find() else { return ExitCode::from(2) };
    if home::start_log(&home).is_err() {
        return ExitCode::from(2);
    }
    match run(&home) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            tracing::error!("stopped by an error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(home: &home::Home) -> windows::core::Result<()> {
    if std::env::args().any(|a| a == "--quit") {
        if !window::ask_to_quit()? {
            tracing::info!("nothing to quit");
        }
        return Ok(());
    }
    window::use_physical_pixels()?;
    let Some(_single) = window::Single::claim()? else {
        tracing::info!("already running");
        return Ok(());
    };
    let _queue = gfx::prepare_thread()?;
    let bar = window::create_bar(window::instance()?)?;
    tracing::info!("started, version {}", env!("CARGO_PKG_VERSION"));
    let end = window::run(&mut app::App::new(home, bar)?);
    tracing::info!("stopped");
    end
}
