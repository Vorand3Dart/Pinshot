use crate::{pt, App, Editor, Layout, Res, P, ZOOM_TIMER};
use std::time::{Duration, Instant};
use windows_sys::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};

const DURATION: Duration = Duration::from_millis(120);
const STEP: f64 = 1.07;

// Remember the fractional point in the original image across the animation.
// Recomputing it from integer window coordinates each frame causes drift.
#[derive(Clone, Copy)]
pub struct Anchor {
    at: P,
    u: f64,
    v: f64,
}
impl Anchor {
    pub fn new(at: P, l: &Layout) -> Self {
        Self {
            at,
            u: (at.x - l.picture.x) as f64 / l.picture.w as f64,
            v: (at.y - l.picture.y) as f64 / l.picture.h as f64,
        }
    }
    pub fn place(self, e: &mut Editor, l: &Layout, z: f64) {
        e.zoom = z.clamp(0.005, 30.);
        let size = pt(e.source.w, e.source.h).scale(e.zoom);
        let (w, h) = (size.x.max(1), size.y.max(1));
        let offset = pt(
            (self.u * w as f64).round() as i32,
            (self.v * h as f64).round() as i32,
        );
        e.pan = self.at - offset + pt(w / 2, h / 2) - l.area.mid();
    }
}
pub struct Motion {
    anchor: Anchor,
    target: f64,
    current: f64,
    last: Instant,
    remaining: Duration,
}
impl Motion {
    pub fn new(e: &Editor, l: &Layout, p: P, now: Instant) -> Self {
        let z = if e.zoom > 0. { e.zoom } else { l.z(e) };
        Self {
            anchor: Anchor::new(p, l),
            target: z,
            current: z,
            last: now,
            remaining: DURATION,
        }
    }
    pub fn wheel(&mut self, l: &Layout, p: P, delta: i16) {
        if self.anchor.at != p {
            self.anchor = Anchor::new(p, l);
        }
        self.target = (self.target * STEP.powf(delta as f64 / 120.)).clamp(0.005, 30.);
        self.remaining = DURATION;
    }
    pub fn advance(&mut self, e: &mut Editor, l: &Layout, now: Instant) -> bool {
        let dt = now.saturating_duration_since(self.last);
        // Quadratic ease-out in log scale, independent of timer granularity.
        let left = self.remaining.saturating_sub(dt);
        let t = left.as_secs_f64() / self.remaining.as_secs_f64();
        self.current = if left.is_zero() {
            self.target
        } else {
            self.current * (self.target / self.current).powf(1. - t * t)
        };
        self.anchor.place(e, l, self.current);
        self.remaining = left;
        self.last = now;
        left.is_zero()
    }
}

impl App {
    pub fn stop_zoom(&mut self) {
        if self.motion.take().is_some() {
            unsafe {
                KillTimer(self.hwnd, ZOOM_TIMER);
            }
        }
    }
    pub fn scroll(&mut self, delta: i16, p: P) -> Res {
        if delta == 0 {
            return Ok(());
        }
        let now = Instant::now();
        let Some(e) = &self.editor else { return Ok(()) };
        self.cursor = p;
        if self.motion.is_none() {
            self.motion = Some(Motion::new(e, &self.layout, p, now));
            if unsafe { SetTimer(self.hwnd, ZOOM_TIMER, 10, None) } == 0 {
                self.motion = None;
                let target = self.layout.z(e) * STEP.powf(delta as f64 / 120.);
                self.editor
                    .as_mut()
                    .unwrap()
                    .zoom_at(target, p, &self.layout);
                return self.paint();
            }
        }
        let motion = self.motion.as_mut().unwrap();
        motion.wheel(&self.layout, p, delta);
        if now.duration_since(motion.last) >= Duration::from_millis(10) {
            self.zoom_tick(now)?
        }
        Ok(())
    }
    pub fn zoom_tick(&mut self, now: Instant) -> Res {
        let Some(motion) = &mut self.motion else {
            return Ok(());
        };
        if now.saturating_duration_since(motion.last) < Duration::from_millis(8) {
            return Ok(());
        }
        let Some(e) = &mut self.editor else {
            self.stop_zoom();
            return Ok(());
        };
        let done = motion.advance(e, &self.layout, now);
        if done {
            self.stop_zoom();
        }
        self.paint()
    }
}
