//! Settings › Appearance › Font: the font of the interface, one of those installed or the
//! app's own (`theme::SANS`). Only the desktop app's: kept in `font.json` in the data folder,
//! and in the backup (`settings_backup.rs`).

use gpui::App;
use std::cell::{Cell, RefCell};

/// The font picked, by its family's name (None: the app's own).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct FontPrefs {
    pub family: Option<String>,
}

// Windows are drawn on the main thread alone (and each test on its own).
thread_local! {
    static PICKED: RefCell<FontPrefs> = RefCell::default();
    /// What is drawn: the font picked, or the app's own while that one isn't installed.
    static DRAWN: Cell<&'static str> = const { Cell::new(crate::theme::SANS) };
    static FAMILIES: RefCell<Option<std::rc::Rc<Vec<String>>>> = const { RefCell::new(None) };
}

/// Fonts of pictures: the interface could not be read in them, nor this setting to go back.
const SYMBOLS: [&str; 12] = [
    "Apple Braille",
    "Apple Color Emoji",
    "Apple Symbols",
    "Bodoni Ornaments",
    "Marlett",
    "Noto Color Emoji",
    "Segoe Fluent Icons",
    "Segoe MDL2 Assets",
    "Symbol",
    "Webdings",
    "Wingdings",
    "Zapf Dingbats",
];

/// The font to draw the interface in.
pub fn family() -> &'static str {
    DRAWN.with(Cell::get)
}

/// The choice as it is now.
pub fn current() -> FontPrefs {
    PICKED.with(|picked| picked.borrow().clone())
}

/// Reads the saved choice as the app starts, after the bundled fonts are added.
pub fn init(cx: &App) {
    apply(load(), cx);
}

/// Draws the interface in `prefs`' font from the next frame, and remembers it.
pub fn set(prefs: FontPrefs, cx: &App) {
    apply(prefs.clone(), cx);
    save(prefs);
}

fn apply(prefs: FontPrefs, cx: &App) {
    let drawn = prefs
        .family
        .as_deref()
        // One that is gone from this computer, or picked on another, is drawn as the app's.
        .filter(|family| families(cx).iter().any(|f| f == family))
        .map_or(crate::theme::SANS, interned);
    DRAWN.with(|d| d.set(drawn));
    PICKED.with(|picked| *picked.borrow_mut() = prefs);
}

/// `family` for as long as the app runs, each kept once.
fn interned(family: &str) -> &'static str {
    thread_local! {
        static NAMES: RefCell<std::collections::HashSet<&'static str>> = RefCell::default();
    }
    NAMES.with(|names| {
        let mut names = names.borrow_mut();
        if let Some(name) = names.get(family) {
            return *name;
        }
        let name: &'static str = Box::leak(family.to_string().into_boxed_str());
        names.insert(name);
        name
    })
}

/// Whether `family` can be picked: not one the system keeps to itself, nor one of pictures.
fn offered(family: &str) -> bool {
    !family.is_empty()
        && !family.starts_with(['.', '@'])
        && !SYMBOLS.contains(&family)
        && !family.starts_with("Wingdings")
}

/// The fonts to pick from, by name: read once, as the setting is first shown
/// (or at launch, while one is picked).
pub fn families(cx: &App) -> std::rc::Rc<Vec<String>> {
    FAMILIES.with(|families| {
        families
            .borrow_mut()
            .get_or_insert_with(|| {
                let mut names = cx.text_system().all_font_names();
                names.retain(|name| offered(name));
                names.sort_by_key(|name| name.to_lowercase());
                names.dedup();
                names.into()
            })
            .clone()
    })
}

fn prefs_path() -> Option<std::path::PathBuf> {
    crate::folders::data_file("font.json")
}

fn load() -> FontPrefs {
    crate::window_frame::kept()
        .then(prefs_path)
        .flatten()
        .and_then(|path| std::fs::read(path).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Saves it off the main thread, written whole or not at all.
fn save(prefs: FontPrefs) {
    let Some(path) = prefs_path().filter(|_| crate::window_frame::kept()) else {
        return;
    };
    std::thread::spawn(move || {
        let written = serde_json::to_vec(&prefs)
            .map_err(std::io::Error::other)
            .and_then(|json| crate::folders::write_whole(&path, &json));
        if written.is_err() {
            eprintln!("nimbra: could not save the interface's font");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fonts_of_pictures_and_the_systems_own_are_not_offered() {
        for family in ["", ".SF NS", "@SimSun", "Wingdings 3", "Zapf Dingbats"] {
            assert!(!offered(family), "{family}");
        }
        assert!(offered("Helvetica Neue") && offered("Geist"));
    }

    #[test]
    fn a_name_is_kept_once() {
        assert!(std::ptr::eq(interned("Avenir"), interned("Avenir")));
    }
}
