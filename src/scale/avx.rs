//! Bilinear filtering in eight-pixel batches on x64 with AVX2. Horizontal
//! and vertical passes round separately, exactly like the scalar renderer.
use super::Sample;
use std::arch::x86_64::*;

struct Quad {
    offsets: [i32; 4],
    weights: [u64; 4],
}

pub(super) struct Filter {
    groups: Vec<Quad>,
    width: usize,
}

impl Filter {
    pub(super) fn new(samples: &[Sample], width: usize) -> Self {
        let mut groups = Vec::new();
        if samples.len() >= 64 && is_x86_feature_detected!("avx2") {
            groups.reserve(samples.len() / 4);
            for chunk in samples[..samples.len() / 8 * 8].as_chunks::<4>().0 {
                let mut q = Quad {
                    offsets: [0; 4],
                    weights: [0; 4],
                };
                for (i, s) in chunk.iter().enumerate() {
                    // A gather fetches both adjacent 32-bit pixels at once.
                    assert!(s.i + 1 < width && s.i <= i32::MAX as usize);
                    q.offsets[i] = s.i as i32;
                    q.weights[i] = s.weight as u64 * 0x0001_0001_0001_0001;
                }
                groups.push(q);
            }
        }
        Self { groups, width }
    }

    pub(super) fn len(&self) -> usize {
        self.groups.len() * 4
    }

    pub(super) fn horizontal(&self, source: &[u32], dest: &mut [u64]) {
        if self.groups.is_empty() {
            return;
        }
        assert_eq!(source.len(), self.width);
        assert!(dest.len() >= self.len());
        // SAFETY: groups exist only on AVX2, input offsets were validated in
        // new(), and each group writes four full u64s to a disjoint slice.
        unsafe {
            filter_x(&self.groups, source, dest);
        }
    }
    pub(super) fn vertical(&self, top: &[u64], bottom: &[u64], weight: u32, dest: &mut [u32]) {
        let n = self.len();
        if n == 0 {
            return;
        }
        assert!(top.len() >= n && bottom.len() >= n && dest.len() >= n);
        // SAFETY: n is a multiple of eight and all slices cover n elements.
        unsafe {
            filter_y(n, top, bottom, weight, dest);
        }
    }
}

#[target_feature(enable = "avx2")]
unsafe fn blend(a: __m256i, b: __m256i, t: __m256i) -> __m256i {
    let delta = _mm256_mullo_epi16(_mm256_sub_epi16(b, a), t);
    let base = _mm256_add_epi16(_mm256_slli_epi16::<8>(a), _mm256_set1_epi16(128));
    _mm256_srli_epi16::<8>(_mm256_add_epi16(base, delta))
}

#[target_feature(enable = "avx2")]
unsafe fn filter_x(groups: &[Quad], source: &[u32], dest: &mut [u64]) {
    // Shuffle each adjacent pair into separate 16-bit B, G, R lanes.
    let left = _mm256_setr_epi8(
        0, -128, 1, -128, 2, -128, -128, -128, 8, -128, 9, -128, 10, -128, -128, -128, 0, -128, 1,
        -128, 2, -128, -128, -128, 8, -128, 9, -128, 10, -128, -128, -128,
    );
    let right = _mm256_add_epi8(left, _mm256_set1_epi8(4));
    for (i, group) in groups.iter().enumerate() {
        let index = _mm_loadu_si128(group.offsets.as_ptr().cast());
        let pair = _mm256_i32gather_epi64::<4>(source.as_ptr().cast(), index);
        let t = _mm256_loadu_si256(group.weights.as_ptr().cast());
        let a = _mm256_shuffle_epi8(pair, left);
        let b = _mm256_shuffle_epi8(pair, right);
        _mm256_storeu_si256(dest.as_mut_ptr().add(i * 4).cast(), blend(a, b, t));
    }
}

#[target_feature(enable = "avx2")]
unsafe fn filter_y(n: usize, top: &[u64], bottom: &[u64], weight: u32, dest: &mut [u32]) {
    let t = _mm256_set1_epi16(weight as i16);
    for i in (0..n).step_by(8) {
        let a = _mm256_loadu_si256(top.as_ptr().add(i).cast());
        let b = _mm256_loadu_si256(bottom.as_ptr().add(i).cast());
        let c = _mm256_loadu_si256(top.as_ptr().add(i + 4).cast());
        let d = _mm256_loadu_si256(bottom.as_ptr().add(i + 4).cast());
        let packed = _mm256_packus_epi16(blend(a, b, t), blend(c, d, t));
        _mm256_storeu_si256(
            dest.as_mut_ptr().add(i).cast(),
            _mm256_permute4x64_epi64::<0xd8>(packed),
        );
    }
}
