use crate::*;
use serde::{Deserialize, Serialize};
use std::{
    ops::{Add, Sub},
    rc::Rc,
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct P {
    pub x: i32,
    pub y: i32,
}
pub fn pt(x: i32, y: i32) -> P {
    P { x, y }
}
impl P {
    pub fn dist(self, b: P) -> f64 {
        ((self.x - b.x) as f64).hypot((self.y - b.y) as f64)
    }
    pub fn scale(self, k: f64) -> P {
        pt(
            (self.x as f64 * k).round() as i32,
            (self.y as f64 * k).round() as i32,
        )
    }
    pub fn clamp(self, w: i32, h: i32) -> P {
        pt(self.x.clamp(0, w - 1), self.y.clamp(0, h - 1))
    }
}
impl Add for P {
    type Output = P;
    fn add(self, b: P) -> P {
        pt(self.x + b.x, self.y + b.y)
    }
}
impl Sub for P {
    type Output = P;
    fn sub(self, b: P) -> P {
        pt(self.x - b.x, self.y - b.y)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct R {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
impl R {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }
    pub fn between(a: P, b: P) -> Self {
        Self::new(
            a.x.min(b.x),
            a.y.min(b.y),
            (b.x - a.x).abs(),
            (b.y - a.y).abs(),
        )
    }
    pub fn right(self) -> i32 {
        self.x + self.w
    }
    pub fn bottom(self) -> i32 {
        self.y + self.h
    }
    pub fn mid(self) -> P {
        pt(self.x + self.w / 2, self.y + self.h / 2)
    }
    pub fn origin(self) -> P {
        pt(self.x, self.y)
    }
    pub fn contains(self, p: P) -> bool {
        p.x >= self.x && p.x < self.right() && p.y >= self.y && p.y < self.bottom()
    }
    pub fn inset(self, k: i32) -> Self {
        Self::new(self.x + k, self.y + k, self.w - 2 * k, self.h - 2 * k)
    }
    pub fn union(self, b: R) -> Self {
        let a = pt(self.x.min(b.x), self.y.min(b.y));
        Self::between(
            a,
            pt(self.right().max(b.right()), self.bottom().max(b.bottom())),
        )
    }
    pub fn intersect(self, b: R) -> Self {
        let x = self.x.max(b.x);
        let y = self.y.max(b.y);
        Self::new(
            x,
            y,
            (self.right().min(b.right()) - x).max(0),
            (self.bottom().min(b.bottom()) - y).max(0),
        )
    }
    pub fn any(self) -> bool {
        self.w > 0 && self.h > 0
    }
}
pub fn around(p: P, r: i32) -> R {
    R::new(p.x - r, p.y - r, 2 * r, 2 * r)
}
pub const GOLD: u32 = 0xffb343;
pub const WHITE: u32 = 0xf1f2f7;
pub const DARK: u32 = 0x17181d;
pub const DIM: u32 = 0xabadba;
pub const SIDE: u32 = 0x202126;
pub const COLORS: [u32; 7] = [
    GOLD, 0xff565d, 0x49dba2, 0x55bcff, 0xbb90ff, 0xffffff, 0x191a20,
];
pub fn contrast(c: u32) -> u32 {
    if 3 * (c >> 16) + 6 * ((c >> 8) & 255) + (c & 255) > 1330 {
        DARK
    } else {
        WHITE
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize, Eq)]
pub enum Tool {
    Select,
    Pin,
    Arrow,
    Line,
    Pen,
    Marker,
    Box,
    Oval,
    Text,
    Cover,
    Crop,
}
use Tool::*;
pub const TOOLS: [(Tool, u8, &str); 11] = [
    (Select, b'V', "Перемещение"),
    (Pin, b'P', "Точка с комментарием"),
    (Arrow, b'A', "Стрелка"),
    (Line, b'L', "Линия"),
    (Pen, b'B', "Карандаш"),
    (Marker, b'H', "Маркер"),
    (Box, b'R', "Рамка"),
    (Oval, b'O', "Эллипс"),
    (Text, b'T', "Текст"),
    (Cover, b'X', "Скрыть участок"),
    (Crop, b'C', "Выделить заново"),
];

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Mark {
    pub kind: Tool,
    pub a: P,
    pub b: P,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<P>,
    pub color: u32,
    pub width: i32,
    pub text: String,
    pub path: Vec<P>,
}
impl Mark {
    pub fn new(kind: Tool, p: P, color: u32, width: i32) -> Self {
        Self {
            kind,
            a: p,
            b: p,
            label: None,
            color,
            width,
            text: String::new(),
            path: if matches!(kind, Pen | Marker) {
                vec![p]
            } else {
                vec![]
            },
        }
    }
    pub fn moved(&self, d: P) -> Self {
        let mut m = self.clone();
        m.a = m.a + d;
        m.b = m.b + d;
        m.label = m.label.map(|p| p + d);
        for p in &mut m.path {
            *p = *p + d;
        }
        m
    }
    pub fn bounds(&self) -> R {
        if self.kind == Text {
            return R::new(
                self.a.x,
                self.a.y,
                (self
                    .text
                    .lines()
                    .map(|s| s.chars().count())
                    .max()
                    .unwrap_or(1) as i32
                    + 1)
                    * (12 + self.width * 2),
                (self.text.lines().count() as i32 + 1) * (18 + self.width * 3),
            );
        }
        let (mut a, mut b) = (self.a, self.a);
        for p in self.path.iter().chain([&self.b]) {
            a.x = a.x.min(p.x);
            a.y = a.y.min(p.y);
            b.x = b.x.max(p.x);
            b.y = b.y.max(p.y);
        }
        R::between(a, b).inset(-self.width)
    }
    pub fn hit(&self, p: P, t: f64) -> bool {
        let segment = |a: P, b: P| {
            let d = b - a;
            let q = p - a;
            let k = ((d.x as f64 * q.x as f64 + d.y as f64 * q.y as f64)
                / a.dist(b).powi(2).max(1.))
            .clamp(0., 1.);
            (a + d.scale(k)).dist(p)
                <= t + self.width as f64 * if self.kind == Marker { 2. } else { 0.6 }
        };
        match self.kind {
            Arrow | Line => segment(self.a, self.b),
            Marker | Pen => {
                self.path.windows(2).any(|v| segment(v[0], v[1])) || self.a.dist(p) <= t
            }
            _ => self.bounds().inset(-(t as i32)).contains(p),
        }
    }
    pub fn extend(&mut self, p: P, shift: bool) {
        let d = p - self.a;
        self.b = if shift && matches!(self.kind, Line | Arrow) {
            let rad = std::f64::consts::FRAC_PI_4;
            let angle = ((d.y as f64).atan2(d.x as f64) / rad).round() * rad;
            self.a
                + pt(
                    (angle.cos() * p.dist(self.a)).round() as i32,
                    (angle.sin() * p.dist(self.a)).round() as i32,
                )
        } else if shift && matches!(self.kind, Box | Oval | Crop) {
            let l = d.x.abs().min(d.y.abs());
            self.a + pt(d.x.signum() * l, d.y.signum() * l)
        } else {
            p
        };
        if matches!(self.kind, Pen | Marker) {
            if shift {
                self.path = vec![self.a, p]
            } else if self.path.last() != Some(&p) {
                self.path.push(p)
            }
        }
    }
}
#[derive(Clone)]
pub struct Frame {
    pub image: Rc<Image>,
    pub marks: Vec<Mark>,
}
pub struct Doc {
    pub f: Frame,
    past: Vec<Revision>,
    future: Vec<Revision>,
}
// History keeps only coordinates and annotations. Old crops share the
// frozen source and are materialized only when an undo crosses a crop.
struct Revision {
    region: Option<R>,
    marks: Vec<Mark>,
}
impl Doc {
    pub fn new(img: Image) -> Self {
        Self::from_image(Rc::new(img))
    }
    fn from_image(image: Rc<Image>) -> Self {
        Self {
            f: Frame {
                image,
                marks: vec![],
            },
            past: vec![],
            future: vec![],
        }
    }
    pub fn from_region(source: &Rc<Image>, r: R) -> Result<Self, String> {
        if r == R::new(0, 0, source.w, source.h) {
            Ok(Self::from_image(source.clone()))
        } else {
            Ok(Self::new(source.crop(r)?))
        }
    }
    pub fn change(&mut self, next: Frame, previous: Option<R>) {
        self.future.clear();
        let marks = std::mem::replace(&mut self.f, next).marks;
        self.past.push(Revision {
            region: previous,
            marks,
        });
        if self.past.len() > 80 {
            self.past.remove(0);
        }
    }
    pub fn put(&mut self, i: usize, m: Mark) {
        if self.f.marks.get(i) == Some(&m) {
            return;
        }
        let mut next = self.f.clone();
        if i < next.marks.len() {
            next.marks[i] = m
        } else {
            next.marks.push(m)
        }
        self.change(next, None);
    }
    pub fn delete(&mut self, i: usize) {
        if i < self.f.marks.len() {
            let mut next = self.f.clone();
            next.marks.remove(i);
            self.change(next, None);
        }
    }
    pub fn undo(&mut self, redo: bool, source: &Rc<Image>, region: &mut R) -> Res {
        let (src, dst) = if redo {
            (&mut self.future, &mut self.past)
        } else {
            (&mut self.past, &mut self.future)
        };
        let Some(next) = src.last() else {
            return Ok(());
        };
        let old_region = if let Some(to) = next.region {
            self.f.image = Self::from_region(source, to)?.f.image;
            Some(std::mem::replace(region, to))
        } else {
            None
        };
        if let Some(n) = src.pop() {
            let marks = std::mem::replace(&mut self.f.marks, n.marks);
            dst.push(Revision {
                region: old_region,
                marks,
            });
        }
        Ok(())
    }
    pub fn can(&self, redo: bool) -> bool {
        if redo {
            !self.future.is_empty()
        } else {
            !self.past.is_empty()
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Badge {
    pub i: usize,
    pub n: usize,
    pub c: P,
    pub r: i32,
}
pub fn number(d: &Draw, c: P, r: i32, color: u32, n: usize) {
    d.dot(c, r, color);
    d.center(
        &n.to_string(),
        around(c, r + 1),
        if n < 100 { r } else { r * 4 / 5 },
        contrast(color),
        true,
    );
}
pub fn shape(d: &Draw, m: &Mark, base: P, z: f64) {
    let sc = |p: P| base + p.scale(z);
    let (a, b) = (sc(m.a), sc(m.b));
    let r = R::between(a, b);
    let t = ((m.width as f64 * z).round() as i32).max(1);
    let c = m.color;
    match m.kind {
        Box | Oval => d.outline(r, t, c, m.kind == Oval),
        Pen | Marker => d.path(
            &m.path.iter().copied().map(sc).collect::<Vec<_>>(),
            if m.kind == Pen { t } else { 4 * t },
            if m.kind == Pen { c } else { 0x66000000 | c },
        ),
        Line => d.line(a, b, t, c),
        Cover => d.rect(r, 0x15161b),
        Arrow => {
            let v = (b - a).scale(1. / a.dist(b).max(1.));
            let length = (t as f64 * 5.5).min(0.65 * a.dist(b));
            let v = if length > 0. {
                (b - a).scale(length / a.dist(b))
            } else {
                v
            };
            let normal = pt(-v.y, v.x).scale(0.42);
            d.line(a, b - v.scale(0.76), t, c);
            d.triangle(b, b - v + normal, b - v - normal, c);
        }
        Text => {
            let sz = ((12. + 2.5 * m.width as f64) * z).round() as i32;
            for p in [pt(1, 1), pt(-1, 1), pt(1, -1), pt(-1, -1), pt(0, 0)] {
                d.text(
                    &m.text,
                    R::new(a.x + p.x, a.y + p.y, 32000, 32000),
                    sz,
                    if p == pt(0, 0) { c } else { contrast(c) },
                    true,
                );
            }
        }
        _ => (),
    }
}
impl Frame {
    pub fn bounds(&self) -> R {
        R::new(0, 0, self.image.w, self.image.h)
    }
    pub fn pins(&self) -> impl Iterator<Item = (usize, &Mark)> {
        self.marks.iter().enumerate().filter(|(_, m)| m.kind == Pin)
    }
    pub fn feedback(&self) -> String {
        let (w, h) = (self.image.w, self.image.h);
        let mut s =
            format!("Замечания к снимку {w} × {h} px. Начало координат — левый верхний угол.\r\n");
        for (i, (_, m)) in self.pins().enumerate() {
            let P { x, y } = m.a;
            s.push_str(&format!(
                "{}. [x={x}, y={y} · {:.1}%, {:.1}%] {}\r\n",
                i + 1,
                100. * x as f64 / w as f64,
                100. * y as f64 / h as f64,
                m.text.replace("\r\n", "\n").replace('\n', "\r\n   ")
            ));
        }
        s
    }
    pub fn badges(&self) -> Vec<Badge> {
        let (w, h) = (self.image.w, self.image.h);
        let mut badges: Vec<Badge> = vec![];
        let pins = self.pins().collect::<Vec<_>>();
        for (j, &(i, m)) in pins.iter().enumerate() {
            let r = (w.max(h) / 85).clamp(14, 44).min(w.min(h) / 3).max(1);
            let pad = (r + 3).min(w.min(h) / 2);
            let mut best = (i32::MAX, m.a);
            for k in 0..24 {
                let angle = ((k % 8) - 1) as f64 * std::f64::consts::FRAC_PI_4;
                let len = (2.35 + (k / 8) as f64 * 2.2) * r as f64;
                let p = m.a + pt((len * angle.cos()) as i32, (len * angle.sin()) as i32);
                let p = pt(p.x.clamp(pad, w - pad), p.y.clamp(pad, h - pad));
                let mut cost = k;
                for (_, other) in &pins {
                    if p.dist(other.a) < r as f64 * 1.6 {
                        cost += 100
                    }
                }
                for other in &badges {
                    if p.dist(other.c) < (2 * r + 4) as f64 {
                        cost += 500
                    }
                }
                if cost < best.0 {
                    best = (cost, p)
                }
                if best.0 <= k {
                    break;
                }
            }
            badges.push(Badge {
                i,
                n: j + 1,
                c: best.1,
                r,
            });
        }
        badges
    }
    pub fn paint_marks(
        &self,
        d: &Draw,
        r: R,
        clip: R,
        selected: Option<usize>,
        cards: Option<&[callout::Card]>,
        editing: Option<usize>,
    ) {
        let z = r.w as f64 / self.image.w as f64;
        let sc = |p: P| r.origin() + p.scale(z);
        d.clip(clip.intersect(r));
        for (i, m) in self.marks.iter().enumerate() {
            if m.kind == Pin {
                continue;
            }
            shape(d, m, r.origin(), z);
            if selected == Some(i) {
                let b = m.bounds();
                let rect = R::between(sc(b.origin()), sc(pt(b.right(), b.bottom()))).inset(-4);
                d.outline(rect, 1, GOLD, false);
            }
        }
        if let Some(cards) = cards {
            self.draw_cards(d, r, cards, clip, selected, editing);
            d.reset();
            return;
        }
        let badges = self.badges();
        for badge in &badges {
            let m = &self.marks[badge.i];
            let a = sc(m.a);
            let c = sc(badge.c);
            let t = ((badge.r as f64 * z / 6.).round() as i32).max(2);
            d.line(a, c, t + 2, DARK);
            d.line(a, c, t, m.color);
            d.dot(a, t + 2, DARK);
            d.dot(a, t + 1, m.color);
        }
        for b in badges {
            let c = sc(b.c);
            let m = &self.marks[b.i];
            let radius = ((b.r as f64 * z).round() as i32).max(8);
            if selected == Some(b.i) {
                d.outline(around(c, radius + 5), 2, m.color, true)
            }
            d.dot(c, radius + 2, DARK);
            if contrast(m.color) == WHITE {
                d.dot(c, radius + 1, WHITE)
            }
            number(d, c, radius, m.color, b.n);
        }
        d.reset();
    }
    pub fn export(&self, inline: bool) -> Result<Rc<Image>, String> {
        if self.marks.is_empty() {
            return Ok(self.image.clone());
        }
        let mut out = self.image.crop(self.bounds())?;
        if !inline || self.pins().next().is_none() {
            self.paint_marks(&out.draw()?, self.bounds(), self.bounds(), None, None, None);
            return Ok(Rc::new(out));
        }
        {
            let d = out.draw()?;
            let cards = self.cards(&d);
            // On very small crops or unusually long notes keep the full text.
            if cards.iter().any(|c| c.overflow) {
                drop(d);
                drop(out);
                return self.export_list(true).map(Rc::new);
            }
            self.paint_marks(&d, self.bounds(), self.bounds(), None, Some(&cards), None);
        }
        Ok(Rc::new(out))
    }
    pub fn export_list(&self, legend: bool) -> Result<Image, String> {
        let mut w = self.image.w;
        let mut h = self.image.h;
        let scale = (w as f64 / 1300.).clamp(1., 2.6);
        let s = |px: i32| (px as f64 * scale).round() as i32;
        let mut rows = vec![];
        if legend && self.pins().next().is_some() {
            let mut sample = Image::new(8, 8, 0)?;
            let d = sample.draw()?;
            let mut top = s(67);
            w += s(382);
            for (_, m) in self.pins() {
                let size = (d.measure(&m.text, s(300), s(18)) + 4).max(s(33));
                rows.push((top, size, m));
                top += size + s(30);
                if top > 32766 {
                    return Err("Список слишком длинный. Скопируйте текст отдельно.".into());
                }
            }
            h = h.max(top + 8);
        }
        let mut out = Image::new(w, h, DARK)?;
        {
            let d = out.draw()?;
            d.image(&self.image, self.bounds());
            self.paint_marks(&d, self.bounds(), self.bounds(), None, None, None);
            if !rows.is_empty() {
                let x = self.image.w;
                d.rect(R::new(x, 0, w - x, h), SIDE);
                d.text(
                    "Комментарии",
                    R::new(x + s(18), s(17), s(320), s(36)),
                    s(20),
                    WHITE,
                    true,
                );
                for (n, (top, height, m)) in rows.iter().enumerate() {
                    d.line(
                        pt(x + s(20), top - s(10)),
                        pt(w - s(20), top - s(10)),
                        1,
                        0x393b43,
                    );
                    number(&d, pt(x + s(34), top + s(16)), s(15), m.color, n + 1);
                    d.text(
                        &m.text,
                        R::new(x + s(62), top + s(3), s(300), *height),
                        s(18),
                        WHITE,
                        false,
                    );
                }
            }
        }
        Ok(out)
    }
}
