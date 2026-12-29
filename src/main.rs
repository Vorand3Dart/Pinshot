#![windows_subsystem = "windows"]
mod callout;
mod commands;
mod damage;
mod edge;
mod files;
mod graphics;
mod input;
mod model;
mod preview;
mod scale;
mod settings;
#[cfg(test)]
mod tests;
mod ui;
mod zoom;
use graphics::*;
use model::*;
use std::{
    cell::{Cell, RefCell},
    ffi::c_void,
    mem::size_of,
    path::PathBuf,
    ptr::{null, null_mut},
};
use ui::{Editor, Layout};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::{Dwm::DwmFlush, Gdi::*},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::{EM_SETLIMITTEXT, EM_SETSEL},
        Input::KeyboardAndMouse::*,
        Shell::*,
        WindowsAndMessaging::*,
    },
};
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
#[cfg(not(test))]
fn pressed(v: u16) -> bool {
    unsafe { GetKeyState(v as i32) < 0 }
}
#[cfg(test)]
fn pressed(v: u16) -> bool {
    tests::MODIFIERS.with(|keys| keys.borrow().contains(&v))
}
#[cfg(test)]
fn mouse() -> P {
    pt(120, 120)
}
#[cfg(not(test))]
fn mouse() -> P {
    unsafe {
        let mut p = POINT::default();
        GetCursorPos(&mut p);
        pt(p.x, p.y)
    }
}
fn error(hwnd: HWND, msg: &str) {
    unsafe {
        MessageBoxW(
            hwnd,
            wide(msg).as_ptr(),
            wide("Pinshot").as_ptr(),
            MB_OK | MB_ICONWARNING | MB_TOPMOST,
        );
    }
}
fn confirm(hwnd: HWND, msg: &str) -> bool {
    unsafe {
        MessageBoxW(
            hwnd,
            wide(msg).as_ptr(),
            wide("Pinshot").as_ptr(),
            MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2 | MB_TOPMOST,
        ) == IDYES
    }
}
fn os_error() -> String {
    std::io::Error::last_os_error().to_string()
}
const TRAY: u32 = WM_APP + 1;
const CONTROL: u32 = WM_APP + 2;
const SHARE_DONE: u32 = WM_APP + 3;
const HOVER: usize = 1;
const COUNTDOWN: usize = 2;
const SNAP: usize = 3;
const ZOOM_TIMER: usize = 4;
const EDGE_TIMER: usize = 5;
const CLASS: &str = "Vorand.Pinshot.Native1";
const PRIMARY: &str = "Pinshot.PrintScreen";
type Res = Result<(), String>;

thread_local! {
 static BACK:RefCell<Option<Image>>=const{RefCell::new(None)};
 static CURSOR:Cell<*const u16>=const{Cell::new(IDC_CROSS)};
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            BACK.with_borrow(|img| {
                if let Some(b) = img {
                    let r = ps.rcPaint;
                    b.present(
                        dc,
                        R::new(r.left, r.top, r.right - r.left, r.bottom - r.top),
                    )
                }
            });
            EndPaint(hwnd, &ps);
            0
        }
        WM_CTLCOLOREDIT => {
            SetTextColor(w as HDC, 0xf8f7f4);
            SetBkColor(w as HDC, 0x1d1817);
            SetDCBrushColor(w as HDC, 0x1d1817);
            GetStockObject(DC_BRUSH) as isize
        }
        WM_SETCURSOR if w == hwnd as usize => {
            SetCursor(LoadCursorW(null_mut(), CURSOR.get()));
            1
        }
        WM_CLOSE | WM_DISPLAYCHANGE => {
            PostMessageW(hwnd, CONTROL, ui::CANCEL as usize, 0);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        WM_ENDSESSION => {
            if w != 0 {
                PostQuitMessage(0);
            }
            0
        }
        TRAY => {
            PostMessageW(hwnd, CONTROL, 0, l);
            0
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}
enum Drag {
    Region {
        start: P,
        old: R,
        edge: u8,
        copy: bool,
        save: bool,
    },
    PinClick {
        start: P,
        at: P,
        cancelled: bool,
    },
    Move {
        start: P,
        i: usize,
    },
    Pin {
        start: P,
        i: usize,
        rect: R,
        field: bool,
    },
    Draw,
    Pan {
        at: P,
        origin: P,
    },
}
struct App {
    hwnd: HWND,
    edit: HWND,
    font: HFONT,
    tray: NOTIFYICONDATAW,
    hot: String,
    hot_ids: Vec<i32>,
    editor: Option<Editor>,
    layout: Layout,
    preview: preview::Preview,
    motion: Option<zoom::Motion>,
    edge: Option<edge::Scroll>,
    drag: Option<Drag>,
    cursor: P,
    hover: u32,
    peek: bool,
    area: R,
    monitor: R,
    folder: PathBuf,
    engine: Option<Engine>,
    last_color: u32,
    last_width: i32,
    prefs: settings::Preferences,
    share: Option<std::sync::mpsc::Receiver<Result<String, String>>>,
    taskbar: u32,
}
impl Drop for App {
    fn drop(&mut self) {
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &self.tray);
            for &id in &self.hot_ids {
                UnregisterHotKey(self.hwnd, id);
            }
            RemovePropW(self.hwnd, wide(PRIMARY).as_ptr());
            DestroyWindow(self.hwnd);
            DeleteObject(self.font);
        }
    }
}
fn fill<const N: usize>(arr: &mut [u16; N], s: &str) {
    arr.fill(0);
    for (a, b) in arr.iter_mut().take(N - 1).zip(s.encode_utf16()) {
        *a = b;
    }
}
impl App {
    unsafe fn new() -> Result<Self, String> {
        let instance = GetModuleHandleW(null());
        let class = wide(CLASS);
        let icon = LoadIconW(instance, 101usize as *const u16);
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            hIcon: icon,
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return Err(os_error());
        }
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            class.as_ptr(),
            wide("Pinshot").as_ptr(),
            WS_POPUP | WS_CLIPCHILDREN,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            return Err(os_error());
        }
        let edit = CreateWindowExW(
            0,
            wide("EDIT").as_ptr(),
            null(),
            WS_CHILD | WS_VSCROLL | (ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN) as u32,
            0,
            0,
            1,
            1,
            hwnd,
            null_mut(),
            instance,
            null(),
        );
        if edit.is_null() {
            return Err(os_error());
        }
        let font = CreateFontW(
            -16,
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            1,
            0,
            0,
            5,
            0,
            wide("Segoe UI").as_ptr(),
        );
        SendMessageW(edit, WM_SETFONT, font as usize, 0);
        SendMessageW(edit, EM_SETLIMITTEXT, 4000, 0);
        let mut hot_ids = vec![];
        let mut hot = "Левый клик в трее".to_string();
        if RegisterHotKey(hwnd, 1, MOD_NOREPEAT, VK_SNAPSHOT as u32) != 0 {
            hot_ids.push(1);
            hot = "Print Screen".into();
            SetPropW(
                hwnd,
                wide(PRIMARY).as_ptr(),
                std::ptr::dangling_mut::<c_void>(),
            );
        }
        if RegisterHotKey(hwnd, 2, MOD_NOREPEAT | MOD_CONTROL | MOD_SHIFT, b'2' as u32) != 0 {
            if hot_ids.is_empty() {
                hot = "Ctrl + Shift + 2".into()
            }
            hot_ids.push(2);
        }
        let mut tray = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: TRAY,
            hIcon: icon,
            ..Default::default()
        };
        fill(&mut tray.szTip, &format!("Pinshot  ·  {hot}"));
        let prefs = settings::Preferences::load();
        Ok(Self {
            hwnd,
            edit,
            font,
            tray,
            hot,
            hot_ids,
            editor: None,
            layout: Layout::default(),
            preview: preview::Preview::default(),
            motion: None,
            edge: None,
            drag: None,
            cursor: pt(0, 0),
            hover: 0,
            peek: false,
            area: R::default(),
            monitor: R::default(),
            folder: prefs.folder.clone().unwrap_or_else(files::folder),
            engine: None,
            last_color: GOLD,
            last_width: 4,
            prefs,
            share: None,
            taskbar: RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
        })
    }
    fn notify(&self, s: &str) {
        if cfg!(test) {
            return;
        }
        unsafe {
            let mut info = self.tray;
            info.uFlags = NIF_INFO;
            info.dwInfoFlags = NIIF_INFO;
            fill(&mut info.szInfoTitle, "Pinshot");
            fill(&mut info.szInfo, s);
            Shell_NotifyIconW(NIM_MODIFY, &info);
        }
    }
    fn ensure_engine(&mut self) -> Res {
        if self.engine.is_none() {
            self.engine = Some(Engine::start()?)
        }
        Ok(())
    }
    fn capture(&mut self) -> Res {
        unsafe {
            if self.editor.is_some() {
                return Ok(());
            }
            KillTimer(self.hwnd, SNAP);
            KillTimer(self.hwnd, COUNTDOWN);
            let area = R::new(
                GetSystemMetrics(SM_XVIRTUALSCREEN),
                GetSystemMetrics(SM_YVIRTUALSCREEN),
                GetSystemMetrics(SM_CXVIRTUALSCREEN),
                GetSystemMetrics(SM_CYVIRTUALSCREEN),
            );
            self.ensure_engine()?;
            DwmFlush();
            let img = Image::capture(area.x, area.y, area.w, area.h)?;
            self.show(Doc::new(img), area, false)
        }
    }
    fn import(&mut self, doc: Doc) -> Res {
        let mut s = monitor(mouse());
        if !s.any() {
            s = R::new(0, 0, 1280, 800)
        }
        self.show(doc, s, true)
    }
    fn show(&mut self, doc: Doc, area: R, imported: bool) -> Res {
        unsafe {
            self.ensure_engine()?;
            let mut e = Editor::new(doc, imported);
            e.color = self.last_color;
            e.width = self.last_width;
            e.legend = self.prefs.inline;
            self.editor = Some(e);
            self.area = area;
            self.cursor = mouse() - area.origin();
            self.monitor = monitor(mouse());
            self.hover = 0;
            self.peek = false;
            self.drag = None;
            self.preview.reset();
            BACK.set(Some(Image::screen(area.w, area.h)?));
            self.paint()?;
            if SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                area.x,
                area.y,
                area.w,
                area.h,
                SWP_SHOWWINDOW,
            ) == 0
            {
                return Err(os_error());
            }
            // A launcher can pass SW_HIDE as its startup show state. Ensure
            // the first real capture is visible before sending it paint work.
            if (GetWindowLongW(self.hwnd, GWL_STYLE) as u32) & WS_VISIBLE == 0 {
                ShowWindow(self.hwnd, SW_SHOWNORMAL);
            }
            SetForegroundWindow(self.hwnd);
            SetFocus(self.hwnd);
            UpdateWindow(self.hwnd);
            Ok(())
        }
    }
    fn hide(&mut self) {
        self.stop_edge();
        self.stop_zoom();
        unsafe {
            KillTimer(self.hwnd, HOVER);
            if GetCapture() == self.hwnd {
                ReleaseCapture();
            }
            ShowWindow(self.edit, SW_HIDE);
            ShowWindow(self.hwnd, SW_HIDE);
            SetWindowTextW(self.edit, wide("").as_ptr());
            if let Some(e) = self.editor.take() {
                self.last_color = e.color;
                self.last_width = e.width;
                self.prefs.inline = e.legend;
            }
            self.drag = None;
            self.layout = Layout::default();
            self.preview.reset();
            BACK.set(None);
        }
    }
    fn paint(&mut self) -> Res {
        let Some(e) = self.editor.as_ref() else {
            return Ok(());
        };
        let mut screen = self.monitor;
        screen.x -= self.area.x;
        screen.y -= self.area.y;
        if !screen.any() {
            screen = R::new(0, 0, self.area.w, self.area.h)
        }
        let interactive = matches!(self.drag, Some(Drag::Region { .. })) || !e.region.any();
        let (next, dirty) = BACK.with_borrow_mut(|img| {
            let out = img.as_mut().ok_or("Нет снимка.")?;
            if interactive {
                return self.preview.render(out, e, self.cursor, screen);
            }
            self.preview.reset();
            ui::render(
                out,
                e,
                self.hover,
                self.cursor,
                self.drag.is_some(),
                screen,
                self.peek,
            )
            .map(|layout| {
                let dirty = layout.damage.unwrap_or(layout.area);
                (layout, vec![dirty])
            })
        })?;
        unsafe {
            if next.input.any() && next.input != self.layout.input {
                let a = next.input;
                SetWindowPos(
                    self.edit,
                    HWND_TOP,
                    a.x,
                    a.y,
                    a.w,
                    a.h,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
            self.layout = next;
            for r in dirty {
                let rect = RECT {
                    left: r.x,
                    top: r.y,
                    right: r.right(),
                    bottom: r.bottom(),
                };
                InvalidateRect(self.hwnd, &rect, 0);
            }
            // WM_PAINT is normally lower priority than mouse input. Present now
            // so a continuous stream of moves cannot starve the visual update.
            UpdateWindow(self.hwnd);
        }
        Ok(())
    }
    fn begin(&mut self, i: usize, mut m: Mark) -> Res {
        unsafe {
            let Some(e) = &mut self.editor else {
                return Ok(());
            };
            if m.kind == Tool::Pin && i >= e.doc.f.marks.len() && e.doc.f.pins().count() >= 500 {
                return Err("Не более 500 точек на снимке.".into());
            }
            if m.kind == Tool::Pin {
                let old = self
                    .layout
                    .cards
                    .iter()
                    .find(|c| c.i == i)
                    .map(|c| c.rect.origin());
                m.label = Some(
                    old.or(m.label)
                        .unwrap_or_else(|| callout::initial(&e.doc.f, m.a, &self.layout.cards)),
                );
            }
            SetWindowTextW(self.edit, wide(&m.text).as_ptr());
            e.begin(i, m);
            self.paint()?;
            ShowWindow(self.edit, SW_SHOW);
            SetFocus(self.edit);
            let end = GetWindowTextLengthW(self.edit);
            SendMessageW(self.edit, EM_SETSEL, end as usize, end as isize);
            Ok(())
        }
    }
    fn finish(&mut self, keep: bool) {
        unsafe {
            let Some(e) = &mut self.editor else { return };
            if let Some((_, m)) = &mut e.draft {
                let mut buf = vec![0u16; 4002];
                let n = GetWindowTextW(self.edit, buf.as_mut_ptr(), buf.len() as i32);
                m.text = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
                e.finish(keep);
                ShowWindow(self.edit, SW_HIDE);
                SetFocus(self.hwnd);
                self.layout.input = R::default();
            }
        }
    }
    fn menu(&self, items: &[(u32, &str)]) -> u32 {
        unsafe {
            let menu = CreatePopupMenu();
            for &(id, title) in items {
                AppendMenuW(
                    menu,
                    if id == 0 { MF_SEPARATOR } else { MF_STRING },
                    id as usize,
                    wide(title).as_ptr(),
                );
            }
            let p = mouse();
            SetForegroundWindow(self.hwnd);
            let choice = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
                p.x,
                p.y,
                0,
                self.hwnd,
                null(),
            );
            DestroyMenu(menu);
            PostMessageW(self.hwnd, WM_NULL, 0, 0);
            choice as u32
        }
    }
    fn tray_menu(&mut self) -> Res {
        let id = self.menu(&[
            (ui::NEW, &format!("Сделать снимок\t{}", self.hot)),
            (ui::DELAY, "Снимок через 3 секунды"),
            (ui::PASTE, "Из буфера обмена"),
            (ui::OPEN, "Открыть изображение или проект…"),
            (ui::FOLDER, "Папка снимков"),
            (0, ""),
            (ui::SETTINGS, "Настройки…"),
            (ui::HELP, "Горячие клавиши"),
            (ui::QUIT, "Выйти из Pinshot"),
        ]);
        self.command(id)
    }
}
fn monitor(p: P) -> R {
    unsafe {
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        GetMonitorInfoW(
            MonitorFromPoint(POINT { x: p.x, y: p.y }, MONITOR_DEFAULTTONEAREST),
            &mut info,
        );
        let r = info.rcMonitor;
        R::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
    }
}
unsafe fn run() -> Result<i32, String> {
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    if args.as_slice() == [std::ffi::OsStr::new("--unregister-startup")] {
        return Ok(if settings::remove_own_startup().is_ok() {
            0
        } else {
            1
        });
    }
    let test = args.iter().any(|s| s == "--test-hotkey");
    let silent = args.iter().any(|s| s == "--tray");
    let previous = FindWindowW(wide(CLASS).as_ptr(), null());
    if !previous.is_null() {
        if test {
            return Ok(if GetPropW(previous, wide(PRIMARY).as_ptr()).is_null() {
                2
            } else {
                0
            });
        }
        if !silent {
            PostMessageW(previous, CONTROL, ui::NEW as usize, 0);
        }
        return Ok(0);
    }
    let mut app = App::new()?;
    if test {
        return Ok(if app.hot_ids.contains(&1) { 0 } else { 2 });
    }
    if app.tray.hIcon.is_null() || Shell_NotifyIconW(NIM_ADD, &app.tray) == 0 {
        return Err("Не удалось добавить значок в трей.".into());
    }
    if let Some(path) = args.first().map(PathBuf::from).filter(|p| p.is_file()) {
        app.ensure_engine()?;
        app.import(files::load(&path)?)?;
    } else if !silent && app.prefs.welcome {
        app.notify(&format!(
            "Снимок — {}. Выделите область и нажмите на место для комментария.",
            app.hot
        ));
    }
    let mut msg = MSG::default();
    loop {
        let state = GetMessageW(&mut msg, null_mut(), 0, 0);
        if state < 0 {
            return Err(os_error());
        }
        if state == 0 {
            break;
        }
        match app.event(&msg) {
            Ok(true) => (),
            Ok(false) => {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            Err(s) => {
                error(app.hwnd, &s);
                if app.paint().is_err() {
                    app.hide();
                }
            }
        }
    }
    Ok(0)
}
fn main() {
    let status = unsafe { run() }.unwrap_or_else(|s| {
        if !std::env::args_os().any(|s| s == "--test-hotkey" || s == "--tray") {
            error(null_mut(), &s)
        }
        1
    });
    if status != 0 {
        std::process::exit(status)
    }
}
