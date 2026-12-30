#![cfg_attr(not(test), windows_subsystem = "windows")]
mod app;
mod config;
mod home;
mod model;
mod platform;
mod ui;

use platform::{taskbar, window};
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
    let end = show(home);
    if end.is_err() {
        // Whatever went wrong, and in whichever run: do not leave without giving the Windows taskbar back.
        taskbar::restore_from_note(&home.taskbar_note());
    }
    tracing::info!("stopped");
    end
}

/// Shows the bar until it is asked to quit.
fn show(home: &home::Home) -> windows::core::Result<()> {
    let config = settings(home);
    let hide = config.hide_windows_taskbar == Some(true);

    let _queue = gfx::prepare_thread()?;
    let inst = window::instance()?;
    let bar = window::create_bar(inst)?;
    let edge = if hide { Some(window::create_edge(inst)?) } else { None };
    let mut app = app::App::new(home, config, bar, edge)?;
    tracing::info!("started, version {}", env!("CARGO_PKG_VERSION"));

    // Only now, with the bar on screen: this is slow, and it must not delay the bar.
    let hidden = if hide {
        taskbar::AutoHide::start(home.taskbar_note())
            .inspect_err(|e| tracing::error!("the Windows taskbar is left alone: {e}"))
            .ok()
    } else {
        // A crashed run may have left the taskbar on auto-hide before the person chose to keep it.
        taskbar::restore_from_note(&home.taskbar_note());
        None
    };
    let end = window::run(&mut app);
    // The bar goes first, so that quitting looks immediate.
    window::hide(bar);
    if let Some(edge) = edge {
        window::hide(edge);
    }
    drop(app);
    if let Some(h) = hidden {
        h.finish();
    }
    end
}

/// The settings, after asking what only the person can decide.
fn settings(home: &home::Home) -> config::Config {
    let config::Loaded { mut config, problem, may_save } = config::load(&home.config);
    if let Some(p) = problem {
        tracing::warn!("settings not used, defaults apply until the file is fixed: {p}");
    }
    let mut ask = |answer: fn(&mut config::Config) -> &mut Option<bool>, name: &str, question: &str| {
        if answer(&mut config).is_none() && may_save {
            let yes = window::ask("Frame", question);
            *answer(&mut config) = Some(yes);
            if let Err(e) = config::save_answer(&home.config, &config, name, yes) {
                tracing::error!("the answer was not saved, so the question will come again: {e}");
            }
        }
    };
    ask(|c| &mut c.hide_windows_taskbar, "hide_windows_taskbar", TASKBAR_QUESTION);
    ask(|c| &mut c.alt_space, "alt_space", SHORTCUT_QUESTION);
    config
}

const TASKBAR_QUESTION: &str = "Hide the Windows taskbar while Frame is running?

Frame sits on the bottom edge of the screen, where the Windows taskbar is. \
Choose Yes to let the Windows taskbar hide itself. Frame puts your setting back when it quits.

Choose No to keep both. Frame will sit above it.";

const SHORTCUT_QUESTION: &str = "Open search with Alt + Space?

Windows uses this shortcut for the menu of a window, to move or resize it with the keyboard. \
Choose Yes to let Frame have it while it runs.

Choose No to keep it as it is. The search key on the bar works either way.";
