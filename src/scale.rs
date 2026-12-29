// Render only the visible part of the zoomed screenshot. The underlying pixels
// and all annotation coordinates stay in the original image's coordinate space.
use crate::{Image, P, R};
#[cfg(target_arch = "x86_64")]
mod avx;

#[derive(Clone, Copy)]
struct Sample {
    i: usize,
    weight: u32,
}

fn sample(x: i32, origin: i32, extent: i32, count: i32, nearest: bool) -> Sample {
    let u = ((x - origin) as f64 + 0.5) * count as f64 / extent as f64 - 0.5;
    let u = u.clamp(0., (count - 1) as f64);
    if nearest {
        return Sample {
            i: u.round() as usize,
            weight: 0,
        };
    }
    let i = (u as i32).min(count - 2);
    Sample {
        i: i as usize,
        weight: ((u - i as f64) * 256.).round() as u32,
    }
}

// Three 16-bit lanes allow an 8-bit fixed-point blend with no inter-channel carry.
#[inline(always)]
fn lanes(c: u32) -> u64 {
    (c & 0xff00ff) as u64 | (((c & 0xff00) as u64) << 24)
}
#[inline(always)]
fn lerp(a: u64, b: u64, t: u32) -> u64 {
    let weighted = b.wrapping_sub(a).wrapping_mul(u64::from(t));
    ((weighted.wrapping_add(a << 8) + 0x0080_0080_0080) >> 8) & 0x00ff_00ff_00ff
}
#[inline(always)]
fn color(q: u64) -> u32 {
    (q as u32) | (((q >> 24) as u32) & 0xff00)
}
fn dim(row: &mut [u32]) {
    for c in row {
        *c = ((*c & 0xfefefe) >> 1) + 0x08090c
    }
}
pub fn draw(out: &mut Image, src: &Image, pic: R, light: R) {
    let all = R::new(0, 0, out.w, out.h);
    draw_part(out, src, pic, light, all);
}
fn draw_part(out: &mut Image, src: &Image, pic: R, light: R, part: R) {
    let w = out.w;
    let (x0, x1) = (part.x as usize, part.right() as usize);
    let (sw, sh) = (src.w, src.h);
    let visible = pic.intersect(part);
    let nearest = pic.w > sw * 2 || sw == 1 || sh == 1;
    let xs: Vec<_> = (visible.x..visible.right())
        .map(|x| sample(x, pic.x, pic.w, sw, nearest))
        .collect();
    #[cfg(target_arch = "x86_64")]
    let filter = avx::Filter::new(if nearest { &[] } else { &xs }, sw as usize);
    #[cfg(target_arch = "x86_64")]
    let tail = filter.len();
    #[cfg(not(target_arch = "x86_64"))]
    let tail = 0;
    let input = &src.data[..];
    let stride = w as usize;
    let rows = |y_start: i32, dst: &mut [u32]| {
        // Adjacent output lines share one or both horizontally resampled rows.
        let reuse = !nearest && (pic.h >= sh || tail > 0) && visible.w > 24;
        let count = if reuse { xs.len() } else { 0 };
        let mut top = vec![0u64; count];
        let mut bottom = vec![0u64; count];
        let mut previous = None;
        let horizontal = |source: &[u32], dest: &mut [u64]| {
            #[cfg(target_arch = "x86_64")]
            filter.horizontal(source, dest);
            for (p, s) in dest[tail..].iter_mut().zip(&xs[tail..]) {
                *p = lerp(lanes(source[s.i]), lanes(source[s.i + 1]), s.weight);
            }
        };
        for (n, row) in dst.chunks_exact_mut(stride).enumerate() {
            let y = n as i32 + y_start;
            let row = &mut row[x0..x1];
            if !visible.any() || y < visible.y || y >= visible.bottom() {
                row.fill(0x121318);
            } else {
                let sy = sample(y, pic.y, pic.h, sh, nearest);
                let off = sy.i * sw as usize;
                let a = &input[off..off + sw as usize];
                row[..visible.x as usize - x0].fill(0x121318);
                row[visible.right() as usize - x0..].fill(0x121318);
                let line = &mut row[visible.x as usize - x0..visible.right() as usize - x0];
                if nearest {
                    for (pixel, s) in line.iter_mut().zip(&xs) {
                        *pixel = a[s.i];
                    }
                } else {
                    let b = &input[off + sw as usize..off + 2 * sw as usize];
                    if reuse {
                        if previous != Some(sy.i) {
                            if previous.is_some_and(|idx| idx + 1 == sy.i) {
                                std::mem::swap(&mut top, &mut bottom);
                            } else {
                                horizontal(a, &mut top);
                            }
                            horizontal(b, &mut bottom);
                            previous = Some(sy.i);
                        }
                        #[cfg(target_arch = "x86_64")]
                        filter.vertical(&top, &bottom, sy.weight, line);
                        for ((dest, &t), &b) in line[tail..]
                            .iter_mut()
                            .zip(&top[tail..])
                            .zip(&bottom[tail..])
                        {
                            *dest = color(lerp(t, b, sy.weight));
                        }
                    } else {
                        for (pixel, s) in line.iter_mut().zip(&xs) {
                            let i = s.i;
                            let top = lerp(lanes(a[i]), lanes(a[i + 1]), s.weight);
                            let bottom = lerp(lanes(b[i]), lanes(b[i + 1]), s.weight);
                            *pixel = color(lerp(top, bottom, sy.weight));
                        }
                    }
                }
            }
            if y < light.y || y >= light.bottom() {
                dim(row)
            } else {
                dim(&mut row[..light.x.clamp(part.x, part.right()) as usize - x0]);
                dim(&mut row[light.right().clamp(part.x, part.right()) as usize - x0..]);
            }
        }
    };
    let workers = match part.w * part.h {
        0..=1_200_000 => 1,
        1_200_001..=2_500_000 => 2,
        _ => 4,
    };
    let dst = &mut out.data[part.y as usize * stride..part.bottom() as usize * stride];
    if workers == 1 {
        rows(part.y, dst);
        return;
    }
    let block = (part.h as usize).div_ceil(workers);
    let part_y = part.y;
    std::thread::scope(|scope| {
        let mut parts = dst.chunks_mut(block * stride);
        let first = parts.next().unwrap();
        for (n, part) in parts.enumerate() {
            let render = &rows;
            scope.spawn(move || render(part_y + ((n + 1) * block) as i32, part));
        }
        rows(part_y, first);
    });
}
// Keep one screen of resampled background only while dragging. During a pan
// the same source pixel stays at the same slot in the circular buffer.
pub struct Viewport {
    pixels: Image,
    pic: R,
    frame: R,
    offset: usize,
}
impl Viewport {
    pub fn render(cache: &mut Option<Self>, out: &mut Image, src: &Image, pic: R, frame: R) {
        let full = R::new(0, 0, out.w, out.h);
        let Some(c) = cache.as_mut().filter(|c| {
            c.pixels.w == out.w
                && c.pixels.h == out.h
                && c.pic.w == pic.w
                && c.pic.h == pic.h
                && c.frame.w == frame.w
                && c.frame.h == frame.h
                && c.frame.origin() - c.pic.origin() == frame.origin() - pic.origin()
        }) else {
            draw(out, src, pic, frame);
            if let Ok(mut pixels) = Image::new(out.w, out.h, 0) {
                pixels.data.copy_from_slice(&out.data);
                *cache = Some(Self {
                    pixels,
                    pic,
                    frame,
                    offset: 0,
                });
            }
            return;
        };
        let diff = pic.origin() - c.pic.origin();
        let common = full.intersect(R::new(diff.x, diff.y, out.w, out.h));
        c.pic = pic;
        c.frame = frame;
        if !common.any() {
            draw(out, src, pic, frame);
            c.offset = 0;
            c.pixels.data.copy_from_slice(&out.data);
            return;
        }
        // Linear ring addressing lets even a diagonal scroll restore the
        // previous viewport with at most two bulk copies. The exposed strips
        // are replaced immediately, before drawing the annotations.
        let delta = diff.y as i64 * i64::from(out.w) + i64::from(diff.x);
        c.offset = (c.offset as i64 - delta).rem_euclid(out.data.len() as i64) as usize;
        let first = out.data.len() - c.offset;
        out.data[..first].copy_from_slice(&c.pixels.data[c.offset..]);
        out.data[first..].copy_from_slice(&c.pixels.data[..c.offset]);
        if diff != P::default() {
            let horizontal = R::new(
                0,
                if diff.y < 0 { common.bottom() } else { 0 },
                out.w,
                diff.y.abs(),
            );
            let vertical = R::new(
                if diff.x < 0 { common.right() } else { 0 },
                common.y,
                diff.x.abs(),
                common.h,
            );
            for strip in [horizontal, vertical].into_iter().filter(|r| r.any()) {
                draw_part(out, src, pic, frame, strip);
                c.transfer(out, strip, true);
            }
        }
    }
    pub fn restore(&mut self, out: &mut Image, r: R) {
        self.transfer(out, r, false);
    }
    fn transfer(&mut self, out: &mut Image, r: R, store: bool) {
        let stride = out.w as usize;
        let cached = &mut self.pixels.data[..];
        let w = r.w as usize;
        for row in r.y..r.bottom() {
            let start = row as usize * stride + r.x as usize;
            let buf = &mut out.data[start..start + w];
            let x = (start + self.offset) % cached.len();
            let len = w.min(cached.len() - x);
            if store {
                cached[x..x + len].copy_from_slice(&buf[..len]);
                cached[..w - len].copy_from_slice(&buf[len..]);
            } else {
                buf[..len].copy_from_slice(&cached[x..x + len]);
                buf[len..].copy_from_slice(&cached[..w - len]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vector_matches_scalar() {
        let mut src = Image::new(217, 101, 0).unwrap();
        for (i, p) in src.data.iter_mut().enumerate() {
            *p = (i as u32)
                .wrapping_mul(0x772d1ac5)
                .rotate_left((i % 32) as u32);
        }
        let mut out = Image::new(289, 177, 0).unwrap();
        let light = R::new(0, 0, out.w, out.h);
        for width in [63, 64, 65, 126, 178, 211, 217, 240, 295, 313, 341, 378, 434] {
            let pic = R::new(-7, 3, width, width / 2);
            draw(&mut out, &src, pic, light);
            for y in 3..pic.bottom().min(out.h) {
                let sy = sample(y, pic.y, pic.h, src.h, false);
                for x in 0..pic.right().min(out.w) {
                    let sx = sample(x, pic.x, pic.w, src.w, false);
                    let read = |row: usize| {
                        let j = row * src.w as usize + sx.i;
                        lerp(lanes(src.data[j]), lanes(src.data[j + 1]), sx.weight)
                    };
                    let expected = color(lerp(read(sy.i), read(sy.i + 1), sy.weight));
                    assert_eq!(
                        out.data[(y * out.w + x) as usize],
                        expected,
                        "{width}: {x} {y}"
                    );
                }
            }
        }
        #[cfg(target_arch = "x86_64")]
        println!("AVX2 available: {}", is_x86_feature_detected!("avx2"));
    }
}
