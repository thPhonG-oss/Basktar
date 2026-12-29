//! What a menu holds, and what keys and the mouse do in it.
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
