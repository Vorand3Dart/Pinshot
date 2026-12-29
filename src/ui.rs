use crate::*;
use Tool::*;
pub const NEW: u32 = 1;
pub const OPEN: u32 = 2;
pub const PASTE: u32 = 3;
pub const UNDO: u32 = 4;
pub const REDO: u32 = 5;
pub const SAVE_AS: u32 = 6;
pub const COPY: u32 = 7;
pub const MORE: u32 = 8;
pub const NOTES: u32 = 9;
pub const LEGEND: u32 = 10;
pub const SCALE: u32 = 13;
pub const FIT: u32 = 14;
pub const PALETTE: u32 = 16;
pub const WIDTH: u32 = 17;
pub const COMMIT: u32 = 18;
pub const CANCEL: u32 = 19;
pub const REMOVE: u32 = 20;
pub const SAVE: u32 = 21;
pub const TOOLS_START: u32 = 100;
pub const TEXT_EDIT: u32 = 26;
pub const HELP: u32 = 27;
pub const QUIT: u32 = 28;
pub const DELAY: u32 = 31;
pub const PRINT: u32 = 33;
pub const PROJECT: u32 = 34;
pub const PAIR: u32 = 35;
pub const ONLY_PINS: u32 = 36;
pub const WITH_NOTES: u32 = 37;
pub const UPLOAD: u32 = 38;
pub const PHOTOPEA: u32 = 39;
pub const SEARCH: u32 = 40;
pub const FOLDER: u32 = 41;
pub const CUSTOM_COLOR: u32 = 43;
pub const SETTINGS: u32 = 44;
pub const COLOR0: u32 = 50;
pub const WEIGHT0: u32 = 60;
pub const THICK: [i32; 6] = [2, 4, 6, 9, 12, 16];
pub const TOOLBAR: u32 = 99;
const SOFT: u32 = 0x32333b;
const LIT: u32 = 0x41424b;

#[derive(Default)]
pub struct Layout {
    pub buttons: Vec<(R, u32)>,
    pub area: R,
    pub picture: R,
    pub input: R,
    pub note: R,
    pub size_tag: R,
    pub badges: Vec<Badge>,
    pub cards: Vec<callout::Card>,
    pub damage: Option<R>,
}
impl Layout {
    pub fn hit(&self, p: P) -> u32 {
        self.buttons
            .iter()
            .rev()
            .find(|(r, _)| r.contains(p))
            .map_or(0, |(_, id)| *id)
    }
    fn add(&mut self, r: R, id: u32) {
        if r.any() {
            self.buttons.push((r, id))
        }
    }
}
pub struct Editor {
    pub doc: Doc,
    pub tool: Tool,
    pub selected: Option<usize>,
    pub draft: Option<(usize, Mark)>,
    pub color: u32,
    pub width: i32,
    pub legend: bool,
    pub zoom: f64,
    pub pan: P,
    pub dragging: Option<(usize, Mark)>,
    pub source: std::rc::Rc<Image>,
    pub region: R,
    pub pending: Option<R>,
    pub imported: bool,
    viewport: RefCell<Option<scale::Viewport>>,
    stroke: Cell<Option<damage::Stroke>>,
    metrics: RefCell<callout::Measurements>,
}
impl Editor {
    pub fn new(doc: Doc, imported: bool) -> Self {
        let source = doc.f.image.clone();
        let region = if imported {
            doc.f.bounds()
        } else {
            R::default()
        };
        Self {
            doc,
            tool: Pin,
            selected: None,
            draft: None,
            color: GOLD,
            width: 4,
            legend: true,
            zoom: 0.,
            pan: pt(0, 0),
            dragging: None,
            source,
            region,
            pending: None,
            imported,
            viewport: RefCell::default(),
            stroke: Cell::default(),
            metrics: RefCell::default(),
        }
    }
    pub fn resize(&mut self, r: R) -> Result<(), String> {
        self.pending = None;
        if !r.any() || r == self.region {
            return Ok(());
        }
        let mut doc = Doc::from_region(&self.source, r)?;
        let delta = self.region.origin() - r.origin();
        doc.f.marks = self
            .doc
            .f
            .marks
            .iter()
            .map(|m| m.moved(delta))
            .filter(|m| {
                if m.kind == Pin {
                    doc.f.bounds().contains(m.a)
                } else {
                    m.bounds().intersect(doc.f.bounds()).any()
                }
            })
            .collect();
        if self.region.any() {
            self.doc.change(doc.f, Some(self.region));
        } else {
            self.doc = doc;
        }
        self.region = r;
        self.select(None);
        Ok(())
    }
    pub fn undo(&mut self, redo: bool) -> Res {
        self.doc.undo(redo, &self.source, &mut self.region)?;
        self.select(None);
        Ok(())
    }
    pub fn fit(&mut self) {
        self.zoom = 0.;
        self.pan = pt(0, 0)
    }
    pub fn effective(&self) -> Frame {
        let mut f = self.doc.f.clone();
        if let Some((i, m)) = self.dragging.as_ref().or(self.draft.as_ref()) {
            if m.kind != Crop {
                if *i < f.marks.len() {
                    f.marks[*i] = m.clone()
                } else {
                    f.marks.push(m.clone())
                }
            }
        }
        f
    }
    pub fn select(&mut self, index: Option<usize>) {
        self.selected = index;
        if let Some(m) = index.and_then(|i| self.doc.f.marks.get(i)) {
            self.color = m.color;
            self.width = m.width
        }
    }
    pub fn begin(&mut self, i: usize, m: Mark) {
        self.select(Some(i));
        self.draft = Some((i, m));
    }
    pub fn finish(&mut self, keep: bool) {
        if let Some((i, mut m)) = self.draft.take() {
            m.text = m.text.trim().to_string();
            if keep && !m.text.is_empty() {
                self.doc.put(i, m);
                self.select(Some(i))
            } else {
                self.select(None)
            }
        }
    }
    pub fn set_style(&mut self, col: Option<u32>, width: Option<i32>) {
        if let Some(c) = col {
            self.color = c
        }
        if let Some(t) = width {
            self.width = t
        }
        let change = |m: &mut Mark| {
            if let Some(c) = col {
                m.color = c
            }
            if let Some(t) = width {
                m.width = t
            }
        };
        if let Some((_, m)) = &mut self.draft {
            change(m)
        } else if let Some(i) = self.selected {
            if let Some(mut m) = self.doc.f.marks.get(i).cloned() {
                change(&mut m);
                self.doc.put(i, m)
            }
        }
    }
    pub fn hit(&self, p: P, z: f64) -> Option<usize> {
        let f = &self.doc.f;
        if !self.legend {
            for b in f.badges() {
                if b.c.dist(p) < (b.r as f64).max(8. / z) + 2. / z
                    || f.marks[b.i].a.dist(p) < 6. / z
                {
                    return Some(b.i);
                }
            }
        }
        f.marks
            .iter()
            .enumerate()
            .rev()
            .find(|(_, m)| m.kind != Pin && m.hit(p, 5. / z))
            .map(|(i, _)| i)
    }
    pub fn zoom_at(&mut self, wanted: f64, p: P, l: &Layout) {
        zoom::Anchor::new(p, l).place(self, l, wanted);
    }
}

fn icon(d: &Draw, tool: Tool, c: P, col: u32) {
    let q = |x, y| c + pt(x, y);
    let l = |x, y, a, b| d.line(q(x, y), q(a, b), 2, col);
    match tool {
        Select => d.path(&[q(-6, -8), q(8, 1), q(1, 2), q(-2, 8), q(-6, -8)], 2, col),
        Pin => {
            d.outline(R::new(c.x - 8, c.y - 8, 16, 14), 2, col, true);
            l(-6, 4, -8, 8);
            l(-8, 8, -1, 6);
            l(-3, -2, 3, -2);
            l(-3, 1, 0, 1);
        }
        Arrow => {
            l(-7, 7, 7, -7);
            l(7, -7, -3, -7);
            l(7, -7, 7, 3);
        }
        Line => l(-7, 7, 7, -7),
        Pen | Marker => {
            d.path(
                &[q(-7, 7), q(-6, 2), q(4, -8), q(8, -4), q(-2, 6), q(-7, 7)],
                2,
                col,
            );
            l(2, -6, 6, -2);
            if tool == Marker {
                l(-8, 8, 8, 8);
                l(-4, 1, 0, 5);
            }
        }
        Box => d.outline(R::new(c.x - 8, c.y - 6, 16, 12), 2, col, false),
        Oval => d.outline(R::new(c.x - 8, c.y - 7, 16, 14), 2, col, true),
        Text => {
            l(-7, -7, 7, -7);
            l(0, -7, 0, 7);
            l(-3, 7, 3, 7);
            l(-7, -7, -7, -4);
            l(7, -7, 7, -4);
        }
        Cover => {
            d.outline(R::new(c.x - 8, c.y - 6, 16, 12), 2, col, false);
            l(-7, 5, 4, -6);
            l(0, 6, 8, -2);
            l(-8, -1, -3, -6);
        }
        Crop => {
            l(-5, -9, -5, 5);
            l(-5, 5, 9, 5);
            l(-9, -5, 5, -5);
            l(5, -5, 5, 9);
        }
    }
}
struct Ui<'a, 'b> {
    d: &'a Draw<'b>,
    l: Layout,
    hover: u32,
}
impl Ui<'_, '_> {
    fn btn(&mut self, id: u32, r: R, s: &str, bg: u32) {
        let fg = if bg == GOLD { DARK } else { WHITE };
        let hover = id == self.hover;
        if bg != 0 || hover {
            self.d.round(
                r,
                8,
                if hover {
                    if bg == GOLD {
                        0xffc264
                    } else {
                        LIT
                    }
                } else {
                    bg
                },
            )
        }
        self.d.center(s, r, 14, fg, bg == GOLD);
        self.l.add(r, id);
    }
}
impl Layout {
    pub fn new(e: &Editor, w: i32, h: i32) -> Self {
        let area = R::new(0, 0, w, h);
        let size = pt(e.source.w, e.source.h);
        let fit = if e.imported {
            ((w - 165).max(1) as f64 / size.x as f64)
                .min((h - 150).max(1) as f64 / size.y as f64)
                .min(2.)
        } else {
            1.
        };
        let pixels = size.scale(if e.zoom > 0. { e.zoom } else { fit });
        let center = area.mid() + e.pan;
        let picture = R::new(
            center.x - pixels.x / 2,
            center.y - pixels.y / 2,
            pixels.x.max(1),
            pixels.y.max(1),
        );
        Self {
            area,
            picture,
            ..Default::default()
        }
    }
    pub fn z(&self, e: &Editor) -> f64 {
        self.picture.w as f64 / e.source.w as f64
    }
    pub fn to_src(&self, e: &Editor, p: P) -> P {
        let q = p - self.picture.origin();
        pt(
            (q.x as f64 * e.source.w as f64 / self.picture.w as f64).round() as i32,
            (q.y as f64 * e.source.h as f64 / self.picture.h as f64).round() as i32,
        )
    }
    pub fn project(&self, e: &Editor, p: P) -> P {
        self.picture.origin()
            + pt(
                (p.x as f64 * self.picture.w as f64 / e.source.w as f64).round() as i32,
                (p.y as f64 * self.picture.h as f64 / e.source.h as f64).round() as i32,
            )
    }
    pub fn pixel(&self, e: &Editor, p: P) -> P {
        self.to_src(e, p) - e.region.origin()
    }
    pub fn frame(&self, e: &Editor) -> R {
        let r = e.pending.unwrap_or(e.region);
        R::between(
            self.project(e, r.origin()),
            self.project(e, pt(r.right(), r.bottom())),
        )
    }
    pub fn grip(&self, e: &Editor, p: P) -> u8 {
        let a = self.frame(e);
        if self.size_tag.contains(p) {
            return 16;
        }
        if !a.any() || !a.inset(-6).contains(p) {
            return 0;
        }
        let x = if (a.x - p.x).abs() <= 5 && p.x <= a.mid().x {
            1
        } else if (a.right() - p.x).abs() <= 5 {
            2
        } else {
            0
        };
        let y = if (a.y - p.y).abs() <= 5 && p.y <= a.mid().y {
            4
        } else if (a.bottom() - p.y).abs() <= 5 {
            8
        } else {
            0
        };
        if a.contains(p) {
            if !matches!(e.tool, Pin | Select | Crop) {
                return 0;
            }
            // Inside the image only the visible handles and the actual
            // one-pixel outline can resize it, not a strip of editing space.
            let handle = (x != 0 && (y != 0 || (p.y - a.mid().y).abs() <= 5))
                || (y != 0 && (p.x - a.mid().x).abs() <= 5);
            if !handle && a.inset(1).contains(p) {
                return 0;
            }
        }
        x + y
    }
}
fn action_icon(d: &Draw, id: u32, p: P, c: u32) {
    let q = |x, y| p + pt(x, y);
    let line = |x, y, u, v| d.line(q(x, y), q(u, v), 2, c);
    match id {
        UNDO | REDO => {
            let k = if id == UNDO { 1 } else { -1 };
            d.path(&[q(-2 * k, -7), q(-7 * k, -2), q(-2 * k, 3)], 2, c);
            d.path(
                &[q(-7 * k, -2), q(3 * k, -2), q(7 * k, 2), q(7 * k, 6)],
                2,
                c,
            );
        }
        COPY => {
            d.outline(R::new(p.x - 2, p.y - 2, 10, 10), 2, c, false);
            d.path(&[q(3, -6), q(3, -8), q(-8, -8), q(-8, 3), q(-6, 3)], 2, c);
        }
        SAVE_AS => {
            line(0, -8, 0, 3);
            d.path(&[q(-5, -2), q(0, 3), q(5, -2)], 2, c);
            d.path(&[q(-8, 4), q(-8, 8), q(8, 8), q(8, 4)], 2, c);
        }
        UPLOAD => {
            line(0, 6, 0, -8);
            d.path(&[q(-5, -3), q(0, -8), q(5, -3)], 2, c);
            d.path(&[q(-8, 4), q(-8, 8), q(8, 8), q(8, 4)], 2, c);
        }
        NOTES => {
            for y in [-6, 0, 6] {
                line(-3, y, 7, y);
                d.dot(q(-7, y), 1, c)
            }
        }
        MORE => {
            for x in [-6, 0, 6] {
                d.dot(q(x, 0), 2, c)
            }
        }
        CANCEL => {
            line(-5, -5, 5, 5);
            line(-5, 5, 5, -5);
        }
        _ => (),
    }
}
pub fn hint(id: u32) -> String {
    if let Some((_, key, label)) = id
        .checked_sub(TOOLS_START)
        .and_then(|i| TOOLS.get(i as usize))
    {
        return format!("{}   {}", label, *key as char);
    }
    match id {
        SAVE_AS => "Сохранить как…   Ctrl + Shift + S",
        COPY => "Копировать снимок   Ctrl + C",
        NOTES => "Текст с координатами   Ctrl + Shift + C",
        UPLOAD => "Временная ссылка   Ctrl + D",
        MORE => "Другие действия",
        CANCEL => "Закрыть   Esc",
        UNDO => "Отменить   Ctrl + Z",
        REDO => "Повторить   Ctrl + Y",
        WIDTH => "Толщина линии",
        PALETTE => "Цвет",
        _ => "",
    }
    .into()
}
fn keep(x: i32, length: i32, lo: i32, hi: i32) -> i32 {
    x.clamp(lo, (hi - length).max(lo))
}
pub fn render(
    out: &mut Image,
    e: &Editor,
    hover: u32,
    at: P,
    drag: bool,
    screen: R,
    peek: bool,
) -> Result<Layout, String> {
    let (w, h) = (out.w, out.h);
    let mut layout = Layout::new(e, w, h);
    let pic = layout.picture;
    let full = layout.area;
    let r = layout.frame(e);
    let z = layout.z(e);
    let native = pic == full && out.w == e.source.w && out.h == e.source.h;
    let view = r.intersect(full);
    let current;
    let f = if e.dragging.is_some() || e.draft.is_some() {
        current = e.effective();
        &current
    } else {
        &e.doc.f
    };
    let editing = e
        .draft
        .as_ref()
        .filter(|(_, m)| m.kind == Pin)
        .map(|(i, _)| *i);
    if view.any() && e.region.any() {
        if e.legend || editing.is_some() {
            layout.cards = e.metrics.borrow_mut().layout(f, out)?;
        } else {
            layout.badges = f.badges();
        }
    }
    let stroke = if drag && view.any() {
        damage::Stroke::new(e, &layout, screen)
    } else {
        None
    };
    let last = e.stroke.take();
    layout.damage = stroke.and_then(|s| s.changed(last));
    if drag && !native {
        let mut cache = e.viewport.borrow_mut();
        if let (Some(buf), Some(part)) = (cache.as_mut(), layout.damage) {
            buf.restore(out, part);
        } else {
            layout.damage = None;
            scale::Viewport::render(&mut cache, out, &e.source, pic, r);
        }
    } else {
        e.viewport.take();
        if native {
            preview::restore(out, &e.source, layout.damage.unwrap_or(full), view);
        } else {
            scale::draw(out, &e.source, pic, view);
        }
    }
    let draw = out.draw()?;
    let d = &draw;
    let mut ui = Ui {
        d,
        l: layout,
        hover,
    };
    if !view.any() {
        d.line(pt(at.x, 0), pt(at.x, h - 1), 1, 0x70ffffff);
        d.line(pt(0, at.y), pt(w - 1, at.y), 1, 0x70ffffff);
        let msg = "Выделите область    ·    Ctrl — копия    ·    Esc — отмена";
        let tip = R::new(
            keep(at.x - 195, 390, screen.x + 6, screen.right() - 6),
            if at.y + 73 < screen.bottom() {
                at.y + 32
            } else {
                at.y - 65
            },
            390,
            32,
        );
        d.round(tip, 8, SIDE);
        d.center(msg, tip, 13, WHITE, false);
        return Ok(ui.l);
    }
    let dirty = ui.l.damage.unwrap_or(full);
    if e.region.any() && dirty.intersect(view).any() {
        let cards = (e.legend || editing.is_some()).then_some(ui.l.cards.as_slice());
        f.paint_marks(d, r, view.intersect(dirty), e.selected, cards, editing);
    }
    if ui.l.damage.is_some() {
        d.clip(dirty);
    }
    d.outline(r, 1, GOLD, false);
    let region = e.pending.unwrap_or(e.region);
    let mut size = format!("{} × {}", region.w, region.h);
    if (z - 1.).abs() > 0.01 {
        size.push_str(&format!("  ·  {:.0}%", z * 100.))
    }
    let width = if size.len() > 16 { 164 } else { 110 };
    let tag = R::new(
        keep(view.x, width, screen.x + 4, screen.right() - 4),
        if view.y > screen.y + 33 {
            view.y - 31
        } else {
            view.y + 7
        },
        width,
        25,
    );
    ui.l.size_tag = tag;
    if tag.inset(-2).intersect(dirty).any() {
        d.round(tag, 6, SIDE);
        d.center(&size, tag, 12, WHITE, true);
    }
    e.stroke.set(stroke);
    if !drag {
        for x in [r.x, r.mid().x, r.right()] {
            for y in [r.y, r.mid().y, r.bottom()] {
                if x != r.mid().x || y != r.mid().y {
                    d.dot(pt(x, y), 4, DARK);
                    d.dot(pt(x, y), 3, GOLD)
                }
            }
        }
    }
    if drag && editing.is_none() {
        return Ok(ui.l);
    }
    let gap = ((screen.h - 32) / 12).clamp(23, 35);
    let th = 12 * gap + 8;
    let x = if r.right() + 53 <= screen.right() {
        r.right() + 7
    } else if r.x - 53 >= screen.x {
        r.x - 51
    } else {
        screen.right() - 51
    };
    let y = keep(r.y, th, screen.y + 6, screen.bottom() - 6);
    let tools = R::new(x, y, 44, th);
    ui.l.add(tools, TOOLBAR);
    d.round(tools, 10, SIDE);
    for (i, (tool, _, _)) in TOOLS.iter().take(10).enumerate() {
        let a = R::new(x + 5, y + 5 + i as i32 * gap, 34, gap - 2);
        let active = e.tool == *tool;
        let id = TOOLS_START + i as u32;
        if active || id == hover {
            d.round(a, 7, if active { GOLD } else { LIT })
        }
        ui.l.add(a, id);
        icon(d, *tool, a.mid(), if active { DARK } else { WHITE });
    }
    for (i, id) in [(10, PALETTE), (11, WIDTH)] {
        let a = R::new(x + 5, y + 5 + i * gap, 34, gap - 2);
        ui.btn(id, a, "", 0);
        if id == PALETTE {
            d.dot(a.mid(), 10, 0xa4a5b0);
            d.dot(a.mid(), 9, e.color)
        } else {
            d.line(
                a.mid() - pt(6, 0),
                a.mid() + pt(6, 0),
                e.width.min(12),
                WHITE,
            )
        }
    }
    let bw = 8 * 35 + 8;
    let mut bx = keep(r.right() - bw, bw, screen.x + 5, screen.right() - 6);
    let by = if r.bottom() + 51 <= screen.bottom() {
        r.bottom() + 7
    } else if r.y - 51 >= screen.y {
        r.y - 49
    } else {
        screen.bottom() - 50
    };
    if tools.intersect(R::new(bx, by, bw, 43)).any() {
        bx = if x - bw - 6 >= screen.x {
            x - bw - 6
        } else {
            x + 50
        }
    }
    d.round(R::new(bx, by, bw, 43), 10, SIDE);
    ui.l.add(R::new(bx, by, bw, 43), TOOLBAR);
    for (i, id) in [UNDO, REDO, UPLOAD, NOTES, MORE, SAVE_AS, COPY, CANCEL]
        .into_iter()
        .enumerate()
    {
        let a = R::new(bx + 5 + i as i32 * 35, by + 5, 33, 33);
        let active = match id {
            UNDO => e.doc.can(false),
            REDO => e.doc.can(true),
            NOTES => f.pins().next().is_some(),
            _ => true,
        };
        if active {
            ui.btn(id, a, "", if id == COPY { GOLD } else { 0 })
        }
        action_icon(
            d,
            id,
            a.mid(),
            if id == COPY {
                DARK
            } else if active {
                WHITE
            } else {
                0x686976
            },
        );
    }
    if let Some(i) = editing {
        let m = &f.marks[i];
        let c = *ui.l.cards.iter().find(|c| c.i == i).unwrap();
        let pos = ui.l.project(e, e.region.origin() + c.rect.origin());
        let a = ui.l.project(e, e.region.origin() + m.a);
        let width = 292.min(screen.w - 10).max(140);
        let left = keep(pos.x, width, screen.x + 4, screen.right() - 4);
        let mut top = keep(pos.y, 124, screen.y + 4, screen.bottom() - 4);
        if R::new(left, top, width, 124).inset(-9).contains(a) {
            top = if a.y - 146 >= screen.y {
                a.y - 144
            } else {
                a.y + 18
            };
            top = keep(top, 124, screen.y + 4, screen.bottom() - 4);
        }
        let card = R::new(left, top, width, 124);
        ui.l.note = card;
        // Mask any toolbar buttons under the editor before adding its actions.
        ui.l.add(card, TOOLBAR);
        callout::leader(d, a, card, 2, m.color);
        callout::dot(d, a, 7, m.color);
        d.round(card.inset(-2), 10, m.color);
        d.round(card, 9, SIDE);
        number(d, pt(left + 23, top + 23), 13, m.color, c.n);
        for off in [0, 5, 10] {
            for x in [20, 26] {
                d.dot(pt(left + x, top + 47 + off), 1, DIM);
            }
        }
        ui.l.input = R::new(left + 45, top + 10, width - 56, 70);
        d.round(ui.l.input.inset(-4), 5, DARK);
        d.text(
            "Shift + Enter — строка",
            R::new(left + 10, top + 96, width - 135, 23),
            12,
            DIM,
            false,
        );
        ui.btn(CANCEL, R::new(card.right() - 125, top + 89, 28, 28), "×", 0);
        ui.btn(
            COMMIT,
            R::new(card.right() - 92, top + 89, 85, 28),
            "Готово ↵",
            GOLD,
        );
    } else if let Some((_, m)) = &e.draft {
        let a = ui.l.project(e, e.region.origin() + m.a);
        let width = 326;
        let left = keep(
            if a.x + width + 18 < screen.right() {
                a.x + 18
            } else {
                a.x - width - 18
            },
            width,
            screen.x + 4,
            screen.right() - 4,
        );
        let mut top = keep(a.y + 17, 159, screen.y + 4, screen.bottom() - 4);
        if top < a.y && a.y - 175 > screen.y {
            top = a.y - 175
        }
        let card = R::new(left, top, width, 158);
        ui.l.note = card;
        d.round(card.inset(-1), 10, 0x51525c);
        d.round(card, 10, SIDE);
        d.text(
            "Надпись",
            R::new(left + 10, top + 8, 205, 25),
            14,
            WHITE,
            true,
        );
        ui.l.input = R::new(left + 13, top + 40, width - 26, 66);
        d.round(ui.l.input.inset(-4), 6, DARK);
        ui.btn(CANCEL, R::new(left + 288, top + 3, 30, 29), "×", 0);
        d.text(
            "Shift + Enter — новая строка",
            R::new(left + 9, top + 124, 202, 25),
            12,
            DIM,
            false,
        );
        ui.btn(
            COMMIT,
            R::new(left + 211, top + 116, 105, 33),
            "Готово   ↵",
            GOLD,
        );
    } else if peek && hover != 0 {
        let msg = hint(hover);
        if !msg.is_empty() {
            let width = (msg.chars().count() as i32 * 8 + 25).max(80);
            let tip = R::new(
                keep(at.x - width / 2, width, screen.x + 5, screen.right() - 6),
                if at.y - 50 < screen.y {
                    at.y + 32
                } else {
                    at.y - 46
                },
                width,
                28,
            );
            d.round(tip, 7, SOFT);
            d.center(&msg, tip, 13, WHITE, false);
        }
    } else if hover == 0 && peek && !e.legend {
        if let Some(m) = e
            .hit(ui.l.pixel(e, at), z)
            .and_then(|i| f.marks.get(i))
            .filter(|m| m.kind == Pin)
        {
            let high = (d.measure(&m.text, 265, 14) + 24).min(screen.h / 2);
            let a = R::new(
                keep(at.x + 18, 289, screen.x + 4, screen.right() - 5),
                keep(at.y + 15, high, screen.y + 4, screen.bottom() - 4),
                289,
                high,
            );
            d.round(a, 9, SIDE);
            d.text(&m.text, a.inset(10), 14, WHITE, false);
        }
    }
    Ok(ui.l)
}
