//! Where the keyboard is on the bar, and what a key press means there.
use crate::model::apps::KeyId;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Press {
    Left,
    Right,
    Home,
    End,
    Enter,
    /// Shift + Enter.
    Extra,
    /// The menu key, or Shift + F10.
    Menu,
    /// Opens upwards, as the menu does.
    Up,
    Escape,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Do {
    Click(KeyId),
    NewWindow(KeyId),
    Menu(KeyId),
    Leave,
}

/// The key that has the keyboard, or none while the bar does not.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Focus {
    on: Option<(usize, KeyId)>,
}

impl Focus {
    /// Starts on the app in front, or on the first key. Returns whether there is any key to start on.
    pub fn enter(&mut self, keys: &[KeyId], active: Option<usize>) -> bool {
        let at = active.filter(|a| *a < keys.len()).unwrap_or(0);
        self.on = keys.get(at).map(|k| (at, *k));
        self.on.is_some()
    }

    pub fn leave(&mut self) {
        self.on = None;
    }

    pub fn at(&self) -> Option<usize> {
        self.on.map(|(at, _)| at)
    }

    pub fn press(&mut self, keys: &[KeyId], press: Press) -> Option<Do> {
        let (at, key) = self.on?;
        let last = keys.len().checked_sub(1)?;
        let to = match press {
            Press::Enter => return Some(Do::Click(key)),
            Press::Extra => return Some(Do::NewWindow(key)),
            Press::Menu | Press::Up => return Some(Do::Menu(key)),
            Press::Escape => return Some(Do::Leave),
            Press::Left => at.checked_sub(1).unwrap_or(last),
            Press::Right => (at + 1) % keys.len(),
            Press::Home => 0,
            Press::End => last,
        };
        self.on = keys.get(to).map(|k| (to, *k));
        None
    }

    /// The row has changed. Stays with the app, or takes the nearest key if that is gone.
    pub fn follow(&mut self, keys: &[KeyId]) {
        let Some((at, key)) = self.on else { return };
        let to = keys.iter().position(|k| *k == key).unwrap_or(at.min(keys.len().saturating_sub(1)));
        self.on = keys.get(to).map(|k| (to, *k));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config::Pin, model::apps::Apps};

    fn ids(n: usize) -> Vec<KeyId> {
        let pins: Vec<Pin> = (0..n).map(|i| Pin { name: String::new(), path: i.to_string() }).collect();
        Apps::new(&pins, &[]).keys().map(|k| k.id).collect()
    }

    #[test]
    fn starts_on_the_app_in_front() {
        let (k, mut f) = (ids(4), Focus::default());
        assert!(f.enter(&k, Some(2)) && f.at() == Some(2));
        assert!(f.enter(&k, None) && f.at() == Some(0));
        assert!(f.enter(&k, Some(9)) && f.at() == Some(0));
        assert!(!f.enter(&[], None) && f.at().is_none());
    }

    #[test]
    fn arrows_go_around() {
        let (k, mut f) = (ids(3), Focus::default());
        f.enter(&k, None);
        let mut at = |p| {
            assert_eq!(f.press(&k, p), None);
            f.at().unwrap()
        };
        assert_eq!(
            [at(Press::Left), at(Press::Right), at(Press::Right), at(Press::End), at(Press::Home)],
            [2, 0, 1, 2, 0]
        );
    }

    #[test]
    fn keys_do_what_the_mouse_does() {
        let (k, mut f) = (ids(3), Focus::default());
        assert_eq!(f.press(&k, Press::Enter), None, "not while the bar does not have the keyboard");
        f.enter(&k, Some(1));
        assert_eq!(f.press(&k, Press::Enter), Some(Do::Click(k[1])));
        assert_eq!(f.press(&k, Press::Extra), Some(Do::NewWindow(k[1])));
        assert_eq!((f.press(&k, Press::Menu), f.press(&k, Press::Up)), (Some(Do::Menu(k[1])), Some(Do::Menu(k[1]))));
        assert_eq!(f.press(&k, Press::Escape), Some(Do::Leave));
    }

    #[test]
    fn stays_with_its_app_when_the_row_changes() {
        let (k, mut f) = (ids(4), Focus::default());
        f.enter(&k, Some(2));
        f.follow(&[k[2], k[0]]);
        assert_eq!(f.at(), Some(0));
        f.follow(&[k[0], k[1]]);
        assert_eq!((f.at(), f.press(&k, Press::Enter)), (Some(0), Some(Do::Click(k[0]))), "the nearest one");
        f.follow(&[]);
        assert_eq!(f.at(), None);
    }
}
