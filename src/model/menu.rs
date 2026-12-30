//! What a menu holds, and what keys and the mouse do in it.
use crate::model::apps::WindowId;

/// Longer lists scroll.
const MOST_ROWS: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Glyph {
    Plus,
    Pin,
    Close,
    Search,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    NewWindow,
    Pin,
    Unpin,
    CloseAll,
    /// Ends the program. Only offered while Windows says that it hangs.
    ForceClose,
    Show(WindowId),
    CloseOne(WindowId),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WindowState {
    Front,
    Open,
    Minimized,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    Item { text: String, glyph: Glyph, command: Command, warning: bool },
    Window { title: String, id: WindowId, state: WindowState },
    Line,
    Note(String),
}

impl Row {
    /// What a screen reader says.
    pub fn say(&self) -> String {
        match self {
            Row::Item { text, .. } | Row::Note(text) => text.clone(),
            Row::Window { title, state: WindowState::Front, .. } => format!("{title}, in front"),
            Row::Window { title, state: WindowState::Minimized, .. } => format!("{title}, minimized"),
            Row::Window { title, .. } => title.clone(),
            Row::Line => String::new(),
        }
    }

    fn command(&self) -> Option<Command> {
        match self {
            Row::Item { command, .. } => Some(*command),
            Row::Window { id, .. } => Some(Command::Show(*id)),
            Row::Line | Row::Note(_) => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    Up,
    Down,
    Home,
    End,
    Enter,
    Delete,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Menu {
    pub rows: Vec<Row>,
    /// The row under the mouse, or chosen with the keyboard.
    pub over: Option<usize>,
    /// The first row in view.
    pub first: usize,
    /// Another number for each menu that opens.
    pub serial: i32,
}

impl Menu {
    pub fn app(pinned: bool, windows: usize, hung: bool) -> Self {
        let item = |text: &str, glyph, command| Row::Item { text: text.into(), glyph, command, warning: false };
        let pin = match pinned {
            true => item("Unpin from the bar", Glyph::Pin, Command::Unpin),
            false => item("Pin to the bar", Glyph::Pin, Command::Pin),
        };
        let rows = match (hung, windows) {
            (true, _) => {
                let end = "Force close".into();
                let end = Row::Item { text: end, glyph: Glyph::Close, command: Command::ForceClose, warning: true };
                vec![Row::Note("Not responding".into()), pin, Row::Line, end]
            }
            (_, 0) => vec![item("Open", Glyph::Plus, Command::NewWindow), pin],
            (_, n) => {
                let close = if n == 1 { "Close window".into() } else { format!("Close all {n} windows") };
                let new = item("New window", Glyph::Plus, Command::NewWindow);
                vec![new, pin, Row::Line, item(&close, Glyph::Close, Command::CloseAll)]
            }
        };
        Self { rows, over: None, first: 0, serial: 0 }
    }

    /// The windows of one app, in the order given.
    pub fn list(app: &str, windows: Vec<(WindowId, String, WindowState)>) -> Self {
        let row = |(id, title, state): (WindowId, String, WindowState)| {
            let title = if title.trim().is_empty() { app.to_owned() } else { title };
            Row::Window { title, id, state }
        };
        Self { rows: windows.into_iter().map(row).collect(), over: None, first: 0, serial: 0 }
    }

    pub fn command(&self, row: usize) -> Option<Command> {
        self.rows.get(row)?.command()
    }

    /// Names a row for as long as it means the same thing: a window by its handle, a command by its menu and place.
    /// Handles are positive, so commands count down from -1.
    pub fn id_of(&self, row: usize) -> i32 {
        match self.rows.get(row) {
            Some(Row::Window { id, .. }) => id.0 as i32,
            _ => -1 - (self.serial % 1_000_000) * 100 - row as i32,
        }
    }

    pub fn row_of(&self, id: i32) -> Option<usize> {
        (0..self.rows.len()).find(|r| self.id_of(*r) == id)
    }

    /// How many rows are in view.
    pub fn shown(&self) -> usize {
        self.rows.len().min(MOST_ROWS)
    }

    pub fn key(&mut self, key: Key) -> Option<Command> {
        let can: Vec<usize> = (0..self.rows.len()).filter(|i| self.rows[*i].command().is_some()).collect();
        let at = self.over.and_then(|o| can.iter().position(|i| *i == o));
        let to = match (key, at) {
            (Key::Enter, _) => return self.rows[self.over?].command(),
            (Key::Delete, _) => match self.rows[self.over?] {
                Row::Window { id, .. } => return Some(Command::CloseOne(id)),
                _ => return None,
            },
            (Key::Home, _) | (Key::Down, None) => 0,
            (Key::End, _) | (Key::Up, None | Some(0)) => can.len().checked_sub(1)?,
            (Key::Down, Some(at)) => (at + 1) % can.len(),
            (Key::Up, Some(at)) => at - 1,
        };
        let row = *can.get(to)?;
        self.over = Some(row);
        self.first = self.first.clamp((row + 1).saturating_sub(MOST_ROWS), row);
        None
    }

    /// The mouse is on this row, or on none. Returns whether that changes anything.
    pub fn point(&mut self, row: Option<usize>) -> bool {
        let row = row.filter(|r| self.rows.get(*r).is_some_and(|r| r.command().is_some()));
        std::mem::replace(&mut self.over, row) != row
    }

    pub fn scroll(&mut self, rows: i32) {
        let last = (self.rows.len() - self.shown()) as i32;
        self.first = (self.first as i32).saturating_add(rows).clamp(0, last) as usize;
    }

    /// A window has closed. Returns whether it was listed.
    pub fn gone(&mut self, window: WindowId) -> bool {
        let Some(row) = self.rows.iter().position(|r| matches!(r, Row::Window { id, .. } if *id == window)) else {
            return false;
        };
        self.rows.remove(row);
        // Never let the mark slide onto a neighbour, or Enter would act on the wrong window.
        self.over = match self.over {
            Some(o) if o == row => None,
            Some(o) if o > row => Some(o - 1),
            other => other,
        };
        self.scroll(0);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(m: &Menu) -> Vec<String> {
        m.rows
            .iter()
            .map(|r| match r {
                Row::Item { text, .. } | Row::Note(text) => text.clone(),
                Row::Line => "-".into(),
                Row::Window { title, .. } => title.clone(),
            })
            .collect()
    }

    fn three() -> Menu {
        Menu::list(
            "Firefox",
            [
                (WindowId(1), "Release notes", WindowState::Front),
                (WindowId(2), "  ", WindowState::Open),
                (WindowId(3), "Inbox", WindowState::Minimized),
            ]
            .map(|(id, t, s)| (id, t.to_owned(), s))
            .into(),
        )
    }

    #[test]
    fn a_closed_app_can_be_opened_and_unpinned() {
        assert_eq!(texts(&Menu::app(true, 0, false)), ["Open", "Unpin from the bar"]);
    }

    #[test]
    fn a_running_app_can_also_be_closed() {
        assert_eq!(texts(&Menu::app(false, 1, false)), ["New window", "Pin to the bar", "-", "Close window"]);
        assert_eq!(texts(&Menu::app(true, 3, false)), ["New window", "Unpin from the bar", "-", "Close all 3 windows"]);
    }

    #[test]
    fn an_app_that_hangs_says_so_and_offers_what_helps() {
        let m = Menu::app(true, 1, true);
        assert_eq!(texts(&m), ["Not responding", "Unpin from the bar", "-", "Force close"]);
        assert!(matches!(m.rows[3], Row::Item { command: Command::ForceClose, warning: true, .. }));
        assert_eq!(m.over, None, "nothing dangerous is chosen for the person");
    }

    #[test]
    fn arrows_skip_what_cannot_be_chosen_and_wrap() {
        let mut m = Menu::app(true, 1, true); // note, item, line, item
        let mut at = |k| {
            assert_eq!(m.key(k), None);
            m.over
        };
        assert_eq!((at(Key::Down), at(Key::Down), at(Key::Down)), (Some(1), Some(3), Some(1)));
        assert_eq!((at(Key::Up), at(Key::Home), at(Key::End)), (Some(3), Some(1), Some(3)));
    }

    #[test]
    fn enter_chooses_only_what_is_marked() {
        let mut m = Menu::app(true, 0, false);
        assert_eq!(m.key(Key::Enter), None);
        m.key(Key::Down);
        assert_eq!(m.key(Key::Enter), Some(Command::NewWindow));
    }

    #[test]
    fn pointing_marks_rows_but_not_lines() {
        let mut m = Menu::app(false, 1, false);
        assert!(m.point(Some(1)) && m.over == Some(1));
        assert!(!m.point(Some(1)), "nothing new");
        assert!(m.point(Some(2)) && m.over.is_none());
        assert!(!m.point(None));
    }

    #[test]
    fn a_window_without_a_title_shows_the_name_of_its_app() {
        assert_eq!(texts(&three()), ["Release notes", "Firefox", "Inbox"]);
    }

    #[test]
    fn choosing_a_window_shows_it_and_delete_closes_it() {
        let mut m = three();
        m.point(Some(2));
        assert_eq!(m.key(Key::Enter), Some(Command::Show(WindowId(3))));
        assert_eq!(m.key(Key::Delete), Some(Command::CloseOne(WindowId(3))));
        assert_eq!(Menu::app(true, 1, false).key(Key::Delete), None);
    }

    #[test]
    fn a_window_that_closes_takes_its_row_along() {
        let mut m = three();
        m.point(Some(2));
        assert!(m.gone(WindowId(1)));
        assert_eq!((texts(&m), m.over), (vec!["Firefox".into(), "Inbox".into()], Some(1)));
        m.gone(WindowId(3));
        assert_eq!((m.over, m.key(Key::Enter)), (None, None), "Enter must not act on a neighbour");
        assert!(!m.gone(WindowId(9)));
    }

    #[test]
    fn a_command_has_another_id_in_every_menu() {
        let (mut a, mut b) = (Menu::app(true, 1, false), Menu::app(true, 1, false));
        (a.serial, b.serial) = (1, 2);
        assert!(a.id_of(3) != b.id_of(3) && a.row_of(a.id_of(3)) == Some(3));
        assert_eq!(b.row_of(a.id_of(3)), None, "an old answer must not act on another app");
        assert_eq!(three().id_of(0), 1, "a window is known by its handle");
    }

    #[test]
    fn at_most_ten_rows_show_and_the_chosen_one_stays_in_view() {
        let mut m = Menu::list("A", (0..25).map(|i| (WindowId(i), format!("{i}"), WindowState::Open)).collect());
        assert_eq!((m.first, m.shown()), (0, 10));
        m.key(Key::End);
        assert_eq!((m.first, m.over), (15, Some(24)));
        m.key(Key::Home);
        assert_eq!((m.first, m.over), (0, Some(0)));
        m.scroll(3);
        assert_eq!(m.first, 3);
        m.scroll(99);
        assert_eq!(m.first, 15);
        m.scroll(-99);
        assert_eq!(m.first, 0);
    }
}
