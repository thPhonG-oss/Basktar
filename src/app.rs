//! Owns everything and routes events. Runs only on the UI thread.
use crate::{config::Config, home::Home};
use std::ops::ControlFlow;

/// Everything that can happen to Frame. Sent through the UI thread's own Windows queue.
#[derive(Debug)]
pub enum Event {
    Quit,
}

pub struct App {
    #[expect(dead_code, reason = "used once the bar is drawn")]
    config: Config,
}

impl App {
    pub fn new(home: &Home) -> Self {
        let loaded = crate::config::load(&home.config);
        if let Some(p) = &loaded.problem {
            tracing::warn!("settings not used, defaults apply until the file is fixed: {p}");
        }
        Self { config: loaded.config }
    }

    pub fn handle(&mut self, e: Event) -> ControlFlow<()> {
        match e {
            Event::Quit => ControlFlow::Break(()),
        }
    }
}
