//! Full AVX-512 groups of contiguous, fixed-size BLAKE3 Merkle messages.
//! The assembly derives from BLAKE3 1.8.6's CC0 implementation; see the
//! adjacent license. All kernels preserve seven compression rounds, fixed
//! strides and zero counters. Canonical kernels keep ordinary transposes;
//! the first-edge interface passes CV word planes directly to parent hashes.
use super::{BLAKE3_IV, Hash};
core::arch::global_asm!(include_str!("merkle_contiguous.S"));
// `FLOCK_MAH_ASM=1` alternates (crate::MAH_ASM): Mahmoud514 a4aa6fa2's leaf kernels as `*_m`.
core::arch::global_asm!(include_str!("merkle_contiguous_m.S"));
// Scalar-move transpose variant of the 1024-byte plane-leaf kernel (see the
// header of the generated file). `FLOCK_NO_LEAF_T=1` restores the shuffle
// transpose in the same binary; read once per process.
core::arch::global_asm!(include_str!("merkle_contiguous_t.S"));
unsafe extern "C" {
    fn flock_blake3_planes_leaf_1024_t(data: *const u8, count: usize, blocks: usize, key: *const u32, counter: u64, increment: bool, flags: u8, start: u8, end: u8, out: *mut u8);
}
#[inline]
fn leaf_t_enabled() -> bool {
    static ON: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("FLOCK_NO_LEAF_T").is_none());
    *ON
}
unsafe extern "C" {
    fn flock_blake3_contiguous_64_m(data: *const u8, count: usize, blocks: usize, key: *const u32, counter: u64, increment: bool, flags: u8, start: u8, end: u8, out: *mut u8);
    fn flock_blake3_contiguous_128_m(data: *const u8, count: usize, blocks: usize, key: *const u32, counter: u64, increment: bool, flags: u8, start: u8, end: u8, out: *mut u8);
    fn flock_blake3_contiguous_256_m(data: *const u8, count: usize, blocks: usize, key: *const u32, counter: u64, increment: bool, flags: u8, start: u8, end: u8, out: *mut u8);
    fn flock_blake3_contiguous_512_m(data: *const u8, count: usize, blocks: usize, key: *const u32, counter: u64, increment: bool, flags: u8, start: u8, end: u8, out: *mut u8);
    fn flock_blake3_contiguous_1024_m(data: *const u8, count: usize, blocks: usize, key: *const u32, counter: u64, increment: bool, flags: u8, start: u8, end: u8, out: *mut u8);
    fn flock_blake3_planes_leaf_64_m(data: *const u8, count: usize, blocks: usize, key: *const u32, counter: u64, increment: bool, flags: u8, start: u8, end: u8, out: *mut u8);
    fn flock_blake3_planes_leaf_128_m(data: *const u8, count: usize, blocks: usize, key: *const u32, counter: u64, increment: bool, flags: u8, start: u8, end: u8, out: *mut u8);
    fn flock_blake3_planes_leaf_256_m(data: *const u8, count: usize, blocks: usize, key: *const u32, counter: u64, increment: bool, flags: u8, start: u8, end: u8, out: *mut u8);
    fn flock_blake3_planes_leaf_512_m(data: *const u8, count: usize, blocks: usize, key: *const u32, counter: u64, increment: bool, flags: u8, start: u8, end: u8, out: *mut u8);
    fn flock_blake3_planes_leaf_1024_m(data: *const u8, count: usize, blocks: usize, key: *const u32, counter: u64, increment: bool, flags: u8, start: u8, end: u8, out: *mut u8);
}
unsafe extern "C" {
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
    let kernel: Kernel = if *crate::MAH_ASM_MK {
        match N {
            64 => flock_blake3_contiguous_64_m,
            128 => flock_blake3_contiguous_128_m,
            256 => flock_blake3_contiguous_256_m,
            512 => flock_blake3_contiguous_512_m,
            1024 => flock_blake3_contiguous_1024_m,
            _ => kernel,
        }
    } else {
        kernel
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
    let leaf: Kernel = if *crate::MAH_ASM_MK {
        match N {
            64 => flock_blake3_planes_leaf_64_m,
            128 => flock_blake3_planes_leaf_128_m,
            256 => flock_blake3_planes_leaf_256_m,
            512 => flock_blake3_planes_leaf_512_m,
            1024 => flock_blake3_planes_leaf_1024_m,
            _ => leaf,
        }
    } else if N == 1024 && leaf_t_enabled() {
        flock_blake3_planes_leaf_1024_t
    } else {
        leaf
    };
    // At most 128 leaves / 64 parents. No typed initialized scratch reference
    // exists before the assembly has written every byte the parent reads.
    #[repr(C, align(64))]
    struct AlignedPlanes([u8; 128 * 32]);
    let mut scratch = core::mem::MaybeUninit::<AlignedPlanes>::uninit();
    for (parents, leaves) in out.chunks_mut(64).zip(data.chunks(128 * N)) {
        let planes = scratch.as_mut_ptr().cast::<u8>();
        // SAFETY: compile-time AVX-512/SysV module gate; disjoint exact-size
        // input/output slices; full 16-lane groups. Zero counters throughout.
        unsafe {
            leaf(leaves.as_ptr(), 2 * parents.len(), N / 64,
                BLAKE3_IV.as_ptr(), 0, false, 0,
                super::BLAKE3_CHUNK_START, super::BLAKE3_CHUNK_END, planes);
            flock_blake3_planes_parent(planes, parents.len(), 1,
                BLAKE3_IV.as_ptr(), 0, false, super::BLAKE3_PARENT, 0, 0,
                parents.as_mut_ptr().cast());
        }
    }
}

#[cfg(test)]
mod plane_tests {
    use super::*;
    /// The scalar-move transpose kernel must produce the same CV word planes
    /// as the reference BLAKE3 chunk hash for every group count and alignment,
    /// and must not read past the last leaf or write outside its planes.
    #[test]
    fn scalar_transpose_leaf_planes_match_hazmat_words() {
        use blake3::hazmat::HasherExt;
        let size = 1024usize;
        let kernel: Kernel = flock_blake3_planes_leaf_1024_t;
        for count in [16usize, 32, 48, 64, 112, 128] {
            for offset in [0usize, 1, 31, 63] {
                let mut seed = 0x9e3779b97f4a7c15u64 ^ ((count as u64) << 20) ^ offset as u64;
                // Exact-size allocation: an over-read past the last leaf would
                // be caught by the guard-page variant below; here it would
                // at least read uninitialised heap under Miri/ASan.
                let mut storage = vec![0u8; offset + count * size];
                for x in &mut storage {
                    seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17;
                    *x = seed as u8;
                }
                let data = &storage[offset..];
                let mut plane_bytes = vec![0xa5u8; count * 32 + 128];
                unsafe {
                    kernel(data.as_ptr(), count, size / 64, BLAKE3_IV.as_ptr(), 0, false,
                        0, super::super::BLAKE3_CHUNK_START, super::super::BLAKE3_CHUNK_END,
                        plane_bytes.as_mut_ptr().add(64));
                }
                for i in 0..count {
                    let cv = blake3::Hasher::new().update(&data[i * size..(i + 1) * size]).finalize_non_root();
                    for word in 0..8 {
                        let p = 64 + (i / 16) * 512 + word * 64 + (i % 16) * 4;
                        assert_eq!(plane_bytes[p..p + 4], cv[word * 4..word * 4 + 4],
                            "count={count} offset={offset} leaf={i} word={word}");
                    }
                }
                assert!(plane_bytes[..64].iter().all(|&x| x == 0xa5));
                assert!(plane_bytes[count * 32 + 64..].iter().all(|&x| x == 0xa5));
            }
        }
    }
    /// Same kernel with the input ending exactly at an unmapped page: any read
    /// beyond the last leaf faults.
    #[test]
    #[cfg(target_os = "linux")]
    fn scalar_transpose_leaf_never_reads_past_the_input() {
        use blake3::hazmat::HasherExt;
        unsafe extern "C" {
            fn mmap(p: *mut core::ffi::c_void, len: usize, prot: i32, flags: i32, fd: i32, off: i64) -> *mut core::ffi::c_void;
            fn mprotect(p: *mut core::ffi::c_void, len: usize, prot: i32) -> i32;
            fn munmap(p: *mut core::ffi::c_void, len: usize) -> i32;
        }
        let size = 1024usize;
        let kernel: Kernel = flock_blake3_planes_leaf_1024_t;
        for count in [16usize, 32, 128] {
            let bytes = count * size;
            let map = (bytes + 4095) / 4096 * 4096 + 4096;
            unsafe {
                let base = mmap(core::ptr::null_mut(), map, 3, 0x22, -1, 0) as *mut u8;
                assert!(!base.is_null() && base as isize != -1);
                assert_eq!(mprotect(base.add(map - 4096).cast(), 4096, 0), 0);
                let data = base.add(map - 4096 - bytes);
                let mut seed = 0x243f6a8885a308d3u64 ^ count as u64;
                for i in 0..bytes {
                    seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17;
                    *data.add(i) = seed as u8;
                }
                let mut planes = vec![0u8; count * 32];
                kernel(data, count, size / 64, BLAKE3_IV.as_ptr(), 0, false,
                    0, super::super::BLAKE3_CHUNK_START, super::super::BLAKE3_CHUNK_END, planes.as_mut_ptr());
                let slice = core::slice::from_raw_parts(data, bytes);
                for i in 0..count {
                    let cv = blake3::Hasher::new().update(&slice[i * size..(i + 1) * size]).finalize_non_root();
                    for word in 0..8 {
                        let p = (i / 16) * 512 + word * 64 + (i % 16) * 4;
                        assert_eq!(planes[p..p + 4], cv[word * 4..word * 4 + 4], "count={count} leaf={i} word={word}");
                    }
                }
                assert_eq!(munmap(base.cast(), map), 0);
            }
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
