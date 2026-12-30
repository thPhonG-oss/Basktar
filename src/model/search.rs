//! Which apps a few letters mean.
use std::collections::HashMap;

/// As many as the launcher shows: two rows of six.
pub const MOST: usize = 12;
pub const COLUMNS: usize = 6;
const REMEMBERED: usize = 30;

/// An installed app.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// Its application ID, as in `shell:AppsFolder\`.
    pub id: String,
    pub name: String,
    /// Its program file, unless it is started with arguments: other apps may then run in the same program.
    pub target: Option<String>,
}

impl Entry {
    /// What its windows may be known by, surest first.
    pub fn identities(&self) -> impl Iterator<Item = &String> {
        [Some(&self.id), self.target.as_ref()].into_iter().flatten()
    }
}

/// Letters with accents, by the letter they are typed as without.
const PLAIN: [(char, &str); 15] = [
    ('a', "àáâãäåāăąǎạảấầẩẫậắằẳẵặ"),
    ('c', "çćĉċč"),
    ('d', "ďđð"),
    ('e', "èéêëēĕėęěẹẻẽếềểễệ"),
    ('g', "ĝğġģ"),
    ('i', "ìíîïĩīĭįıỉị"),
    ('l', "ĺļľŀł"),
    ('n', "ñńņňŉ"),
    ('o', "òóôõöøōŏőơọỏốồổỗộớờởỡợ"),
    ('r', "ŕŗř"),
    ('s', "śŝşš"),
    ('t', "ţťŧ"),
    ('u', "ùúûüũūŭůűųưụủứừửữự"),
    ('y', "ýÿŷỳỵỷỹ"),
    ('z', "źżž"),
];

/// Lower case and without accents, so that "ghi chu" finds "Ghi chú".
pub fn fold(text: &str) -> String {
    let plain = |c: char| PLAIN.iter().find(|(_, with)| with.contains(c)).map_or(c, |(p, _)| *p);
    let is_mark = |c: &char| ('\u{300}'..='\u{36F}').contains(c);
    text.chars().flat_map(char::to_lowercase).filter(|c| !is_mark(c)).map(plain).collect()
}

/// The installed apps, ready to be searched.
pub struct Search {
    entries: Vec<Entry>,
    /// Folded names, in the same order.
    names: Vec<String>,
    /// Place among the last used, by entry. The last one is 0.
    recent: HashMap<usize, usize>,
}

/// How well a name matches. Smaller is better.
fn rank(name: &str, word: &str) -> Option<u8> {
    let words = || name.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty());
    if name == word {
        Some(0)
    } else if words().any(|w| w.starts_with(word)) {
        Some(1)
    } else if words().filter_map(|w| w.chars().next()).collect::<String>().starts_with(word) {
        Some(2)
    } else {
        name.contains(word).then_some(3)
    }
}

impl Search {
    /// `recent` holds IDs, last used first.
    pub fn new(entries: Vec<Entry>, recent: Vec<String>) -> Self {
        let names = entries.iter().map(|e| fold(&e.name)).collect();
        let place: HashMap<String, usize> = recent.iter().enumerate().map(|(i, id)| (id.to_lowercase(), i)).collect();
        let recent = entries.iter().enumerate().filter_map(|(i, e)| Some((i, *place.get(&e.id.to_lowercase())?)));
        Self { recent: recent.collect(), names, entries }
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The best matches, as places in `entries`. Without text, what was used last and then the alphabet.
    pub fn find(&self, text: &str) -> Vec<usize> {
        let text = fold(text);
        let words: Vec<&str> = text.split_whitespace().collect();
        let last_used = |i: usize| self.recent.get(&i).copied().unwrap_or(usize::MAX);
        let mut found: Vec<(u8, usize)> = (0..self.entries.len())
            .filter_map(|i| {
                let name = &self.names[i];
                if *name == text.trim() {
                    return Some((0, i));
                }
                // Every word has to be there, and the weakest match counts.
                words.iter().try_fold(0, |worst, w| Some(rank(name, w)?.max(worst))).map(|r| (r.max(1), i))
            })
            .collect();
        found.sort_by_cached_key(|(r, i)| {
            let length = if words.is_empty() { 0 } else { self.names[*i].chars().count() };
            (*r, last_used(*i), length, self.names[*i].clone())
        });
        found.into_iter().map(|(_, i)| i).take(MOST).collect()
    }
}

/// Puts an app at the front of the last used.
pub fn remember(recent: &mut Vec<String>, id: &str) {
    recent.retain(|r| !r.eq_ignore_ascii_case(id));
    recent.insert(0, id.to_owned());
    recent.truncate(REMEMBERED);
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Left,
    Right,
    Up,
    Down,
}

/// Moves over a grid of `count` results. Sideways it goes around, up and down it stops at the edge.
pub fn walk(at: usize, step: Step, count: usize) -> usize {
    let Some(last) = count.checked_sub(1) else { return 0 };
    match step {
        Step::Left => at.checked_sub(1).unwrap_or(last),
        Step::Right => {
            if at >= last {
                0
            } else {
                at + 1
            }
        }
        Step::Up => at.checked_sub(COLUMNS).unwrap_or(at),
        Step::Down if at / COLUMNS == last / COLUMNS => at,
        Step::Down => (at + COLUMNS).min(last),
    }
}

/// Which result to choose once the list of apps has been renewed: the same app if it is still found, or the first.
pub fn follow(entries: &[Entry], found: &[usize], chosen: Option<&str>) -> usize {
    found.iter().position(|i| Some(entries[*i].id.as_str()) == chosen).unwrap_or(0)
}

/// Which end of a selection moves. Windows does not say, but the other end is where it was.
/// `was` holds the two ends and the caret before.
pub fn caret(was: (usize, usize, usize), now: (usize, usize)) -> usize {
    let still = if was.2 == was.0 { was.1 } else { was.0 };
    if now.1 == still { now.0 } else { now.1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    const APPS: [&str; 12] = [
        "Visual Studio Code",
        "Firefox",
        "File Explorer",
        "Ghi chú nhanh",
        "Notepad",
        "Terminal",
        "Remote Desktop",
        "Settings",
        "Đo tốc độ",
        "Code",
        "Media Player",
        "Barcode Reader",
    ];

    fn search(recent: &[&str]) -> Search {
        let entries = APPS.iter().map(|n| Entry { id: format!("id {n}"), name: n.to_string(), target: None }).collect();
        Search::new(entries, recent.iter().map(|n| format!("ID {n}")).collect())
    }

    fn names(s: &Search, text: &str) -> Vec<String> {
        s.find(text).into_iter().map(|i| s.entries()[i].name.clone()).collect()
    }

    #[test]
    fn accents_and_case_do_not_matter() {
        assert_eq!(fold("Ghi CHÚ Đặng Ưỡn ỳ Ångström ñ"), "ghi chu dang uon y angstrom n");
        let s = search(&[]);
        for text in ["ghi chu", "GHI CHÚ", "ghi chú"] {
            assert_eq!(names(&s, text), ["Ghi chú nhanh"], "{text}");
        }
        assert_eq!(names(&s, "do toc"), ["Đo tốc độ"]);
        // Typed letter by letter as decomposed text, as some input methods send it.
        assert_eq!(names(&s, "chu\u{301}"), ["Ghi chú nhanh"]);
    }

    #[test]
    fn better_matches_come_first() {
        // The whole name, then a word that starts with it, then one that merely contains it.
        assert_eq!(names(&search(&[]), "code"), ["Code", "Visual Studio Code", "Barcode Reader"]);
    }

    #[test]
    fn initials_work() {
        assert_eq!(names(&search(&[]), "vsc"), ["Visual Studio Code"]);
        assert_eq!(names(&search(&[]), "fe")[0], "File Explorer");
    }

    #[test]
    fn every_word_has_to_match() {
        assert_eq!(names(&search(&[]), "stu vis"), ["Visual Studio Code"]);
        assert!(names(&search(&[]), "stu fire").is_empty());
    }

    #[test]
    fn what_was_used_lately_wins_among_equals() {
        assert_eq!(names(&search(&[]), "f"), ["Firefox", "File Explorer"]);
        assert_eq!(names(&search(&["File Explorer"]), "f"), ["File Explorer", "Firefox"]);
        assert_eq!(names(&search(&["Barcode Reader"]), "code")[0], "Code", "but not against a better match");
    }

    #[test]
    fn without_text_the_last_used_come_first_and_the_alphabet_fills_up() {
        let s = search(&["Terminal", "gone", "Notepad"]);
        let n = names(&s, "  ");
        assert_eq!(n[..4], ["Terminal", "Notepad", "Barcode Reader", "Code"]);
        assert_eq!(n.len(), 12);
        assert_eq!(n.last().unwrap(), "Visual Studio Code");
    }

    #[test]
    fn at_most_twelve() {
        let many = (0..50).map(|i| Entry { id: i.to_string(), name: format!("App {i}"), target: None }).collect();
        assert_eq!(Search::new(many, vec![]).find("app").len(), 12);
    }

    #[test]
    fn the_grid_is_walked_with_arrows() {
        let at = |from, step, n| walk(from, step, n);
        assert_eq!((at(0, Step::Right, 12), at(0, Step::Left, 12), at(11, Step::Right, 12)), (1, 11, 0));
        assert_eq!((at(2, Step::Down, 12), at(8, Step::Up, 12)), (8, 2));
        assert_eq!((at(8, Step::Down, 12), at(2, Step::Up, 12)), (8, 2), "nothing beyond the edge");
        assert_eq!(at(4, Step::Down, 8), 7, "the last one, if the row below is short");
        assert_eq!(at(0, Step::Down, 0), 0);
    }

    #[test]
    fn recent_apps_are_kept_once_and_not_for_ever() {
        let mut r: Vec<String> = (0..30).map(|i| i.to_string()).collect();
        remember(&mut r, "X");
        assert_eq!((r.len(), r[0].as_str(), r[29].as_str()), (30, "X", "28"));
        remember(&mut r, "5");
        assert_eq!((r.len(), r[0].as_str(), r.iter().filter(|i| *i == "5").count()), (30, "5", 1));
    }

    #[test]
    fn the_choice_stays_on_its_app_when_the_list_is_renewed() {
        let entries = |names: &[&str]| -> Vec<Entry> {
            names.iter().map(|n| Entry { id: n.to_string(), name: n.to_string(), target: None }).collect()
        };
        let new = entries(&["A new one", "Access", "Camera"]);
        assert_eq!(follow(&new, &[0, 1, 2], Some("Camera")), 2);
        assert_eq!(follow(&new, &[0, 1, 2], Some("Removed")), 0);
        assert_eq!(follow(&new, &[], Some("Camera")), 0);
        assert_eq!(follow(&new, &[0], None), 0);
    }

    #[test]
    fn the_caret_is_the_end_that_moves() {
        assert_eq!(caret((5, 5, 5), (6, 6)), 6, "typing");
        assert_eq!(caret((5, 5, 5), (4, 5)), 4, "Shift + Left");
        assert_eq!(caret((4, 5, 4), (0, 5)), 0, "then Shift + Home");
        assert_eq!(caret((0, 5, 0), (5, 8)), 8, "then Shift + End, across the start");
        assert_eq!(caret((5, 5, 5), (0, 9)), 9, "Ctrl + A");
        assert_eq!(caret((0, 9, 9), (9, 9)), 9, "Right");
    }
}
