// Interactive selection: the source is frozen, so moving the border only
// changes the symmetric difference of two rectangles plus the decorations.
use super::*;
use std::rc::Rc;

#[derive(Clone, Copy, Default)]
struct Guides {
    inside: R,
    strokes: [R; 4],
    label: R,
    selecting: bool,
}
impl Guides {
    fn new(rect: R, area: R, monitor: R, cursor: P, zoom: f64) -> Self {
        let inside = rect.intersect(area);
        let clamp_x =
            |x: i32, w: i32| x.clamp(monitor.x + 4, (monitor.right() - 4 - w).max(monitor.x + 4));
        if !inside.any() {
            let y = if cursor.y + 73 < monitor.bottom() {
                cursor.y + 32
            } else {
                cursor.y - 65
            };
            return Self {
                inside,
                strokes: [
                    R::new(cursor.x, 0, 1, area.h),
                    R::new(0, cursor.y, area.w, 1),
                    R::default(),
                    R::default(),
                ],
                label: R::new(clamp_x(cursor.x - 195, 390), y, 390, 32),
                selecting: false,
            };
        }
        let width = if (zoom - 1.).abs() > 0.01 { 178 } else { 120 };
        Self {
            inside,
            selecting: true,
            label: R::new(
                clamp_x(inside.x, width),
                if inside.y > monitor.y + 33 {
                    inside.y - 31
                } else {
                    inside.y + 7
                },
                width,
                25,
            ),
            strokes: [
                R::new(rect.x, rect.y, rect.w + 1, 1),
                R::new(rect.x, rect.bottom(), rect.w + 1, 1),
                R::new(rect.x, rect.y, 1, rect.h + 1),
                R::new(rect.right(), rect.y, 1, rect.h + 1),
            ],
        }
    }
    fn add(self, dirty: &mut Vec<R>) {
        dirty.extend(self.strokes);
        dirty.push(self.label);
    }
}
fn difference(a: R, b: R, out: &mut Vec<R>) {
    if !a.any() {
        return;
    }
    let common = a.intersect(b);
    if !common.any() {
        out.push(a);
        return;
    }
    out.extend([
        R::new(a.x, a.y, a.w, common.y - a.y),
        R::new(a.x, common.bottom(), a.w, a.bottom() - common.bottom()),
        R::new(a.x, common.y, common.x - a.x, common.h),
        R::new(
            common.right(),
            common.y,
            a.right() - common.right(),
            common.h,
        ),
    ]);
}

#[inline]
fn shade(src: &[u32], dst: &mut [u32]) {
    for (p, &c) in dst.iter_mut().zip(src) {
        *p = ((c & 0xfefefe) >> 1) + 0x08090c;
    }
}
pub fn restore(out: &mut Image, src: &Image, r: R, inside: R) {
    let stride = out.w as usize;
    let dst = &mut out.data[..];
    let input = &src.data[..];
    if r == R::new(0, 0, src.w, src.h) && inside == r {
        dst.copy_from_slice(input);
        return;
    }
    for y in r.y..r.bottom() {
        let i = y as usize * stride;
        let a = i + r.x as usize;
        let b = i + r.right() as usize;
        if y < inside.y || y >= inside.bottom() || r.right() <= inside.x || r.x >= inside.right() {
            shade(&input[a..b], &mut dst[a..b]);
        } else {
            let x1 = i + inside.x.max(r.x) as usize;
            let x2 = i + inside.right().min(r.right()) as usize;
            shade(&input[a..x1], &mut dst[a..x1]);
            dst[x1..x2].copy_from_slice(&input[x1..x2]);
            shade(&input[x2..b], &mut dst[x2..b]);
        }
    }
}
fn background(e: &Editor, l: &Layout, spare: Option<Rc<Image>>) -> Result<Rc<Image>, String> {
    let native = l.picture == l.area && e.source.w == l.area.w && e.source.h == l.area.h;
    if native && e.doc.f.marks.is_empty() {
        return Ok(e.source.clone());
    }
    let mut frozen = match spare
        .and_then(Rc::into_inner)
        .filter(|img| img.w == l.area.w && img.h == l.area.h)
    {
        Some(buffer) => buffer,
        None => Image::new(l.area.w, l.area.h, 0x121318)?,
    };
    if native {
        frozen.data.copy_from_slice(&e.source.data)
    } else {
        scale::draw(&mut frozen, &e.source, l.picture, l.area);
    }
    if !e.doc.f.marks.is_empty() {
        let draw = frozen.draw()?;
        let start = l.project(e, e.region.origin());
        let end = l.project(e, pt(e.region.right(), e.region.bottom()));
        let cards = e.legend.then(|| e.doc.f.cards(&draw));
        e.doc.f.paint_marks(
            &draw,
            R::between(start, end),
            l.area,
            None,
            cards.as_deref(),
            None,
        );
    }
    Ok(Rc::new(frozen))
}

#[derive(Default)]
pub struct Preview {
    frozen: Option<Rc<Image>>,
    picture: R,
    last: Option<Guides>,
    caption: Option<(String, Image)>,
}
impl Preview {
    pub fn reset(&mut self) {
        *self = Self::default();
    }
    pub fn render(
        &mut self,
        out: &mut Image,
        e: &Editor,
        at: P,
        monitor: R,
    ) -> Result<(Layout, Vec<R>), String> {
        let layout = Layout::new(e, out.w, out.h);
        let area = layout.area;
        let z = layout.z(e);
        let guide = Guides::new(layout.frame(e), area, monitor, at, z);
        if self.picture != layout.picture || self.frozen.is_none() {
            self.frozen = Some(background(e, &layout, self.frozen.take())?);
            self.picture = layout.picture;
            self.last = None;
        }
        let mut dirty = Vec::with_capacity(18);
        if let Some(prev) = self.last {
            difference(prev.inside, guide.inside, &mut dirty);
            difference(guide.inside, prev.inside, &mut dirty);
            prev.add(&mut dirty);
            guide.add(&mut dirty);
            for r in &mut dirty {
                *r = r.intersect(area)
            }
            dirty.retain(|r| r.any());
        } else {
            dirty.push(area);
        }
        let src = self.frozen.as_ref().unwrap();
        for &r in &dirty {
            restore(out, src, r, guide.inside)
        }
        let stride = out.w as usize;
        for edge in guide.strokes {
            let edge = edge.intersect(area);
            if !edge.any() {
                continue;
            }
            for y in edge.y..edge.bottom() {
                let i = y as usize * stride + edge.x as usize;
                let row = &mut out.data[i..i + edge.w as usize];
                if guide.selecting {
                    row.fill(GOLD)
                } else {
                    for c in row {
                        *c = ((*c & 0xfefefe) >> 1) + 0x777777
                    }
                }
            }
        }
        let r = e.pending.unwrap_or(e.region);
        let text = if !guide.selecting {
            "Выделите область    ·    Ctrl — копия    ·    Esc — отмена".to_owned()
        } else if (z - 1.).abs() > 0.01 {
            format!("{} × {}  ·  {:.0}%", r.w, r.h, z * 100.)
        } else {
            format!("{} × {}", r.w, r.h)
        };
        let tag = guide.label;
        if self.caption.as_ref().is_none_or(|(msg, _)| *msg != text) {
            let mut tile = Image::new(tag.w, tag.h, SIDE)?;
            tile.draw()?.center(
                &text,
                R::new(0, 0, tag.w, tag.h),
                if guide.selecting { 12 } else { 13 },
                WHITE,
                guide.selecting,
            );
            self.caption = Some((text, tile));
        }
        let tile = &self.caption.as_ref().unwrap().1;
        let visible = tag.intersect(area);
        if visible.any() {
            for y in visible.y..visible.bottom() {
                let a = (y * area.w + visible.x) as usize;
                let b = ((y - tag.y) * tag.w + visible.x - tag.x) as usize;
                let w = visible.w as usize;
                out.data[a..a + w].copy_from_slice(&tile.data[b..b + w]);
            }
        }
        self.last = Some(guide);
        Ok((layout, dirty))
    }
}
