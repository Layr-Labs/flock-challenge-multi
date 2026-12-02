//! Full AVX-512 groups of contiguous, fixed-size BLAKE3 Merkle messages.
//! The assembly derives from BLAKE3 1.8.6's CC0 implementation; see the
//! adjacent license. All kernels preserve seven compression rounds, fixed
//! strides and zero counters. Canonical kernels keep ordinary transposes;
//! the first-edge interface passes CV word planes directly to parent hashes.
use super::{BLAKE3_IV, Hash};
core::arch::global_asm!(include_str!("merkle_contiguous.S"));
core::arch::global_asm!(include_str!("merkle_leaf_scalar_pipe.S"));
core::arch::global_asm!(include_str!("merkle_leaf_v3.S"));
unsafe extern "C" {
    fn flock_leaf_scalar_pipe16(data: *const u8, count: usize, iv: *const u32, out: *mut u8);
    fn flock_leaf_scalar_pipe16_v3(data: *const u8, count: usize, iv: *const u32, out: *mut u8);
    fn flock_parent_planes16_fast(planes: *const u8, parents: usize, iv: *const u32, out: *mut u8);
    fn flock_parent_planes16_keep(planes: *const u8, parents: usize, iv: *const u32, out: *mut u8);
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

#[repr(C, align(64))]
struct AlignedPlanes([u8; 128 * 32]);

static LEAF_V3_ON: crate::KFlag = crate::KFlag(true);
static PARENT_PLANES_V3_ON: crate::KFlag = crate::KFlag(true);

/// Collapse a complete 128-leaf (128 KiB) L0 slab across 3 Merkle edges while
/// keeping intermediate parent levels (64 and 32) in word-plane layout in place.
/// Only the final 16 parent CVs are transposed into canonical `Hash` order.
#[allow(dead_code)]
#[inline]
pub(super) fn cut3_1k_fast(data: &[u8], out: &mut [Hash]) {
    assert_eq!(data.len(), 128 * 1024);
    assert_eq!(out.len(), 16);
    let mut scratch = core::mem::MaybeUninit::<AlignedPlanes>::uninit();
    let planes = scratch.as_mut_ptr().cast::<u8>();
    let iv = BLAKE3_IV.as_ptr();
    unsafe {
        if *LEAF_V3_ON {
            flock_leaf_scalar_pipe16_v3(data.as_ptr(), 128, iv, planes);
        } else {
            flock_leaf_scalar_pipe16(data.as_ptr(), 128, iv, planes);
        }
        flock_parent_planes16_keep(planes, 64, iv, planes);
        flock_parent_planes16_keep(planes, 32, iv, planes);
        flock_parent_planes16_fast(planes, 16, iv, out.as_mut_ptr().cast());
    }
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
    let leaf_v3 = N == 1024 && *LEAF_V3_ON;
    let parent_v3 = *PARENT_PLANES_V3_ON;
    // At most 128 leaves / 64 parents. No typed initialized scratch reference
    // exists before the assembly has written every byte the parent reads.
    let mut scratch = core::mem::MaybeUninit::<AlignedPlanes>::uninit();
    for (parents, leaves) in out.chunks_mut(64).zip(data.chunks(128 * N)) {
        let planes = scratch.as_mut_ptr().cast::<u8>();
        // SAFETY: compile-time AVX-512/SysV module gate; disjoint exact-size
        // input/output slices; full 16-lane groups. Zero counters throughout.
        unsafe {
            if leaf_v3 {
                flock_leaf_scalar_pipe16_v3(
                    leaves.as_ptr(),
                    2 * parents.len(),
                    BLAKE3_IV.as_ptr(),
                    planes,
                );
            } else if N == 1024 {
                flock_leaf_scalar_pipe16(
                    leaves.as_ptr(),
                    2 * parents.len(),
                    BLAKE3_IV.as_ptr(),
                    planes,
                );
            } else {
                leaf(leaves.as_ptr(), 2 * parents.len(), N / 64,
                    BLAKE3_IV.as_ptr(), 0, false, 0,
                    super::BLAKE3_CHUNK_START, super::BLAKE3_CHUNK_END, planes);
            }
            if parent_v3 {
                flock_parent_planes16_fast(
                    planes,
                    parents.len(),
                    BLAKE3_IV.as_ptr(),
                    parents.as_mut_ptr().cast(),
                );
            } else {
                flock_blake3_planes_parent(planes, parents.len(), 1,
                    BLAKE3_IV.as_ptr(), 0, false, super::BLAKE3_PARENT, 0, 0,
                    parents.as_mut_ptr().cast());
            }
        }
    }
}

#[cfg(test)]
mod plane_tests {
    use super::*;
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

    #[test]
    fn leaf_v3_matches_hazmat_words() {
        use blake3::hazmat::HasherExt;
        const SIZE: usize = 1024;
        for count in [16usize, 32, 64, 128] {
            for offset in [0usize, 1, 31, 63] {
                let mut seed = 0x517cc1b727220a95u64 ^ (count as u64) ^ ((offset as u64) << 16);
                let mut storage = vec![0u8; offset + count * SIZE];
                for x in &mut storage {
                    seed ^= seed << 13;
                    seed ^= seed >> 7;
                    seed ^= seed << 17;
                    *x = seed as u8;
                }
                let data = &storage[offset..];
                let mut v3_planes = vec![0xa5u8; count * 32 + 128];
                let mut ref_planes = vec![0xa5u8; count * 32 + 128];
                unsafe {
                    flock_leaf_scalar_pipe16_v3(
                        data.as_ptr(),
                        count,
                        BLAKE3_IV.as_ptr(),
                        v3_planes.as_mut_ptr().add(64),
                    );
                    flock_blake3_planes_leaf_1024(
                        data.as_ptr(),
                        count,
                        SIZE / 64,
                        BLAKE3_IV.as_ptr(),
                        0,
                        false,
                        0,
                        super::super::BLAKE3_CHUNK_START,
                        super::super::BLAKE3_CHUNK_END,
                        ref_planes.as_mut_ptr().add(64),
                    );
                }
                assert_eq!(v3_planes, ref_planes, "v3 vs planes_leaf_1024 count={count} offset={offset}");
                for i in 0..count {
                    let cv = blake3::Hasher::new()
                        .update(&data[i * SIZE..(i + 1) * SIZE])
                        .finalize_non_root();
                    for word in 0..8 {
                        let p = 64 + (i / 16) * 512 + word * 64 + (i % 16) * 4;
                        assert_eq!(
                            v3_planes[p..p + 4],
                            cv[word * 4..word * 4 + 4],
                            "v3 count={count} offset={offset} leaf={i} word={word}"
                        );
                    }
                }
                assert!(v3_planes[..64].iter().all(|&x| x == 0xa5));
                assert!(v3_planes[count * 32 + 64..].iter().all(|&x| x == 0xa5));
            }
        }
    }

    #[test]
    fn parent_planes_v3_and_cut3_match_hazmat() {
        use blake3::hazmat::{HasherExt, merge_subtrees_non_root};
        let mut seed = 0x9e3779b97f4a7c15u64;
        let mut data = vec![0u8; 128 * 1024];
        for x in &mut data {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            *x = seed as u8;
        }
        let l0: Vec<[u8; 32]> = (0..128)
            .map(|i| blake3::Hasher::new().update(&data[i * 1024..(i + 1) * 1024]).finalize_non_root())
            .collect();
        let l1: Vec<[u8; 32]> = (0..64)
            .map(|i| merge_subtrees_non_root(&l0[2 * i], &l0[2 * i + 1], blake3::hazmat::Mode::Hash))
            .collect();
        let l2: Vec<[u8; 32]> = (0..32)
            .map(|i| merge_subtrees_non_root(&l1[2 * i], &l1[2 * i + 1], blake3::hazmat::Mode::Hash))
            .collect();
        let l3: Vec<[u8; 32]> = (0..16)
            .map(|i| merge_subtrees_non_root(&l2[2 * i], &l2[2 * i + 1], blake3::hazmat::Mode::Hash))
            .collect();

        let mut got_l1 = vec![Hash::default(); 64];
        hash_leaf_pairs::<1024>(&data, &mut got_l1);
        for i in 0..64 {
            assert_eq!(got_l1[i], l1[i], "hash_leaf_pairs v3 mismatch at parent {i}");
        }

        let mut got_l3 = vec![Hash::default(); 16];
        cut3_1k_fast(&data, &mut got_l3);
        for i in 0..16 {
            assert_eq!(got_l3[i], l3[i], "cut3_1k_fast mismatch at parent {i}");
        }
    }
}
