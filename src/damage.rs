use crate::*;

// Partial paints are valid inside one uninterrupted drag. Any change to
// the camera, selection or UI returns to a complete render and starts over.
#[derive(Clone, Copy, PartialEq)]
pub struct Stroke {
    area: R,
    screen: R,
    picture: R,
    frame: R,
    index: usize,
    selected: Option<usize>,
    bounds: R,
}

impl Stroke {
    pub fn new(e: &Editor, l: &Layout, screen: R) -> Option<Self> {
        let (index, m) = e.dragging.as_ref()?;
        if e.draft.is_some() || e.pending.is_some() || !e.region.any() {
            return None;
        }
        let frame = l.frame(e);
        let z = frame.w as f64 / e.doc.f.image.w as f64;
        let project = |p: P| frame.origin() + p.scale(z);
        let rect = |r: R| R::between(project(r.origin()), project(pt(r.right(), r.bottom())));
        let t = ((m.width as f64 * z).round() as i32).max(1);
        let bounds = match m.kind {
            Tool::Pin => {
                // Auto-placement in older projects can also move other cards.
                if !e.legend || e.doc.f.pins().any(|(_, pin)| pin.label.is_none()) {
                    return None;
                }
                let c = l.cards.iter().find(|c| c.i == *index)?;
                let a = project(m.a);
                rect(c.rect)
                    .union(around(a, 1))
                    .inset(-((12. * z).ceil() as i32) - 8)
            }
            Tool::Text | Tool::Crop | Tool::Select => return None,
            _ => rect(m.bounds()).inset(
                -8 - t * match m.kind {
                    Tool::Arrow => 6,
                    Tool::Marker => 2,
                    _ => 1,
                },
            ),
        };
        Some(Self {
            area: l.area,
            screen,
            picture: l.picture,
            frame,
            index: *index,
            selected: e.selected,
            bounds,
        })
    }
    pub fn changed(self, previous: Option<Self>) -> Option<R> {
        let prior = previous?;
        if self
            != (Self {
                bounds: self.bounds,
                ..prior
            })
        {
            return None;
        }
        let damage = self.bounds.union(prior.bounds).intersect(self.area);
        damage.any().then_some(damage)
    }
}
