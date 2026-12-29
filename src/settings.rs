use super::*;
use serde::{Deserialize, Serialize};
use std::os::windows::ffi::OsStringExt;
use windows_sys::Win32::{
    Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS},
    System::{
        Com::{CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED},
        Registry::*,
    },
    UI::Controls::{CheckDlgButton, IsDlgButtonChecked, BST_CHECKED},
};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const PREFS: &str = r"Software\Pinshot";
const DIALOG: usize = 202;
const STARTUP: i32 = 212;
const WELCOME: i32 = 213;
const INLINE: i32 = 214;
const PAN: i32 = 215;
const PATH: i32 = 216;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub folder: Option<PathBuf>,
    pub keys: hotkeys::Bindings,
    pub inline: bool,
    pub auto_pan: bool,
    pub welcome: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            folder: None,
            keys: hotkeys::Bindings::default(),
            inline: true,
            auto_pan: true,
            welcome: true,
        }
    }
}
impl Preferences {
    pub fn load() -> Self {
        if cfg!(test) {
            return Self::default();
        }
        let mut prefs: Self = read(PREFS, "Settings")
            .ok()
            .flatten()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default();
        if prefs.keys.validate().is_err() {
            prefs.keys = hotkeys::Bindings::default();
        }
        prefs
    }
}

fn reg_error(code: u32) -> String {
    std::io::Error::from_raw_os_error(code as i32).to_string()
}
fn read(key: &str, name: &str) -> Result<Option<String>, String> {
    let (k, n) = (wide(key), wide(name));
    let mut len = 0;
    unsafe {
        let status = RegGetValueW(
            HKEY_CURRENT_USER,
            k.as_ptr(),
            n.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            null_mut(),
            &mut len,
        );
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if status != ERROR_SUCCESS {
            return Err(reg_error(status));
        }
        if len > 131072 {
            return Err("Слишком длинная запись настроек".into());
        }
        let mut buf = vec![0u16; (len as usize).div_ceil(2)];
        let status = RegGetValueW(
            HKEY_CURRENT_USER,
            k.as_ptr(),
            n.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            buf.as_mut_ptr().cast(),
            &mut len,
        );
        if status != ERROR_SUCCESS {
            return Err(reg_error(status));
        }
        let end = buf.iter().position(|v| *v == 0).unwrap_or(buf.len());
        Ok(Some(String::from_utf16_lossy(&buf[..end])))
    }
}
fn write(key: &str, name: &str, value: Option<&str>) -> Res {
    let (k, n) = (wide(key), wide(name));
    let status = unsafe {
        if let Some(s) = value {
            let data = wide(s);
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                k.as_ptr(),
                n.as_ptr(),
                REG_SZ,
                data.as_ptr().cast(),
                (data.len() * 2) as u32,
            )
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, k.as_ptr(), n.as_ptr())
        }
    };
    if status == ERROR_SUCCESS || (value.is_none() && status == ERROR_FILE_NOT_FOUND) {
        Ok(())
    } else {
        Err(reg_error(status))
    }
}
fn startup_command(exe: &std::path::Path) -> String {
    format!("\"{}\" --tray", exe.display())
}
// An uninstall must leave a different installation's startup command alone.
pub fn remove_own_startup() -> Res {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    if read(RUN, "Pinshot")?.is_some_and(|cmd| cmd.eq_ignore_ascii_case(&startup_command(&exe))) {
        write(RUN, "Pinshot", None)?;
    }
    Ok(())
}

struct Dialog {
    prefs: Preferences,
    saved: hotkeys::Bindings,
    active: hotkeys::Active,
    owner: HWND,
    startup: Option<String>,
}
impl Dialog {
    fn save(&mut self, checked: bool) -> Res {
        let Dialog {
            prefs,
            saved,
            active,
            owner,
            startup,
        } = self;
        active.apply(*owner, saved, &prefs.keys, || {
            Self::persist(prefs, startup, checked)
        })
    }
    fn persist(prefs: &Preferences, startup: &Option<String>, checked: bool) -> Res {
        let json = serde_json::to_string(prefs).map_err(|e| e.to_string())?;
        let old = read(PREFS, "Settings")?;
        write(PREFS, "Settings", Some(&json))?;
        if checked != startup.is_some() {
            let result = (|| {
                if read(RUN, "Pinshot")? != *startup {
                    return Err("Автозапуск изменился. Откройте настройки ещё раз.".into());
                }
                let exe = std::env::current_exe().map_err(|e| e.to_string())?;
                let cmd = startup_command(&exe);
                write(RUN, "Pinshot", checked.then_some(cmd.as_str()))
            })();
            if result.is_err() {
                write(PREFS, "Settings", old.as_deref())?;
            }
            result?;
        }
        Ok(())
    }
}

unsafe fn folder_picker(hwnd: HWND) -> Option<PathBuf> {
    let title = wide("Папка для снимков Pinshot");
    let info = BROWSEINFOW {
        hwndOwner: hwnd,
        lpszTitle: title.as_ptr(),
        ulFlags: BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE,
        ..Default::default()
    };
    let pidl = SHBrowseForFolderW(&info);
    if pidl.is_null() {
        return None;
    }
    let mut buf = [0u16; 260];
    let ok = SHGetPathFromIDListW(pidl, buf.as_mut_ptr());
    CoTaskMemFree(pidl.cast());
    if ok == 0 {
        return None;
    }
    let n = buf.iter().position(|v| *v == 0)?;
    Some(std::ffi::OsString::from_wide(&buf[..n]).into())
}
unsafe fn show_path(hwnd: HWND, prefs: &Preferences) {
    let path = prefs.folder.clone().unwrap_or_else(files::folder);
    SetDlgItemTextW(hwnd, PATH, wide(&path.to_string_lossy()).as_ptr());
}

unsafe extern "system" fn dialog(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> isize {
    if msg == WM_INITDIALOG {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, l);
        let state = &*(l as *const Dialog);
        SetDlgItemTextW(
            hwnd,
            210,
            wide(concat!("Pinshot   ", env!("CARGO_PKG_VERSION"))).as_ptr(),
        );
        let summary = state.active.summary(&state.saved);
        let summary = if summary.is_empty() {
            state.active.title()
        } else {
            summary
        };
        SetDlgItemTextW(hwnd, 211, wide(&summary).as_ptr());
        for (id, value) in [
            (STARTUP, state.startup.is_some()),
            (WELCOME, state.prefs.welcome),
            (INLINE, state.prefs.inline),
            (PAN, state.prefs.auto_pan),
        ] {
            CheckDlgButton(hwnd, id, value as u32);
        }
        show_path(hwnd, &state.prefs);
        return 1;
    }
    if msg == WM_CLOSE {
        EndDialog(hwnd, 0);
        return 1;
    }
    if msg != WM_COMMAND {
        return 0;
    }
    let state = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Dialog;
    if state.is_null() {
        return 0;
    }
    let id = (w & 0xffff) as i32;
    match id {
        IDCANCEL => {
            EndDialog(hwnd, 0);
        }
        IDOK => {
            let checked = |id| IsDlgButtonChecked(hwnd, id) == BST_CHECKED;
            (*state).prefs.inline = checked(INLINE);
            (*state).prefs.auto_pan = checked(PAN);
            (*state).prefs.welcome = checked(WELCOME);
            let startup = checked(STARTUP);
            if let Err(e) = (*state).save(startup) {
                error(hwnd, &e);
            } else {
                EndDialog(hwnd, 1);
            }
        }
        217 | 218 => {
            if id == 218 {
                (*state).prefs.folder = None;
            } else if let Some(path) = folder_picker(hwnd) {
                (*state).prefs.folder = Some(path);
            }
            show_path(hwnd, &(*state).prefs);
        }
        220 => {
            let s = &mut *state;
            let result =
                hotkeys::configure(hwnd, s.prefs.keys.clone(), s.active.clone(), true, |keys| {
                    s.prefs.keys = keys.clone();
                    SetDlgItemTextW(
                        hwnd,
                        211,
                        wide("Клавиши изменены. Нажмите «Сохранить».").as_ptr(),
                    );
                    Ok(())
                });
            if let Err(e) = result {
                error(hwnd, &e);
            }
        }
        219 => {
            if let Err(e) =
                files::open_external(concat!(env!("CARGO_PKG_REPOSITORY"), "/releases/latest"))
            {
                error(hwnd, &e);
            }
        }
        _ => return 0,
    }
    1
}

impl App {
    fn refresh_hotkeys(&mut self) {
        fill(
            &mut self.tray.szTip,
            &format!("Pinshot  ·  {}", self.active.title()),
        );
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &self.tray);
        }
    }
    pub fn hotkeys(&mut self) -> Res {
        if self.editor.is_some() {
            return Ok(());
        }
        hotkeys::configure(
            self.hwnd,
            self.prefs.keys.clone(),
            self.active.clone(),
            false,
            |keys| {
                let mut prefs = self.prefs.clone();
                prefs.keys = keys.clone();
                self.active.apply(self.hwnd, &self.prefs.keys, keys, || {
                    let json = serde_json::to_string(&prefs).map_err(|e| e.to_string())?;
                    write(PREFS, "Settings", Some(&json))
                })?;
                self.prefs = prefs;
                self.refresh_hotkeys();
                Ok(())
            },
        )
    }
    pub fn settings(&mut self) -> Res {
        if self.editor.is_some() {
            return Ok(());
        }
        let mut state = Dialog {
            prefs: self.prefs.clone(),
            saved: self.prefs.keys.clone(),
            active: self.active.clone(),
            owner: self.hwnd,
            startup: read(RUN, "Pinshot")?,
        };
        let result = unsafe {
            let com = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
            let result = DialogBoxParamW(
                GetModuleHandleW(null()),
                DIALOG as *const u16,
                self.hwnd,
                Some(dialog),
                std::ptr::from_mut(&mut state) as isize,
            );
            if com >= 0 {
                CoUninitialize();
            }
            result
        };
        if result == -1 {
            return Err(os_error());
        }
        if result == 1 {
            self.prefs = state.prefs;
            self.active = state.active;
            self.refresh_hotkeys();
            self.folder = self.prefs.folder.clone().unwrap_or_else(files::folder);
        }
        Ok(())
    }
}

#[cfg(test)]
pub fn check_dialog_resource(owner: HWND) {
    let mut state = Dialog {
        prefs: Preferences::default(),
        saved: hotkeys::Bindings::default(),
        active: hotkeys::Active::default(),
        owner,
        startup: Some("test".into()),
    };
    unsafe {
        let hwnd = CreateDialogParamW(
            GetModuleHandleW(null()),
            DIALOG as *const u16,
            owner,
            Some(dialog),
            std::ptr::from_mut(&mut state) as isize,
        );
        assert!(!hwnd.is_null(), "settings: {}", os_error());
        assert_eq!(IsDlgButtonChecked(hwnd, STARTUP), BST_CHECKED);
        assert_eq!(IsDlgButtonChecked(hwnd, PAN), BST_CHECKED);
        assert_ne!(GetWindowTextLengthW(GetDlgItem(hwnd, PATH)), 0);
        CheckDlgButton(hwnd, STARTUP, 0);
        assert_eq!(IsDlgButtonChecked(hwnd, STARTUP), 0);
        assert_ne!(DestroyWindow(hwnd), 0);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preferences_and_startup_path() {
        let mut p: Preferences = serde_json::from_str("{}").unwrap();
        assert_eq!(p, Preferences::default());
        p.folder = Some(PathBuf::from(r"C:\Мои снимки"));
        p.inline = false;
        p.auto_pan = false;
        p.welcome = false;
        let json = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<Preferences>(&json).unwrap(), p);
        assert_eq!(
            startup_command(std::path::Path::new(r"C:\Program Files\Pinshot.exe")),
            r#""C:\Program Files\Pinshot.exe" --tray"#
        );
    }
}
