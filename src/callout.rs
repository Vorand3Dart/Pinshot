use crate::*;

// Persistent positions and sizes are in crop pixels, so the saved image and
// the zoomed preview use the same layout and line breaks.
#[derive(Clone, Copy, Debug)]
pub struct Card {
    pub i: usize,
    pub n: usize,
    pub rect: R,
    pub overflow: bool,
}

fn scale(bounds: R) -> f64 {
    (bounds.w as f64 / 1600.).clamp(1., 1.8)
}

pub fn fit(bounds: R, pos: P, w: i32, h: i32) -> R {
    let pad = 4.min(((bounds.w - w).min(bounds.h - h) / 2).max(0));
    let x = pos.x.clamp(pad, (bounds.w - w - pad).max(pad));
    let y = pos.y.clamp(pad, (bounds.h - h - pad).max(pad));
    R::new(x, y, w, h)
}

fn place(f: &Frame, a: P, w: i32, h: i32, others: &[Card]) -> R {
    let b = f.bounds();
    let dx = (b.w / 11).clamp(38, 160);
    let dy = (b.h / 10).clamp(26, 100);
    let mut best = (i64::MAX, R::default());
    for (x, y) in [
        (dx, dy),
        (-w - dx, dy),
        (dx, -h - dy),
        (-w - dx, -h - dy),
        (-w / 2, dy),
        (-w / 2, -h - dy),
        (dx, -h / 2),
        (-w - dx, -h / 2),
        (dx, dy + h + 12),
        (-w - dx, dy + h + 12),
        (dx, -2 * h - dy - 12),
        (-w - dx, -2 * h - dy - 12),
    ] {
        let target = a + pt(x, y);
        let r = fit(b, target, w, h);
        let mut penalty = target.dist(r.origin()) as i64;
        if r.inset(-14).contains(a) {
            penalty += 10_000_000;
        }
        for c in others {
            let overlap = r.inset(-8).intersect(c.rect);
            penalty += (overlap.w * overlap.h) as i64;
            if r.inset(-10).contains(f.marks[c.i].a) {
                penalty += 500_000;
            }
        }
        if penalty < best.0 {
            best = (penalty, r);
        }
        if penalty == 0 {
            break;
        }
    }
    best.1
}

pub fn initial(f: &Frame, a: P, others: &[Card]) -> P {
    let k = scale(f.bounds());
    place(
        f,
        a,
        (292. * k).round() as i32,
        (90. * k).round() as i32,
        others,
    )
    .origin()
}

pub fn leader(d: &Draw, a: P, r: R, thickness: i32, color: u32) {
    d.line(a, r.mid(), thickness + 2, DARK);
    d.line(a, r.mid(), thickness, color);
}

pub fn dot(d: &Draw, a: P, radius: i32, color: u32) {
    d.dot(a, radius + 2, DARK);
    d.dot(a, radius + 1, WHITE);
    d.dot(a, radius, color);
    d.dot(a, (radius / 3).max(1), contrast(color));
}

// Text is measured in source pixels and does not change when panning,
// zooming, moving the point, or moving the field.
#[derive(Default)]
pub struct Measurements {
    width: i32,
    entries: Vec<(String, P)>,
}
impl Measurements {
    fn measure(f: &Frame, d: &Draw) -> Self {
        let k = scale(f.bounds());
        let px = |n: i32| (n as f64 * k).round() as i32;
        let max_w = px(292).min((f.image.w - 8).max(128));
        Self {
            width: f.image.w,
            entries: f
                .pins()
                .map(|(_, m)| {
                    (
                        m.text.clone(),
                        d.measure_text(&m.text, max_w - px(56), px(16)),
                    )
                })
                .collect(),
        }
    }
    pub fn layout(&mut self, f: &Frame, out: &mut Image) -> Result<Vec<Card>, String> {
        if self.width != f.image.w
            || !self
                .entries
                .iter()
                .map(|(s, _)| s)
                .eq(f.pins().map(|(_, m)| &m.text))
        {
            if f.pins().next().is_none() {
                self.entries.clear();
                self.width = f.image.w;
                return Ok(vec![]);
            }
            *self = Self::measure(f, &out.draw()?);
        }
        Ok(f.arrange(self))
    }
}
impl Frame {
    pub fn cards(&self, d: &Draw) -> Vec<Card> {
        self.arrange(&Measurements::measure(self, d))
    }
    fn arrange(&self, sizes: &Measurements) -> Vec<Card> {
        let b = self.bounds();
        let k = scale(b);
        let px = |n: i32| (n as f64 * k).round() as i32;
        let max_w = px(292).min((b.w - 8).max(128));
        let mut cards = Vec::new();
        for (n, (i, m)) in self.pins().enumerate() {
            let text = sizes.entries[n].1;
            let w = if m.text.is_empty() {
                max_w
            } else {
                (text.x + px(60)).clamp(px(108), max_w)
            };
            let h = (text.y + px(20)).max(px(46));
            let rect = match m.label {
                Some(p) => fit(b, p, w, h),
                None => place(self, m.a, w, h, &cards),
            };
            cards.push(Card {
                i,
                n: n + 1,
                rect,
                overflow: w > b.w || h > b.h,
            });
        }
        cards
    }

    pub fn draw_cards(
        &self,
        d: &Draw,
        frame: R,
        cards: &[Card],
        clip: R,
        selected: Option<usize>,
        editing: Option<usize>,
    ) {
        let z = frame.w as f64 / self.image.w as f64;
        let k = scale(self.bounds()) * z;
        let px = |n: i32| ((n as f64 * k).round() as i32).max(1);
        let sc = |p: P| frame.origin() + p.scale(z);
        let project = |r: R| R::between(sc(r.origin()), sc(pt(r.right(), r.bottom())));
        let show = |c: &&Card| Some(c.i) != editing;
        for c in cards.iter().filter(show) {
            let m = &self.marks[c.i];
            let r = project(c.rect);
            if R::between(sc(m.a), r.mid())
                .inset(-px(3) - 2)
                .intersect(clip)
                .any()
            {
                leader(d, sc(m.a), r, px(2), m.color);
            }
        }
        for c in cards.iter().filter(show) {
            let m = &self.marks[c.i];
            let r = project(c.rect);
            if r.w < 4 || r.h < 4 || !r.inset(-px(1) - 2).intersect(clip).any() {
                continue;
            }
            let active = selected == Some(c.i);
            d.round(
                r.inset(-px(1)),
                px(9),
                if active { m.color } else { 0x6b6d77 },
            );
            d.round(r, px(8), SIDE);
            number(d, r.origin() + pt(px(23), px(23)), px(13), m.color, c.n);
            let text = R::new(r.x + px(44), r.y + px(10), r.w - px(55), r.h - px(14));
            if text.any() {
                d.text(&m.text, text, px(16), WHITE, false);
            }
        }
        // A point stays grabbable even if its field is dragged across it.
        for c in cards.iter().filter(show) {
            let m = &self.marks[c.i];
            let radius = px(6).max(3);
            if around(sc(m.a), radius + 4).intersect(clip).any() {
                dot(d, sc(m.a), radius, m.color);
            }
        }
    }
}

impl Layout {
    pub fn pin_at(&self, e: &Editor, p: P) -> Option<(Card, bool)> {
        let pixel = self.pixel(e, p);
        let z = self.z(e);
        let active = e.draft.as_ref().filter(|(_, m)| m.kind == Tool::Pin);
        if let Some((i, m)) = active {
            if let Some(c) = self.cards.iter().find(|c| c.i == *i) {
                if self.note.contains(p) {
                    return Some((*c, true));
                }
                if pixel.dist(m.a) * z <= 11. {
                    return Some((*c, false));
                }
            }
        }
        if !e.legend || !e.doc.f.bounds().contains(pixel) {
            return None;
        }
        let radius = (scale(e.doc.f.bounds()) * 7.).max(10. / z);
        for c in self.cards.iter().rev() {
            if e.doc
                .f
                .marks
                .get(c.i)
                .is_some_and(|m| pixel.dist(m.a) <= radius)
            {
                return Some((*c, false));
            }
        }
        self.cards
            .iter()
            .rev()
            .find(|c| c.rect.contains(pixel) && Some(c.i) != active.map(|a| a.0))
            .map(|c| (*c, true))
    }
}
