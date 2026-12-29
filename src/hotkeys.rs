use super::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ui::*;

mod dialog;
#[cfg(test)]
pub use dialog::check_resource;
pub use dialog::configure;

// IDs are persisted. Keep the command IDs and tool slots stable across releases.
const SECOND: u32 = 45;
pub const SELECT_ALL: u32 = 46;
const SECOND_REDO: u32 = 47;
const GLOBAL: [u32; 2] = [NEW, SECOND];
const CS: u32 = MOD_CONTROL | MOD_SHIFT;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chord {
    key: u16,
    mods: u32,
}

impl Chord {
    pub fn current(key: u16) -> Self {
        Self {
            key,
            mods: (pressed(VK_CONTROL) as u32 * MOD_CONTROL)
                | (pressed(VK_SHIFT) as u32 * MOD_SHIFT)
                | (pressed(VK_MENU) as u32 * MOD_ALT),
        }
    }
    fn title(self) -> String {
        let mut s = String::new();
        for (flag, text) in [
            (MOD_CONTROL, "Ctrl+"),
            (MOD_ALT, "Alt+"),
            (MOD_SHIFT, "Shift+"),
        ] {
            if self.mods & flag != 0 {
                s.push_str(text);
            }
        }
        s.push_str(&key_name(self.key));
        s
    }
    // Character entry, AltGr and native edit commands have priority inside text fields.
    pub fn in_text(self, cmd: u32) -> bool {
        self.mods & MOD_CONTROL != 0
            && self.mods & MOD_ALT == 0
            && matches!(
                cmd,
                COPY | NOTES
                    | SAVE
                    | SAVE_AS
                    | PRINT
                    | UPLOAD
                    | WITH_NOTES
                    | ONLY_PINS
                    | PAIR
                    | PROJECT
            )
            && !matches!(
                self.key,
                VK_A | VK_V | VK_X | VK_Z | VK_Y | VK_INSERT | VK_DELETE
            )
            && (self.key != VK_C || self.mods != MOD_CONTROL || cmd == COPY)
    }
}

const EXTRA_KEYS: &[(u16, &str)] = &[
    (VK_SNAPSHOT, "Print Screen"),
    (VK_INSERT, "Insert"),
    (VK_DELETE, "Del"),
    (VK_HOME, "Home"),
    (VK_END, "End"),
    (VK_PRIOR, "Page Up"),
    (VK_NEXT, "Page Down"),
    (VK_PAUSE, "Pause"),
    (VK_SCROLL, "Scroll Lock"),
    (VK_ADD, "Num +"),
    (VK_SUBTRACT, "Num -"),
    (VK_MULTIPLY, "Num *"),
    (VK_DIVIDE, "Num /"),
    (VK_DECIMAL, "Num ."),
    (VK_OEM_MINUS, "-"),
    (VK_OEM_PLUS, "="),
    (VK_OEM_1, ";"),
    (VK_OEM_2, "/"),
    (VK_OEM_3, "\u{60}"),
    (VK_OEM_4, "["),
    (VK_OEM_5, "\\"),
    (VK_OEM_6, "]"),
    (VK_OEM_7, "'"),
    (VK_OEM_COMMA, ","),
    (VK_OEM_PERIOD, "."),
];
fn keys() -> impl Iterator<Item = u16> {
    EXTRA_KEYS
        .iter()
        .take(1)
        .map(|p| p.0)
        .chain(VK_F1..=VK_F24)
        .chain(VK_A..=VK_Z)
        .chain(VK_0..=VK_9)
        .chain(VK_NUMPAD0..=VK_NUMPAD9)
        .chain(EXTRA_KEYS.iter().skip(1).map(|p| p.0))
}
fn key_name(k: u16) -> String {
    match k {
        VK_F1..=VK_F24 => format!("F{}", k - VK_F1 + 1),
        VK_NUMPAD0..=VK_NUMPAD9 => format!("Num {}", k - VK_NUMPAD0),
        VK_A..=VK_Z | VK_0..=VK_9 => (k as u8 as char).to_string(),
        _ => EXTRA_KEYS
            .iter()
            .find(|p| p.0 == k)
            .map_or("?", |p| p.1)
            .into(),
    }
}

// Zero denotes a command without a default shortcut.
const COMMANDS: &[(u32, &str, u16, u32)] = &[
    (NEW, "Снимок экрана", VK_SNAPSHOT, 0),
    (SECOND, "Снимок экрана (резерв)", VK_2, CS),
    (COPY, "Копировать снимок", VK_C, MOD_CONTROL),
    (NOTES, "Текст с координатами", VK_C, CS),
    (SAVE, "Сохранить PNG", VK_S, MOD_CONTROL),
    (SAVE_AS, "Сохранить как…", VK_S, CS),
    (UNDO, "Отменить", VK_Z, MOD_CONTROL),
    (REDO, "Повторить", VK_Y, MOD_CONTROL),
    (SECOND_REDO, "Повторить (резерв)", VK_Z, CS),
    (REMOVE, "Удалить отметку", VK_DELETE, 0),
    (SELECT_ALL, "Выделить весь экран", VK_A, MOD_CONTROL),
    (FIT, "Сбросить масштаб", VK_0, MOD_CONTROL),
    (SCALE, "Масштаб 100 %", VK_1, MOD_CONTROL),
    (OPEN, "Открыть файл", VK_O, MOD_CONTROL),
    (PASTE, "Открыть из буфера", VK_V, MOD_CONTROL),
    (CANCEL, "Закрыть редактор", VK_X, MOD_CONTROL),
    (PRINT, "Печать", VK_P, MOD_CONTROL),
    (UPLOAD, "Временная ссылка", VK_D, MOD_CONTROL),
    (PHOTOPEA, "Открыть Photopea", VK_E, MOD_CONTROL),
    (HELP, "Справка", VK_F1, 0),
    (LEGEND, "Текст в выносках", 0, 0),
    (WITH_NOTES, "Копировать со списком", 0, 0),
    (ONLY_PINS, "Копировать только с метками", 0, 0),
    (PAIR, "Сохранить PNG и Markdown", 0, 0),
    (PROJECT, "Сохранить проект", 0, 0),
    (SEARCH, "Поиск похожих в Google", 0, 0),
];
#[derive(Clone, Copy)]
struct Action {
    id: u32,
    name: &'static str,
    default: Option<Chord>,
}
fn actions() -> impl Iterator<Item = Action> {
    let commands = COMMANDS.iter().map(|&(id, name, key, mods)| Action {
        id,
        name,
        default: (key != 0).then_some(Chord { key, mods }),
    });
    let tools = TOOLS.iter().enumerate().map(|(i, &(_, key, name))| Action {
        id: TOOLS_START + i as u32,
        name,
        default: Some(Chord {
            key: key as u16,
            mods: 0,
        }),
    });
    commands
        .clone()
        .take(2)
        .chain(tools)
        .chain(commands.skip(2))
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Bindings(BTreeMap<u32, Option<Chord>>);
impl Bindings {
    fn chord(&self, action: Action) -> Option<Chord> {
        self.0.get(&action.id).copied().unwrap_or(action.default)
    }
    fn get(&self, id: u32) -> Option<Chord> {
        actions().find(|a| a.id == id).and_then(|a| self.chord(a))
    }
    fn assign(&mut self, action: Action, chord: Option<Chord>) {
        if action.default == chord {
            self.0.remove(&action.id);
        } else {
            self.0.insert(action.id, chord);
        }
    }
    pub fn command(&self, chord: Chord) -> Option<u32> {
        let id = actions()
            .skip(2)
            .find(|&a| self.chord(a) == Some(chord))?
            .id;
        Some(if id == SECOND_REDO { REDO } else { id })
    }
    pub fn label(&self, id: u32, text: &str, sep: &str) -> String {
        match self.get(id) {
            Some(c) => format!("{text}{sep}{}", c.title()),
            None => text.into(),
        }
    }
    pub fn hint(&self, id: u32) -> String {
        actions()
            .find(|a| a.id == id)
            .map_or_else(String::new, |a| self.label(id, a.name, "   "))
    }
    pub fn help(&self, active: &str) -> String {
        let mut msg = format!("Снимок — {active}. Доступен также левый клик в трее.\nCtrl + выделение — копия, Alt + выделение — сохранить.\nСтрелки — сдвиг, Shift + стрелки — размер рамки.\nКолесо — масштаб, средняя кнопка — сдвиг.\nТочку и поле можно двигать отдельно. Клик по полю — правка.\nEnter — готово, Shift + Enter — новая строка. Esc — отмена.\n");
        let mut count = 0;
        for action in actions().skip(2) {
            if let Some(c) = self.chord(action) {
                msg.push_str(if count % 2 == 0 { "\n" } else { "      " });
                msg.push_str(&format!("{} — {}", c.title(), action.name));
                count += 1;
            }
        }
        msg.push_str("\n\nИзменить сочетания можно в настройках Pinshot в трее.");
        msg
    }
    pub fn validate(&self) -> Res {
        for a in actions() {
            let Some(c) = self.chord(a) else { continue };
            if !keys().any(|k| k == c.key)
                || c.mods & !(CS | MOD_ALT) != 0
                || c.key == VK_F4 && c.mods & MOD_ALT != 0
                || c.key == VK_DELETE && c.mods & (MOD_CONTROL | MOD_ALT) == MOD_CONTROL | MOD_ALT
            {
                return Err(format!("«{}» — выберите другое сочетание.", a.name));
            }
            if GLOBAL.contains(&a.id) {
                if c.key == VK_F12 {
                    return Err("F12 зарезервирована Windows. Выберите другую клавишу.".into());
                }
                if c.mods & (MOD_CONTROL | MOD_ALT) == 0
                    && !matches!(c.key, VK_SNAPSHOT | VK_F1..=VK_F24 | VK_PAUSE | VK_SCROLL)
                {
                    return Err("Для снимка добавьте Ctrl или Alt либо выберите Print Screen или F-клавишу.".into());
                }
            }
            if let Some(other) = actions()
                .take_while(|b| b.id != a.id)
                .find(|&b| self.chord(b) == Some(c))
            {
                return Err(format!(
                    "{} назначено дважды — «{}» и «{}».",
                    c.title(),
                    other.name,
                    a.name
                ));
            }
        }
        Ok(())
    }
}
// Register the new combination before releasing any working one. A changed
// secondary shortcut, for example, must never cost us Print Screen.
#[derive(Clone, Default)]
pub struct Active(Vec<(i32, Chord)>);
impl Active {
    pub fn start(hwnd: HWND, bindings: &Bindings) -> Self {
        let mut active = Self::default();
        active
            .apply(hwnd, bindings, bindings, || Ok(()))
            .expect("best effort startup");
        active
    }
    pub fn primary(&self, bindings: &Bindings) -> bool {
        bindings.get(NEW).is_some_and(|c| self.has(c))
    }
    fn has(&self, c: Chord) -> bool {
        self.0.iter().any(|&(_, v)| v == c)
    }
    pub fn matches(&self, id: usize, l: isize) -> bool {
        self.0.iter().any(|&(slot, c)| {
            slot as usize == id
                && c.key == (l >> 16) as u16
                && c.mods == (l as u32 & (CS | MOD_ALT | MOD_WIN))
        })
    }
    pub fn summary(&self, bindings: &Bindings) -> String {
        GLOBAL
            .iter()
            .filter_map(|&id| bindings.get(id))
            .map(|c| {
                if self.has(c) {
                    c.title()
                } else {
                    format!("{} (недоступно)", c.title())
                }
            })
            .collect::<Vec<_>>()
            .join("  /  ")
    }
    pub fn title(&self) -> String {
        if self.0.is_empty() {
            return "Левый клик в трее".into();
        }
        self.0
            .iter()
            .map(|(_, c)| c.title())
            .collect::<Vec<_>>()
            .join("  /  ")
    }
    pub fn unregister(&self, hwnd: HWND) {
        for &(id, _) in &self.0 {
            unsafe {
                UnregisterHotKey(hwnd, id);
            }
        }
    }
    pub fn apply(
        &mut self,
        hwnd: HWND,
        old: &Bindings,
        new: &Bindings,
        save: impl FnOnce() -> Res,
    ) -> Res {
        self.transition(old, new, save, |id, chord| unsafe {
            match chord {
                Some(c) => RegisterHotKey(hwnd, id, c.mods | MOD_NOREPEAT, c.key as u32) != 0,
                None => UnregisterHotKey(hwnd, id) != 0,
            }
        })?;
        unsafe {
            if self.primary(new) {
                SetPropW(
                    hwnd,
                    wide(PRIMARY).as_ptr(),
                    std::ptr::dangling_mut::<c_void>(),
                );
            } else {
                RemovePropW(hwnd, wide(PRIMARY).as_ptr());
            }
        }
        Ok(())
    }
    fn transition(
        &mut self,
        old: &Bindings,
        new: &Bindings,
        save: impl FnOnce() -> Res,
        mut reserve: impl FnMut(i32, Option<Chord>) -> bool,
    ) -> Res {
        let mut next = Self::default();
        let mut staged = Self::default();
        let result = (|| {
            for action in GLOBAL {
                let Some(c) = new.get(action) else { continue };
                if let Some(&entry) = self.0.iter().find(|(_, key)| *key == c) {
                    next.0.push(entry);
                    continue;
                }
                let id = (1..=4)
                    .find(|i| !self.0.iter().chain(&staged.0).any(|(other, _)| other == i))
                    .unwrap();
                if !reserve(id, Some(c)) {
                    // A binding already unavailable on launch must not prevent
                    // editing the other preferences.
                    if old.get(action) == Some(c) {
                        continue;
                    }
                    return Err(format!("Windows не разрешила назначить {}. Возможно, сочетание уже занято. Выберите другое.",c.title()));
                }
                staged.0.push((id, c));
                next.0.push((id, c));
            }
            save()
        })();
        if let Err(e) = result {
            for (id, _) in staged.0 {
                reserve(id, None);
            }
            return Err(e);
        }
        for &(id, c) in &self.0 {
            if !next.has(c) {
                reserve(id, None);
            }
        }
        *self = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registration_conflict_rollback_swap_and_disable() {
        let old = Bindings::default();
        let mut keys = old.clone();
        let first = Chord {
            key: VK_F16,
            mods: CS,
        };
        let second = Chord {
            key: VK_F17,
            mods: CS,
        };
        keys.assign(actions().next().unwrap(), Some(first));
        keys.assign(actions().nth(1).unwrap(), Some(second));
        let mut active = Active::default();
        let occupied = Cell::new(true);
        let slots = RefCell::new(BTreeMap::new());
        let reserve = |id: i32, chord: Option<Chord>| {
            let mut slots = slots.borrow_mut();
            match chord {
                Some(c) => {
                    if (occupied.get() && c == second) || slots.values().any(|&v| v == c) {
                        return false;
                    }
                    assert_eq!(slots.insert(id, c), None);
                }
                None => {
                    assert!(slots.remove(&id).is_some());
                }
            }
            true
        };
        active.transition(&old, &old, || Ok(()), reserve).unwrap();
        let initial = slots.borrow().clone();
        assert_eq!(initial.len(), 2);
        assert!(active
            .transition(&old, &keys, || panic!("conflict must not save"), reserve)
            .is_err());
        assert_eq!(*slots.borrow(), initial);
        occupied.set(false);
        assert!(active
            .transition(&old, &keys, || Err("write failure".into()), reserve)
            .is_err());
        assert_eq!(*slots.borrow(), initial);
        active.transition(&old, &keys, || Ok(()), reserve).unwrap();
        assert!(active.primary(&keys));
        assert!(active.matches(
            active.0[0].0 as usize,
            ((first.key as isize) << 16) | CS as isize
        ));
        assert!(!active.matches(
            active.0[0].0 as usize,
            ((second.key as isize) << 16) | CS as isize
        ));
        let mut swapped = keys.clone();
        swapped.assign(actions().next().unwrap(), Some(second));
        swapped.assign(actions().nth(1).unwrap(), Some(first));
        active
            .transition(&keys, &swapped, || Ok(()), reserve)
            .unwrap();
        assert_eq!(active.0[0].1, second);
        let mut cleared = keys.clone();
        cleared.assign(actions().next().unwrap(), None);
        cleared.assign(actions().nth(1).unwrap(), None);
        active
            .transition(&swapped, &cleared, || Ok(()), reserve)
            .unwrap();
        assert!(slots.borrow().is_empty());
        assert!(active.0.is_empty());
    }
    #[test]
    fn defaults_and_overrides_roundtrip() {
        let mut prefs = settings::Preferences::default();
        let keys = &mut prefs.keys;
        keys.validate().unwrap();
        for a in actions() {
            if let Some(c) = keys.chord(a) {
                if !GLOBAL.contains(&a.id) {
                    assert_eq!(
                        keys.command(c),
                        Some(if a.id == SECOND_REDO { REDO } else { a.id })
                    );
                }
                assert!(keys.hint(a.id).contains(&c.title()));
            }
        }
        assert_eq!(keys.get(NEW).unwrap().title(), "Print Screen");
        assert_eq!(keys.get(SECOND).unwrap().title(), "Ctrl+Shift+2");
        keys.assign(actions().nth(1).unwrap(), None);
        keys.assign(
            actions().find(|a| a.id == COPY).unwrap(),
            Some(Chord {
                key: VK_F9,
                mods: MOD_ALT,
            }),
        );
        assert_eq!(
            keys.command(Chord {
                key: VK_C,
                mods: MOD_CONTROL
            }),
            None
        );
        assert_eq!(
            keys.command(Chord {
                key: VK_F9,
                mods: MOD_ALT
            }),
            Some(COPY)
        );
        assert!(keys.help("F10").contains("Alt+F9 — Копировать снимок"));
        assert_eq!(keys.hint(COPY), "Копировать снимок   Alt+F9");
        let json = serde_json::to_string(&prefs).unwrap();
        let back: settings::Preferences = serde_json::from_str(&json).unwrap();
        assert_eq!(back, prefs);
        assert_eq!(back.keys.get(SECOND), None);
    }
    #[test]
    fn reject_ambiguous_and_reserved_keys() {
        let mut bindings = Bindings::default();
        for (id, key, mods) in [
            (NEW, VK_Q, 0),
            (NEW, VK_F12, 0),
            (NEW, VK_S, MOD_CONTROL),
            (SECOND, VK_SNAPSHOT, 0),
            (COPY, VK_ESCAPE, 0),
            (SAVE, VK_F4, MOD_ALT),
            (COPY, VK_DELETE, MOD_ALT | MOD_CONTROL),
            (SAVE, VK_X, MOD_WIN),
            (COPY, VK_Z, CS),
            (SAVE, VK_A, 0),
        ] {
            let a = actions().find(|a| a.id == id).unwrap();
            bindings.assign(a, Some(Chord { key, mods }));
            assert!(bindings.validate().is_err(), "{id} {key} {mods}");
            bindings.assign(a, a.default);
        }
        assert_eq!(bindings, Bindings::default());
    }
    #[test]
    fn typing_and_altgr_have_priority() {
        for key in [VK_A, VK_C, VK_V, VK_X, VK_Z, VK_Y, VK_INSERT, VK_DELETE] {
            assert!(!Chord {
                key,
                mods: MOD_CONTROL
            }
            .in_text(SAVE));
        }
        for mods in [0, MOD_ALT, MOD_ALT | MOD_CONTROL, MOD_SHIFT] {
            assert!(!Chord { key: VK_S, mods }.in_text(SAVE));
        }
        assert!(Chord {
            key: VK_C,
            mods: MOD_CONTROL
        }
        .in_text(COPY));
        assert!(Chord {
            key: VK_C,
            mods: CS
        }
        .in_text(NOTES));
        assert!(Chord {
            key: VK_S,
            mods: MOD_CONTROL
        }
        .in_text(SAVE));
    }
}
