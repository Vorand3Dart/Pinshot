use crate::*;
use std::time::Instant;

pub struct Scroll {
    last: Instant,
    fraction: [f64; 2],
}

// Positive displacement moves the image right/down. Stop at the selection,
// not the boundary of the original, uncropped capture.
fn axis(at: i32, low: i32, high: i32, start: i32, end: i32) -> (f64, i32) {
    let band = ((high - low) / 20).clamp(12, 40);
    let (distance, available) = if at < low + band {
        (at - low, (low - start).max(0))
    } else if at >= high - band {
        (high - 1 - at, (high - end).min(0))
    } else {
        return (0., 0);
    };
    let amount = 1. - distance.max(0) as f64 / band as f64;
    let speed = (high - low).clamp(800, 1850) as f64;
    (
        available.signum() as f64 * speed * amount * amount,
        available,
    )
}

impl Scroll {
    fn advance(&mut self, now: Instant, axes: [(f64, i32); 2]) -> P {
        let dt = now.saturating_duration_since(self.last).as_secs_f64();
        if dt < 0.008 {
            return P::default();
        }
        self.last = now;
        let mut change = [0; 2];
        for (i, (velocity, limit)) in axes.into_iter().enumerate() {
            if self.fraction[i] * velocity <= 0. {
                self.fraction[i] = 0.;
            }
            let amount = self.fraction[i] + velocity * dt.min(0.04);
            change[i] = (amount as i32).clamp(limit.min(0), limit.max(0));
            self.fraction[i] = amount.fract();
        }
        pt(change[0], change[1])
    }
}

impl App {
    pub fn stop_edge(&mut self) {
        if self.edge.take().is_some() {
            unsafe {
                KillTimer(self.hwnd, EDGE_TIMER);
            }
        }
    }

    pub fn advance_edge(&mut self, now: Instant) -> bool {
        let Some(e) = self.editor.as_mut() else {
            self.stop_edge();
            return false;
        };
        if !self.prefs.auto_pan
            || !matches!(self.drag, Some(Drag::Draw))
            || !matches!(
                e.dragging.as_ref().map(|(_, m)| m.kind),
                Some(Tool::Line | Tool::Arrow)
            )
        {
            self.stop_edge();
            return false;
        }
        let frame = self.layout.frame(e);
        let global = self.area.origin() + self.cursor;
        if !self.monitor.contains(global) && self.area.contains(global) {
            self.monitor = monitor(global);
        }
        let mut view = self.monitor;
        view.x -= self.area.x;
        view.y -= self.area.y;
        view = view.intersect(self.layout.area);
        if !view.any() {
            view = self.layout.area;
        }
        let axes = [
            axis(self.cursor.x, view.x, view.right(), frame.x, frame.right()),
            axis(
                self.cursor.y,
                view.y,
                view.bottom(),
                frame.y,
                frame.bottom(),
            ),
        ];
        if axes.iter().all(|(_, remaining)| *remaining == 0) {
            self.stop_edge();
            return false;
        }
        let Some(scroll) = self.edge.as_mut() else {
            if unsafe { SetTimer(self.hwnd, EDGE_TIMER, 10, None) } != 0 {
                self.edge = Some(Scroll {
                    last: now,
                    fraction: [0.; 2],
                });
            }
            return false;
        };
        let delta = scroll.advance(now, axes);
        if delta == P::default() {
            return false;
        }
        e.pan = e.pan + delta;
        // The live endpoint is computed from this transform before painting.
        self.layout.picture.x += delta.x;
        self.layout.picture.y += delta.y;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn edge_speed_and_bounds() {
        assert_eq!(axis(500, 0, 1000, -50, 1050), (0., 0));
        assert_eq!(axis(999, 0, 1000, -50, 1000), (0., 0));
        let right = axis(999, 0, 1000, -50, 1100);
        let top = axis(0, 0, 800, -5, 2000);
        assert!(right.0 < axis(981, 0, 1000, -50, 1100).0);
        let now = Instant::now();
        let mut scroll = Scroll {
            last: now,
            fraction: [0.; 2],
        };
        assert_eq!(
            scroll.advance(now + Duration::from_millis(20), [right, top]),
            pt(-20, 5)
        );
        assert_eq!(
            scroll.advance(now + Duration::from_millis(500), [right, top]),
            pt(-40, 5)
        );
    }
}
