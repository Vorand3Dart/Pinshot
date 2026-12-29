use super::*;
use windows_sys::Win32::UI::Controls::{CheckDlgButton, IsDlgButtonChecked, BST_CHECKED};

const RESOURCE: *const u16 = 203usize as *const u16;
const LIST: i32 = 230;
const RECORD: i32 = 231;
const MODIFIERS: [(i32, u32); 3] = [(232, MOD_CONTROL), (233, MOD_ALT), (234, MOD_SHIFT)];
const KEY: i32 = 235;
const STATUS: i32 = 236;
const CLEAR: i32 = 237;
const RESET: i32 = 238;
const RESET_ALL: i32 = 239;
const CAPTURED: u32 = WM_APP + 20;
const RECORD_ENDED: u32 = WM_APP + 21;

struct State<'a> {
    draft: Bindings,
    active: Active,
    nested: bool,
    submit: &'a mut dyn FnMut(&Bindings) -> Res,
}

pub fn configure(
    owner: HWND,
    draft: Bindings,
    active: Active,
    nested: bool,
    mut submit: impl FnMut(&Bindings) -> Res,
) -> Res {
    let mut state = State {
        draft,
        active,
        nested,
        submit: &mut submit,
    };
    let code = unsafe {
        DialogBoxParamW(
            GetModuleHandleW(null()),
            RESOURCE,
            owner,
            Some(dialog),
            std::ptr::from_mut(&mut state) as isize,
        )
    };
    if code == -1 {
        Err(os_error())
    } else {
        Ok(())
    }
}

unsafe fn status(hwnd: HWND, text: &str) {
    SetDlgItemTextW(hwnd, STATUS, wide(text).as_ptr());
}
unsafe fn combo(hwnd: HWND, chord: Option<Chord>) {
    let mods = chord.map_or(0, |c| c.mods);
    for (id, flag) in MODIFIERS {
        CheckDlgButton(hwnd, id, u32::from(mods & flag != 0));
    }
    let index = chord.and_then(|c| keys().position(|k| k == c.key));
    SendDlgItemMessageW(hwnd, KEY, CB_SETCURSEL, index.unwrap_or(usize::MAX), 0);
}
unsafe fn selection(hwnd: HWND) -> Option<Action> {
    let i = SendDlgItemMessageW(hwnd, LIST, LB_GETCURSEL, 0, 0);
    actions().nth(usize::try_from(i).ok()?)
}
impl State<'_> {
    unsafe fn describe(&self, hwnd: HWND) {
        let valid = self.draft.validate();
        EnableWindow(GetDlgItem(hwnd, IDOK), valid.is_ok() as i32);
        if let Err(e) = valid {
            status(hwnd, &e);
        } else if let Some(a) = selection(hwnd) {
            if GLOBAL.contains(&a.id) {
                let text = match self.draft.chord(a) {
                    Some(c) if self.active.has(c) => "Действует во всей Windows. Для Print Screen можно воспользоваться списком справа.",
                    Some(_) => "Действует во всей Windows. Доступность сочетания проверяется при сохранении.",
                    None => "Без сочетания снимок можно сделать левым кликом по значку Pinshot в трее.",
                };
                status(hwnd, text);
            } else {
                status(hwnd,"Действует только в редакторе. Дважды щёлкните по строке, чтобы записать сочетание.");
            }
        }
    }
    unsafe fn select(&self, hwnd: HWND) {
        combo(hwnd, selection(hwnd).and_then(|a| self.draft.chord(a)));
        self.describe(hwnd);
    }
    unsafe fn refresh(&self, hwnd: HWND) {
        let list = GetDlgItem(hwnd, LIST);
        let index = SendMessageW(list, LB_GETCURSEL, 0, 0).max(0);
        let first = SendMessageW(list, LB_GETTOPINDEX, 0, 0).max(0);
        SendMessageW(list, WM_SETREDRAW, 0, 0);
        SendMessageW(list, LB_RESETCONTENT, 0, 0);
        for a in actions() {
            let title = self.draft.chord(a).map_or_else(|| "—".into(), Chord::title);
            let line = wide(&format!("{}\t{}", a.name, title));
            SendMessageW(list, LB_ADDSTRING, 0, line.as_ptr() as isize);
        }
        SendMessageW(list, LB_SETCURSEL, index as usize, 0);
        SendMessageW(list, LB_SETTOPINDEX, first as usize, 0);
        SendMessageW(list, WM_SETREDRAW, 1, 0);
        InvalidateRect(list, null(), 1);
        self.select(hwnd);
    }
    unsafe fn change(&mut self, hwnd: HWND, chord: Option<Chord>) {
        if let Some(a) = selection(hwnd) {
            self.draft.assign(a, chord);
            self.refresh(hwnd);
        }
    }
}

// Only intercept messages for the focused recording button, never install
// a global keyboard hook. The dropdown also works for keys Windows consumes.
unsafe fn stop_recording(button: HWND) {
    RemoveWindowSubclass(button, Some(recorder), 1);
    SetWindowTextW(button, wide("Нажать клавиши…").as_ptr());
    SendMessageW(GetParent(button), RECORD_ENDED, 0, 0);
}
unsafe extern "system" fn recorder(
    button: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    let hwnd = GetParent(button);
    match msg {
        WM_GETDLGCODE if w != VK_TAB as usize => return DLGC_WANTALLKEYS as isize,
        WM_SYSKEYDOWN | WM_KEYDOWN | WM_KEYUP | WM_SYSKEYUP
            if matches!(msg, WM_SYSKEYDOWN | WM_KEYDOWN) || w as u16 == VK_SNAPSHOT =>
        {
            let k = w as u16;
            if k == VK_ESCAPE {
                stop_recording(button);
                SetFocus(GetDlgItem(hwnd, LIST));
            } else if keys().any(|v| v == k) && !pressed(VK_LWIN) && !pressed(VK_RWIN) {
                let chord = Chord::current(k);
                stop_recording(button);
                SendMessageW(hwnd, CAPTURED, w, chord.mods as isize);
                SetFocus(GetDlgItem(hwnd, LIST));
            } else if !matches!(k, VK_CONTROL | VK_SHIFT | VK_MENU) {
                status(
                    hwnd,
                    "Клавиша недоступна. Нажмите другое сочетание или Esc для отмены.",
                );
            }
            return 0;
        }
        WM_CHAR | WM_SYSCHAR => return 0,
        WM_KILLFOCUS => stop_recording(button),
        WM_NCDESTROY => {
            RemoveWindowSubclass(button, Some(recorder), 1);
        }
        _ => (),
    }
    DefSubclassProc(button, msg, w, l)
}
unsafe extern "system" fn dialog(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> isize {
    if msg == WM_INITDIALOG {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, l);
        let state = &*(l as *const State);
        if state.nested {
            SetDlgItemTextW(hwnd, IDOK, wide("Готово").as_ptr());
        }
        let tab = 163i32;
        SendDlgItemMessageW(
            hwnd,
            LIST,
            LB_SETTABSTOPS,
            1,
            std::ptr::from_ref(&tab) as isize,
        );
        for key in keys() {
            SendDlgItemMessageW(
                hwnd,
                KEY,
                CB_ADDSTRING,
                0,
                wide(&key_name(key)).as_ptr() as isize,
            );
        }
        state.refresh(hwnd);
        return 1;
    }
    if msg == WM_CLOSE {
        EndDialog(hwnd, 0);
        return 1;
    }
    if !matches!(msg, WM_COMMAND | CAPTURED | RECORD_ENDED) {
        return 0;
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut State;
    if ptr.is_null() {
        return 0;
    }
    if msg == RECORD_ENDED {
        (*ptr).describe(hwnd);
        return 1;
    }
    if msg == CAPTURED {
        (*ptr).change(
            hwnd,
            Some(Chord {
                key: w as u16,
                mods: l as u32,
            }),
        );
        return 1;
    }
    let id = (w & 0xffff) as i32;
    let signal = (w >> 16) as u32;
    match (id, signal) {
        (IDCANCEL, _) => {
            EndDialog(hwnd, 0);
        }
        (IDOK, _) => {
            let state = &mut *ptr;
            match state
                .draft
                .validate()
                .and_then(|_| (state.submit)(&state.draft))
            {
                Ok(()) => {
                    EndDialog(hwnd, 1);
                }
                Err(e) => status(hwnd, &e),
            }
        }
        (LIST, LBN_SELCHANGE) => (*ptr).select(hwnd),
        (RECORD, BN_CLICKED) | (LIST, LBN_DBLCLK) => {
            let button = GetDlgItem(hwnd, RECORD);
            SetFocus(button);
            if SetWindowSubclass(button, Some(recorder), 1, 0) != 0 {
                SetWindowTextW(button, wide("Жду нажатия…").as_ptr());
                status(hwnd,"Нажмите сочетание. Esc — отмена записи. Для Print Screen используйте список справа.");
            }
        }
        (KEY, CBN_SELCHANGE) | (232..=234, BN_CLICKED) => {
            let index = SendDlgItemMessageW(hwnd, KEY, CB_GETCURSEL, 0, 0);
            if let Ok(i) = usize::try_from(index) {
                if let Some(key) = keys().nth(i) {
                    let mut mods = 0;
                    for (id, flag) in MODIFIERS {
                        if IsDlgButtonChecked(hwnd, id) == BST_CHECKED {
                            mods |= flag;
                        }
                    }
                    (*ptr).change(hwnd, Some(Chord { key, mods }));
                }
            } else {
                status(hwnd, "Выберите клавишу в списке справа.");
            }
        }
        (CLEAR, BN_CLICKED) => (*ptr).change(hwnd, None),
        (RESET, BN_CLICKED) => {
            if let Some(a) = selection(hwnd) {
                (*ptr).change(hwnd, a.default);
            }
        }
        (RESET_ALL, BN_CLICKED) => {
            (*ptr).draft = Bindings::default();
            (*ptr).refresh(hwnd);
        }
        _ => return 0,
    }
    1
}
#[cfg(test)]
pub fn check_resource(owner: HWND) -> Bindings {
    unsafe {
        let mut state = State {
            draft: Bindings::default(),
            active: Active::default(),
            nested: false,
            submit: &mut |_| panic!("no registry writes"),
        };
        let h = CreateDialogParamW(
            GetModuleHandleW(null()),
            RESOURCE,
            owner,
            Some(dialog),
            std::ptr::from_mut(&mut state) as isize,
        );
        assert!(!h.is_null(), "hotkeys: {}", os_error());
        let notify = |id: i32, code: u32| {
            SendMessageW(h, WM_COMMAND, id as usize | ((code as usize) << 16), 0)
        };
        let select = |index: usize| {
            SendDlgItemMessageW(h, LIST, LB_SETCURSEL, index, 0);
            notify(LIST, LBN_SELCHANGE);
        };
        assert_eq!(
            SendDlgItemMessageW(h, LIST, LB_GETCOUNT, 0, 0),
            actions().count() as isize
        );
        assert_eq!(
            SendDlgItemMessageW(h, KEY, CB_GETCOUNT, 0, 0),
            keys().count() as isize
        );
        assert_eq!(selection(h).unwrap().id, NEW);
        assert_eq!(
            GetWindowLongW(GetDlgItem(h, LIST), GWL_STYLE) as u32 & LBS_SORT as u32,
            0
        );
        notify(RECORD, 0);
        SendMessageW(GetDlgItem(h, RECORD), WM_KEYDOWN, VK_ESCAPE as usize, 0);
        assert_eq!(state.draft, Bindings::default());
        notify(RECORD, 0);
        crate::tests::MODIFIERS.set(vec![VK_CONTROL, VK_MENU]);
        SendMessageW(GetDlgItem(h, RECORD), WM_SYSKEYDOWN, VK_K as usize, 0);
        crate::tests::MODIFIERS.set(vec![]);
        assert_eq!(state.draft.get(NEW).unwrap().title(), "Ctrl+Alt+K");
        notify(CLEAR, 0);
        assert!(state.draft.get(NEW).is_none());
        notify(RESET, 0);
        assert_eq!(state.draft, Bindings::default());
        select(1);
        assert_eq!(IsDlgButtonChecked(h, 232), BST_CHECKED);
        assert_eq!(IsDlgButtonChecked(h, 234), BST_CHECKED);
        let idx = keys().position(|k| k == VK_F8).unwrap();
        SendDlgItemMessageW(h, KEY, CB_SETCURSEL, idx, 0);
        notify(KEY, CBN_SELCHANGE);
        assert_eq!(state.draft.get(SECOND).unwrap().title(), "Ctrl+Shift+F8");
        notify(RESET_ALL, 0);
        assert_eq!(state.draft, Bindings::default());
        select(3);
        notify(RECORD, 0);
        SendMessageW(GetDlgItem(h, RECORD), WM_KEYDOWN, VK_A as usize, 0);
        assert_eq!(IsWindowEnabled(GetDlgItem(h, IDOK)), 0);
        notify(LIST, LBN_DBLCLK);
        SendMessageW(GetDlgItem(h, RECORD), WM_KEYDOWN, VK_Q as usize, 0);
        assert_ne!(IsWindowEnabled(GetDlgItem(h, IDOK)), 0);
        assert_eq!(state.draft.get(TOOLS_START + 1).unwrap().title(), "Q");
        assert_ne!(DestroyWindow(h), 0);
        state.draft
    }
}
