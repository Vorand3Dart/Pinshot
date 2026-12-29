use crate::*;
use std::ffi::c_void;
use std::marker::PhantomData;
use windows_sys::{
    core::GUID,
    Win32::{
        Graphics::{Gdi::*, GdiPlus::*},
        System::{Com::StructuredStorage::*, Memory::*},
        UI::Shell::SHCreateMemStream,
    },
};

const RGB32: i32 = 0x22009;
pub struct Engine(usize);
impl Engine {
    pub fn start() -> Result<Self, String> {
        unsafe {
            let input = GdiplusStartupInput {
                GdiplusVersion: 1,
                SuppressExternalCodecs: 1,
                ..Default::default()
            };
            let mut id = 0;
            if GdiplusStartup(&mut id, &input, null_mut()) != 0 {
                return Err("Не удалось запустить GDI+".into());
            }
            Ok(Self(id))
        }
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        unsafe { GdiplusShutdown(self.0) }
    }
}

pub struct Image {
    pub w: i32,
    pub h: i32,
    pub data: Pixels,
}
pub enum Pixels {
    Heap(Vec<u32>),
    Screen(Screen),
}
// Only the overlay uses a top-down DIB. The memory DC and its bits have the
// same lifetime and are accessed on the UI thread. Present flushes GDI before
// the next CPU write. Exports and the captured source remain ordinary Vecs.
pub struct Screen {
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    ptr: *mut u32,
    len: usize,
}
impl Drop for Screen {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.previous);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}
impl std::ops::Deref for Pixels {
    type Target = [u32];
    fn deref(&self) -> &Self::Target {
        match self {
            Self::Heap(v) => v,
            Self::Screen(b) => unsafe { std::slice::from_raw_parts(b.ptr, b.len) },
        }
    }
}
impl std::ops::DerefMut for Pixels {
    fn deref_mut(&mut self) -> &mut Self::Target {
        match self {
            Self::Heap(v) => v,
            Self::Screen(b) => unsafe { std::slice::from_raw_parts_mut(b.ptr, b.len) },
        }
    }
}
struct Native<'a>(*mut GpImage, PhantomData<&'a [u32]>);
impl Drop for Native<'_> {
    fn drop(&mut self) {
        unsafe {
            GdipDisposeImage(self.0);
        }
    }
}
struct Stream(*mut c_void);
impl Drop for Stream {
    fn drop(&mut self) {
        unsafe {
            // IUnknown::Release is the third entry of the COM vtable.
            let table = *(self.0 as *const *const *const ());
            let release: unsafe extern "system" fn(*mut c_void) -> u32 =
                std::mem::transmute(*table.add(2));
            release(self.0);
        }
    }
}
pub fn valid(w: i32, h: i32) -> Result<(), String> {
    if w < 1 || h < 1 || w > 32766 || h > 32766 || w as i64 * h as i64 > 80_000_000 {
        Err("Слишком большой или пустой снимок. Предел — 80 Мп и 32 766 px на сторону.".into())
    } else {
        Ok(())
    }
}
impl Image {
    #[cfg(test)]
    pub fn test_dc(&self) -> HDC {
        let Pixels::Screen(s) = &self.data else {
            panic!("missing memory DC")
        };
        s.dc
    }
    pub fn new(w: i32, h: i32, col: u32) -> Result<Self, String> {
        valid(w, h)?;
        Ok(Self {
            w,
            h,
            data: Pixels::Heap(vec![col; (w * h) as usize]),
        })
    }
    pub fn screen(w: i32, h: i32) -> Result<Self, String> {
        valid(w, h)?;
        let mut image = Self {
            w,
            h,
            data: Pixels::Heap(Vec::new()),
        };
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return Self::new(w, h, DARK);
            }
            let mut bits = null_mut();
            let bitmap =
                CreateDIBSection(dc, &image.info(), DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() || bits.is_null() {
                if !bitmap.is_null() {
                    DeleteObject(bitmap);
                }
                DeleteDC(dc);
                return Self::new(w, h, DARK);
            }
            let previous = SelectObject(dc, bitmap);
            if previous.is_null() {
                DeleteObject(bitmap);
                DeleteDC(dc);
                return Self::new(w, h, DARK);
            }
            let len = (w * h) as usize;
            std::ptr::write_bytes(bits.cast::<u32>(), 0, len);
            image.data = Pixels::Screen(Screen {
                dc,
                bitmap,
                previous,
                ptr: bits.cast(),
                len,
            });
        }
        Ok(image)
    }
    pub fn present(&self, dc: HDC, dirty: R) {
        if !dirty.any() {
            return;
        }
        if let Pixels::Screen(b) = &self.data {
            unsafe {
                let ok = BitBlt(
                    dc, dirty.x, dirty.y, dirty.w, dirty.h, b.dc, dirty.x, dirty.y, SRCCOPY,
                );
                GdiFlush();
                if ok != 0 {
                    return;
                }
            }
        }
        self.blit(dc, R::new(0, 0, self.w, self.h));
    }
    pub fn info(&self) -> BITMAPINFO {
        BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: 40,
                biWidth: self.w,
                biHeight: -self.h,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        }
    }
    pub fn capture(x: i32, y: i32, w: i32, h: i32) -> Result<Self, String> {
        unsafe {
            let src = GetDC(null_mut());
            if src.is_null() {
                return Err(os_error());
            }
            let image = Self::from_dc(src, x, y, w, h);
            ReleaseDC(null_mut(), src);
            image
        }
    }
    pub unsafe fn from_dc(src: HDC, x: i32, y: i32, w: i32, h: i32) -> Result<Self, String> {
        let image = Self::screen(w, h)?;
        let Pixels::Screen(buf) = &image.data else {
            return Err("Не удалось создать буфер захвата.".into());
        };
        if BitBlt(buf.dc, 0, 0, w, h, src, x, y, SRCCOPY | CAPTUREBLT) == 0
            && BitBlt(buf.dc, 0, 0, w, h, src, x, y, SRCCOPY) == 0
        {
            return Err("Windows не вернула снимок.".into());
        }
        GdiFlush();
        Ok(image)
    }
    pub fn crop(&self, r: R) -> Result<Self, String> {
        if r.x < 0
            || r.y < 0
            || r.x.saturating_add(r.w) > self.w
            || r.y.saturating_add(r.h) > self.h
        {
            return Err("Проверьте границы.".into());
        }
        valid(r.w, r.h)?;
        let mut dst = Vec::with_capacity((r.w * r.h) as usize);
        if r.w == self.w {
            dst.extend_from_slice(
                &self.data[(r.y * self.w) as usize..(r.bottom() * self.w) as usize],
            );
        } else {
            for i in r.y..r.bottom() {
                let start = (i * self.w + r.x) as usize;
                dst.extend_from_slice(&self.data[start..start + r.w as usize]);
            }
        }
        Ok(Self {
            w: r.w,
            h: r.h,
            data: Pixels::Heap(dst),
        })
    }
    pub fn blit(&self, dc: HDC, r: R) {
        unsafe {
            StretchDIBits(
                dc,
                r.x,
                r.y,
                r.w,
                r.h,
                0,
                0,
                self.w,
                self.h,
                self.data.as_ptr().cast(),
                &self.info(),
                DIB_RGB_COLORS,
                SRCCOPY,
            );
        }
    }
    fn bitmap(&self) -> Result<Native<'_>, String> {
        unsafe {
            let mut bmp = null_mut();
            if GdipCreateBitmapFromScan0(
                self.w,
                self.h,
                self.w * 4,
                RGB32,
                self.data.as_ptr().cast(),
                &mut bmp,
            ) != 0
            {
                return Err("Не удалось создать изображение.".into());
            }
            Ok(Native(bmp.cast(), PhantomData))
        }
    }
    fn encode_png(&self) -> Result<Vec<u8>, png::EncodingError> {
        use std::io::Write;
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, self.w as u32, self.h as u32);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fastest);
        let mut writer = encoder.write_header()?;
        // A single scanline avoids a second 24 MiB RGB buffer at 4K.
        let mut row = vec![0u8; self.w as usize * 3];
        {
            let mut stream = writer.stream_writer_with_size(64 * 1024)?;
            for line in self.data.chunks_exact(self.w as usize) {
                for (&pixel, rgb) in line.iter().zip(row.as_chunks_mut::<3>().0) {
                    rgb.copy_from_slice(&pixel.to_be_bytes()[1..]);
                }
                stream.write_all(&row)?;
            }
            stream.finish()?;
        }
        writer.finish()?;
        Ok(bytes)
    }
    pub fn encode(&self, ext: &str) -> Result<Vec<u8>, String> {
        if ext == "png" {
            if let Ok(bytes) = self.encode_png() {
                return Ok(bytes);
            }
        }
        self.encode_native(ext)
    }
    pub(crate) fn encode_native(&self, ext: &str) -> Result<Vec<u8>, String> {
        unsafe {
            let codec = GUID::from_u128(match ext {
                "jpg" | "jpeg" => 0x557cf401_1a04_11d3_9a73_0000f81ef32e,
                "bmp" => 0x557cf400_1a04_11d3_9a73_0000f81ef32e,
                _ => 0x557cf406_1a04_11d3_9a73_0000f81ef32e,
            });
            let bmp = self.bitmap()?;
            let mut stream = null_mut();
            let mut mem = null_mut();
            if CreateStreamOnHGlobal(null_mut(), 1, &mut stream) != 0 {
                return Err("Не удалось создать поток.".into());
            }
            let stream = Stream(stream);
            let mut quality = 95u32;
            let params = EncoderParameters {
                Count: 1,
                Parameter: [EncoderParameter {
                    Guid: EncoderQuality,
                    NumberOfValues: 1,
                    Type: 4,
                    Value: (&mut quality as *mut u32).cast(),
                }],
            };
            let opt = if matches!(ext, "jpg" | "jpeg") {
                &params as *const _
            } else {
                null()
            };
            if GdipSaveImageToStream(bmp.0, stream.0, &codec, opt) != 0
                || GetHGlobalFromStream(stream.0, &mut mem) != 0
            {
                return Err("Ошибка кодирования изображения.".into());
            }
            let size = GlobalSize(mem);
            let ptr = GlobalLock(mem);
            if ptr.is_null() || size == 0 {
                return Err("Не удалось прочитать поток.".into());
            }
            let mut bytes = std::slice::from_raw_parts(ptr.cast::<u8>(), size).to_vec();
            GlobalUnlock(mem);
            if ext == "png" {
                if let Some(i) = bytes.windows(8).rposition(|w| w == b"IEND\xaeB\x60\x82") {
                    bytes.truncate(i + 8);
                }
            }
            Ok(bytes)
        }
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        unsafe {
            if bytes.len() > 350_000_000 {
                return Err("Слишком большой файл.".into());
            }
            let raw = SHCreateMemStream(bytes.as_ptr(), bytes.len() as u32);
            if raw.is_null() {
                return Err("Не удалось создать поток.".into());
            }
            let stream = Stream(raw);
            let mut p = null_mut();
            if GdipLoadImageFromStream(stream.0, &mut p) != 0 {
                return Err("Файл повреждён или формат не поддерживается.".into());
            }
            let img = Native(p, PhantomData);
            let (mut w, mut h) = (0, 0);
            GdipGetImageWidth(img.0, &mut w);
            GdipGetImageHeight(img.0, &mut h);
            let mut data = Self::new(w as i32, h as i32, 0xffffff)?;
            let draw = data.draw()?;
            if GdipDrawImageRectI(draw.g, img.0, 0, 0, w as i32, h as i32) != 0 {
                return Err("Ошибка чтения пикселей.".into());
            }
            drop(draw);
            Ok(data)
        }
    }
    pub fn draw(&mut self) -> Result<Draw<'_>, String> {
        unsafe {
            let mut bmp = null_mut();
            if GdipCreateBitmapFromScan0(
                self.w,
                self.h,
                self.w * 4,
                RGB32,
                self.data.as_mut_ptr().cast(),
                &mut bmp,
            ) != 0
            {
                return Err("Ошибка холста.".into());
            }
            let native = Native(bmp.cast(), PhantomData);
            let mut g = null_mut();
            if GdipGetImageGraphicsContext(native.0, &mut g) != 0 {
                return Err("Ошибка отрисовки.".into());
            }
            GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
            GdipSetTextRenderingHint(g, TextRenderingHintAntiAliasGridFit);
            let mut font = null_mut();
            if GdipCreateFontFamilyFromName(wide("Segoe UI").as_ptr(), null_mut(), &mut font) != 0 {
                GdipGetGenericFontFamilySansSerif(&mut font);
            }
            Ok(Draw {
                _target: native,
                g,
                font,
                _exclusive: PhantomData,
            })
        }
    }
}

pub struct Draw<'a> {
    _target: Native<'a>,
    g: *mut GpGraphics,
    font: *mut GpFontFamily,
    _exclusive: PhantomData<&'a mut [u32]>,
}
impl Drop for Draw<'_> {
    fn drop(&mut self) {
        unsafe {
            GdipDeleteFontFamily(self.font);
            GdipDeleteGraphics(self.g);
        }
    }
}
fn argb(c: u32) -> u32 {
    if c <= 0xffffff {
        0xff000000 | c
    } else {
        c
    }
}
impl Draw<'_> {
    pub fn clip(&self, r: R) {
        unsafe {
            GdipSetClipRectI(self.g, r.x, r.y, r.w, r.h, CombineModeReplace);
        }
    }
    pub fn reset(&self) {
        unsafe {
            GdipResetClip(self.g);
        }
    }
    pub fn image(&self, src: &Image, r: R) {
        if let Ok(b) = src.bitmap() {
            unsafe {
                GdipSetInterpolationMode(
                    self.g,
                    if r.w > src.w * 2 {
                        InterpolationModeNearestNeighbor
                    } else {
                        InterpolationModeBilinear
                    },
                );
                GdipSetPixelOffsetMode(self.g, PixelOffsetModeHalf);
                GdipDrawImageRectI(self.g, b.0, r.x, r.y, r.w, r.h);
                GdipSetPixelOffsetMode(self.g, PixelOffsetModeDefault);
            }
        }
    }
    fn brush(&self, c: u32, f: impl FnOnce(*mut GpBrush)) {
        unsafe {
            let mut b = null_mut();
            if GdipCreateSolidFill(argb(c), &mut b) == 0 {
                f(b.cast());
                GdipDeleteBrush(b.cast());
            }
        }
    }
    pub fn rect(&self, r: R, c: u32) {
        if r.w > 0 && r.h > 0 {
            self.brush(c, |b| unsafe {
                GdipFillRectangleI(self.g, b, r.x, r.y, r.w, r.h);
            })
        }
    }
    pub fn round(&self, r: R, k: i32, c: u32) {
        let k = k.min(r.h / 2).min(r.w / 2);
        if k < 2 {
            self.rect(r, c);
            return;
        }
        unsafe {
            let mut p = null_mut();
            GdipCreatePath(FillModeWinding, &mut p);
            for (x, y, deg) in [
                (r.x, r.y, 180),
                (r.right() - 2 * k, r.y, 270),
                (r.right() - 2 * k, r.bottom() - 2 * k, 0),
                (r.x, r.bottom() - 2 * k, 90),
            ] {
                GdipAddPathArcI(p, x, y, k * 2, k * 2, deg as f32, 90.);
            }
            GdipClosePathFigure(p);
            self.brush(c, |b| {
                GdipFillPath(self.g, b, p);
            });
            GdipDeletePath(p);
        }
    }
    pub fn dot(&self, p: P, r: i32, c: u32) {
        self.brush(c, |b| unsafe {
            GdipFillEllipseI(self.g, b, p.x - r, p.y - r, r * 2, r * 2);
        })
    }
    pub fn triangle(&self, a: P, b: P, c: P, col: u32) {
        self.brush(col, |brush| unsafe {
            let pts = [a, b, c].map(|p| Point { X: p.x, Y: p.y });
            GdipFillPolygonI(self.g, brush, pts.as_ptr(), 3, FillModeWinding);
        })
    }
    fn pen(&self, c: u32, width: i32, f: impl FnOnce(*mut GpPen)) {
        unsafe {
            let mut pen = null_mut();
            if GdipCreatePen1(argb(c), width.max(1) as f32, UnitPixel, &mut pen) == 0 {
                GdipSetPenLineCap197819(pen, LineCapRound, LineCapRound, DashCapRound);
                GdipSetPenLineJoin(pen, LineJoinRound);
                f(pen);
                GdipDeletePen(pen);
            }
        }
    }
    pub fn line(&self, a: P, b: P, width: i32, c: u32) {
        self.pen(c, width, |p| unsafe {
            GdipDrawLineI(self.g, p, a.x, a.y, b.x, b.y);
        })
    }
    pub fn path(&self, v: &[P], width: i32, c: u32) {
        if v.len() == 1 {
            self.dot(v[0], (width / 2).max(1), c);
            return;
        }
        let pts: Vec<_> = v.iter().map(|p| Point { X: p.x, Y: p.y }).collect();
        self.pen(c, width, |p| unsafe {
            GdipDrawLinesI(self.g, p, pts.as_ptr(), pts.len() as i32);
        })
    }
    pub fn outline(&self, r: R, width: i32, c: u32, oval: bool) {
        self.pen(c, width, |p| unsafe {
            if oval {
                GdipDrawEllipseI(self.g, p, r.x, r.y, r.w, r.h);
            } else {
                GdipDrawRectangleI(self.g, p, r.x, r.y, r.w, r.h);
            }
        })
    }
    fn string(&self, text: &str, r: R, size: i32, col: u32, flags: u8) -> P {
        unsafe {
            if text.is_empty() {
                return P::default();
            }
            let mut font = null_mut();
            let mut fmt = null_mut();
            let style = if flags & 1 > 0 { FontStyleBold } else { 0 };
            if GdipCreateFont(self.font, size.max(1) as f32, style, UnitPixel, &mut font) != 0 {
                return P::default();
            }
            GdipCreateStringFormat(
                if flags & 4 == 0 {
                    StringFormatFlagsNoWrap
                } else {
                    0
                },
                0,
                &mut fmt,
            );
            if flags & 2 > 0 {
                GdipSetStringFormatAlign(fmt, StringAlignmentCenter);
                GdipSetStringFormatLineAlign(fmt, StringAlignmentCenter);
            }
            let rect = RectF {
                X: r.x as f32,
                Y: r.y as f32,
                Width: r.w as f32,
                Height: r.h as f32,
            };
            let s = wide(text);
            let mut bounds = RectF::default();
            if flags & 8 != 0 {
                GdipMeasureString(
                    self.g,
                    s.as_ptr(),
                    -1,
                    font,
                    &rect,
                    fmt,
                    &mut bounds,
                    null_mut(),
                    null_mut(),
                );
            } else {
                self.brush(col, |b| {
                    GdipDrawString(self.g, s.as_ptr(), -1, font, &rect, fmt, b);
                });
            }
            GdipDeleteStringFormat(fmt);
            GdipDeleteFont(font);
            pt(bounds.Width.ceil() as i32, bounds.Height.ceil() as i32)
        }
    }
    pub fn measure(&self, text: &str, w: i32, size: i32) -> i32 {
        self.measure_text(text, w, size).y
    }
    pub fn measure_text(&self, text: &str, w: i32, size: i32) -> P {
        self.string(text, R::new(0, 0, w, 1000000), size, 0, 12)
    }
    pub fn text(&self, s: &str, r: R, size: i32, col: u32, bold: bool) {
        self.string(s, r, size, col, 4 + bold as u8);
    }
    pub fn center(&self, s: &str, r: R, size: i32, col: u32, bold: bool) {
        self.string(s, r, size, col, 2 + bold as u8);
    }
}
use std::result::Result::Ok;
