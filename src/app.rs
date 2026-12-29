//! Owns everything and routes events. Runs only on the UI thread.
use std::ops::ControlFlow;

/// Everything that can happen to Frame. Sent through the UI thread's own Windows queue.
#[derive(Debug)]
pub enum Event {
    Quit,
}

pub struct App {}

impl App {
    pub fn handle(&mut self, e: Event) -> ControlFlow<()> {
        match e {
            Event::Quit => ControlFlow::Break(()),
        }
    }
}
