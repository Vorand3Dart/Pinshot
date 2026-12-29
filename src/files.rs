use crate::*;
use std::{
    ffi::OsString,
    fs,
    io::Write,
    mem::size_of,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    Networking::WinHttp::*,
    Storage::{FileSystem::*, Xps::*},
    System::{DataExchange::*, Memory::*, SystemInformation::GetLocalTime},
    UI::{Controls::Dialogs::*, Shell::*, WindowsAndMessaging::*},
};

pub fn folder() -> PathBuf {
    let mut buf = [0u16; 260];
    unsafe {
        SHGetFolderPathW(
            null_mut(),
            CSIDL_MYPICTURES as i32,
            null_mut(),
            0,
            buf.as_mut_ptr(),
        );
    }
    let n = buf.iter().position(|&x| x == 0).unwrap_or(260);
    PathBuf::from(OsString::from_wide(&buf[..n])).join("Pinshot")
}
pub fn stamp() -> String {
    unsafe {
        let mut t = SYSTEMTIME::default();
        GetLocalTime(&mut t);
        format!(
            "Pinshot {:04}-{:02}-{:02} {:02}-{:02}-{:02}-{:03}",
            t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds
        )
    }
}
fn path_w(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain(Some(0)).collect()
}
pub fn open_external(target: &str) -> Result<(), String> {
    if unsafe {
        ShellExecuteW(
            null_mut(),
            wide("open").as_ptr(),
            wide(target).as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    } as isize
        <= 32
    {
        Err("Не удалось открыть.".into())
    } else {
        Ok(())
    }
}
pub fn pick(hwnd: HWND, dir: &Path, save: bool, project: bool) -> Result<Option<PathBuf>, String> {
    unsafe {
        let filter = wide(if project {
            "Проект Pinshot\0*.pinshot\0"
        } else if save {
            "PNG\0*.png\0JPEG\0*.jpg;*.jpeg\0BMP\0*.bmp\0"
        } else {
            "Изображения и проекты\0*.png;*.jpg;*.jpeg;*.bmp;*.gif;*.tiff;*.pinshot\0Все файлы\0*.*\0"
        });
        let mut name = vec![0u16; 32768];
        if save {
            let value = wide(&stamp());
            name[..value.len()].copy_from_slice(&value);
        }
        let initial = path_w(dir);
        // Append the selected format ourselves. A fixed default suffix can
        // otherwise force ".png" when the dialog switches to JPEG or BMP.
        let mut of = OPENFILENAMEW {
            lStructSize: size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: hwnd,
            lpstrFile: name.as_mut_ptr(),
            nMaxFile: name.len() as u32,
            lpstrInitialDir: initial.as_ptr(),
            lpstrFilter: filter.as_ptr(),
            nFilterIndex: 1,
            lpstrDefExt: null(),
            Flags: OFN_EXPLORER
                | OFN_NOCHANGEDIR
                | OFN_PATHMUSTEXIST
                | if save {
                    OFN_OVERWRITEPROMPT
                } else {
                    OFN_FILEMUSTEXIST
                },
            ..Default::default()
        };
        let ok = if save {
            GetSaveFileNameW(&mut of)
        } else {
            GetOpenFileNameW(&mut of)
        };
        if ok == 0 {
            if CommDlgExtendedError() != 0 {
                return Err("Не удалось открыть диалог файла.".into());
            }
            return Ok(None);
        }
        let mut path = PathBuf::from(OsString::from_wide(
            &name[..name.iter().position(|&x| x == 0).unwrap_or(name.len())],
        ));
        if save {
            let chosen = if project {
                "pinshot"
            } else {
                match of.nFilterIndex {
                    2 => "jpg",
                    3 => "bmp",
                    _ => "png",
                }
            };
            if path.extension().is_none() {
                path.set_extension(chosen);
                if path.exists() && !confirm(hwnd, &format!("Заменить файл {}?", path.display()))
                {
                    return Ok(None);
                }
            }
            let ext = extension(&path);
            if project && ext != "pinshot"
                || !project && !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "bmp")
            {
                return Err("Проверьте расширение файла.".into());
            }
        }
        Ok(Some(path))
    }
}
fn extension(p: &Path) -> String {
    p.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase()
}
fn err(e: impl ToString) -> String {
    e.to_string()
}
const MAGIC: &[u8] = b"PINSHOT1";
pub fn save(path: &Path, f: &Frame, legend: bool, replace: bool) -> Result<(), String> {
    let ext = extension(path);
    let bytes = if ext == "pinshot" {
        let json = serde_json::to_vec(&f.marks).map_err(err)?;
        if json.len() > 16_000_000 {
            return Err("Слишком много объектов в проекте.".into());
        }
        let mut v = MAGIC.to_vec();
        v.extend((json.len() as u32).to_le_bytes());
        v.extend(json);
        v.extend(f.image.encode("png")?);
        v
    } else {
        f.export(legend)?.encode(&ext)?
    };
    save_bytes(path, &bytes, replace)
}
pub fn save_bytes(path: &Path, bytes: &[u8], replace: bool) -> Result<(), String> {
    let tmp = path.with_extension(format!("{}.{}.tmp", std::process::id(), stamp()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .map_err(err)?;
    let result = file.write_all(bytes).and_then(|_| file.sync_all());
    drop(file);
    let result = result.and_then(|_| unsafe {
        if MoveFileExW(
            path_w(&tmp).as_ptr(),
            path_w(path).as_ptr(),
            if replace {
                MOVEFILE_REPLACE_EXISTING
            } else {
                0
            },
        ) == 0
        {
            Err(std::io::Error::last_os_error())
        } else {
            Ok(())
        }
    });
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result.map_err(err)
}
pub fn load(path: &Path) -> Result<Doc, String> {
    if fs::metadata(path).map_err(err)?.len() > 360_000_000 {
        return Err("Размер файла превышает 360 МБ.".into());
    }
    let buf = fs::read(path).map_err(err)?;
    if !buf.starts_with(MAGIC) {
        return Ok(Doc::new(Image::decode(&buf)?));
    }
    let bad = "Файл проекта повреждён.";
    if buf.len() < 12 {
        return Err(bad.into());
    }
    let n = u32::from_le_bytes(buf[8..12].try_into().unwrap()) as usize;
    if n > 16_000_000 || n + 12 >= buf.len() {
        return Err(bad.into());
    }
    let marks: Vec<Mark> = serde_json::from_slice(&buf[12..12 + n]).map_err(err)?;
    let mut doc = Doc::new(Image::decode(&buf[12 + n..])?);
    let valid = |p: &P| p.x.unsigned_abs() < 100_000 && p.y.unsigned_abs() < 100_000;
    if marks.len() > 10000 || marks.iter().filter(|m| m.kind == Tool::Pin).count() > 500 {
        return Err(bad.into());
    }
    for m in &marks {
        if !valid(&m.a)
            || !valid(&m.b)
            || m.label.as_ref().is_some_and(|p| !valid(p))
            || !m.path.iter().all(valid)
            || !(1..=32).contains(&m.width)
            || m.color > 0xffffff
            || m.text.len() > 16000
            || m.text.contains('\0')
            || matches!(m.kind, Tool::Crop | Tool::Select)
            || m.kind == Tool::Pin && !doc.f.bounds().contains(m.a)
        {
            return Err(bad.into());
        }
    }
    doc.f.marks = marks;
    Ok(doc)
}

struct Clipboard;
impl Drop for Clipboard {
    fn drop(&mut self) {
        unsafe {
            CloseClipboard();
        }
    }
}
fn clipboard(hwnd: HWND) -> Result<Clipboard, String> {
    for _ in 0..8 {
        if unsafe { OpenClipboard(hwnd) } != 0 {
            return Ok(Clipboard);
        }
        std::thread::sleep(std::time::Duration::from_millis(12));
    }
    Err("Буфер обмена занят. Повторите копирование.".into())
}
fn png() -> u32 {
    unsafe { RegisterClipboardFormatW(wide("PNG").as_ptr()) }
}
fn send(fmt: u32, bytes: &[u8]) -> Result<(), String> {
    send_with(fmt, bytes.len(), |dst| dst.copy_from_slice(bytes))
}
fn send_with(fmt: u32, len: usize, fill: impl FnOnce(&mut [u8])) -> Res {
    unsafe {
        let h = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, len);
        if h.is_null() {
            return Err("Недостаточно памяти.".into());
        }
        let ptr = GlobalLock(h);
        if !ptr.is_null() {
            fill(std::slice::from_raw_parts_mut(ptr.cast(), len));
            GlobalUnlock(h);
            if !SetClipboardData(fmt, h).is_null() {
                return Ok(());
            }
        }
        GlobalFree(h);
        Err("Не удалось записать в буфер.".into())
    }
}
pub fn text(hwnd: HWND, s: &str) -> Result<(), String> {
    let bytes: Vec<u8> = wide(s).into_iter().flat_map(u16::to_le_bytes).collect();
    let _held = clipboard(hwnd)?;
    unsafe {
        EmptyClipboard();
    }
    send(13, &bytes)
}
fn dib_size(img: &Image) -> usize {
    size_of::<BITMAPINFOHEADER>() + img.data.len() * 4
}

fn write_dib(img: &Image, dst: &mut [u8]) {
    let mut info = img.info().bmiHeader;
    info.biHeight = img.h;
    let (header, body) = dst.split_at_mut(size_of::<BITMAPINFOHEADER>());
    header.copy_from_slice(unsafe {
        std::slice::from_raw_parts(
            (&info as *const BITMAPINFOHEADER).cast::<u8>(),
            header.len(),
        )
    });
    let w = img.w as usize;
    for (row, out) in img
        .data
        .chunks_exact(w)
        .rev()
        .zip(body.chunks_exact_mut(w * 4))
    {
        for (&pixel, bytes) in row.iter().zip(out.as_chunks_mut::<4>().0) {
            bytes.copy_from_slice(&(pixel | 0xff000000).to_le_bytes());
        }
    }
}

#[cfg(test)]
pub fn dib(img: &Image) -> Vec<u8> {
    let mut data = vec![0; dib_size(img)];
    write_dib(img, &mut data);
    data
}
pub fn copy(hwnd: HWND, img: &Image) -> Result<(), String> {
    let encoded = img.encode("png")?;
    let _held = clipboard(hwnd)?;
    unsafe {
        EmptyClipboard();
    }
    let result = send(png(), &encoded);
    // Directly populate CF_DIB in its final movable buffer. No second
    // full-size image or per-pixel Vec growth while the clipboard is open.
    send_with(8, dib_size(img), |dst| write_dib(img, dst)).or(result)
}
fn read(fmt: u32) -> Option<Vec<u8>> {
    unsafe {
        let h = GetClipboardData(fmt);
        if h.is_null() {
            return None;
        }
        let len = GlobalSize(h);
        if len == 0 || len > 350_000_000 {
            return None;
        }
        let p = GlobalLock(h);
        if p.is_null() {
            return None;
        }
        let data = std::slice::from_raw_parts(p.cast::<u8>(), len).to_vec();
        GlobalUnlock(h);
        Some(data)
    }
}
pub fn from_dib(data: &[u8]) -> Result<Image, String> {
    if data.len() < 40 {
        return Err("Некорректный BMP.".into());
    }
    let header = unsafe { std::ptr::read_unaligned(data.as_ptr().cast::<BITMAPINFOHEADER>()) };
    let colors = if header.biClrUsed != 0 {
        header.biClrUsed
    } else if header.biBitCount <= 8 {
        1 << header.biBitCount
    } else {
        0
    };
    if colors > 65536 || header.biSize > 124 {
        return Err("Неизвестный формат BMP.".into());
    }
    let offset = 14
        + header.biSize
        + colors * 4
        + if header.biCompression == BI_BITFIELDS && header.biSize == 40 {
            12
        } else {
            0
        };
    let mut bytes = b"BM".to_vec();
    bytes.extend(((data.len() + 14) as u32).to_le_bytes());
    bytes.extend([0; 4]);
    bytes.extend(offset.to_le_bytes());
    bytes.extend(data);
    Image::decode(&bytes)
}
pub fn paste(hwnd: HWND) -> Result<Doc, String> {
    let _held = clipboard(hwnd)?;
    if let Some(bytes) = read(png()) {
        if let Ok(img) = Image::decode(&bytes) {
            return Ok(Doc::new(img));
        }
    }
    if let Some(bytes) = read(8) {
        return Ok(Doc::new(from_dib(&bytes)?));
    }
    Err("В буфере нет изображения.".into())
}
pub fn print_bounds(img: &Image, w: i32, h: i32) -> R {
    let z = (w as f64 / img.w as f64).min(h as f64 / img.h as f64);
    let size = pt(img.w, img.h).scale(z);
    R::new(
        (w - size.x) / 2,
        (h - size.y) / 2,
        size.x.max(1),
        size.y.max(1),
    )
}
pub fn print(hwnd: HWND, img: &Image) -> Result<(), String> {
    unsafe {
        let mut dialog = PRINTDLGW {
            lStructSize: size_of::<PRINTDLGW>() as u32,
            hwndOwner: hwnd,
            Flags: PD_RETURNDC | PD_NOPAGENUMS | PD_NOSELECTION,
            ..Default::default()
        };
        let ok = PrintDlgW(&mut dialog);
        for h in [dialog.hDevMode, dialog.hDevNames] {
            if !h.is_null() {
                GlobalFree(h);
            }
        }
        if ok == 0 {
            if CommDlgExtendedError() != 0 {
                return Err("Не удалось открыть диалог печати.".into());
            }
            return Ok(());
        }
        let dc = dialog.hDC;
        let name = wide("Pinshot");
        let info = DOCINFOW {
            cbSize: size_of::<DOCINFOW>() as i32,
            lpszDocName: name.as_ptr(),
            ..Default::default()
        };
        let w = GetDeviceCaps(dc, HORZRES as i32);
        let h = GetDeviceCaps(dc, VERTRES as i32);
        let mut result = StartDocW(dc, &info) > 0 && StartPage(dc) > 0;
        if result {
            SetStretchBltMode(dc, HALFTONE);
            img.blit(dc, print_bounds(img, w, h));
            result = EndPage(dc) > 0 && EndDoc(dc) > 0;
        }
        if !result {
            AbortDoc(dc);
        }
        DeleteDC(dc);
        if result {
            Ok(())
        } else {
            Err("Не удалось напечатать снимок.".into())
        }
    }
}

pub fn valid_link(s: &str) -> bool {
    s.strip_prefix("https://litter.catbox.moe/")
        .and_then(|v| v.strip_suffix(".png"))
        .is_some_and(|p| {
            !p.is_empty()
                && p.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        })
}
pub fn upload_request(bytes: &[u8]) -> (Vec<u16>, Vec<u8>) {
    let boundary = "----PinshotUpload9hn38f";
    let header = wide(&format!(
        "Content-Type: multipart/form-data; boundary={boundary}\r\n"
    ));
    let mut data = Vec::with_capacity(bytes.len() + 512);
    for (key, value) in [("reqtype", "fileupload"), ("time", "1h")] {
        data.extend(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{key}\"\r\n\r\n{value}\r\n"
            )
            .as_bytes(),
        );
    }
    data.extend(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"fileToUpload\"; filename=\"pinshot.png\"\r\nContent-Type: image/png\r\n\r\n").as_bytes());
    data.extend_from_slice(bytes);
    data.extend(format!("\r\n--{boundary}--\r\n").as_bytes());
    (header, data)
}
pub fn share(bytes: Vec<u8>) -> Result<String, String> {
    unsafe {
        use std::ffi::c_void;
        struct Http(*mut c_void);
        impl Drop for Http {
            fn drop(&mut self) {
                unsafe {
                    WinHttpCloseHandle(self.0);
                }
            }
        }
        let fail = "Не удалось загрузить снимок на Litterbox.";
        let handle = |p: *mut c_void| if p.is_null() { Err(fail) } else { Ok(Http(p)) };
        let session = handle(WinHttpOpen(
            wide("Pinshot/1.0").as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, 5000, 8000, 30000, 30000);
        let conn = handle(WinHttpConnect(
            session.0,
            wide("litterbox.catbox.moe").as_ptr(),
            443,
            0,
        ))?;
        let req = handle(WinHttpOpenRequest(
            conn.0,
            wide("POST").as_ptr(),
            wide("/resources/internals/api.php").as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        let policy = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
        if WinHttpSetOption(
            req.0,
            WINHTTP_OPTION_REDIRECT_POLICY,
            (&policy as *const u32).cast(),
            4,
        ) == 0
        {
            return Err(fail.into());
        }
        let (header, data) = upload_request(&bytes);
        drop(bytes);
        let n = data.len() as u32;
        if WinHttpSendRequest(
            req.0,
            header.as_ptr(),
            (header.len() - 1) as u32,
            data.as_ptr().cast(),
            n,
            n,
            0,
        ) == 0
            || WinHttpReceiveResponse(req.0, null_mut()) == 0
        {
            return Err(fail.into());
        }
        let mut reply = [0u8; 512];
        let mut pos = 0usize;
        while pos < reply.len() {
            let mut count = 0;
            if WinHttpReadData(
                req.0,
                reply[pos..].as_mut_ptr().cast(),
                (reply.len() - pos) as u32,
                &mut count,
            ) == 0
            {
                return Err(fail.into());
            }
            if count == 0 {
                break;
            }
            pos += count as usize;
        }
        let link = String::from_utf8_lossy(&reply[..pos]).trim().to_owned();
        if valid_link(&link) {
            Ok(link)
        } else {
            Err(fail.into())
        }
    }
}
