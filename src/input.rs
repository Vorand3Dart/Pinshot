use super::*;
use ui::*;
use windows_sys::Win32::UI::Controls::EM_GETSEL;

pub fn resized(start: P, p: P, old: R, edge: u8, bounds: R) -> R {
    if edge == 0 {
        return R::between(start, p).intersect(bounds);
    }
    if edge == 16 {
        return R::new(
            (old.x + p.x - start.x).clamp(0, bounds.w - old.w),
            (old.y + p.y - start.y).clamp(0, bounds.h - old.h),
            old.w,
            old.h,
        );
    }
    // Retain the offset within the handle, even when grabbed from outside.
    let delta = p - start;
    let a = pt(
        if edge & 1 != 0 {
            old.x + delta.x
        } else {
            old.x
        },
        if edge & 4 != 0 {
            old.y + delta.y
        } else {
            old.y
        },
    );
    let b = pt(
        if edge & 2 != 0 {
            old.right() + delta.x
        } else {
            old.right()
        },
        if edge & 8 != 0 {
            old.bottom() + delta.y
        } else {
            old.bottom()
        },
    );
    R::between(a, b).intersect(bounds)
}

impl App {
    pub fn event(&mut self, msg: &MSG) -> Result<bool, String> {
        let (m, w, l) = (msg.message, msg.wParam, msg.lParam);
        let own = msg.hwnd == self.hwnd;
        if m == self.taskbar && m != 0 {
            unsafe {
                Shell_NotifyIconW(NIM_ADD, &self.tray);
            }
            return Ok(true);
        }
        if own {
            match m {
                WM_HOTKEY => {
                    if self.editor.is_none() {
                        self.capture()?
                    }
                    return Ok(true);
                }
                CONTROL => {
                    if w != 0 {
                        self.command(w as u32)?;
                    } else if l as u32 == WM_LBUTTONUP {
                        self.command(NEW)?
                    } else if l as u32 == WM_RBUTTONUP {
                        self.tray_menu()?
                    }
                    return Ok(true);
                }
                SHARE_DONE => {
                    if let Some(rx) = self.share.take() {
                        let link = rx.try_recv().map_err(|_| "Не удалось получить ссылку.")??;
                        files::text(self.hwnd, &link)?;
                        self.notify(&format!("Ссылка на час скопирована.\n{link}"));
                    }
                    return Ok(true);
                }
                WM_TIMER if w == ZOOM_TIMER => {
                    self.zoom_tick(std::time::Instant::now())?;
                    return Ok(true);
                }
                WM_TIMER if w == EDGE_TIMER => {
                    if self.edge.is_some() {
                        if unsafe { GetCapture() } != self.hwnd {
                            self.command(CANCEL)?;
                        } else if self.advance_edge(std::time::Instant::now()) {
                            self.update_drag();
                            self.paint()?;
                        }
                    }
                    return Ok(true);
                }
                WM_TIMER if matches!(w, COUNTDOWN | SNAP | HOVER) => {
                    unsafe {
                        KillTimer(self.hwnd, w);
                    }
                    if w == HOVER {
                        self.peek = true;
                        self.paint()?
                    } else {
                        self.capture()?
                    }
                    return Ok(true);
                }
                _ => (),
            }
        }
        if self.editor.is_none() {
            return Ok(false);
        }
        if (own || msg.hwnd == self.edit) && matches!(m, WM_KEYDOWN | WM_SYSKEYDOWN) {
            return self.key(w as u16, l);
        }
        if !own {
            return Ok(false);
        }
        if matches!(
            m,
            WM_MOUSEMOVE
                | WM_LBUTTONDOWN
                | WM_LBUTTONUP
                | WM_RBUTTONDOWN
                | WM_MBUTTONDOWN
                | WM_MBUTTONUP
        ) {
            self.cursor = pt(l as i16 as i32, (l >> 16) as i16 as i32);
            let global = self.area.origin() + self.cursor;
            if !self.monitor.contains(global)
                && self.drag.is_none()
                && self.editor.as_ref().is_some_and(|e| !e.region.any())
            {
                self.monitor = monitor(global);
            }
        }
        match m {
            WM_MOUSEMOVE => self.mouse_move()?,
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => self.down(m)?,
            WM_LBUTTONUP | WM_MBUTTONUP => self.up()?,
            WM_MOUSEWHEEL if self.drag.is_none() => {
                // Wheel coordinates are in screen space, including negative monitors.
                let at = pt(l as i16 as i32, (l >> 16) as i16 as i32) - self.area.origin();
                self.scroll((w >> 16) as i16, at)?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn key(&mut self, k: u16, l: isize) -> Result<bool, String> {
        self.stop_zoom();
        let ctrl = pressed(VK_CONTROL);
        let shift = pressed(VK_SHIFT);
        let edit = self.editor.as_ref().unwrap().draft.is_some();
        if k == VK_ESCAPE {
            if l & (1 << 30) == 0 {
                self.command(CANCEL)?
            }
            return Ok(true);
        }
        if self.drag.is_some() {
            return Ok(true);
        }
        if edit {
            if k == VK_RETURN && !shift {
                self.command(COMMIT)?;
                return Ok(true);
            }
            if !ctrl {
                return Ok(false);
            }
            if k == b'C' as u16 && !shift {
                let range = unsafe { SendMessageW(self.edit, EM_GETSEL, 0, 0) } as u32;
                if (range & 65535) != (range >> 16) {
                    return Ok(false);
                }
            }
            if !b"CSDP".contains(&(k as u8)) {
                return Ok(false);
            }
        }
        if k == VK_F1 {
            self.command(HELP)?;
            return Ok(true);
        }
        let mut cmd = 0;
        let e = self.editor.as_mut().unwrap();
        if ctrl {
            match k as u8 {
                b'A' => {
                    e.resize(R::new(0, 0, e.source.w, e.source.h))?;
                    self.paint()?;
                    return Ok(true);
                }
                b'C' => cmd = if shift { NOTES } else { COPY },
                b'S' => cmd = if shift { SAVE_AS } else { SAVE },
                b'O' => cmd = OPEN,
                b'V' => cmd = PASTE,
                b'X' => cmd = CANCEL,
                b'P' => cmd = PRINT,
                b'D' => cmd = UPLOAD,
                b'E' => cmd = PHOTOPEA,
                b'Z' => cmd = if shift { REDO } else { UNDO },
                b'Y' => cmd = REDO,
                b'0' => cmd = FIT,
                b'1' => cmd = SCALE,
                _ => (),
            }
        } else if k == VK_DELETE {
            cmd = REMOVE
        } else if k == VK_RETURN {
            cmd = if e
                .selected
                .and_then(|i| e.doc.f.marks.get(i))
                .is_some_and(|m| matches!(m.kind, Tool::Text | Tool::Pin))
            {
                TEXT_EDIT
            } else {
                COPY
            }
        } else if let Some(idx) = TOOLS.iter().position(|(_, key, _)| *key as u16 == k) {
            cmd = TOOLS_START + idx as u32;
        }
        if e.region.any() && matches!(k, VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN) {
            let step = if ctrl { 10 } else { 1 };
            let delta = match k {
                VK_LEFT => pt(-step, 0),
                VK_RIGHT => pt(step, 0),
                VK_UP => pt(0, -step),
                _ => pt(0, step),
            };
            if let Some(i) = e.selected {
                if let Some(m) = e.doc.f.marks.get(i) {
                    let out = m.moved(delta);
                    if out.kind != Tool::Pin || e.doc.f.bounds().contains(out.a) {
                        e.doc.put(i, out)
                    }
                }
            } else {
                let r = e.region;
                if shift {
                    e.resize(R::new(
                        r.x,
                        r.y,
                        (r.w + delta.x).clamp(1, e.source.w - r.x),
                        (r.h + delta.y).clamp(1, e.source.h - r.y),
                    ))?
                } else {
                    e.resize(R::new(
                        (r.x + delta.x).clamp(0, e.source.w - r.w),
                        (r.y + delta.y).clamp(0, e.source.h - r.h),
                        r.w,
                        r.h,
                    ))?
                }
            }
            self.paint()?;
            return Ok(true);
        }
        if cmd != 0 {
            self.command(cmd)?;
            return Ok(true);
        }
        Ok(false)
    }
    fn down(&mut self, button: u32) -> Res {
        self.stop_zoom();
        if self.drag.is_some() {
            return Ok(());
        }
        let p = self.cursor;
        self.peek = false;
        let id = self.layout.hit(p);
        if id == TOOLBAR && !self.layout.note.contains(p) {
            return Ok(());
        }
        if button == WM_LBUTTONDOWN
            && id != 0
            && (!self.layout.note.contains(p) || matches!(id, COMMIT | CANCEL))
        {
            return self.command(id);
        }
        let e = self.editor.as_ref().unwrap();
        let pin = self.layout.pin_at(e, p);
        if button == WM_LBUTTONDOWN {
            if let Some((c, field)) =
                pin.filter(|(c, _)| e.draft.as_ref().is_some_and(|(i, _)| *i == c.i))
            {
                self.drag = Some(Drag::Pin {
                    start: self.layout.pixel(e, p),
                    i: c.i,
                    rect: c.rect,
                    field,
                });
                unsafe {
                    KillTimer(self.hwnd, HOVER);
                    SetCapture(self.hwnd);
                }
                return Ok(());
            }
        }
        if self.layout.note.contains(p) {
            return Ok(());
        }
        let closed_editor = e.draft.is_some();
        self.finish(true);
        if closed_editor {
            // Commit before placing the next pin so it avoids the final,
            // wrapped size of the previous field, even on consecutive clicks.
            self.paint()?;
        }
        let e = self.editor.as_mut().unwrap();
        let src = self.layout.to_src(e, p);
        let pixel = src - e.region.origin();
        let edge = self.layout.grip(e, p);
        let pin = pin.filter(|(c, _)| edge != 16 && c.i < e.doc.f.marks.len());
        let hit = if e.region.contains(src) {
            pin.map(|(c, _)| c.i)
                .or_else(|| e.hit(pixel, self.layout.z(e)))
        } else {
            None
        };
        if button == WM_RBUTTONDOWN {
            if let Some(i) = hit {
                e.select(hit);
                let can_edit = matches!(e.doc.f.marks[i].kind, Tool::Pin | Tool::Text);
                self.paint()?;
                let items = [
                    (TEXT_EDIT, "Изменить текст"),
                    (PALETTE, "Цвет"),
                    (WIDTH, "Толщина"),
                    (REMOVE, "Удалить"),
                ];
                let id = self.menu(&items[if can_edit { 0 } else { 1 }..]);
                return self.command(id);
            }
            return self.command(CANCEL);
        }
        let pin_hit = hit.is_some_and(|i| e.doc.f.marks[i].kind == Tool::Pin);
        let action = if button == WM_MBUTTONDOWN || pressed(VK_SPACE) {
            Drag::Pan {
                at: p,
                origin: e.pan,
            }
        } else if let Some((c, field)) = pin.filter(|_| matches!(e.tool, Tool::Pin | Tool::Select))
        {
            e.select(Some(c.i));
            Drag::Pin {
                start: pixel,
                i: c.i,
                rect: c.rect,
                field,
            }
        } else if let Some(i) =
            hit.filter(|_| edge == 0 && (e.tool == Tool::Select || e.tool == Tool::Pin && pin_hit))
        {
            e.select(Some(i));
            Drag::Move { start: pixel, i }
        } else if !e.region.any() || edge != 0 || e.tool == Tool::Crop {
            let bounds = R::new(0, 0, e.source.w, e.source.h);
            if edge == 0 && !bounds.contains(src) {
                return self.paint();
            }
            e.select(None);
            Drag::Region {
                start: src,
                old: e.region,
                edge,
                copy: pressed(VK_CONTROL),
                save: pressed(VK_MENU),
            }
        } else if !e.region.contains(src) || e.tool == Tool::Select {
            e.select(None);
            return self.paint();
        } else if e.tool == Tool::Pin {
            Drag::PinClick {
                start: pixel,
                at: p,
                cancelled: false,
            }
        } else {
            e.select(None);
            let m = Mark::new(e.tool, pixel, e.color, e.width);
            let n = e.doc.f.marks.len();
            if n >= 10000 {
                return Err("Слишком много объектов.".into());
            }
            if e.tool == Tool::Text {
                return self.begin(n, m);
            }
            e.dragging = Some((n, m));
            Drag::Draw
        };
        let deferred = matches!(action, Drag::PinClick { .. });
        self.drag = Some(action);
        unsafe {
            KillTimer(self.hwnd, HOVER);
            SetCapture(self.hwnd);
        }
        if deferred && !self.layout.note.any() {
            Ok(())
        } else {
            self.paint()
        }
    }
    fn update_drag(&mut self) {
        let e = self.editor.as_mut().unwrap();
        let src = self.layout.to_src(e, self.cursor);
        let pixel = src - e.region.origin();
        let w = e.doc.f.image.w;
        let h = e.doc.f.image.h;
        match self.drag.as_mut() {
            Some(Drag::PinClick { at, cancelled, .. }) => {
                *cancelled |= at.dist(self.cursor) >= 4.;
            }
            Some(Drag::Region {
                start, old, edge, ..
            }) => {
                e.pending = Some(resized(
                    *start,
                    src,
                    *old,
                    *edge,
                    R::new(0, 0, e.source.w, e.source.h),
                ));
            }
            Some(Drag::Draw) => {
                if let Some((_, m)) = &mut e.dragging {
                    m.extend(pixel.clamp(w, h), pressed(VK_SHIFT))
                }
            }
            Some(Drag::Pin {
                start,
                i,
                rect,
                field,
            }) => {
                if e.dragging.is_some() || start.dist(pixel) * self.layout.z(e) > 2. {
                    let mut m = e
                        .draft
                        .as_ref()
                        .map(|(_, m)| m)
                        .unwrap_or_else(|| &e.doc.f.marks[*i])
                        .clone();
                    let delta = pixel - *start;
                    if *field {
                        m.label = Some(
                            callout::fit(e.doc.f.bounds(), rect.origin() + delta, rect.w, rect.h)
                                .origin(),
                        );
                    } else {
                        m.a = (m.a + delta).clamp(w, h);
                        m.b = m.a;
                        m.label = Some(rect.origin());
                    }
                    e.dragging = Some((*i, m));
                }
            }
            Some(Drag::Move { start, i }) => {
                let m = &e.doc.f.marks[*i];
                let mut delta = pixel - *start;
                if e.dragging.is_some() || start.dist(pixel) * self.layout.z(e) > 2. {
                    if m.kind == Tool::Pin {
                        delta = (m.a + delta).clamp(w, h) - m.a
                    }
                    let mut next = m.moved(delta);
                    if m.kind == Tool::Pin {
                        next.label = m.label;
                    }
                    e.dragging = Some((*i, next));
                }
            }
            Some(Drag::Pan { at, origin }) => {
                e.pan = *origin + (self.cursor - *at);
            }
            None => (),
        }
    }
    fn up(&mut self) -> Res {
        self.stop_edge();
        if self.drag.is_none() {
            return Ok(());
        }
        self.update_drag();
        unsafe {
            ReleaseCapture();
        }
        let e = self.editor.as_mut().unwrap();
        match self.drag.take().unwrap() {
            Drag::PinClick {
                start, cancelled, ..
            } => {
                if cancelled {
                    return Ok(());
                }
                let m = Mark::new(Tool::Pin, start, e.color, e.width);
                let n = e.doc.f.marks.len();
                return self.begin(n, m);
            }
            Drag::Region { copy, save, .. } => {
                if let Some(rect) = e.pending.take().filter(|r| r.any()) {
                    e.resize(rect)?;
                    if e.tool == Tool::Crop {
                        e.tool = Tool::Pin
                    }
                    self.monitor = monitor(self.area.origin() + self.cursor);
                    if copy || pressed(VK_CONTROL) {
                        return self.command(COPY);
                    }
                    if save || pressed(VK_MENU) {
                        return self.command(SAVE);
                    }
                }
            }
            Drag::Pan { .. } => (),
            Drag::Pin { .. } if e.draft.is_some() => {
                if let Some(next) = e.dragging.take() {
                    e.draft = Some(next);
                }
                unsafe {
                    SetFocus(self.edit);
                }
            }
            action => {
                if let Some((index, m)) = e.dragging.take() {
                    if m.a != m.b || !m.path.is_empty() || index < e.doc.f.marks.len() {
                        e.doc.put(index, m);
                        if matches!(action, Drag::Move { .. } | Drag::Pin { .. }) {
                            e.select(Some(index))
                        }
                    }
                } else if let Drag::Move { i, .. } | Drag::Pin { i, .. } = action {
                    let m = e.doc.f.marks[i].clone();
                    if matches!(m.kind, Tool::Pin | Tool::Text) {
                        return self.begin(i, m);
                    }
                }
            }
        }
        self.hover = 0;
        self.paint()
    }
    fn mouse_move(&mut self) -> Res {
        if self.drag.is_some() {
            if unsafe { GetCapture() } != self.hwnd {
                return self.command(CANCEL);
            }
            if matches!(self.drag, Some(Drag::Draw)) {
                self.advance_edge(std::time::Instant::now());
            }
            self.update_drag();
            if matches!(self.drag, Some(Drag::PinClick { .. })) {
                return Ok(());
            }
            return self.paint();
        }
        let e = self.editor.as_ref().unwrap();
        let p = self.cursor;
        let hover = self.layout.hit(p);
        let z = self.layout.z(e);
        let pixel = self.layout.pixel(e, p);
        let pin = self.layout.pin_at(e, p).is_some()
            || self.layout.badges.iter().any(|b| {
                b.c.dist(pixel) < (b.r as f64).max(8. / z) + 2. / z
                    || e.doc
                        .f
                        .marks
                        .get(b.i)
                        .is_some_and(|m| m.a.dist(pixel) < 6. / z)
            });
        let target = pin
            || (e.tool == Tool::Select
                && e.doc
                    .f
                    .marks
                    .iter()
                    .any(|m| m.kind != Tool::Pin && m.hit(pixel, 5. / z)));
        let cursor = if hover == TOOLBAR && self.layout.note.contains(p) && pin {
            IDC_SIZEALL
        } else if hover != 0 {
            IDC_HAND
        } else if pin && e.tool == Tool::Pin || target && e.tool == Tool::Select {
            IDC_SIZEALL
        } else {
            match self.layout.grip(e, p) {
                1 | 2 => IDC_SIZEWE,
                4 | 8 => IDC_SIZENS,
                5 | 10 => IDC_SIZENWSE,
                6 | 9 => IDC_SIZENESW,
                16 => IDC_SIZEALL,
                _ => IDC_CROSS,
            }
        };
        if CURSOR.get() != cursor {
            CURSOR.set(cursor);
            unsafe {
                SetCursor(LoadCursorW(null_mut(), cursor));
            }
        }
        let dirty = self.peek || hover != self.hover || !e.region.any();
        self.hover = hover;
        self.peek = false;
        unsafe {
            KillTimer(self.hwnd, HOVER);
            if hover != 0 || (pin && !e.legend) {
                SetTimer(self.hwnd, HOVER, if pin { 140 } else { 390 }, None);
            }
        }
        if self.motion.is_some() {
            return self.zoom_tick(std::time::Instant::now());
        }
        if dirty {
            self.paint()?
        }
        Ok(())
    }
}
