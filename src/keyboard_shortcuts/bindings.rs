//! Defaults, edited shortcuts, and the matching rules shared by the editor and file windows.
use gpui_kit::{Keystroke, Modifiers};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, sync::LazyLock};

pub(super) struct Entry {
    pub action: Shortcut,
    pub group: &'static str,
    pub label: &'static str,
    defaults: Vec<Chord>,
}

// Keep the persisted IDs, display order and factory shortcuts in one place.
macro_rules! shortcuts {
    ($($group:literal => { $($action:ident: $label:literal => [$($key:literal),*]),* $(,)? }),* $(,)?) => {
        #[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub(crate) enum Shortcut { $($($action,)*)* }

        pub(super) static ENTRIES: LazyLock<Vec<Entry>> = LazyLock::new(|| vec![
            $($(Entry { action: Shortcut::$action, group: $group, label: $label,
                defaults: vec![$(Chord::from(&Keystroke::parse($key).unwrap())),*] },)*)*
        ]);
    };
}

shortcuts! {
    "Windows and tabs" => {
        NewWindow: "New Window" => ["ctrl-n"],
        NewTab: "New Tab" => ["ctrl-t"],
        SwitchTab: "Switch Tabs" => ["ctrl-tab"],
        CloseTab: "Close Tab" => ["ctrl-w"],
        Split: "Split View" => ["f3"],
        FocusOther: "Focus Other View" => ["ctrl-f3"],
        Preferences: "Preferences" => ["ctrl-,"],
    },
    "Navigation" => {
        Search: "Search" => ["ctrl-f"],
        Location: "Edit Location" => ["ctrl-l"],
        Back: "Back" => ["alt-left"],
        Forward: "Forward" => ["alt-right"],
        Parent: "Parent Folder" => ["backspace"],
        Reload: "Reload" => ["ctrl-r", "f5"],
    },
    "View" => {
        Preview: "Quick Preview" => ["space"],
        Hidden: "Show Hidden Files" => ["ctrl-h"],
        ViewMode: "Cycle View Mode" => ["ctrl-shift-v"],
        Larger: "Increase Icon Size" => ["ctrl-+"],
        Smaller: "Decrease Icon Size" => ["ctrl--"],
        NormalSize: "Reset Icon Size" => ["ctrl-0"],
    },
    "Files and folders" => {
        Open: "Open" => ["enter"],
        NewFolder: "New Folder" => ["ctrl-shift-n"],
        Rename: "Rename" => ["f2"],
        BatchRename: "Batch Rename" => ["ctrl-f2"],
        SelectAll: "Select All" => ["ctrl-a"],
        Copy: "Copy" => ["ctrl-c"],
        Cut: "Cut" => ["ctrl-x"],
        Paste: "Paste" => ["ctrl-v"],
        Undo: "Undo" => ["ctrl-z"],
        Redo: "Redo" => ["ctrl-shift-z", "ctrl-y"],
        Trash: "Move to Trash" => ["delete"],
        Delete: "Delete Permanently" => ["shift-delete"],
        Properties: "Properties" => [],
        CopyPath: "Copy Path" => [],
        Terminal: "Open in Terminal" => [],
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Chord {
    modifiers: Modifiers,
    key: String,
}

// Treat the keypad and layout-specific zoom keys as the same binding, including
// during conflict checks. Borrow the event key on the hot dispatch path.
fn normalized(stroke: &Keystroke) -> (Modifiers, &str) {
    let mut m = stroke.modifiers;
    let mut key = stroke.key.as_str();
    if m.control && !m.alt && !m.platform && !m.function {
        key = match key {
            "+" | "=" | "equal" | "kp_add" | "add" => "+",
            "-" | "minus" | "kp_subtract" | "subtract" => "-",
            "0" | "kp_0" => "0",
            _ => return (m, key),
        };
        m.shift = false;
    }
    (m, key)
}

impl From<&Keystroke> for Chord {
    fn from(stroke: &Keystroke) -> Self {
        let (modifiers, key) = normalized(stroke);
        Self { modifiers, key: key.to_owned() }
    }
}

impl Chord {
    pub fn label(&self) -> String {
        let m = self.modifiers;
        let mut text = String::new();
        for (on, prefix) in [(m.control,"Ctrl+"), (m.alt,"Alt+"), (m.platform,"Super+"), (m.shift,"Shift+"), (m.function,"Fn+")] {
            if on {text.push_str(prefix);}
        }
        let mut chars = self.key.chars();
        if let Some(first) = chars.next() {text.extend(first.to_uppercase());}
        text.push_str(chars.as_str());
        text
    }

    fn validate(&self) -> Result<(), String> {
        if matches!(self.key.as_str(), "" | "escape" | "shift" | "control" | "ctrl" | "alt" | "super" | "meta") {
            return Err("Choose a key other than Escape or a modifier alone.".into());
        }
        if self.modifiers == Modifiers::default() && matches!(self.key.as_str(), "tab" | "up" | "down" | "left" | "right" | "home" | "end") {
            return Err("That key is reserved for navigation. Add a modifier.".into());
        }
        Ok(())
    }
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub(super) struct Bindings(BTreeMap<Shortcut, Option<Chord>>);

impl Bindings {
    pub fn keys<'a>(&'a self, entry: &'a Entry) -> &'a [Chord] {
        match self.0.get(&entry.action) {
            Some(key) => key.as_slice(),
            None => &entry.defaults,
        }
    }

    pub fn customized(&self, action: Shortcut) -> bool {self.0.contains_key(&action)}

    pub fn resolve(&self, stroke: &Keystroke) -> Option<Shortcut> {
        let (modifiers, key) = normalized(stroke);
        ENTRIES.iter().find(|entry| self.keys(entry).iter().any(|chord| chord.modifiers == modifiers && chord.key == key)).map(|entry| entry.action)
    }

    fn check(&self, action: Shortcut, keys: &[Chord]) -> Result<(), String> {
        for key in keys {
            key.validate()?;
            if let Some(other) = ENTRIES.iter().find(|other| other.action != action && self.keys(other).contains(key)) {
                return Err(format!("{} is assigned to {}. Clear it there first.", key.label(), other.label));
            }
        }
        Ok(())
    }

    pub fn assign(&mut self, action: Shortcut, key: Option<Chord>) -> Result<(), String> {
        self.check(action, key.as_slice())?;
        if action.entry().defaults.as_slice() == key.as_slice() {self.0.remove(&action);}
        else {self.0.insert(action, key);}
        Ok(())
    }

    pub fn reset(&mut self, action: Shortcut) -> Result<(), String> {
        self.check(action, &action.entry().defaults)?;
        self.0.remove(&action);
        Ok(())
    }

    pub fn load() -> Result<Self,String> {
        let path = crate::settings::preferences::path().with_file_name("shortcuts.json");
        let bytes = match fs::read(path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            result => result.map_err(|e| e.to_string())?,
        };
        let bindings: Self = serde_json::from_slice(&bytes).map_err(|e|e.to_string())?;
        for entry in ENTRIES.iter() { bindings.check(entry.action, bindings.keys(entry))?; }
        Ok(bindings)
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = crate::settings::preferences::path().with_file_name("shortcuts.json");
        let dir = path.parent().unwrap();
        fs::create_dir_all(dir)?;
        let file = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer_pretty(file.as_file(), self)?;
        file.persist(path)?;
        Ok(())
    }
}

impl Shortcut {
    pub(super) fn entry(self) -> &'static Entry { &ENTRIES[self as usize] }
}
