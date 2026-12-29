//! What the mouse does to the keys: hover, press, and when a press counts as a click.
/// A second click on the same key within this time is part of a double click.
const DOUBLE_CLICK_MS: u32 = 400;

/// Mouse input, already turned from a position into a key.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    Move(Option<usize>),
    Leave,
    Down(Option<usize>),
    Up(Option<usize>),
    /// The press can no longer be finished: capture was lost or the bar changed.
    Cancel,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Look {
    #[default]
    Normal,
    Hover,
    Pressed,
}

#[derive(Debug, Default)]
pub struct Pointer {
    over: Option<usize>,
    pressed: Option<usize>,
    /// Key and time of the last click, counted or not.
    last: Option<(usize, u32)>,
}

impl Pointer {
    /// Returns the key that was clicked, if this input completes a click. `at_ms` may wrap around.
    pub fn on(&mut self, input: Input, at_ms: u32) -> Option<usize> {
        match input {
            Input::Move(key) => self.over = key,
            Input::Leave => self.over = None,
            Input::Down(key) => (self.over, self.pressed) = (key, key),
            Input::Up(key) => {
                self.over = key;
                let clicked = self.pressed.take().filter(|p| key == Some(*p))?;
                let again = self.last.is_some_and(|(k, t)| k == clicked && at_ms.wrapping_sub(t) < DOUBLE_CLICK_MS);
                self.last = Some((clicked, at_ms));
                return (!again).then_some(clicked);
            }
            Input::Cancel => {
                if self.pressed.take().is_some() {
                    self.over = None;
                }
            }
        }
        None
    }

    pub fn look(&self, key: usize) -> Look {
        match (self.over == Some(key), self.pressed) {
            (true, Some(p)) if p == key => Look::Pressed,
            (true, None) => Look::Hover,
            _ => Look::Normal,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn click(p: &mut Pointer, key: usize, at: u32) -> Option<usize> {
        p.on(Input::Down(Some(key)), at);
        p.on(Input::Up(Some(key)), at.wrapping_add(50))
    }

    #[test]
    fn launches_on_release() {
        let mut p = Pointer::default();
        assert_eq!(p.on(Input::Down(Some(2)), 0), None);
        assert_eq!(p.look(2), Look::Pressed);
        assert_eq!(p.on(Input::Up(Some(2)), 50), Some(2));
        assert_eq!(p.look(2), Look::Hover);
    }

    #[test]
    fn sliding_off_cancels() {
        let mut p = Pointer::default();
        p.on(Input::Down(Some(2)), 0);
        p.on(Input::Move(Some(3)), 10);
        assert_eq!((p.look(2), p.look(3)), (Look::Normal, Look::Normal));
        assert_eq!(p.on(Input::Up(Some(3)), 20), None);
    }

    #[test]
    fn sliding_back_presses_again() {
        let mut p = Pointer::default();
        p.on(Input::Down(Some(2)), 0);
        p.on(Input::Move(None), 10);
        p.on(Input::Move(Some(2)), 20);
        assert_eq!(p.look(2), Look::Pressed);
    }

    #[test]
    fn a_double_click_counts_once() {
        let mut p = Pointer::default();
        assert_eq!((click(&mut p, 1, 0), click(&mut p, 1, 200), click(&mut p, 1, 700)), (Some(1), None, Some(1)));
    }

    #[test]
    fn two_apps_in_a_row_both_launch() {
        let mut p = Pointer::default();
        assert_eq!((click(&mut p, 1, 0), click(&mut p, 2, 200)), (Some(1), Some(2)));
    }

    #[test]
    fn the_clock_may_wrap() {
        let mut p = Pointer::default();
        assert_eq!((click(&mut p, 1, u32::MAX - 60), click(&mut p, 1, 100)), (Some(1), None));
    }

    #[test]
    fn losing_capture_launches_nothing() {
        let mut p = Pointer::default();
        p.on(Input::Down(Some(2)), 0);
        p.on(Input::Cancel, 10);
        assert_eq!(p.look(2), Look::Normal);
        assert_eq!(p.on(Input::Up(Some(2)), 20), None);
    }

    #[test]
    fn releasing_capture_after_a_click_keeps_the_hover() {
        // Windows reports the end of our own capture the same way as a stolen one.
        let mut p = Pointer::default();
        click(&mut p, 2, 0);
        p.on(Input::Cancel, 60);
        assert_eq!(p.look(2), Look::Hover);
    }

    #[test]
    fn leaving_clears_the_hover() {
        let mut p = Pointer::default();
        p.on(Input::Move(Some(1)), 0);
        assert_eq!(p.look(1), Look::Hover);
        p.on(Input::Leave, 10);
        assert_eq!(p.look(1), Look::Normal);
    }
}
