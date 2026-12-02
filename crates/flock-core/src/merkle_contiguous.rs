//! Full AVX-512 groups of contiguous, fixed-size BLAKE3 Merkle messages.
//! The assembly derives from BLAKE3 1.8.6's CC0 implementation; see the
//! adjacent license. All kernels preserve seven compression rounds, fixed
//! strides and zero counters. Canonical kernels keep ordinary transposes;
//! the first-edge interface passes CV word planes directly to parent hashes.
use super::{BLAKE3_IV, Hash};
use core::arch::x86_64::*;
core::arch::global_asm!(include_str!("merkle_contiguous.S"));
core::arch::global_asm!(include_str!("merkle_leaf_scalar_pipe.S"));
unsafe extern "C" {
    fn flock_leaf_scalar_pipe16(data: *const u8, count: usize, iv: *const u32, out: *mut u8);
    fn flock_blake3_contiguous_64(
        data: *const u8,
        count: usize,
        blocks: usize,
        key: *const u32,
        counter: u64,
        increment: bool,
        flags: u8,
        start: u8,
        end: u8,
        out: *mut u8,
    );
    fn flock_blake3_contiguous_128(
        data: *const u8,
        count: usize,
        blocks: usize,
        key: *const u32,
        counter: u64,
        increment: bool,
        flags: u8,
        start: u8,
        end: u8,
        out: *mut u8,
    );
    fn flock_blake3_contiguous_256(
        data: *const u8,
        count: usize,
        blocks: usize,
        key: *const u32,
        counter: u64,
        increment: bool,
        flags: u8,
        start: u8,
        end: u8,
        out: *mut u8,
    );
    fn flock_blake3_contiguous_512(
        data: *const u8,
        count: usize,
        blocks: usize,
        key: *const u32,
        counter: u64,
        increment: bool,
        flags: u8,
        start: u8,
        end: u8,
        out: *mut u8,
    );
    fn flock_blake3_contiguous_1024(
        data: *const u8,
        count: usize,
        blocks: usize,
        key: *const u32,
        counter: u64,
        increment: bool,
        flags: u8,
        start: u8,
        end: u8,
        out: *mut u8,
    );
}
type Kernel =
    unsafe extern "C" fn(*const u8, usize, usize, *const u32, u64, bool, u8, u8, u8, *mut u8);

/// Hash only complete 16-message groups. The caller retains the ordinary
/// platform implementation for its partial group, unsupported targets and
/// non-contiguous indexed leaves.
#[inline]
pub(super) fn hash_many<const N: usize>(
    data: &[u8],
    out: &mut [Hash],
    flags: u8,
    start: u8,
    end: u8,
) {
    let kernel: Kernel = match N {
        64 => flock_blake3_contiguous_64,
        128 => flock_blake3_contiguous_128,
        256 => flock_blake3_contiguous_256,
        512 => flock_blake3_contiguous_512,
        1024 => flock_blake3_contiguous_1024,
        _ => unreachable!("unsupported contiguous BLAKE3 size"),
    };
    assert!(!out.is_empty() && out.len() % 16 == 0);
    assert_eq!(data.len(), out.len() * N);
    // SAFETY: the compile-time module gate supplies AVX-512F/VL and the Linux
    // SysV ABI. Each message has exactly N initialized readable bytes, every
    // output has 32 writable bytes, and the slices cannot alias. The kernel
    // handles one or more complete groups only. Key, flags, start and end have
    // the same meanings as upstream hash_many; zero/no-increment is fixed.
    unsafe {
        kernel(
            data.as_ptr(),
            out.len(),
            N / 64,
            BLAKE3_IV.as_ptr(),
            0,
            false,
            flags,
            start,
            end,
            out.as_mut_ptr().cast(),
        );
    }
}

unsafe extern "C" {
    fn flock_blake3_planes_leaf_64(data: *const u8, count: usize, blocks: usize, key: *const u32, counter: u64, increment: bool, flags: u8, start: u8, end: u8, out: *mut u8);
    fn flock_blake3_planes_leaf_128(data: *const u8, count: usize, blocks: usize, key: *const u32, counter: u64, increment: bool, flags: u8, start: u8, end: u8, out: *mut u8);
    fn flock_blake3_planes_leaf_256(data: *const u8, count: usize, blocks: usize, key: *const u32, counter: u64, increment: bool, flags: u8, start: u8, end: u8, out: *mut u8);
    fn flock_blake3_planes_leaf_512(data: *const u8, count: usize, blocks: usize, key: *const u32, counter: u64, increment: bool, flags: u8, start: u8, end: u8, out: *mut u8);
    fn flock_blake3_planes_leaf_1024(data: *const u8, count: usize, blocks: usize, key: *const u32, counter: u64, increment: bool, flags: u8, start: u8, end: u8, out: *mut u8);
    fn flock_blake3_planes_parent(data: *const u8, count: usize, blocks: usize, key: *const u32, counter: u64, increment: bool, flags: u8, start: u8, end: u8, out: *mut u8);
}

/// Complete groups only. Every 32 leaves become 16 canonical parent CVs.
/// Scratch order is [leaf_group_of_16][cv_word][message_lane], little endian.
#[inline]
pub(super) fn hash_leaf_pairs<const N: usize>(data: &[u8], out: &mut [Hash]) {
    assert!(!out.is_empty() && out.len() % 16 == 0);
    assert_eq!(data.len(), 2 * out.len() * N);
    let leaf: Kernel = match N {
        64 => flock_blake3_planes_leaf_64,
        128 => flock_blake3_planes_leaf_128,
        256 => flock_blake3_planes_leaf_256,
        512 => flock_blake3_planes_leaf_512,
        1024 => flock_blake3_planes_leaf_1024,
        _ => unreachable!("unsupported plane leaf size"),
    };
    // At most 128 leaves / 64 parents. No typed initialized scratch reference
    // exists before the assembly has written every byte the parent reads.
    #[repr(C, align(64))]
    struct AlignedPlanes([u8; 128 * 32]);
    static SCALAR_PIPE: crate::KFlag = crate::KFlag(true);
    let scalar_pipe = N == 1024 && *SCALAR_PIPE;
    let mut scratch = core::mem::MaybeUninit::<AlignedPlanes>::uninit();
    for (parents, leaves) in out.chunks_mut(64).zip(data.chunks(128 * N)) {
        let planes = scratch.as_mut_ptr().cast::<u8>();
        // SAFETY: compile-time AVX-512/SysV module gate; disjoint exact-size
        // input/output slices; full 16-lane groups. Zero counters throughout.
        unsafe {
            if scalar_pipe {
                flock_leaf_scalar_pipe16(leaves.as_ptr(), 2 * parents.len(), BLAKE3_IV.as_ptr(), planes);
            } else {
                leaf(leaves.as_ptr(), 2 * parents.len(), N / 64,
                    BLAKE3_IV.as_ptr(), 0, false, 0,
                    super::BLAKE3_CHUNK_START, super::BLAKE3_CHUNK_END, planes);
            }
            flock_blake3_planes_parent(planes, parents.len(), 1,
                BLAKE3_IV.as_ptr(), 0, false, super::BLAKE3_PARENT, 0, 0,
                parents.as_mut_ptr().cast());
        }
    }
}

type Planes = [__m512i; 8];

pub(super) fn hash_blake3_octets_1k(data: &[u8], out: &mut [Hash]) {
    assert_eq!(data.len(), 128 * 1024);
    assert_eq!(out.len(), 16);
    let mut scratch = core::mem::MaybeUninit::<[Planes; 8]>::uninit();
    unsafe {
        let planes = scratch.as_mut_ptr().cast::<Planes>();
        for i in 0..8 {
            leaf_planes_1k(data.as_ptr().add(i * 16 * 1024), planes.add(i));
        }
        for width in [4, 2, 1] {
            for i in 0..width {
                parent_planes(planes.add(2 * i), planes.add(2 * i + 1), planes.add(i));
            }
        }
        store_canonical(&*planes, out.as_mut_ptr());
    }
}

#[inline(never)]
#[target_feature(enable = "avx512f")]
unsafe fn leaf_planes_1k(data: *const u8, out: *mut Planes) {
    let mut cv = BLAKE3_IV.map(|word| _mm512_set1_epi32(word as i32));
    for block in 0..16 {
        let rows: [[__m512i; 4]; 4] = core::array::from_fn(|g| {
            let load = |i| unsafe { _mm512_loadu_si512(data.add((4 * g + i) * 1024 + block * 64).cast()) };
            unpack_four(load(0), load(1), load(2), load(3))
        });
        let words: [[__m512i; 4]; 4] = core::array::from_fn(|i| {
            let a = _mm512_shuffle_i32x4::<0x88>(rows[0][i], rows[1][i]);
            let b = _mm512_shuffle_i32x4::<0xdd>(rows[0][i], rows[1][i]);
            let c = _mm512_shuffle_i32x4::<0x88>(rows[2][i], rows[3][i]);
            let d = _mm512_shuffle_i32x4::<0xdd>(rows[2][i], rows[3][i]);
            [
                _mm512_shuffle_i32x4::<0x88>(a, c),
                _mm512_shuffle_i32x4::<0x88>(b, d),
                _mm512_shuffle_i32x4::<0xdd>(a, c),
                _mm512_shuffle_i32x4::<0xdd>(b, d),
            ]
        });
        let m = core::array::from_fn(|i| words[i % 4][i / 4]);
        let flags = (u8::from(block == 0) * super::BLAKE3_CHUNK_START)
            | (u8::from(block == 15) * super::BLAKE3_CHUNK_END);
        cv = compress_planes(cv, m, flags);
    }
    unsafe { out.write(cv) };
}

#[inline(never)]
#[target_feature(enable = "avx512f")]
unsafe fn parent_planes(lo: *const Planes, hi: *const Planes, out: *mut Planes) {
    let ev = _mm512_setr_epi32(0, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30);
    let od = _mm512_setr_epi32(1, 3, 5, 7, 9, 11, 13, 15, 17, 19, 21, 23, 25, 27, 29, 31);
    let m: [__m512i; 16] = core::array::from_fn(|i| unsafe {
        _mm512_permutex2var_epi32((*lo)[i % 8], if i < 8 { ev } else { od }, (*hi)[i % 8])
    });
    let iv = BLAKE3_IV.map(|word| _mm512_set1_epi32(word as i32));
    let cv = compress_planes(iv, m, super::BLAKE3_PARENT);
    unsafe { out.write(cv) };
}

#[inline(always)]
fn compress_planes(cv: Planes, m: [__m512i; 16], flags: u8) -> Planes {
    unsafe {
        let iv = BLAKE3_IV;
        let mut v = [
            cv[0], cv[1], cv[2], cv[3], cv[4], cv[5], cv[6], cv[7],
            _mm512_set1_epi32(iv[0] as i32), _mm512_set1_epi32(iv[1] as i32),
            _mm512_set1_epi32(iv[2] as i32), _mm512_set1_epi32(iv[3] as i32),
            _mm512_setzero_si512(), _mm512_setzero_si512(),
            _mm512_set1_epi32(64), _mm512_set1_epi32(flags as i32),
        ];
        macro_rules! round {
            ($x0:literal,$y0:literal,$x1:literal,$y1:literal,$x2:literal,$y2:literal,$x3:literal,$y3:literal,
             $x4:literal,$y4:literal,$x5:literal,$y5:literal,$x6:literal,$y6:literal,$x7:literal,$y7:literal) => {
                mix(&mut v, 0, 4, 8, 12, m[$x0], m[$y0]);
                mix(&mut v, 1, 5, 9, 13, m[$x1], m[$y1]);
                mix(&mut v, 2, 6, 10, 14, m[$x2], m[$y2]);
                mix(&mut v, 3, 7, 11, 15, m[$x3], m[$y3]);
                mix(&mut v, 0, 5, 10, 15, m[$x4], m[$y4]);
                mix(&mut v, 1, 6, 11, 12, m[$x5], m[$y5]);
                mix(&mut v, 2, 7, 8, 13, m[$x6], m[$y6]);
                mix(&mut v, 3, 4, 9, 14, m[$x7], m[$y7]);
            };
        }
        round!(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15);
        round!(2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8);
        round!(3, 4, 10, 12, 13, 2, 7, 14, 6, 5, 9, 0, 11, 15, 8, 1);
        round!(10, 7, 12, 9, 14, 3, 13, 15, 4, 0, 11, 2, 5, 8, 1, 6);
        round!(12, 13, 9, 11, 15, 10, 14, 8, 7, 2, 5, 3, 0, 1, 6, 4);
        round!(9, 14, 11, 5, 8, 12, 15, 1, 13, 3, 0, 10, 2, 6, 4, 7);
        round!(11, 15, 5, 0, 1, 9, 8, 6, 14, 10, 2, 12, 3, 4, 7, 13);
        core::array::from_fn(|i| _mm512_xor_si512(v[i], v[i + 8]))
    }
}

#[inline(always)]
fn mix(v: &mut [__m512i; 16], a: usize, b: usize, c: usize, d: usize, x: __m512i, y: __m512i) {
    let (mut va, mut vb, mut vc, mut vd) = (v[a], v[b], v[c], v[d]);
    unsafe {
        va = _mm512_add_epi32(_mm512_add_epi32(va, vb), x);
        vd = _mm512_ror_epi32::<16>(_mm512_xor_si512(vd, va));
        vc = _mm512_add_epi32(vc, vd);
        vb = _mm512_ror_epi32::<12>(_mm512_xor_si512(vb, vc));
        va = _mm512_add_epi32(_mm512_add_epi32(va, vb), y);
        vd = _mm512_ror_epi32::<8>(_mm512_xor_si512(vd, va));
        vc = _mm512_add_epi32(vc, vd);
        vb = _mm512_ror_epi32::<7>(_mm512_xor_si512(vb, vc));
    }
    (v[a], v[b], v[c], v[d]) = (va, vb, vc, vd);
}

#[inline(always)]
fn unpack_four(a: __m512i, b: __m512i, c: __m512i, d: __m512i) -> [__m512i; 4] {
    unsafe {
        let ab0 = _mm512_unpacklo_epi32(a, b);
        let ab1 = _mm512_unpackhi_epi32(a, b);
        let cd0 = _mm512_unpacklo_epi32(c, d);
        let cd1 = _mm512_unpackhi_epi32(c, d);
        [
            _mm512_unpacklo_epi64(ab0, cd0),
            _mm512_unpackhi_epi64(ab0, cd0),
            _mm512_unpacklo_epi64(ab1, cd1),
            _mm512_unpackhi_epi64(ab1, cd1),
        ]
    }
}

#[target_feature(enable = "avx512f")]
unsafe fn store_canonical(planes: &Planes, out: *mut Hash) {
    let [a, b, c, d, e, f, g, h] = *planes;
    let lo = unpack_four(a, b, c, d);
    let hi = unpack_four(e, f, g, h);
    let low_pair = _mm512_setr_epi64(0, 1, 8, 9, 2, 3, 10, 11);
    let high_pair = _mm512_setr_epi64(4, 5, 12, 13, 6, 7, 14, 15);
    for i in 0..4 {
        let low = _mm512_permutex2var_epi64(lo[i], low_pair, hi[i]);
        let high = _mm512_permutex2var_epi64(lo[i], high_pair, hi[i]);
        unsafe {
            _mm256_storeu_si256(out.add(i).cast(), _mm512_castsi512_si256(low));
            _mm256_storeu_si256(out.add(i + 4).cast(), _mm512_extracti64x4_epi64::<1>(low));
            _mm256_storeu_si256(out.add(i + 8).cast(), _mm512_castsi512_si256(high));
            _mm256_storeu_si256(out.add(i + 12).cast(), _mm512_extracti64x4_epi64::<1>(high));
        }
    }
}

#[cfg(test)]
mod plane_tests {
    use super::*;

    #[test]
    fn depth_three_planes_match_canonical_merkle_nodes() {
        use super::super::{HashKind, hash_leaf, hash_pair};

        for offset in [0, 17, 63] {
            let mut storage = vec![0u8; offset + 128 * 1024];
            let mut seed = 0x7e132fa819c56db4u64;
            for byte in &mut storage {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                *byte = seed as u8;
            }
            let data = &storage[offset..];
            let mut expected: Vec<_> = data.chunks_exact(1024)
                .map(|leaf| hash_leaf(leaf, HashKind::Blake3))
                .collect();
            for _ in 0..3 {
                expected = expected.chunks_exact(2)
                    .map(|pair| hash_pair(&pair[0], &pair[1], HashKind::Blake3))
                    .collect();
            }
            let mut actual = [[0u8; 32]; 16];
            hash_blake3_octets_1k(data, &mut actual);
            assert_eq!(actual.as_slice(), expected);
        }
    }

    #[test]
    fn direct_leaf_planes_match_hazmat_words() {
        use blake3::hazmat::HasherExt;
        for size in [64usize, 128, 256, 512, 1024] {
            let leaf: Kernel = match size {
                64 => flock_blake3_planes_leaf_64,
                128 => flock_blake3_planes_leaf_128,
                256 => flock_blake3_planes_leaf_256,
                512 => flock_blake3_planes_leaf_512,
                1024 => flock_blake3_planes_leaf_1024,
                _ => unreachable!(),
            };
            for count in [16usize, 32, 64, 128] {
                for offset in [0usize, 1, 31, 63] {
                    let mut seed = 0x9e3779b97f4a7c15u64;
                    let mut storage = vec![0u8; offset + count * size];
                    for x in &mut storage {
                        seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17;
                        *x = seed as u8;
                    }
                    let data = &storage[offset..];
                    let mut plane_bytes = vec![0xa5u8; count * 32 + 128];
                    unsafe {
                        leaf(data.as_ptr(), count, size / 64, BLAKE3_IV.as_ptr(), 0, false,
                            0, super::super::BLAKE3_CHUNK_START, super::super::BLAKE3_CHUNK_END,
                            plane_bytes.as_mut_ptr().add(64));
                    }
                    for i in 0..count {
                        let cv = blake3::Hasher::new().update(&data[i * size..(i + 1) * size]).finalize_non_root();
                        for word in 0..8 {
                            let p = 64 + (i / 16) * 512 + word * 64 + (i % 16) * 4;
                            assert_eq!(plane_bytes[p..p + 4], cv[word * 4..word * 4 + 4],
                                "size={size} count={count} offset={offset} leaf={i} word={word}");
                        }
                    }
                    assert!(plane_bytes[..64].iter().all(|&x| x == 0xa5));
                    assert!(plane_bytes[count * 32 + 64..].iter().all(|&x| x == 0xa5));
                }
            }
        }
    }
}
