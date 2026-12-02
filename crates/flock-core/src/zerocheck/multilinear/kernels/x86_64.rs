use crate::field::gf2_128::x86_64::{WideGhashX4, f128x4_loadu};
use crate::field::{F128, F256Unreduced};

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
pub(crate) unsafe fn fold_round2_pair_x86_unchecked_8(
    table_data: *const F128,
    a0_bytes: *const u8,
    a1_bytes: *const u8,
    b0_bytes: *const u8,
    b1_bytes: *const u8,
) -> [F128; 4] {
    use core::arch::x86_64::*;

    unsafe {
        let rows = [a0_bytes, a1_bytes, b0_bytes, b1_bytes];
        let mut acc = [_mm_setzero_si128(); 4];
        for chunk in 0..8 {
            let table_chunk = table_data.add(chunk * 256);
            for lane in 0..4 {
                let entry = table_chunk.add(*rows[lane].add(chunk) as usize);
                acc[lane] = _mm_xor_si128(acc[lane], _mm_load_si128(entry.cast::<__m128i>()));
            }
        }
        acc.map(|value| core::mem::transmute::<__m128i, F128>(value))
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[target_feature(enable = "avx512f,vpclmulqdq")]
pub(crate) unsafe fn fold_and_message_x86_avx512(
    a_in: &[F128],
    b_in: &[F128],
    a_out: &mut [F128],
    b_out: &mut [F128],
    r_fold: F128,
    eq_lo: &[F128],
) -> (F128, F128) {
    use crate::field::gf2_128::x86_64::{ghash_mul_x4, ghash_shift64_x4};
    use core::arch::x86_64::*;

    debug_assert_eq!(a_in.len(), 2 * a_out.len());
    debug_assert_eq!(b_in.len(), 2 * b_out.len());
    debug_assert_eq!(a_out.len(), 2 * eq_lo.len());

    #[inline(always)]
    unsafe fn fold_x4(
        src: *const F128,
        r: __m512i,
        r64: __m512i,
        even_idx: __m512i,
        odd_idx: __m512i,
        split: bool,
    ) -> __m512i {
        use crate::field::gf2_128::x86_64::{ghash_mul_x4, ghash_mul_x4_split};
        use core::arch::x86_64::*;

        unsafe {
            let lo = _mm512_loadu_si512(src.cast::<__m512i>());
            let hi = _mm512_loadu_si512(src.add(4).cast::<__m512i>());
            let even = _mm512_permutex2var_epi64(lo, even_idx, hi);
            let odd = _mm512_permutex2var_epi64(lo, odd_idx, hi);
            let diff = _mm512_xor_si512(even, odd);
            let prod = if split {
                ghash_mul_x4_split(diff, r, r64)
            } else {
                ghash_mul_x4(r, diff)
            };
            _mm512_xor_si512(even, prod)
        }
    }

    unsafe {
        let r = _mm512_broadcast_i32x4(_mm_set_epi64x(r_fold.hi as i64, r_fold.lo as i64));
        let split = zc_fold_split_enabled();
        let r64 = if split { ghash_shift64_x4(r) } else { r };
        let even_idx = _mm512_set_epi64(13, 12, 9, 8, 5, 4, 1, 0);
        let odd_idx = _mm512_set_epi64(15, 14, 11, 10, 7, 6, 3, 2);
        let mut p1_wide = WideGhashX4::zero();
        let mut pinf_wide = WideGhashX4::zero();
        let mut p1_tail = F256Unreduced::ZERO;
        let mut pinf_tail = F256Unreduced::ZERO;
        let mut x_lo = 0;

        if luna_foldmsg_reorder_enabled() {
            while x_lo + 4 <= eq_lo.len() {
                let output = 2 * x_lo;
                let a_lo =
                    fold_x4(a_in.as_ptr().add(2 * output), r, r64, even_idx, odd_idx, split);
                let a_hi = fold_x4(
                    a_in.as_ptr().add(2 * (output + 4)),
                    r,
                    r64,
                    even_idx,
                    odd_idx,
                    split,
                );
                let b_lo =
                    fold_x4(b_in.as_ptr().add(2 * output), r, r64, even_idx, odd_idx, split);
                let b_hi = fold_x4(
                    b_in.as_ptr().add(2 * (output + 4)),
                    r,
                    r64,
                    even_idx,
                    odd_idx,
                    split,
                );

                let a0 = _mm512_permutex2var_epi64(a_lo, even_idx, a_hi);
                let a1 = _mm512_permutex2var_epi64(a_lo, odd_idx, a_hi);
                let b0 = _mm512_permutex2var_epi64(b_lo, even_idx, b_hi);
                let b1 = _mm512_permutex2var_epi64(b_lo, odd_idx, b_hi);
                let g1 = ghash_mul_x4(a1, b1);
                let g_inf = ghash_mul_x4(_mm512_xor_si512(a0, a1), _mm512_xor_si512(b0, b1));
                let eq = f128x4_loadu(eq_lo.as_ptr().add(x_lo));
                p1_wide.mul_acc(eq, g1);
                pinf_wide.mul_acc(eq, g_inf);

                _mm512_storeu_si512(a_out.as_mut_ptr().add(output).cast::<__m512i>(), a_lo);
                _mm512_storeu_si512(a_out.as_mut_ptr().add(output + 4).cast::<__m512i>(), a_hi);
                _mm512_storeu_si512(b_out.as_mut_ptr().add(output).cast::<__m512i>(), b_lo);
                _mm512_storeu_si512(b_out.as_mut_ptr().add(output + 4).cast::<__m512i>(), b_hi);

                x_lo += 4;
            }
        } else {
            while x_lo + 4 <= eq_lo.len() {
                let output = 2 * x_lo;
                let a_lo =
                    fold_x4(a_in.as_ptr().add(2 * output), r, r64, even_idx, odd_idx, split);
                let a_hi = fold_x4(
                    a_in.as_ptr().add(2 * (output + 4)),
                    r,
                    r64,
                    even_idx,
                    odd_idx,
                    split,
                );
                let b_lo =
                    fold_x4(b_in.as_ptr().add(2 * output), r, r64, even_idx, odd_idx, split);
                let b_hi = fold_x4(
                    b_in.as_ptr().add(2 * (output + 4)),
                    r,
                    r64,
                    even_idx,
                    odd_idx,
                    split,
                );

                _mm512_storeu_si512(a_out.as_mut_ptr().add(output).cast::<__m512i>(), a_lo);
                _mm512_storeu_si512(a_out.as_mut_ptr().add(output + 4).cast::<__m512i>(), a_hi);
                _mm512_storeu_si512(b_out.as_mut_ptr().add(output).cast::<__m512i>(), b_lo);
                _mm512_storeu_si512(b_out.as_mut_ptr().add(output + 4).cast::<__m512i>(), b_hi);

                let a0 = _mm512_permutex2var_epi64(a_lo, even_idx, a_hi);
                let a1 = _mm512_permutex2var_epi64(a_lo, odd_idx, a_hi);
                let b0 = _mm512_permutex2var_epi64(b_lo, even_idx, b_hi);
                let b1 = _mm512_permutex2var_epi64(b_lo, odd_idx, b_hi);
                let g1 = ghash_mul_x4(a1, b1);
                let g_inf = ghash_mul_x4(_mm512_xor_si512(a0, a1), _mm512_xor_si512(b0, b1));
                let eq = f128x4_loadu(eq_lo.as_ptr().add(x_lo));
                p1_wide.mul_acc(eq, g1);
                pinf_wide.mul_acc(eq, g_inf);
                x_lo += 4;
            }
        }

        if x_lo < eq_lo.len() {
            debug_assert_eq!(eq_lo.len() - x_lo, 2);
            let output = 2 * x_lo;
            let a_folded = fold_x4(
                a_in.as_ptr().add(2 * output),
                r,
                r64,
                even_idx,
                odd_idx,
                split,
            );
            let b_folded = fold_x4(
                b_in.as_ptr().add(2 * output),
                r,
                r64,
                even_idx,
                odd_idx,
                split,
            );

            if luna_foldmsg_reorder_enabled() {
                let a0_0 = core::mem::transmute::<__m128i, F128>(
                    _mm512_extracti32x4_epi32::<0>(a_folded),
                );
                let a1_0 = core::mem::transmute::<__m128i, F128>(
                    _mm512_extracti32x4_epi32::<1>(a_folded),
                );
                let b0_0 = core::mem::transmute::<__m128i, F128>(
                    _mm512_extracti32x4_epi32::<0>(b_folded),
                );
                let b1_0 = core::mem::transmute::<__m128i, F128>(
                    _mm512_extracti32x4_epi32::<1>(b_folded),
                );
                let eq_0 = eq_lo[x_lo];
                p1_tail ^= eq_0.mul_unreduced(a1_0 * b1_0);
                pinf_tail ^= eq_0.mul_unreduced((a0_0 + a1_0) * (b0_0 + b1_0));

                let a0_1 = core::mem::transmute::<__m128i, F128>(
                    _mm512_extracti32x4_epi32::<2>(a_folded),
                );
                let a1_1 = core::mem::transmute::<__m128i, F128>(
                    _mm512_extracti32x4_epi32::<3>(a_folded),
                );
                let b0_1 = core::mem::transmute::<__m128i, F128>(
                    _mm512_extracti32x4_epi32::<2>(b_folded),
                );
                let b1_1 = core::mem::transmute::<__m128i, F128>(
                    _mm512_extracti32x4_epi32::<3>(b_folded),
                );
                let eq_1 = eq_lo[x_lo + 1];
                p1_tail ^= eq_1.mul_unreduced(a1_1 * b1_1);
                pinf_tail ^= eq_1.mul_unreduced((a0_1 + a1_1) * (b0_1 + b1_1));

                _mm512_storeu_si512(a_out.as_mut_ptr().add(output).cast::<__m512i>(), a_folded);
                _mm512_storeu_si512(b_out.as_mut_ptr().add(output).cast::<__m512i>(), b_folded);
            } else {
                _mm512_storeu_si512(a_out.as_mut_ptr().add(output).cast::<__m512i>(), a_folded);
                _mm512_storeu_si512(b_out.as_mut_ptr().add(output).cast::<__m512i>(), b_folded);

                for lane in 0..2 {
                    let o = output + 2 * lane;
                    let a0 = a_out[o];
                    let a1 = a_out[o + 1];
                    let b0 = b_out[o];
                    let b1 = b_out[o + 1];
                    let eq = eq_lo[x_lo + lane];
                    p1_tail ^= eq.mul_unreduced(a1 * b1);
                    pinf_tail ^= eq.mul_unreduced((a0 + a1) * (b0 + b1));
                }
            }
        }

        p1_tail ^= p1_wide.fold();
        pinf_tail ^= pinf_wide.fold();
        (p1_tail.reduce(), pinf_tail.reduce())
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[inline]
pub(crate) fn round2_baked_elide_route_ok(
    has_mats: bool,
    lo_size: usize,
    bake: Option<&R2EqBake>,
) -> bool {
    has_mats
        && lo_size >= 128
        && lo_size.is_multiple_of(128)
        && zc_r2_unroll16_enabled()
        && zc_pkt_pf_enabled()
        && zc_pkt_pf_far_enabled()
        && zc_pkt_pf_spread_enabled()
        && bake.is_some_and(|bk| bk.canonical_elide)
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
#[inline(never)]
pub(crate) unsafe fn round2_lookahead_chunk_baked_elide_x86(
    a_pkt: *const u8,
    b_pkt: *const u8,
    row_base: usize,
    lo_size: usize,
    bk: &R2EqBake,
) -> [F128; 8] {
    use crate::field::gf2_128::x86_64::ghash_mul_x4;
    use core::arch::x86_64::*;
    debug_assert!(lo_size >= 128 && lo_size.is_multiple_of(128));
    debug_assert_eq!(row_base & 255, 0);

    unsafe {
        let mut acc = [WideGhashX4::zero(); 8];
        let mut fa_store = core::mem::MaybeUninit::<FoldCache>::uninit();
        let mut fb_store = core::mem::MaybeUninit::<FoldCache>::uninit();
        let fa = (*fa_store.as_mut_ptr()).0.as_mut_ptr();
        let fb = (*fb_store.as_mut_ptr()).0.as_mut_ptr();
        let a_mats_ptr = bk.a_mats.as_ptr().cast::<u64>();
        let b_mats_slice = bk.b_mats.as_ptr();

        macro_rules! pf_quarter {
            ($g0:expr, $q:expr) => {{
                let next = ($g0 + 64 * ZC_PKT_PF_TILES) * 8;
                let l0 = 2 * ($q as usize);
                for l in l0..l0 + 2 {
                    _mm_prefetch(
                        a_pkt.wrapping_add(next + 64 * l).cast::<i8>(),
                        core::arch::x86_64::_MM_HINT_T0,
                    );
                    _mm_prefetch(
                        b_pkt.wrapping_add(next + 64 * l).cast::<i8>(),
                        core::arch::x86_64::_MM_HINT_T0,
                    );
                }
            }};
        }

        macro_rules! ld_group {
            ($g:expr) => {{
                let g_off = 4 * ($g as usize);
                (
                    _mm512_loadu_si512(fa.add(g_off).cast::<__m512i>()),
                    _mm512_loadu_si512(fa.add(16 + g_off).cast::<__m512i>()),
                    _mm512_loadu_si512(fa.add(32 + g_off).cast::<__m512i>()),
                    _mm512_loadu_si512(fa.add(48 + g_off).cast::<__m512i>()),
                    _mm512_loadu_si512(fb.add(g_off).cast::<__m512i>()),
                    _mm512_loadu_si512(fb.add(16 + g_off).cast::<__m512i>()),
                    _mm512_loadu_si512(fb.add(32 + g_off).cast::<__m512i>()),
                    _mm512_loadu_si512(fb.add(48 + g_off).cast::<__m512i>()),
                )
            }};
        }

        macro_rules! accum1 {
            ($g0:expr, $grp:expr) => {{
                pf_quarter!($g0, $grp);
                let (a0w, a1w, a2w, a3w, b0, b1, b2, b3) = ld_group!($grp);
                acc[0].mul_acc(a1w, b1);
                acc[1].mul_acc(_mm512_xor_si512(a0w, a1w), _mm512_xor_si512(b0, b1));
                acc[2].mul_acc(a3w, b3);
                acc[3].mul_acc(_mm512_xor_si512(a2w, a3w), _mm512_xor_si512(b2, b3));
                acc[4].mul_acc(a2w, b2);
                let e_aw = _mm512_xor_si512(a0w, a2w);
                let e_b = _mm512_xor_si512(b0, b2);
                let o_aw = _mm512_xor_si512(a1w, a3w);
                let o_b = _mm512_xor_si512(b1, b3);
                acc[5].mul_acc(e_aw, e_b);
                acc[6].mul_acc(o_aw, o_b);
                acc[7].mul_acc(_mm512_xor_si512(e_aw, o_aw), _mm512_xor_si512(e_b, o_b));
            }};
        }

        macro_rules! accum2 {
            ($g0:expr, $grp0:expr, $grp1:expr) => {{
                pf_quarter!($g0, $grp0);
                let (a0w, a1w, a2w, a3w, b0, b1, b2, b3) = ld_group!($grp0);
                pf_quarter!($g0, $grp1);
                let (c0w, c1w, c2w, c3w, d0, d1, d2, d3) = ld_group!($grp1);
                acc[0].mul_acc2(a1w, b1, c1w, d1);
                acc[1].mul_acc2(
                    _mm512_xor_si512(a0w, a1w),
                    _mm512_xor_si512(b0, b1),
                    _mm512_xor_si512(c0w, c1w),
                    _mm512_xor_si512(d0, d1),
                );
                acc[2].mul_acc2(a3w, b3, c3w, d3);
                acc[3].mul_acc2(
                    _mm512_xor_si512(a2w, a3w),
                    _mm512_xor_si512(b2, b3),
                    _mm512_xor_si512(c2w, c3w),
                    _mm512_xor_si512(d2, d3),
                );
                acc[4].mul_acc2(a2w, b2, c2w, d2);
                let e_aw = _mm512_xor_si512(a0w, a2w);
                let e_b = _mm512_xor_si512(b0, b2);
                let o_aw = _mm512_xor_si512(a1w, a3w);
                let o_b = _mm512_xor_si512(b1, b3);
                let e_cw = _mm512_xor_si512(c0w, c2w);
                let e_d = _mm512_xor_si512(d0, d2);
                let o_cw = _mm512_xor_si512(c1w, c3w);
                let o_d = _mm512_xor_si512(d1, d3);
                acc[5].mul_acc2(e_aw, e_b, e_cw, e_d);
                acc[6].mul_acc2(o_aw, o_b, o_cw, o_d);
                acc[7].mul_acc2(
                    _mm512_xor_si512(e_aw, o_aw),
                    _mm512_xor_si512(e_b, o_b),
                    _mm512_xor_si512(e_cw, o_cw),
                    _mm512_xor_si512(e_d, o_d),
                );
            }};
        }

        let mut x_lo = 0;
        while x_lo + 128 <= lo_size {
            let batch_base = x_lo >> 5;
            {
                let g0 = row_base + 2 * x_lo;
                let bm = &(*b_mats_slice.add(batch_base)).0;
                gfni_fold64_rows_tr_bcast_skip_group::<true>(
                    a_pkt.add(g0 * 8),
                    a_mats_ptr,
                    fa,
                    0,
                );
                gfni_fold64_rows_tr_bcast_skip_group::<false>(
                    b_pkt.add(g0 * 8),
                    bm.as_ptr(),
                    fb,
                    0,
                );
                pf_quarter!(g0, 0);
                #[cfg(test)]
                R2_CANON_ELIDE_HITS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                accum1!(g0, 1);
                accum2!(g0, 2, 3);
            }
            {
                let g0 = row_base + 2 * (x_lo + 32);
                let bm = &(*b_mats_slice.add(batch_base + 1)).0;
                gfni_fold64_rows_masked_tr_bcast4(a_pkt.add(g0 * 8), a_mats_ptr, fa, 0);
                gfni_fold64_rows_masked_tr_bcast(b_pkt.add(g0 * 8), bm, fb, 0);
                accum2!(g0, 0, 1);
                accum2!(g0, 2, 3);
            }
            {
                let g0 = row_base + 2 * (x_lo + 64);
                let bm = &(*b_mats_slice.add(batch_base + 2)).0;
                gfni_fold64_rows_masked_tr_bcast4(a_pkt.add(g0 * 8), a_mats_ptr, fa, 0);
                gfni_fold64_rows_masked_tr_bcast(b_pkt.add(g0 * 8), bm, fb, 0);
                accum2!(g0, 0, 1);
                accum2!(g0, 2, 3);
            }
            {
                let g0 = row_base + 2 * (x_lo + 96);
                let bm = &(*b_mats_slice.add(batch_base + 3)).0;
                gfni_fold64_rows_tr_bcast_skip_group::<true>(
                    a_pkt.add(g0 * 8),
                    a_mats_ptr,
                    fa,
                    3,
                );
                gfni_fold64_rows_tr_bcast_skip_group::<false>(
                    b_pkt.add(g0 * 8),
                    bm.as_ptr(),
                    fb,
                    3,
                );
                accum2!(g0, 0, 1);
                accum1!(g0, 2);
                pf_quarter!(g0, 3);
                #[cfg(test)]
                R2_CANON_ELIDE_HITS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
            x_lo += 128;
        }

        let mut out = [F128::ZERO; 8];
        let lane_w = f128x4_loadu(bk.lane.as_ptr());
        let lane_w64 = crate::field::gf2_128::x86_64::ghash_shift64_x4(lane_w);
        for i in 0..8 {
            let scaled = crate::field::gf2_128::x86_64::ghash_mul_x4_split(
                acc[i].reduce_lanes(),
                lane_w,
                lane_w64,
            );
            let l = crate::field::gf2_128::x86_64::f128x4_extract(scaled);
            out[i] = l[0] + l[1] + l[2] + l[3];
        }
        out
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[cfg_attr(
    all(
        target_feature = "avx512bw",
        target_feature = "avx512vbmi",
        target_feature = "gfni"
    ),
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn round2_lookahead_chunk_x86_avx512<const WRITE: bool, const BAKE: bool>(
    table_data: *const F128,
    mats: Option<&[u64; 128]>,
    a_pkt: *const u8,
    b_pkt: *const u8,
    row_base: usize,
    a_chunk: &mut [F128],
    b_chunk: &mut [F128],
    eq_lo: &[F128],
    pair_idx_base: usize,
    pair_in_block_mask: usize,
    useful_pairs_inclusive: usize,
    wtab: Option<&[F128]>,
    bake: Option<&R2EqBake>,
) -> [F128; 8] {
    #[cfg(all(target_feature = "avx512vbmi", target_feature = "gfni"))]
    if !WRITE
        && BAKE
        && (pair_idx_base & 127) == 0
        && (row_base & 255) == 0
        && round2_baked_elide_route_ok(mats.is_some(), eq_lo.len(), bake)
        && let Some(bk) = bake
    {
        return unsafe {
            round2_lookahead_chunk_baked_elide_x86(
                a_pkt,
                b_pkt,
                row_base,
                eq_lo.len(),
                bk,
            )
        };
    }
    unsafe {
        round2_lookahead_chunk_general_x86_avx512::<WRITE, BAKE>(
            table_data,
            mats,
            a_pkt,
            b_pkt,
            row_base,
            a_chunk,
            b_chunk,
            eq_lo,
            pair_idx_base,
            pair_in_block_mask,
            useful_pairs_inclusive,
            wtab,
            bake,
        )
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[cfg_attr(
    all(
        target_feature = "avx512bw",
        target_feature = "avx512vbmi",
        target_feature = "gfni"
    ),
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
unsafe fn round2_lookahead_chunk_general_x86_avx512<const WRITE: bool, const BAKE: bool>(
    table_data: *const F128,
    mats: Option<&[u64; 128]>,
    a_pkt: *const u8,
    b_pkt: *const u8,
    row_base: usize,
    a_chunk: &mut [F128],
    b_chunk: &mut [F128],
    eq_lo: &[F128],
    pair_idx_base: usize,
    pair_in_block_mask: usize,
    useful_pairs_inclusive: usize,
    wtab: Option<&[F128]>,
    bake: Option<&R2EqBake>,
) -> [F128; 8] {
    use crate::field::gf2_128::x86_64::ghash_mul_x4;
    use core::arch::x86_64::*;

    let lo_size = eq_lo.len();
    debug_assert!(!BAKE || (!WRITE && bake.is_some() && lo_size.is_multiple_of(32)));
    debug_assert!(!WRITE || a_chunk.len() == 2 * lo_size);
    debug_assert!(!WRITE || b_chunk.len() == 2 * lo_size);
    debug_assert!(lo_size.is_multiple_of(2));

    unsafe {
        let odd_idx = _mm512_set_epi64(15, 14, 11, 10, 7, 6, 3, 2);
        let mut acc = [WideGhashX4::zero(); 8];
        let wsplit = zc_wsplit_enabled();
        let mut tail = [F256Unreduced::ZERO; 8];
        let mut x_lo = 0;
        const B_ONES_BLOCK_PAIRS: usize = 128;
        const B_SPARSE_PAIR: usize = 120;
        const B_SPECIAL_ONES: u8 = 0;
        const B_SPECIAL_SPARSE: u8 = 1;
        const B_SPECIAL_NONE: u8 = 2;
        let canon_elide = BAKE && bake.is_some_and(|bk| bk.canonical_elide);
        let b_ones_on = zc_b_ones_enabled() || canon_elide;
        let b_sparse_on = zc_b_sparse_enabled() || canon_elide;
        let pair_in_b_block = pair_idx_base & (B_ONES_BLOCK_PAIRS - 1);
        let (mut b_special_head, mut b_special_kind) = match (b_ones_on, b_sparse_on) {
            (true, true) if pair_in_b_block == 0 => (0, B_SPECIAL_ONES),
            (true, true) if pair_in_b_block <= B_SPARSE_PAIR => {
                (B_SPARSE_PAIR - pair_in_b_block, B_SPECIAL_SPARSE)
            }
            (true, true) => (B_ONES_BLOCK_PAIRS - pair_in_b_block, B_SPECIAL_ONES),
            (true, false) => (
                (B_ONES_BLOCK_PAIRS - pair_in_b_block) & (B_ONES_BLOCK_PAIRS - 1),
                B_SPECIAL_ONES,
            ),
            (false, true) => (
                (B_SPARSE_PAIR + B_ONES_BLOCK_PAIRS - pair_in_b_block)
                    & (B_ONES_BLOCK_PAIRS - 1),
                B_SPECIAL_SPARSE,
            ),
            (false, false) => (usize::MAX, B_SPECIAL_NONE),
        };
        let use_batch = cfg!(all(target_feature = "avx512vbmi", target_feature = "gfni"))
            && mats.is_some()
            && lo_size >= 32
            && lo_size.is_multiple_of(32);
        let regfold_on = zc_regfold_enabled();
        let mut fa_store = core::mem::MaybeUninit::<FoldCache>::uninit();
        let mut fb_store = core::mem::MaybeUninit::<FoldCache>::uninit();
        let fa = &mut (*fa_store.as_mut_ptr()).0;
        let fb = &mut (*fb_store.as_mut_ptr()).0;
        let pf_tiles = if zc_pkt_pf_far_enabled() {
            ZC_PKT_PF_TILES
        } else {
            1
        };
        let pf_on = zc_pkt_pf_enabled();
        let pf_spread = zc_pkt_pf_spread_enabled();

        #[cfg(all(target_feature = "avx512vbmi", target_feature = "gfni"))]
        let tr_emit = !WRITE
            && use_batch
            && lo_size.is_multiple_of(8)
            && zc_regfold_enabled()
            && zc_r2_tr_enabled();
        #[cfg(not(all(target_feature = "avx512vbmi", target_feature = "gfni")))]
        let tr_emit = false;
        #[cfg(all(target_feature = "avx512vbmi", target_feature = "gfni"))]
        let tr_bcast = tr_emit && zc_r2_bcast_enabled();
        #[cfg(all(target_feature = "avx512vbmi", target_feature = "gfni"))]
        let b_canonical_values = if tr_bcast && !canon_elide && zc_b_canonical_prefold_enabled() {
            let mut values = [F128::ZERO; 2];
            for bit in 0..64 {
                let basis = *table_data.add((bit / 8) * 256 + (1 << (bit % 8)));
                values[0] += basis;
                if bit < 49 {
                    values[1] += basis;
                }
            }
            Some(values)
        } else {
            None
        };
        #[cfg(all(target_feature = "avx512vbmi", target_feature = "gfni"))]
        let b_canonical_direct = tr_bcast && zc_b_canonical_direct_enabled();
        let mut b_direct_pending = false;
        #[allow(unused_mut)]
        let mut b_direct_folded = F128::ZERO;
        #[allow(unused_mut)]
        let mut b_batch_scale = F128::ONE;
        macro_rules! spread_pf {
            ($x:expr) => {{
            #[cfg(all(target_feature = "avx512vbmi", target_feature = "gfni"))]
            if use_batch && pf_on && pf_spread {
                let tile_base = row_base + 2 * ($x & !31);
                let next = (tile_base + 64 * pf_tiles) * 8;
                let l0 = ($x & 31) >> 2;
                for l in l0..l0 + 2 {
                    _mm_prefetch(
                        a_pkt.wrapping_add(next + 64 * l).cast::<i8>(),
                        core::arch::x86_64::_MM_HINT_T0,
                    );
                    _mm_prefetch(
                        b_pkt.wrapping_add(next + 64 * l).cast::<i8>(),
                        core::arch::x86_64::_MM_HINT_T0,
                    );
                }
            }
            }};
        }
        macro_rules! load_window {
            ($x:expr, $special_now:expr) => {{
            if use_batch && regfold_on {
                let r0 = 2 * ($x % 32);
                if tr_emit {
                    let g = r0 / 4;
                    let ld = |base: *const F128, k: usize| {
                        _mm512_loadu_si512(base.add(16 * k + g).cast::<__m512i>())
                    };
                    let (a0, a1, a2, a3) = (
                        ld(fa.as_ptr(), 0),
                        ld(fa.as_ptr(), 1),
                        ld(fa.as_ptr(), 2),
                        ld(fa.as_ptr(), 3),
                    );
                    let (b0, b1, b2, b3) = if $special_now && b_direct_pending {
                        let value = _mm512_broadcast_i32x4(_mm_set_epi64x(
                            b_direct_folded.hi as i64,
                            b_direct_folded.lo as i64,
                        ));
                        if b_special_kind == B_SPECIAL_ONES {
                            (value, value, value, value)
                        } else {
                            let zero = _mm512_setzero_si512();
                            (_mm512_maskz_mov_epi64(0x03, value), zero, zero, zero)
                        }
                    } else {
                        (
                            ld(fb.as_ptr(), 0),
                            ld(fb.as_ptr(), 1),
                            ld(fb.as_ptr(), 2),
                            ld(fb.as_ptr(), 3),
                        )
                    };
                    (a0, a1, a2, a3, b0, b1, b2, b3)
                } else {
                    let fap = fa.as_ptr().add(r0).cast::<__m512i>();
                    let fbp = fb.as_ptr().add(r0).cast::<__m512i>();
                    let za = [
                        _mm512_loadu_si512(fap),
                        _mm512_loadu_si512(fap.add(1)),
                        _mm512_loadu_si512(fap.add(2)),
                        _mm512_loadu_si512(fap.add(3)),
                    ];
                    let zb = [
                        _mm512_loadu_si512(fbp),
                        _mm512_loadu_si512(fbp.add(1)),
                        _mm512_loadu_si512(fbp.add(2)),
                        _mm512_loadu_si512(fbp.add(3)),
                    ];
                    if WRITE {
                        let ac = a_chunk.as_mut_ptr().add(2 * $x).cast::<__m512i>();
                        let bc = b_chunk.as_mut_ptr().add(2 * $x).cast::<__m512i>();
                        for i in 0..4 {
                            _mm512_storeu_si512(ac.add(i), za[i]);
                            _mm512_storeu_si512(bc.add(i), zb[i]);
                        }
                    }
                    let [a0, a1, a2, a3] = transpose4_lanes(za[0], za[1], za[2], za[3]);
                    let [b0, b1, b2, b3] = transpose4_lanes(zb[0], zb[1], zb[2], zb[3]);
                    (a0, a1, a2, a3, b0, b1, b2, b3)
                }
            } else {
                let mut a = [[F128::ZERO; 4]; 4];
                let mut b = [[F128::ZERO; 4]; 4];
                for lane in 0..4 {
                    for half in 0..2 {
                        let pair = $x + 2 * lane + half;
                        let x0l = 2 * pair;
                        let x1l = x0l + 1;
                        if ((pair_idx_base + pair) & pair_in_block_mask) >= useful_pairs_inclusive {
                            if WRITE {
                                a_chunk[x0l] = F128::ZERO;
                                a_chunk[x1l] = F128::ZERO;
                                b_chunk[x0l] = F128::ZERO;
                                b_chunk[x1l] = F128::ZERO;
                            }
                            continue;
                        }
                        let x0g = row_base + x0l;
                        let x1g = x0g + 1;
                        let folded = if use_batch {
                            let r = 2 * (pair % 32);
                            [fa[r], fa[r + 1], fb[r], fb[r + 1]]
                        } else {
                            fold_round2_pair_x86_unchecked_8(
                                table_data,
                                a_pkt.add(x0g * 8),
                                a_pkt.add(x1g * 8),
                                b_pkt.add(x0g * 8),
                                b_pkt.add(x1g * 8),
                            )
                        };
                        a[2 * half][lane] = folded[0];
                        a[2 * half + 1][lane] = folded[1];
                        b[2 * half][lane] = folded[2];
                        b[2 * half + 1][lane] = folded[3];
                        if WRITE {
                            a_chunk[x0l] = folded[0];
                            a_chunk[x1l] = folded[1];
                            b_chunk[x0l] = folded[2];
                            b_chunk[x1l] = folded[3];
                        }
                    }
                }
                (
                    f128x4_loadu(a[0].as_ptr()),
                    f128x4_loadu(a[1].as_ptr()),
                    f128x4_loadu(a[2].as_ptr()),
                    f128x4_loadu(a[3].as_ptr()),
                    f128x4_loadu(b[0].as_ptr()),
                    f128x4_loadu(b[1].as_ptr()),
                    f128x4_loadu(b[2].as_ptr()),
                    f128x4_loadu(b[3].as_ptr()),
                )
            }
            }};
        }
        macro_rules! eq_weights {
            ($x:expr, $a0:expr, $a1:expr, $a2:expr, $a3:expr) => {{
            if BAKE {
                ($a0, $a1, $a2, $a3)
            } else if let Some(wt) = wtab {
                let wp = wt.as_ptr().add($x) as *const __m512i;
                let w = _mm512_loadu_si512(wp);
                let w64 = _mm512_loadu_si512(wp.add(1));
                (
                    crate::field::gf2_128::x86_64::ghash_mul_x4_split($a0, w, w64),
                    crate::field::gf2_128::x86_64::ghash_mul_x4_split($a1, w, w64),
                    crate::field::gf2_128::x86_64::ghash_mul_x4_split($a2, w, w64),
                    crate::field::gf2_128::x86_64::ghash_mul_x4_split($a3, w, w64),
                )
            } else {
                let e_lo = f128x4_loadu(eq_lo.as_ptr().add($x));
                let e_hi = f128x4_loadu(eq_lo.as_ptr().add($x + 4));
                let w = _mm512_permutex2var_epi64(e_lo, odd_idx, e_hi);
                if wsplit {
                    let w64 = crate::field::gf2_128::x86_64::ghash_shift64_x4(w);
                    (
                        crate::field::gf2_128::x86_64::ghash_mul_x4_split($a0, w, w64),
                        crate::field::gf2_128::x86_64::ghash_mul_x4_split($a1, w, w64),
                        crate::field::gf2_128::x86_64::ghash_mul_x4_split($a2, w, w64),
                        crate::field::gf2_128::x86_64::ghash_mul_x4_split($a3, w, w64),
                    )
                } else {
                    (
                        ghash_mul_x4(w, $a0),
                        ghash_mul_x4(w, $a1),
                        ghash_mul_x4(w, $a2),
                        ghash_mul_x4(w, $a3),
                    )
                }
            }
            }};
        }
        let unroll16 = zc_r2_unroll16_enabled();
        while x_lo + 8 <= lo_size {
            #[cfg(all(target_feature = "avx512vbmi", target_feature = "gfni"))]
            if use_batch && x_lo.is_multiple_of(32) {
                b_direct_pending = false;
                let m = mats.unwrap();
                let g0 = row_base + 2 * x_lo;
                let dead = 0u8;
                let _ = (pair_in_block_mask, useful_pairs_inclusive);
                if tr_bcast {
                    let bm: &[u64; 128] = match (BAKE, bake) {
                        (true, Some(bk)) => {
                            match (canon_elide, g0 & 255) {
                                (true, 0) => gfni_fold64_rows_tr_bcast_skip_group::<true>(
                                    a_pkt.add(g0 * 8),
                                    bk.a_mats.as_ptr().cast::<u64>(),
                                    fa.as_mut_ptr(),
                                    0,
                                ),
                                (true, 192) => gfni_fold64_rows_tr_bcast_skip_group::<true>(
                                    a_pkt.add(g0 * 8),
                                    bk.a_mats.as_ptr().cast::<u64>(),
                                    fa.as_mut_ptr(),
                                    3,
                                ),
                                _ => gfni_fold64_rows_masked_tr_bcast4(
                                    a_pkt.add(g0 * 8),
                                    bk.a_mats.as_ptr().cast::<u64>(),
                                    fa.as_mut_ptr(),
                                    dead,
                                ),
                            }
                            b_batch_scale = bk.b_scale[x_lo >> 5];
                            &bk.b_mats[x_lo >> 5].0
                        }
                        _ => {
                            gfni_fold64_rows_masked_tr_bcast(
                                a_pkt.add(g0 * 8),
                                m,
                                fa.as_mut_ptr(),
                                dead,
                            );
                            m
                        }
                    };
                    match (b_canonical_values.as_ref(), g0 & 255) {
                        (_, 0) if canon_elide => gfni_fold64_rows_tr_bcast_skip_group::<false>(
                            b_pkt.add(g0 * 8),
                            bm.as_ptr(),
                            fb.as_mut_ptr(),
                            0,
                        ),
                        (_, 192) if canon_elide => gfni_fold64_rows_tr_bcast_skip_group::<false>(
                            b_pkt.add(g0 * 8),
                            bm.as_ptr(),
                            fb.as_mut_ptr(),
                            3,
                        ),
                        (Some(values), 0) if b_ones_on => {
                            let folded = if BAKE {
                                b_batch_scale * values[0]
                            } else {
                                values[0]
                            };
                            if b_canonical_direct
                                && b_special_head == x_lo
                                && b_special_kind == B_SPECIAL_ONES
                            {
                                b_direct_pending = gfni_fold64_rows_tr_bcast_b_canonical_impl::<false>(
                                    b_pkt.add(g0 * 8),
                                    bm,
                                    fb.as_mut_ptr(),
                                    0,
                                    folded,
                                );
                                b_direct_folded = folded;
                            } else {
                                gfni_fold64_rows_tr_bcast_b_canonical(
                                    b_pkt.add(g0 * 8),
                                    bm,
                                    fb.as_mut_ptr(),
                                    0,
                                    folded,
                                );
                            }
                        }
                        (Some(values), 192) if b_sparse_on => {
                            let folded = if BAKE {
                                b_batch_scale * values[1]
                            } else {
                                values[1]
                            };
                            if b_canonical_direct
                                && b_special_head == x_lo + 24
                                && b_special_kind == B_SPECIAL_SPARSE
                            {
                                b_direct_pending = gfni_fold64_rows_tr_bcast_b_canonical_impl::<false>(
                                    b_pkt.add(g0 * 8),
                                    bm,
                                    fb.as_mut_ptr(),
                                    3,
                                    folded,
                                );
                                b_direct_folded = folded;
                            } else {
                                gfni_fold64_rows_tr_bcast_b_canonical(
                                    b_pkt.add(g0 * 8),
                                    bm,
                                    fb.as_mut_ptr(),
                                    3,
                                    folded,
                                );
                            }
                        }
                        _ => gfni_fold64_rows_masked_tr_bcast(
                            b_pkt.add(g0 * 8),
                            bm,
                            fb.as_mut_ptr(),
                            dead,
                        ),
                    }
                } else if tr_emit {
                    gfni_fold64_rows_masked_tr(a_pkt.add(g0 * 8), m, fa.as_mut_ptr(), dead);
                    gfni_fold64_rows_masked_tr(b_pkt.add(g0 * 8), m, fb.as_mut_ptr(), dead);
                } else {
                    gfni_fold64_rows_masked(a_pkt.add(g0 * 8), m, fa.as_mut_ptr(), dead);
                    gfni_fold64_rows_masked(b_pkt.add(g0 * 8), m, fb.as_mut_ptr(), dead);
                }
                if pf_on && !pf_spread {
                    let next = (g0 + 64 * pf_tiles) * 8;
                    for l in 0..8 {
                        _mm_prefetch(
                            a_pkt.wrapping_add(next + 64 * l).cast::<i8>(),
                            core::arch::x86_64::_MM_HINT_T0,
                        );
                        _mm_prefetch(
                            b_pkt.wrapping_add(next + 64 * l).cast::<i8>(),
                            core::arch::x86_64::_MM_HINT_T0,
                        );
                    }
                }
            }
            spread_pf!(x_lo);
            let b_special_now = x_lo == b_special_head;
            if canon_elide && b_special_now {
                #[cfg(test)]
                R2_CANON_ELIDE_HITS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                b_direct_pending = false;
                if b_special_kind == B_SPECIAL_ONES {
                    b_special_head = b_special_head.wrapping_add(B_SPARSE_PAIR);
                    b_special_kind = B_SPECIAL_SPARSE;
                } else {
                    b_special_head =
                        b_special_head.wrapping_add(B_ONES_BLOCK_PAIRS - B_SPARSE_PAIR);
                    b_special_kind = B_SPECIAL_ONES;
                }
                x_lo += 8;
                continue;
            }
            let (a0, a1, a2, a3, b0, b1, b2, b3) = load_window!(x_lo, b_special_now);
            if b_special_now {
                let b_direct = b_direct_pending;
                b_direct_pending = false;
                let special_kind = b_special_kind;
                if b_ones_on && b_sparse_on {
                    if special_kind == B_SPECIAL_ONES {
                        b_special_head = b_special_head.wrapping_add(B_SPARSE_PAIR);
                        b_special_kind = B_SPECIAL_SPARSE;
                    } else {
                        b_special_head =
                            b_special_head.wrapping_add(B_ONES_BLOCK_PAIRS - B_SPARSE_PAIR);
                        b_special_kind = B_SPECIAL_ONES;
                    }
                } else {
                    b_special_head = b_special_head.wrapping_add(B_ONES_BLOCK_PAIRS);
                }
                if special_kind == B_SPECIAL_ONES {
                    let probe = if BAKE { b_batch_scale } else { F128::ONE };
                    let probe_z =
                        _mm512_broadcast_i32x4(_mm_set_epi64x(probe.hi as i64, probe.lo as i64));
                    let is_one = if b_direct {
                        b_direct_folded == probe
                    } else {
                        let one = probe_z;
                        let all = _mm512_cmpeq_epi64_mask(b0, one)
                            & _mm512_cmpeq_epi64_mask(b1, one)
                            & _mm512_cmpeq_epi64_mask(b2, one)
                            & _mm512_cmpeq_epi64_mask(b3, one);
                        all == 0xff
                    };
                    if is_one && BAKE {
                        #[cfg(test)]
                        B_ONES_HITS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        acc[0].mul_acc(a1, probe_z);
                        acc[2].mul_acc(a3, probe_z);
                        acc[4].mul_acc(a2, probe_z);
                        x_lo += 8;
                        continue;
                    }
                    if is_one {
                        let (a1w, a2w, a3w) = if let Some(wt) = wtab {
                            let wp = wt.as_ptr().add(x_lo) as *const __m512i;
                            let w = _mm512_loadu_si512(wp);
                            let w64 = _mm512_loadu_si512(wp.add(1));
                            (
                                crate::field::gf2_128::x86_64::ghash_mul_x4_split(a1, w, w64),
                                crate::field::gf2_128::x86_64::ghash_mul_x4_split(a2, w, w64),
                                crate::field::gf2_128::x86_64::ghash_mul_x4_split(a3, w, w64),
                            )
                        } else {
                            let e_lo = f128x4_loadu(eq_lo.as_ptr().add(x_lo));
                            let e_hi = f128x4_loadu(eq_lo.as_ptr().add(x_lo + 4));
                            let w = _mm512_permutex2var_epi64(e_lo, odd_idx, e_hi);
                            if wsplit {
                                let w64 =
                                    crate::field::gf2_128::x86_64::ghash_shift64_x4(w);
                                (
                                    crate::field::gf2_128::x86_64::ghash_mul_x4_split(
                                        a1, w, w64,
                                    ),
                                    crate::field::gf2_128::x86_64::ghash_mul_x4_split(
                                        a2, w, w64,
                                    ),
                                    crate::field::gf2_128::x86_64::ghash_mul_x4_split(
                                        a3, w, w64,
                                    ),
                                )
                            } else {
                                (ghash_mul_x4(w, a1), ghash_mul_x4(w, a2), ghash_mul_x4(w, a3))
                            }
                        };
                        #[cfg(test)]
                        B_ONES_HITS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        acc[0].mul_acc_one(a1w);
                        acc[2].mul_acc_one(a3w);
                        acc[4].mul_acc_one(a2w);
                        x_lo += 8;
                        continue;
                    }
                } else {
                    let (b0_lane0, is_sparse) = if b_direct {
                        (b0, true)
                    } else {
                        let zero = _mm512_setzero_si512();
                        let b0_lane0 = _mm512_maskz_mov_epi64(0x03, b0);
                        let all = _mm512_cmpeq_epi64_mask(b0, b0_lane0)
                            & _mm512_cmpeq_epi64_mask(b1, zero)
                            & _mm512_cmpeq_epi64_mask(b2, zero)
                            & _mm512_cmpeq_epi64_mask(b3, zero);
                        (b0_lane0, all == 0xff)
                    };
                    if is_sparse {
                        #[cfg(test)]
                        B_SPARSE_HITS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let a1_msg = _mm512_xor_si512(a0, a1);
                        let a5_msg = _mm512_xor_si512(a0, a2);
                        let a7_msg = _mm512_xor_si512(a1_msg, _mm512_xor_si512(a2, a3));
                        if BAKE {
                            acc[1].mul_acc(a1_msg, b0_lane0);
                            acc[5].mul_acc(a5_msg, b0_lane0);
                            acc[7].mul_acc(a7_msg, b0_lane0);
                            x_lo += 8;
                            continue;
                        }
                        let wb = if let Some(wt) = wtab {
                            let wp = wt.as_ptr().add(x_lo) as *const __m512i;
                            let w = _mm512_loadu_si512(wp);
                            let w64 = _mm512_loadu_si512(wp.add(1));
                            crate::field::gf2_128::x86_64::ghash_mul_x4_split(
                                b0_lane0, w, w64,
                            )
                        } else {
                            let e_lo = f128x4_loadu(eq_lo.as_ptr().add(x_lo));
                            let e_hi = f128x4_loadu(eq_lo.as_ptr().add(x_lo + 4));
                            let w = _mm512_permutex2var_epi64(e_lo, odd_idx, e_hi);
                            if wsplit {
                                let w64 =
                                    crate::field::gf2_128::x86_64::ghash_shift64_x4(w);
                                crate::field::gf2_128::x86_64::ghash_mul_x4_split(
                                    b0_lane0, w, w64,
                                )
                            } else {
                                ghash_mul_x4(w, b0_lane0)
                            }
                        };
                        acc[1].mul_acc(a1_msg, wb);
                        acc[5].mul_acc(a5_msg, wb);
                        acc[7].mul_acc(a7_msg, wb);
                        x_lo += 8;
                        continue;
                    }
                }
            }
            let (a0w, a1w, a2w, a3w) = eq_weights!(x_lo, a0, a1, a2, a3);
            if unroll16
                && x_lo + 16 <= lo_size
                && (x_lo & 31) != 24
                && b_special_head != x_lo + 8
            {
                let x_hi = x_lo + 8;
                spread_pf!(x_hi);
                let (c0, c1, c2, c3, d0, d1, d2, d3) = load_window!(x_hi, false);
                let (c0w, c1w, c2w, c3w) = eq_weights!(x_hi, c0, c1, c2, c3);
                acc[0].mul_acc2(a1w, b1, c1w, d1);
                acc[1].mul_acc2(
                    _mm512_xor_si512(a0w, a1w),
                    _mm512_xor_si512(b0, b1),
                    _mm512_xor_si512(c0w, c1w),
                    _mm512_xor_si512(d0, d1),
                );
                acc[2].mul_acc2(a3w, b3, c3w, d3);
                acc[3].mul_acc2(
                    _mm512_xor_si512(a2w, a3w),
                    _mm512_xor_si512(b2, b3),
                    _mm512_xor_si512(c2w, c3w),
                    _mm512_xor_si512(d2, d3),
                );
                acc[4].mul_acc2(a2w, b2, c2w, d2);
                let e_aw = _mm512_xor_si512(a0w, a2w);
                let e_b = _mm512_xor_si512(b0, b2);
                let o_aw = _mm512_xor_si512(a1w, a3w);
                let o_b = _mm512_xor_si512(b1, b3);
                let e_cw = _mm512_xor_si512(c0w, c2w);
                let e_d = _mm512_xor_si512(d0, d2);
                let o_cw = _mm512_xor_si512(c1w, c3w);
                let o_d = _mm512_xor_si512(d1, d3);
                acc[5].mul_acc2(e_aw, e_b, e_cw, e_d);
                acc[6].mul_acc2(o_aw, o_b, o_cw, o_d);
                acc[7].mul_acc2(
                    _mm512_xor_si512(e_aw, o_aw),
                    _mm512_xor_si512(e_b, o_b),
                    _mm512_xor_si512(e_cw, o_cw),
                    _mm512_xor_si512(e_d, o_d),
                );
                x_lo += 16;
                continue;
            }
            acc[0].mul_acc(a1w, b1);
            acc[1].mul_acc(_mm512_xor_si512(a0w, a1w), _mm512_xor_si512(b0, b1));
            acc[2].mul_acc(a3w, b3);
            acc[3].mul_acc(_mm512_xor_si512(a2w, a3w), _mm512_xor_si512(b2, b3));
            acc[4].mul_acc(a2w, b2);
            let e_aw = _mm512_xor_si512(a0w, a2w);
            let e_b = _mm512_xor_si512(b0, b2);
            let o_aw = _mm512_xor_si512(a1w, a3w);
            let o_b = _mm512_xor_si512(b1, b3);
            acc[5].mul_acc(e_aw, e_b);
            acc[6].mul_acc(o_aw, o_b);
            acc[7].mul_acc(_mm512_xor_si512(e_aw, o_aw), _mm512_xor_si512(e_b, o_b));
            x_lo += 8;
        }

        while x_lo + 2 <= lo_size {
            let mut rows = [[F128::ZERO; 4]; 2];
            let mut any = false;
            for half in 0..2 {
                let pair = x_lo + half;
                let x0l = 2 * pair;
                let x1l = x0l + 1;
                if ((pair_idx_base + pair) & pair_in_block_mask) >= useful_pairs_inclusive {
                    if WRITE {
                        a_chunk[x0l] = F128::ZERO;
                        a_chunk[x1l] = F128::ZERO;
                        b_chunk[x0l] = F128::ZERO;
                        b_chunk[x1l] = F128::ZERO;
                    }
                    continue;
                }
                any = true;
                let x0g = row_base + x0l;
                let x1g = x0g + 1;
                rows[half] = fold_round2_pair_x86_unchecked_8(
                    table_data,
                    a_pkt.add(x0g * 8),
                    a_pkt.add(x1g * 8),
                    b_pkt.add(x0g * 8),
                    b_pkt.add(x1g * 8),
                );
                if WRITE {
                    a_chunk[x0l] = rows[half][0];
                    a_chunk[x1l] = rows[half][1];
                    b_chunk[x0l] = rows[half][2];
                    b_chunk[x1l] = rows[half][3];
                }
            }
            if any {
                let [a0, a1, b0, b1] = rows[0];
                let [a2, a3, b2, b3] = rows[1];
                let wt = eq_lo[x_lo + 1];
                let (a0w, a1w, a2w, a3w) = (wt * a0, wt * a1, wt * a2, wt * a3);
                tail[0] ^= a1w.mul_unreduced(b1);
                tail[1] ^= (a0w + a1w).mul_unreduced(b0 + b1);
                tail[2] ^= a3w.mul_unreduced(b3);
                tail[3] ^= (a2w + a3w).mul_unreduced(b2 + b3);
                tail[4] ^= a2w.mul_unreduced(b2);
                let (e_aw, e_b) = (a0w + a2w, b0 + b2);
                let (o_aw, o_b) = (a1w + a3w, b1 + b3);
                tail[5] ^= e_aw.mul_unreduced(e_b);
                tail[6] ^= o_aw.mul_unreduced(o_b);
                tail[7] ^= (e_aw + o_aw).mul_unreduced(e_b + o_b);
            }
            x_lo += 2;
        }

        let mut out = [F128::ZERO; 8];
        if BAKE {
            let lane_w = f128x4_loadu(bake.unwrap().lane.as_ptr());
            for i in 0..8 {
                let scaled = ghash_mul_x4(lane_w, acc[i].reduce_lanes());
                let l = crate::field::gf2_128::x86_64::f128x4_extract(scaled);
                out[i] = tail[i].reduce() + (l[0] + l[1] + l[2] + l[3]);
            }
        } else {
            for i in 0..8 {
                tail[i] ^= acc[i].fold();
                out[i] = tail[i].reduce();
            }
        }
        out
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[target_feature(enable = "avx512f,vpclmulqdq")]
pub(crate) unsafe fn fold2_and_message_x86_avx512(
    a_in: &[F128],
    b_in: &[F128],
    a_out: &mut [F128],
    b_out: &mut [F128],
    rho1: F128,
    rho2: F128,
    eq_lo: &[F128],
) -> (F128, F128) {
    use crate::field::gf2_128::x86_64::ghash_mul_x4;
    use core::arch::x86_64::*;

    debug_assert_eq!(a_in.len(), 4 * a_out.len());
    debug_assert_eq!(b_in.len(), 4 * b_out.len());
    debug_assert_eq!(a_out.len(), 2 * eq_lo.len());

    #[inline(always)]
    unsafe fn fold_x4(
        src: *const F128,
        r: __m512i,
        even_idx: __m512i,
        odd_idx: __m512i,
    ) -> __m512i {
        use core::arch::x86_64::*;
        unsafe {
            let lo = _mm512_loadu_si512(src.cast::<__m512i>());
            let hi = _mm512_loadu_si512(src.add(4).cast::<__m512i>());
            fold_regs(lo, hi, r, even_idx, odd_idx)
        }
    }

    #[inline(always)]
    unsafe fn fold_regs(
        lo: __m512i,
        hi: __m512i,
        r: __m512i,
        even_idx: __m512i,
        odd_idx: __m512i,
    ) -> __m512i {
        use crate::field::gf2_128::x86_64::ghash_mul_x4;
        use core::arch::x86_64::*;
        unsafe {
            let even = _mm512_permutex2var_epi64(lo, even_idx, hi);
            let odd = _mm512_permutex2var_epi64(lo, odd_idx, hi);
            _mm512_xor_si512(even, ghash_mul_x4(r, _mm512_xor_si512(even, odd)))
        }
    }

    unsafe {
        let r1 = _mm512_broadcast_i32x4(_mm_set_epi64x(rho1.hi as i64, rho1.lo as i64));
        let r2 = _mm512_broadcast_i32x4(_mm_set_epi64x(rho2.hi as i64, rho2.lo as i64));
        let even_idx = _mm512_set_epi64(13, 12, 9, 8, 5, 4, 1, 0);
        let odd_idx = _mm512_set_epi64(15, 14, 11, 10, 7, 6, 3, 2);
        let mut p1_wide = WideGhashX4::zero();
        let mut pinf_wide = WideGhashX4::zero();
        let mut p1_tail = F256Unreduced::ZERO;
        let mut pinf_tail = F256Unreduced::ZERO;
        let mut x_lo = 0;

        while x_lo + 4 <= eq_lo.len() {
            let output = 2 * x_lo;
            let input = 4 * output;
            let a_src = a_in.as_ptr().add(input);
            let b_src = b_in.as_ptr().add(input);
            let ta0 = fold_x4(a_src, r1, even_idx, odd_idx);
            let ta1 = fold_x4(a_src.add(8), r1, even_idx, odd_idx);
            let ta2 = fold_x4(a_src.add(16), r1, even_idx, odd_idx);
            let ta3 = fold_x4(a_src.add(24), r1, even_idx, odd_idx);
            let tb0 = fold_x4(b_src, r1, even_idx, odd_idx);
            let tb1 = fold_x4(b_src.add(8), r1, even_idx, odd_idx);
            let tb2 = fold_x4(b_src.add(16), r1, even_idx, odd_idx);
            let tb3 = fold_x4(b_src.add(24), r1, even_idx, odd_idx);
            let a_lo = fold_regs(ta0, ta1, r2, even_idx, odd_idx);
            let a_hi = fold_regs(ta2, ta3, r2, even_idx, odd_idx);
            let b_lo = fold_regs(tb0, tb1, r2, even_idx, odd_idx);
            let b_hi = fold_regs(tb2, tb3, r2, even_idx, odd_idx);

            _mm512_storeu_si512(a_out.as_mut_ptr().add(output).cast::<__m512i>(), a_lo);
            _mm512_storeu_si512(a_out.as_mut_ptr().add(output + 4).cast::<__m512i>(), a_hi);
            _mm512_storeu_si512(b_out.as_mut_ptr().add(output).cast::<__m512i>(), b_lo);
            _mm512_storeu_si512(b_out.as_mut_ptr().add(output + 4).cast::<__m512i>(), b_hi);

            let a0 = _mm512_permutex2var_epi64(a_lo, even_idx, a_hi);
            let a1 = _mm512_permutex2var_epi64(a_lo, odd_idx, a_hi);
            let b0 = _mm512_permutex2var_epi64(b_lo, even_idx, b_hi);
            let b1 = _mm512_permutex2var_epi64(b_lo, odd_idx, b_hi);
            let g1 = ghash_mul_x4(a1, b1);
            let g_inf = ghash_mul_x4(_mm512_xor_si512(a0, a1), _mm512_xor_si512(b0, b1));
            let eq = f128x4_loadu(eq_lo.as_ptr().add(x_lo));
            p1_wide.mul_acc(eq, g1);
            pinf_wide.mul_acc(eq, g_inf);
            x_lo += 4;
        }

        if x_lo < eq_lo.len() {
            debug_assert_eq!(eq_lo.len() - x_lo, 2);
            let output = 2 * x_lo;
            let input = 4 * output;
            let a_src = a_in.as_ptr().add(input);
            let b_src = b_in.as_ptr().add(input);
            let ta0 = fold_x4(a_src, r1, even_idx, odd_idx);
            let ta1 = fold_x4(a_src.add(8), r1, even_idx, odd_idx);
            let tb0 = fold_x4(b_src, r1, even_idx, odd_idx);
            let tb1 = fold_x4(b_src.add(8), r1, even_idx, odd_idx);
            let a_folded = fold_regs(ta0, ta1, r2, even_idx, odd_idx);
            let b_folded = fold_regs(tb0, tb1, r2, even_idx, odd_idx);
            _mm512_storeu_si512(a_out.as_mut_ptr().add(output).cast::<__m512i>(), a_folded);
            _mm512_storeu_si512(b_out.as_mut_ptr().add(output).cast::<__m512i>(), b_folded);

            for lane in 0..2 {
                let o = output + 2 * lane;
                let a0 = a_out[o];
                let a1 = a_out[o + 1];
                let b0 = b_out[o];
                let b1 = b_out[o + 1];
                let eq = eq_lo[x_lo + lane];
                p1_tail ^= eq.mul_unreduced(a1 * b1);
                pinf_tail ^= eq.mul_unreduced((a0 + a1) * (b0 + b1));
            }
        }

        p1_tail ^= p1_wide.fold();
        pinf_tail ^= pinf_wide.fold();
        (p1_tail.reduce(), pinf_tail.reduce())
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[inline]
pub(crate) fn fold2_plain_defer_wtab_route_ok(
    split: bool,
    lo_size: usize,
    has_wtab: bool,
) -> bool {
    !split
        && has_wtab
        && lo_size >= 16
        && lo_size.is_multiple_of(16)
        && zc_fold_defer_enabled()
        && zc_tail_pf_enabled()
        && zc_tail_pf_spread_enabled()
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[cfg_attr(
    all(
        target_feature = "avx512bw",
        target_feature = "avx512vbmi",
        target_feature = "gfni"
    ),
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(all(
        target_feature = "avx512bw",
        target_feature = "avx512vbmi",
        target_feature = "gfni"
    )),
    target_feature(enable = "avx512f,vpclmulqdq")
)]
#[inline]
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn fold2_and_message_lookahead_defer_wtab_x86<
    const NT_OUT: bool,
    const IN_LM: bool,
    const OUT_LM: bool,
>(
    a_in: *const F128,
    b_in: *const F128,
    a_out: *mut F128,
    b_out: *mut F128,
    rho_a: F128,
    rho_b: F128,
    lo_size: usize,
    wt: &[F128],
) -> [F128; 8] {
    let mut unused = [F128::ZERO; 18];
    unsafe {
        fold2_and_message_lookahead_defer_wtab_casc_x86::<NT_OUT, IN_LM, OUT_LM, false>(
            a_in, b_in, a_out, b_out, rho_a, rho_b, lo_size, wt, &mut unused, F128::ZERO,
        )
    }
}

/// [`fold2_and_message_lookahead_defer_wtab_x86`] with the deeper tail
/// cascade (`CASC`, see `casc_block`): the outputs go out in octet layout
/// (`OUT_LM` ignored) and `la7` receives the per-chunk biquadratic of the
/// round two ahead of this level's message, on the odd-lane weight.
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
fn tail_lv2_mode() -> u8 {
    static MODE: std::sync::LazyLock<u8> = std::sync::LazyLock::new(|| {
        if std::env::var_os("FLOCK_NO_TAIL_LV2_GFNI_RED").is_some() {
            0
        } else if std::env::var_os("FLOCK_NO_TAIL_LV2_KSTAR_NT").is_some() {
            1
        } else {
            2
        }
    });
    *MODE
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[cfg_attr(
    all(
        target_feature = "avx512bw",
        target_feature = "avx512vbmi",
        target_feature = "gfni"
    ),
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(all(
        target_feature = "avx512bw",
        target_feature = "avx512vbmi",
        target_feature = "gfni"
    )),
    target_feature(enable = "avx512f,vpclmulqdq")
)]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn fold2_and_message_lookahead_defer_wtab_casc_x86<
    const NT_OUT: bool,
    const IN_LM: bool,
    const OUT_LM: bool,
    const CASC: bool,
>(
    a_in: *const F128,
    b_in: *const F128,
    a_out: *mut F128,
    b_out: *mut F128,
    rho_a: F128,
    rho_b: F128,
    lo_size: usize,
    wt: &[F128],
    la7: &mut [F128; 18],
    kappa6: F128,
) -> [F128; 8] {
    unsafe {
        match tail_lv2_mode() {
            2 if !NT_OUT || (((a_out as usize) | (b_out as usize)) & 63 == 0) => {
                fold2_and_message_lookahead_defer_wtab_casc_x86_impl::<
                    NT_OUT,
                    IN_LM,
                    OUT_LM,
                    CASC,
                    true,
                    true,
                >(a_in, b_in, a_out, b_out, rho_a, rho_b, lo_size, wt, la7, kappa6)
            }
            1 | 2 => fold2_and_message_lookahead_defer_wtab_casc_x86_impl::<
                NT_OUT,
                IN_LM,
                OUT_LM,
                CASC,
                true,
                false,
            >(a_in, b_in, a_out, b_out, rho_a, rho_b, lo_size, wt, la7, kappa6),
            _ => fold2_and_message_lookahead_defer_wtab_casc_x86_impl::<
                NT_OUT,
                IN_LM,
                OUT_LM,
                CASC,
                false,
                false,
            >(a_in, b_in, a_out, b_out, rho_a, rho_b, lo_size, wt, la7, kappa6),
        }
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[cfg_attr(
    all(
        target_feature = "avx512bw",
        target_feature = "avx512vbmi",
        target_feature = "gfni"
    ),
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(all(
        target_feature = "avx512bw",
        target_feature = "avx512vbmi",
        target_feature = "gfni"
    )),
    target_feature(enable = "avx512f,vpclmulqdq")
)]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
unsafe fn fold2_and_message_lookahead_defer_wtab_casc_x86_impl<
    const NT_OUT: bool,
    const IN_LM: bool,
    const OUT_LM: bool,
    const CASC: bool,
    const SPLIT_GFNI: bool,
    const KSTAR_NT: bool,
>(
    a_in: *const F128,
    b_in: *const F128,
    a_out: *mut F128,
    b_out: *mut F128,
    rho_a: F128,
    rho_b: F128,
    lo_size: usize,
    wt: &[F128],
    la7: &mut [F128; 18],
    kappa6: F128,
) -> [F128; 8] {
    use crate::field::gf2_128::x86_64::ghash_shift64_x4;
    use core::arch::x86_64::*;
    debug_assert!(lo_size.is_multiple_of(16));

    unsafe {
        let ra = _mm512_broadcast_i32x4(_mm_set_epi64x(rho_a.hi as i64, rho_a.lo as i64));
        let rb = _mm512_broadcast_i32x4(_mm_set_epi64x(rho_b.hi as i64, rho_b.lo as i64));
        let rho_ab = rho_a * rho_b;
        let rarb = _mm512_broadcast_i32x4(_mm_set_epi64x(rho_ab.hi as i64, rho_ab.lo as i64));
        let (ra64, rb64, rarb64) = if SPLIT_GFNI {
            (ghash_shift64_x4(ra), ghash_shift64_x4(rb), ghash_shift64_x4(rarb))
        } else {
            (ra, rb, rarb)
        };
        let mut acc = [WideGhashX4::zero(); 8];
        let wt_ptr = wt.as_ptr();
        const PF_OFF: usize = ZC_TAIL_PF_TILES * 64 * core::mem::size_of::<F128>();

        macro_rules! step8_fast {
            ($x_lo:expr) => {{
                let x = $x_lo;
                let output = 2 * x;
                let input = 4 * output;
                let a_src = a_in.add(input);
                let b_src = b_in.add(input);
                let pa = a_src.cast::<i8>().wrapping_add(PF_OFF);
                let pb = b_src.cast::<i8>().wrapping_add(PF_OFF);
                for l in 0..4 {
                    _mm_prefetch(pa.wrapping_add(64 * l), _MM_HINT_T0);
                    _mm_prefetch(pb.wrapping_add(64 * l), _MM_HINT_T0);
                }
                let fold16 = |p: *const F128| {
                    if SPLIT_GFNI {
                        fold16_to_4_deferred_split_gfni::<IN_LM, true>(
                            p, ra, rb, rarb, ra64, rb64, rarb64,
                        )
                    } else {
                        fold16_to_4_deferred_gen::<IN_LM, false>(p, ra, rb, rarb, ra, rb, rarb)
                    }
                };
                let oa0 = fold16(a_src);
                let oa1 = fold16(a_src.add(16));
                let oa2 = fold16(a_src.add(32));
                let oa3 = fold16(a_src.add(48));
                let ob0 = fold16(b_src);
                let ob1 = fold16(b_src.add(16));
                let ob2 = fold16(b_src.add(32));
                let ob3 = fold16(b_src.add(48));
                for l in 4..8 {
                    _mm_prefetch(pa.wrapping_add(64 * l), _MM_HINT_T0);
                    _mm_prefetch(pb.wrapping_add(64 * l), _MM_HINT_T0);
                }
                let ap = a_out.add(output);
                let bp = b_out.add(output);
                let (a0, a1, a2, a3, b0, b1, b2, b3) = if CASC {
                    let [a0, a1, a2, a3] = transpose4_lanes(oa0, oa1, oa2, oa3);
                    let [b0, b1, b2, b3] = transpose4_lanes(ob0, ob1, ob2, ob3);
                    for l in 8..16 {
                        _mm_prefetch(pa.wrapping_add(64 * l), _MM_HINT_T0);
                        _mm_prefetch(pb.wrapping_add(64 * l), _MM_HINT_T0);
                    }
                    (a0, a1, a2, a3, b0, b1, b2, b3)
                } else if OUT_LM {
                    let [a0, a1, a2, a3] = transpose4_lanes(oa0, oa1, oa2, oa3);
                    let [b0, b1, b2, b3] = transpose4_lanes(ob0, ob1, ob2, ob3);
                    if NT_OUT {
                        if KSTAR_NT {
                            _mm512_stream_si512(ap.cast::<__m512i>(), a0);
                            _mm512_stream_si512(ap.add(4).cast::<__m512i>(), a1);
                            _mm512_stream_si512(ap.add(8).cast::<__m512i>(), a2);
                            _mm512_stream_si512(ap.add(12).cast::<__m512i>(), a3);
                            _mm512_stream_si512(bp.cast::<__m512i>(), b0);
                            _mm512_stream_si512(bp.add(4).cast::<__m512i>(), b1);
                            _mm512_stream_si512(bp.add(8).cast::<__m512i>(), b2);
                            _mm512_stream_si512(bp.add(12).cast::<__m512i>(), b3);
                        } else {
                            stream_tile_as_xmm16(ap, a0, a1, a2, a3);
                            stream_tile_as_xmm16(bp, b0, b1, b2, b3);
                        }
                    } else {
                        _mm512_storeu_si512(ap.cast::<__m512i>(), a0);
                        _mm512_storeu_si512(ap.add(4).cast::<__m512i>(), a1);
                        _mm512_storeu_si512(ap.add(8).cast::<__m512i>(), a2);
                        _mm512_storeu_si512(ap.add(12).cast::<__m512i>(), a3);
                        _mm512_storeu_si512(bp.cast::<__m512i>(), b0);
                        _mm512_storeu_si512(bp.add(4).cast::<__m512i>(), b1);
                        _mm512_storeu_si512(bp.add(8).cast::<__m512i>(), b2);
                        _mm512_storeu_si512(bp.add(12).cast::<__m512i>(), b3);
                    }
                    for l in 8..16 {
                        _mm_prefetch(pa.wrapping_add(64 * l), _MM_HINT_T0);
                        _mm_prefetch(pb.wrapping_add(64 * l), _MM_HINT_T0);
                    }
                    (a0, a1, a2, a3, b0, b1, b2, b3)
                } else {
                    if NT_OUT {
                        if KSTAR_NT {
                            _mm512_stream_si512(ap.cast::<__m512i>(), oa0);
                            _mm512_stream_si512(ap.add(4).cast::<__m512i>(), oa1);
                            _mm512_stream_si512(ap.add(8).cast::<__m512i>(), oa2);
                            _mm512_stream_si512(ap.add(12).cast::<__m512i>(), oa3);
                            _mm512_stream_si512(bp.cast::<__m512i>(), ob0);
                            _mm512_stream_si512(bp.add(4).cast::<__m512i>(), ob1);
                            _mm512_stream_si512(bp.add(8).cast::<__m512i>(), ob2);
                            _mm512_stream_si512(bp.add(12).cast::<__m512i>(), ob3);
                        } else {
                            stream_tile_as_xmm16(ap, oa0, oa1, oa2, oa3);
                            stream_tile_as_xmm16(bp, ob0, ob1, ob2, ob3);
                        }
                    } else {
                        _mm512_storeu_si512(ap.cast::<__m512i>(), oa0);
                        _mm512_storeu_si512(ap.add(4).cast::<__m512i>(), oa1);
                        _mm512_storeu_si512(ap.add(8).cast::<__m512i>(), oa2);
                        _mm512_storeu_si512(ap.add(12).cast::<__m512i>(), oa3);
                        _mm512_storeu_si512(bp.cast::<__m512i>(), ob0);
                        _mm512_storeu_si512(bp.add(4).cast::<__m512i>(), ob1);
                        _mm512_storeu_si512(bp.add(8).cast::<__m512i>(), ob2);
                        _mm512_storeu_si512(bp.add(12).cast::<__m512i>(), ob3);
                    }
                    for l in 8..12 {
                        _mm_prefetch(pa.wrapping_add(64 * l), _MM_HINT_T0);
                        _mm_prefetch(pb.wrapping_add(64 * l), _MM_HINT_T0);
                    }
                    let [a0, a1, a2, a3] = transpose4_lanes(oa0, oa1, oa2, oa3);
                    let [b0, b1, b2, b3] = transpose4_lanes(ob0, ob1, ob2, ob3);
                    for l in 12..16 {
                        _mm_prefetch(pa.wrapping_add(64 * l), _MM_HINT_T0);
                        _mm_prefetch(pb.wrapping_add(64 * l), _MM_HINT_T0);
                    }
                    (a0, a1, a2, a3, b0, b1, b2, b3)
                };
                let wp = wt_ptr.add(x) as *const __m512i;
                let w = _mm512_loadu_si512(wp);
                let w64 = _mm512_loadu_si512(wp.add(1));
                let a0w = ghash_mul_x4_split_sel::<SPLIT_GFNI>(a0, w, w64);
                let a1w = if KSTAR_NT && IN_LM && !CASC {
                    ghash_mul_x4_split_sel::<false>(a1, w, w64)
                } else {
                    ghash_mul_x4_split_sel::<SPLIT_GFNI>(a1, w, w64)
                };
                let a2w = if KSTAR_NT && IN_LM {
                    ghash_mul_x4_split_sel::<false>(a2, w, w64)
                } else {
                    ghash_mul_x4_split_sel::<SPLIT_GFNI>(a2, w, w64)
                };
                let a3w = if KSTAR_NT && IN_LM {
                    ghash_mul_x4_split_sel::<false>(a3, w, w64)
                } else {
                    ghash_mul_x4_split_sel::<SPLIT_GFNI>(a3, w, w64)
                };
                (a0w, a1w, a2w, a3w, b0, b1, b2, b3, [a0, a1, a2, a3], (w, w64))
            }};
        }

        let mut acc7 = [WideGhashX4::zero(); 10];
        let mut x_lo = 0;
        while x_lo + 16 <= lo_size {
            let (a0w, a1w, a2w, a3w, b0, b1, b2, b3, a_t, wa) = step8_fast!(x_lo);
            let (c0w, c1w, c2w, c3w, d0, d1, d2, d3, c_t, wc) = step8_fast!(x_lo + 8);
            if CASC {
                let _ = (wa, wc);
                let _ = casc_block::<NT_OUT, false, false, KSTAR_NT>(
                    a_t, c_t, [a0w, a1w, a2w, a3w], [c0w, c1w, c2w, c3w],
                    [b0, b1, b2, b3], [d0, d1, d2, d3],
                    a_out.add(2 * x_lo), b_out.add(2 * x_lo), &mut acc7,
                );
            }
            acc[0].mul_acc2(a1w, b1, c1w, d1);
            acc[1].mul_acc2(
                _mm512_xor_si512(a0w, a1w),
                _mm512_xor_si512(b0, b1),
                _mm512_xor_si512(c0w, c1w),
                _mm512_xor_si512(d0, d1),
            );
            acc[2].mul_acc2(a3w, b3, c3w, d3);
            acc[3].mul_acc2(
                _mm512_xor_si512(a2w, a3w),
                _mm512_xor_si512(b2, b3),
                _mm512_xor_si512(c2w, c3w),
                _mm512_xor_si512(d2, d3),
            );
            acc[4].mul_acc2(a2w, b2, c2w, d2);
            let e_aw = _mm512_xor_si512(a0w, a2w);
            let e_b = _mm512_xor_si512(b0, b2);
            let o_aw = _mm512_xor_si512(a1w, a3w);
            let o_b = _mm512_xor_si512(b1, b3);
            let e_cw = _mm512_xor_si512(c0w, c2w);
            let e_d = _mm512_xor_si512(d0, d2);
            let o_cw = _mm512_xor_si512(c1w, c3w);
            let o_d = _mm512_xor_si512(d1, d3);
            acc[5].mul_acc2(e_aw, e_b, e_cw, e_d);
            acc[6].mul_acc2(o_aw, o_b, o_cw, o_d);
            acc[7].mul_acc2(
                _mm512_xor_si512(e_aw, o_aw),
                _mm512_xor_si512(e_b, o_b),
                _mm512_xor_si512(e_cw, o_cw),
                _mm512_xor_si512(e_d, o_d),
            );
            x_lo += 16;
        }

        if NT_OUT {
            _mm_sfence();
        }
        if CASC {
            let (sums, l7) = casc_finish(&acc, &acc7, kappa6);
            *la7 = l7;
            return sums;
        }
        let lo4 = crate::field::gf2_128::x86_64::f128x4_extract(
            WideGhashX4::fold4_and_reduce(acc[0], acc[1], acc[2], acc[3]),
        );
        let hi4 = crate::field::gf2_128::x86_64::f128x4_extract(
            WideGhashX4::fold4_and_reduce(acc[4], acc[5], acc[6], acc[7]),
        );
        [
            lo4[0], lo4[1], lo4[2], lo4[3], hi4[0], hi4[1], hi4[2], hi4[3],
        ]
    }
}

/// Three-variable fold of one octet block (32 inputs, see
/// [`fold3_from_packed_lookahead_c4_lm_wtab_b_canon_casc_x86`]): lane `g` of
/// the result is the block's group `g` folded at `(ρa, ρb, ρc)` (Möbius
/// expansion, one deferred reduction). `r = [ρa, ρb, ρaρb, ρc, ρaρc, ρbρc, ρaρbρc]`.
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
unsafe fn fold32_oct_to_4(
    src: *const F128,
    r: &[core::arch::x86_64::__m512i; 7],
) -> core::arch::x86_64::__m512i {
    use core::arch::x86_64::*;
    unsafe {
        let x: [__m512i; 8] =
            core::array::from_fn(|j| _mm512_loadu_si512(src.add(4 * j).cast::<__m512i>()));
        fold32_oct_regs_to_4(x, r)
    }
}

/// [`fold32_oct_to_4`] on the eight octet ZMMs already in registers.
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
unsafe fn fold32_oct_regs_to_4(
    x: [core::arch::x86_64::__m512i; 8],
    r: &[core::arch::x86_64::__m512i; 7],
) -> core::arch::x86_64::__m512i {
    use crate::field::gf2_128::x86_64::WideGhashX4;
    use core::arch::x86_64::*;
    unsafe {
        let x01 = _mm512_xor_si512(x[0], x[1]);
        let x02 = _mm512_xor_si512(x[0], x[2]);
        let x04 = _mm512_xor_si512(x[0], x[4]);
        let x0123 = _mm512_ternarylogic_epi64::<0x96>(x01, x[2], x[3]);
        let x0145 = _mm512_ternarylogic_epi64::<0x96>(x01, x[4], x[5]);
        let x0246 = _mm512_ternarylogic_epi64::<0x96>(x02, x[4], x[6]);
        let x4567 = _mm512_ternarylogic_epi64::<0x96>(x[4], x[5], _mm512_xor_si512(x[6], x[7]));
        let xall = _mm512_xor_si512(x0123, x4567);
        let mut acc = WideGhashX4::from_mul(r[0], x01);
        acc.mul_acc2(r[1], x02, r[2], x0123);
        acc.mul_acc2(r[3], x04, r[4], x0145);
        acc.mul_acc2(r[5], x0246, r[6], xall);
        _mm512_xor_si512(x[0], acc.reduce_lanes())
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "gfni"
))]
#[repr(C, align(16))]
struct GfniRed0x87Mats([u64; 2]);

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "gfni"
))]
// Exhaustively verified on 256/256 bytes and 10,000 random 128-bit pairs.
static GFNI_RED_0X87_MATS: GfniRed0x87Mats =
    GfniRed0x87Mats([0x0103_070e_1c38_70e1u64, 0xc284_0810_2040_8000u64]);

/// 7-uop GFNI `0x87 = 1 + x + x^2 + x^7` reduction (`gf2_128_reduce_x4` equivalent):
/// cuts Port-5-only uops in half (`2 -> 1`: single `vpshufd $0x4E` instead of `vpslldq + vpclmulqdq`)
/// using 2 Port-0 shifts + 4 `p05` uops (`3 vgf2p8affineqb + 1 vpternlogq`), zero extra ZMM constants.
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "gfni"
))]
#[inline(always)]
unsafe fn gf2_128_reduce_x4_gfni(
    mut t0: core::arch::x86_64::__m512i,
    t1: core::arch::x86_64::__m512i,
) -> core::arch::x86_64::__m512i {
    use core::arch::x86_64::__m512i;
    unsafe {
        let (_s, _he, _ho): (__m512i, __m512i, __m512i);
        let ke: u64 = 0x00FF_00FF_00FF_00FFu64;
        let ko: u8 = 0xAAu8;
        let mp = core::ptr::addr_of!(GFNI_RED_0X87_MATS.0).cast::<u64>();
        core::arch::asm!(
            "vpshufd {s:z}, {t1:z}, 0x4E",
            "vgf2p8affineqb {he:z}, {s:z}, qword ptr [{m} + 8]{{1to8}}, 0",
            "vgf2p8affineqb {ho:z}, {t1:z}, qword ptr [{m} + 8]{{1to8}}, 0",
            "vgf2p8affineqb {s:z}{{{ke}}}, {s:z}, qword ptr [{m}]{{1to8}}, 0",
            "vpsllq {he:z}, {he:z}, 8",
            "vpsrlq {he:z}{{{ko}}}, {ho:z}, 56",
            "vpternlogq {t0:z}, {s:z}, {he:z}, 0x96",
            t0 = inout(zmm_reg) t0,
            t1 = in(zmm_reg) t1,
            m = in(reg) mp,
            ke = in(kreg) ke,
            ko = in(kreg) ko,
            s = out(zmm_reg) _s,
            he = out(zmm_reg) _he,
            ho = out(zmm_reg) _ho,
            options(pure, readonly, nostack, preserves_flags),
        );
        t0
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
unsafe fn gf2_128_reduce_x4_sel<const GFNI_RED: bool>(
    t0: core::arch::x86_64::__m512i,
    t1: core::arch::x86_64::__m512i,
) -> core::arch::x86_64::__m512i {
    #[cfg(all(target_feature = "avx512bw", target_feature = "gfni"))]
    if GFNI_RED {
        return unsafe { gf2_128_reduce_x4_gfni(t0, t1) };
    }
    use core::arch::x86_64::*;
    unsafe {
        let poly = _mm512_set_epi64(0, 0x87, 0, 0x87, 0, 0x87, 0, 0x87);
        let shifted = _mm512_bslli_epi128::<8>(t1);
        let red = _mm512_clmulepi64_epi128::<0x01>(t1, poly);
        _mm512_ternarylogic_epi64::<0x96>(t0, shifted, red)
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
pub(crate) unsafe fn ghash_mul_x4_split_sel<const GFNI_RED: bool>(
    v: core::arch::x86_64::__m512i,
    t: core::arch::x86_64::__m512i,
    t_x64: core::arch::x86_64::__m512i,
) -> core::arch::x86_64::__m512i {
    use core::arch::x86_64::*;
    unsafe {
        let lo = _mm512_xor_si512(
            _mm512_clmulepi64_epi128::<0x00>(v, t),
            _mm512_clmulepi64_epi128::<0x01>(v, t_x64),
        );
        let hi = _mm512_xor_si512(
            _mm512_clmulepi64_epi128::<0x10>(v, t),
            _mm512_clmulepi64_epi128::<0x11>(v, t_x64),
        );
        gf2_128_reduce_x4_sel::<GFNI_RED>(lo, hi)
    }
}

/// Fused `acc ^ ghash_mul_x4_split_sel::<GFNI_RED>(v, t, t_x64)`: folds `acc`
/// directly into `lo` via `vpternlogq $0x96`, saving 1 XOR and shortening
/// `acc`'s live range across the multiply+reduce.
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
pub(crate) unsafe fn ghash_mul_xor_x4_split_sel<const GFNI_RED: bool>(
    v: core::arch::x86_64::__m512i,
    t: core::arch::x86_64::__m512i,
    t_x64: core::arch::x86_64::__m512i,
    acc: core::arch::x86_64::__m512i,
) -> core::arch::x86_64::__m512i {
    use core::arch::x86_64::*;
    unsafe {
        let lo = _mm512_ternarylogic_epi64::<0x96>(
            acc,
            _mm512_clmulepi64_epi128::<0x00>(v, t),
            _mm512_clmulepi64_epi128::<0x01>(v, t_x64),
        );
        let hi = _mm512_xor_si512(
            _mm512_clmulepi64_epi128::<0x10>(v, t),
            _mm512_clmulepi64_epi128::<0x11>(v, t_x64),
        );
        gf2_128_reduce_x4_sel::<GFNI_RED>(lo, hi)
    }
}

/// Fused `acc ^ ghash_mul_x4(x, y)` using `GFNI_RED` on the final reduction only
/// (exact Golden Cove `k* = 1` balance for Port-5-bound non-broadcast multiplies).
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
pub(crate) unsafe fn ghash_mul_xor_x4_gfni1<const GFNI_RED: bool>(
    x: core::arch::x86_64::__m512i,
    y: core::arch::x86_64::__m512i,
    acc: core::arch::x86_64::__m512i,
) -> core::arch::x86_64::__m512i {
    use core::arch::x86_64::*;
    unsafe {
        let t1 = _mm512_xor_si512(
            _mm512_clmulepi64_epi128::<0x01>(x, y),
            _mm512_clmulepi64_epi128::<0x10>(x, y),
        );
        let t2 = _mm512_clmulepi64_epi128::<0x11>(x, y);
        let t1_red = gf2_128_reduce_x4_sel::<false>(t1, t2);
        let t0 = _mm512_xor_si512(acc, _mm512_clmulepi64_epi128::<0x00>(x, y));
        gf2_128_reduce_x4_sel::<GFNI_RED>(t0, t1_red)
    }
}

/// Split-basis `(r, r*x^64)` octet fold: accumulates only 2 ZMMs `(lo, hi)` instead of 3,
/// folds `x[0]` directly into `lo` (freeing `x[0]` early and saving 1 XOR), and needs only
/// ONE reduction instead of two (`-1 vpclmulqdq - 1 vpslldq`, or `-2 vpclmulqdq - 2 vpslldq + 1 vpshufd`
/// with `GFNI_RED=true`).
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
unsafe fn fold32_oct_regs_to_4_split<const GFNI_RED: bool>(
    x: [core::arch::x86_64::__m512i; 8],
    r: &[core::arch::x86_64::__m512i; 7],
    r64: &[core::arch::x86_64::__m512i; 7],
) -> core::arch::x86_64::__m512i {
    use core::arch::x86_64::*;
    unsafe {
        let x01 = _mm512_xor_si512(x[0], x[1]);
        let x02 = _mm512_xor_si512(x[0], x[2]);
        let x04 = _mm512_xor_si512(x[0], x[4]);
        let x0123 = _mm512_ternarylogic_epi64::<0x96>(x01, x[2], x[3]);
        let x0145 = _mm512_ternarylogic_epi64::<0x96>(x01, x[4], x[5]);
        let x0246 = _mm512_ternarylogic_epi64::<0x96>(x02, x[4], x[6]);
        let x4567 = _mm512_ternarylogic_epi64::<0x96>(x[4], x[5], _mm512_xor_si512(x[6], x[7]));
        let xall = _mm512_xor_si512(x0123, x4567);

        let mut lo = _mm512_ternarylogic_epi64::<0x96>(
            x[0],
            _mm512_clmulepi64_epi128::<0x00>(x01, r[0]),
            _mm512_clmulepi64_epi128::<0x01>(x01, r64[0]),
        );
        let mut hi = _mm512_xor_si512(
            _mm512_clmulepi64_epi128::<0x10>(x01, r[0]),
            _mm512_clmulepi64_epi128::<0x11>(x01, r64[0]),
        );
        macro_rules! acc_s {
            ($v:expr, $i:literal) => {{
                let v = $v;
                let rk = r[$i];
                let rk64 = r64[$i];
                lo = _mm512_ternarylogic_epi64::<0x96>(
                    lo,
                    _mm512_clmulepi64_epi128::<0x00>(v, rk),
                    _mm512_clmulepi64_epi128::<0x01>(v, rk64),
                );
                hi = _mm512_ternarylogic_epi64::<0x96>(
                    hi,
                    _mm512_clmulepi64_epi128::<0x10>(v, rk),
                    _mm512_clmulepi64_epi128::<0x11>(v, rk64),
                );
            }};
        }
        acc_s!(x02, 1);
        acc_s!(x0123, 2);
        acc_s!(x04, 3);
        acc_s!(x0145, 4);
        acc_s!(x0246, 5);
        acc_s!(xall, 6);
        gf2_128_reduce_x4_sel::<GFNI_RED>(lo, hi)
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
unsafe fn fold32_oct_to_4_split<const GFNI_RED: bool>(
    src: *const F128,
    r: &[core::arch::x86_64::__m512i; 7],
    r64: &[core::arch::x86_64::__m512i; 7],
) -> core::arch::x86_64::__m512i {
    use core::arch::x86_64::*;
    unsafe {
        let x: [__m512i; 8] =
            core::array::from_fn(|j| _mm512_loadu_si512(src.add(4 * j).cast::<__m512i>()));
        fold32_oct_regs_to_4_split::<GFNI_RED>(x, r, r64)
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[cfg_attr(
    all(
        target_feature = "avx512bw",
        target_feature = "avx512vbmi",
        target_feature = "gfni"
    ),
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(all(
        target_feature = "avx512bw",
        target_feature = "avx512vbmi",
        target_feature = "gfni"
    )),
    target_feature(enable = "avx512f,vpclmulqdq")
)]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
unsafe fn fold3_oct_and_message_lookahead_wtab_x86_split<
    const NT_OUT: bool,
    const OUT_LM: bool,
    const B7: bool,
    const A31: bool,
    const GFNI_RED: bool,
    const FAST_B7_NT: bool,
>(
    a_in: *const F128,
    b_in: *const F128,
    a_out: *mut F128,
    b_out: *mut F128,
    rho: [F128; 3],
    lo_size: usize,
    wt: &[F128],
    b_canon: &[F128; 4],
) -> [F128; 8] {
    crate::realign_frame64!();
    use crate::field::gf2_128::x86_64::ghash_shift64_x4;
    use core::arch::x86_64::*;
    debug_assert!(lo_size.is_multiple_of(16));

    unsafe {
        let bc = |t: F128| _mm512_broadcast_i32x4(_mm_set_epi64x(t.hi as i64, t.lo as i64));
        let kv = f128x4_loadu(b_canon.as_ptr());
        let kv0 = bc(b_canon[0]);
        let kv1 = bc(b_canon[1]);
        let kv6 = bc(b_canon[2]);
        let kv7 = bc(b_canon[3]);
        let [ra, rb, rc] = rho;
        let r = [
            bc(ra),
            bc(rb),
            bc(ra * rb),
            bc(rc),
            bc(ra * rc),
            bc(rb * rc),
            bc(ra * rb * rc),
        ];
        let r64: [__m512i; 7] = core::array::from_fn(|i| ghash_shift64_x4(r[i]));
        let mut acc = [WideGhashX4::zero(); 8];
        let wt_ptr = wt.as_ptr();
        const PF_OFF: usize = 2 * ZC_TAIL_PF_TILES * 64 * core::mem::size_of::<F128>();

        macro_rules! step8_fast {
            ($x_lo:expr) => {{
                let x = $x_lo;
                let output = 2 * x;
                let input = 8 * output;
                let a_src = if A31 { a_in.add(31 * input / 32) } else { a_in.add(input) };
                let b_src = if B7 { b_in.add(7 * input / 8) } else { b_in.add(input) };
                let pa = a_src.cast::<i8>().wrapping_add(PF_OFF);
                let pb = b_src.cast::<i8>().wrapping_add(if B7 { 7 * PF_OFF / 8 } else { PF_OFF });
                let fa = |k: usize, z7: __m512i| {
                    for j in 0..8 {
                        _mm_prefetch(pa.wrapping_add(64 * (8 * k + j)), _MM_HINT_T0);
                    }
                    let p = a_src.add(28 * k);
                    let x: [__m512i; 8] = core::array::from_fn(|j| {
                        if j == 7 { z7 } else { _mm512_loadu_si512(p.add(4 * j).cast::<__m512i>()) }
                    });
                    fold32_oct_regs_to_4_split::<GFNI_RED>(x, &r, &r64)
                };
                let (oa0, oa1, oa2, oa3) = if A31 {
                    let z7 = a31_unpack(a_src.add(112));
                    (fa(0, z7[0]), fa(1, z7[1]), fa(2, z7[2]), fa(3, z7[3]))
                } else {
                    for l in 0..32 {
                        _mm_prefetch(pa.wrapping_add(64 * l), _MM_HINT_T0);
                    }
                    (
                        fold32_oct_to_4_split::<GFNI_RED>(a_src, &r, &r64),
                        fold32_oct_to_4_split::<GFNI_RED>(a_src.add(32), &r, &r64),
                        fold32_oct_to_4_split::<GFNI_RED>(a_src.add(64), &r, &r64),
                        fold32_oct_to_4_split::<GFNI_RED>(a_src.add(96), &r, &r64),
                    )
                };
                let fb = |k: usize| {
                    let step = if B7 { 7 } else { 8 };
                    for j in 0..step {
                        _mm_prefetch(pb.wrapping_add(64 * (step * k + j)), _MM_HINT_T0);
                    }
                    if B7 {
                        let unpacked = if FAST_B7_NT {
                            b7_unpack_fast(b_src.add(28 * k), kv0, kv1, kv6, kv7)
                        } else {
                            b7_unpack(b_src.add(28 * k), kv, kv6, kv7)
                        };
                        fold32_oct_regs_to_4_split::<GFNI_RED>(unpacked, &r, &r64)
                    } else {
                        fold32_oct_to_4_split::<GFNI_RED>(b_src.add(32 * k), &r, &r64)
                    }
                };
                let ob0 = fb(0);
                let ob1 = fb(1);
                let ob2 = fb(2);
                let ob3 = fb(3);
                let ap = a_out.add(output);
                let bp = b_out.add(output);
                let [a0, a1, a2, a3] = transpose4_lanes(oa0, oa1, oa2, oa3);
                let [b0, b1, b2, b3] = transpose4_lanes(ob0, ob1, ob2, ob3);
                let (s, t) = if OUT_LM {
                    ([a0, a1, a2, a3], [b0, b1, b2, b3])
                } else {
                    ([oa0, oa1, oa2, oa3], [ob0, ob1, ob2, ob3])
                };
                if NT_OUT {
                    if FAST_B7_NT {
                        for k in 0..4 {
                            debug_assert_eq!(ap.add(4 * k) as usize % 64, 0);
                            debug_assert_eq!(bp.add(4 * k) as usize % 64, 0);
                            _mm512_stream_si512(ap.add(4 * k).cast::<__m512i>(), s[k]);
                            _mm512_stream_si512(bp.add(4 * k).cast::<__m512i>(), t[k]);
                        }
                    } else {
                        stream_tile_as_xmm16(ap, s[0], s[1], s[2], s[3]);
                        stream_tile_as_xmm16(bp, t[0], t[1], t[2], t[3]);
                    }
                } else {
                    for k in 0..4 {
                        _mm512_storeu_si512(ap.add(4 * k).cast::<__m512i>(), s[k]);
                        _mm512_storeu_si512(bp.add(4 * k).cast::<__m512i>(), t[k]);
                    }
                }
                let wp = wt_ptr.add(x) as *const __m512i;
                let w = _mm512_loadu_si512(wp);
                let w64 = _mm512_loadu_si512(wp.add(1));
                let a0w = ghash_mul_x4_split_sel::<GFNI_RED>(a0, w, w64);
                let a1w = ghash_mul_x4_split_sel::<GFNI_RED>(a1, w, w64);
                let a2w = ghash_mul_x4_split_sel::<GFNI_RED>(a2, w, w64);
                let a3w = ghash_mul_x4_split_sel::<GFNI_RED>(a3, w, w64);
                (a0w, a1w, a2w, a3w, b0, b1, b2, b3)
            }};
        }

        let mut x_lo = 0;
        while x_lo + 16 <= lo_size {
            let (a0w, a1w, a2w, a3w, b0, b1, b2, b3) = step8_fast!(x_lo);
            let (c0w, c1w, c2w, c3w, d0, d1, d2, d3) = step8_fast!(x_lo + 8);
            acc[0].mul_acc2(a1w, b1, c1w, d1);
            acc[1].mul_acc2(
                _mm512_xor_si512(a0w, a1w),
                _mm512_xor_si512(b0, b1),
                _mm512_xor_si512(c0w, c1w),
                _mm512_xor_si512(d0, d1),
            );
            acc[2].mul_acc2(a3w, b3, c3w, d3);
            acc[3].mul_acc2(
                _mm512_xor_si512(a2w, a3w),
                _mm512_xor_si512(b2, b3),
                _mm512_xor_si512(c2w, c3w),
                _mm512_xor_si512(d2, d3),
            );
            acc[4].mul_acc2(a2w, b2, c2w, d2);
            let e_aw = _mm512_xor_si512(a0w, a2w);
            let e_b = _mm512_xor_si512(b0, b2);
            let o_aw = _mm512_xor_si512(a1w, a3w);
            let o_b = _mm512_xor_si512(b1, b3);
            let e_cw = _mm512_xor_si512(c0w, c2w);
            let e_d = _mm512_xor_si512(d0, d2);
            let o_cw = _mm512_xor_si512(c1w, c3w);
            let o_d = _mm512_xor_si512(d1, d3);
            acc[5].mul_acc2(e_aw, e_b, e_cw, e_d);
            acc[6].mul_acc2(o_aw, o_b, o_cw, o_d);
            acc[7].mul_acc2(
                _mm512_xor_si512(e_aw, o_aw),
                _mm512_xor_si512(e_b, o_b),
                _mm512_xor_si512(e_cw, o_cw),
                _mm512_xor_si512(e_d, o_d),
            );
            x_lo += 16;
        }

        if NT_OUT {
            _mm_sfence();
        }
        let lo4 = crate::field::gf2_128::x86_64::f128x4_extract(
            WideGhashX4::fold4_and_reduce(acc[0], acc[1], acc[2], acc[3]),
        );
        let hi4 = crate::field::gf2_128::x86_64::f128x4_extract(
            WideGhashX4::fold4_and_reduce(acc[4], acc[5], acc[6], acc[7]),
        );
        [
            lo4[0], lo4[1], lo4[2], lo4[3], hi4[0], hi4[1], hi4[2], hi4[3],
        ]
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
fn tail_lv1_split_mode() -> u8 {
    static MODE: std::sync::LazyLock<u8> = std::sync::LazyLock::new(|| {
        if std::env::var_os("FLOCK_NO_TAIL_LV1_SPLIT").is_some() {
            0
        } else if std::env::var_os("FLOCK_NO_TAIL_LV1_GFNI_RED").is_some() {
            1
        } else if std::env::var_os("FLOCK_NO_TAIL_LV1_B7_NT").is_some() {
            2
        } else {
            3
        }
    });
    *MODE
}

/// Deeper-cascade plain level: folds `X_a, X_b, X_c` of octet-layout inputs
/// (eight inputs per output) and accumulates the next round's message plus its
/// deferred quadratic exactly like [`fold2_and_message_lookahead_defer_wtab_x86`]
/// (same eight per-chunk sums, same tile/lane conventions for the outputs).
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[cfg_attr(
    all(
        target_feature = "avx512bw",
        target_feature = "avx512vbmi",
        target_feature = "gfni"
    ),
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(all(
        target_feature = "avx512bw",
        target_feature = "avx512vbmi",
        target_feature = "gfni"
    )),
    target_feature(enable = "avx512f,vpclmulqdq")
)]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn fold3_oct_and_message_lookahead_wtab_x86<
    const NT_OUT: bool,
    const OUT_LM: bool,
    const B7: bool,
    const A31: bool,
>(
    a_in: *const F128,
    b_in: *const F128,
    a_out: *mut F128,
    b_out: *mut F128,
    rho: [F128; 3],
    lo_size: usize,
    wt: &[F128],
    b_canon: &[F128; 4],
) -> [F128; 8] {
    match tail_lv1_split_mode() {
        3 => {
            if !NT_OUT || (((a_out as usize) | (b_out as usize)) & 63 == 0) {
                return unsafe {
                    fold3_oct_and_message_lookahead_wtab_x86_split::<
                        NT_OUT,
                        OUT_LM,
                        B7,
                        A31,
                        true,
                        true,
                    >(a_in, b_in, a_out, b_out, rho, lo_size, wt, b_canon)
                };
            }
            return unsafe {
                fold3_oct_and_message_lookahead_wtab_x86_split::<
                    NT_OUT,
                    OUT_LM,
                    B7,
                    A31,
                    true,
                    false,
                >(a_in, b_in, a_out, b_out, rho, lo_size, wt, b_canon)
            };
        }
        2 => {
            return unsafe {
                fold3_oct_and_message_lookahead_wtab_x86_split::<
                    NT_OUT,
                    OUT_LM,
                    B7,
                    A31,
                    true,
                    false,
                >(a_in, b_in, a_out, b_out, rho, lo_size, wt, b_canon)
            };
        }
        1 => {
            return unsafe {
                fold3_oct_and_message_lookahead_wtab_x86_split::<
                    NT_OUT,
                    OUT_LM,
                    B7,
                    A31,
                    false,
                    false,
                >(a_in, b_in, a_out, b_out, rho, lo_size, wt, b_canon)
            };
        }
        _ => {}
    }
    crate::realign_frame64!();
    use core::arch::x86_64::*;
    debug_assert!(lo_size.is_multiple_of(16));

    unsafe {
        let bc = |t: F128| _mm512_broadcast_i32x4(_mm_set_epi64x(t.hi as i64, t.lo as i64));
        // B7 input (see [`b7_pack`]): the static lanes come from `b_canon`.
        let kv = f128x4_loadu(b_canon.as_ptr());
        let kv6 = bc(b_canon[2]);
        let kv7 = bc(b_canon[3]);
        let [ra, rb, rc] = rho;
        let r = [
            bc(ra),
            bc(rb),
            bc(ra * rb),
            bc(rc),
            bc(ra * rc),
            bc(rb * rc),
            bc(ra * rb * rc),
        ];
        let mut acc = [WideGhashX4::zero(); 8];
        let wt_ptr = wt.as_ptr();
        const PF_OFF: usize = 2 * ZC_TAIL_PF_TILES * 64 * core::mem::size_of::<F128>();

        macro_rules! step8_fast {
            ($x_lo:expr) => {{
                let x = $x_lo;
                let output = 2 * x;
                let input = 8 * output;
                let a_src = if A31 { a_in.add(31 * input / 32) } else { a_in.add(input) };
                // B7 blocks are 28 inputs (seven lines) instead of 32.
                let b_src = if B7 { b_in.add(7 * input / 8) } else { b_in.add(input) };
                let pa = a_src.cast::<i8>().wrapping_add(PF_OFF);
                let pb = b_src.cast::<i8>().wrapping_add(if B7 { 7 * PF_OFF / 8 } else { PF_OFF });
                let fa = |k: usize, z7: __m512i| {
                    for j in 0..8 {
                        _mm_prefetch(pa.wrapping_add(64 * (8 * k + j)), _MM_HINT_T0);
                    }
                    let p = a_src.add(28 * k);
                    let x: [__m512i; 8] = core::array::from_fn(|j| {
                        if j == 7 { z7 } else { _mm512_loadu_si512(p.add(4 * j).cast::<__m512i>()) }
                    });
                    fold32_oct_regs_to_4(x, &r)
                };
                let (oa0, oa1, oa2, oa3) = if A31 {
                    let z7 = a31_unpack(a_src.add(112));
                    (fa(0, z7[0]), fa(1, z7[1]), fa(2, z7[2]), fa(3, z7[3]))
                } else {
                    for l in 0..32 {
                        _mm_prefetch(pa.wrapping_add(64 * l), _MM_HINT_T0);
                    }
                    (
                        fold32_oct_to_4(a_src, &r),
                        fold32_oct_to_4(a_src.add(32), &r),
                        fold32_oct_to_4(a_src.add(64), &r),
                        fold32_oct_to_4(a_src.add(96), &r),
                    )
                };
                let fb = |k: usize| {
                    let step = if B7 { 7 } else { 8 };
                    for j in 0..step {
                        _mm_prefetch(pb.wrapping_add(64 * (step * k + j)), _MM_HINT_T0);
                    }
                    if B7 {
                        fold32_oct_regs_to_4(b7_unpack(b_src.add(28 * k), kv, kv6, kv7), &r)
                    } else {
                        fold32_oct_to_4(b_src.add(32 * k), &r)
                    }
                };
                let ob0 = fb(0);
                let ob1 = fb(1);
                let ob2 = fb(2);
                let ob3 = fb(3);
                let ap = a_out.add(output);
                let bp = b_out.add(output);
                let [a0, a1, a2, a3] = transpose4_lanes(oa0, oa1, oa2, oa3);
                let [b0, b1, b2, b3] = transpose4_lanes(ob0, ob1, ob2, ob3);
                let (s, t) = if OUT_LM {
                    ([a0, a1, a2, a3], [b0, b1, b2, b3])
                } else {
                    ([oa0, oa1, oa2, oa3], [ob0, ob1, ob2, ob3])
                };
                if NT_OUT {
                    stream_tile_as_xmm16(ap, s[0], s[1], s[2], s[3]);
                    stream_tile_as_xmm16(bp, t[0], t[1], t[2], t[3]);
                } else {
                    for k in 0..4 {
                        _mm512_storeu_si512(ap.add(4 * k).cast::<__m512i>(), s[k]);
                        _mm512_storeu_si512(bp.add(4 * k).cast::<__m512i>(), t[k]);
                    }
                }
                let wp = wt_ptr.add(x) as *const __m512i;
                let w = _mm512_loadu_si512(wp);
                let w64 = _mm512_loadu_si512(wp.add(1));
                let a0w = crate::field::gf2_128::x86_64::ghash_mul_x4_split(a0, w, w64);
                let a1w = crate::field::gf2_128::x86_64::ghash_mul_x4_split(a1, w, w64);
                let a2w = crate::field::gf2_128::x86_64::ghash_mul_x4_split(a2, w, w64);
                let a3w = crate::field::gf2_128::x86_64::ghash_mul_x4_split(a3, w, w64);
                (a0w, a1w, a2w, a3w, b0, b1, b2, b3)
            }};
        }

        let mut x_lo = 0;
        while x_lo + 16 <= lo_size {
            let (a0w, a1w, a2w, a3w, b0, b1, b2, b3) = step8_fast!(x_lo);
            let (c0w, c1w, c2w, c3w, d0, d1, d2, d3) = step8_fast!(x_lo + 8);
            acc[0].mul_acc2(a1w, b1, c1w, d1);
            acc[1].mul_acc2(
                _mm512_xor_si512(a0w, a1w),
                _mm512_xor_si512(b0, b1),
                _mm512_xor_si512(c0w, c1w),
                _mm512_xor_si512(d0, d1),
            );
            acc[2].mul_acc2(a3w, b3, c3w, d3);
            acc[3].mul_acc2(
                _mm512_xor_si512(a2w, a3w),
                _mm512_xor_si512(b2, b3),
                _mm512_xor_si512(c2w, c3w),
                _mm512_xor_si512(d2, d3),
            );
            acc[4].mul_acc2(a2w, b2, c2w, d2);
            let e_aw = _mm512_xor_si512(a0w, a2w);
            let e_b = _mm512_xor_si512(b0, b2);
            let o_aw = _mm512_xor_si512(a1w, a3w);
            let o_b = _mm512_xor_si512(b1, b3);
            let e_cw = _mm512_xor_si512(c0w, c2w);
            let e_d = _mm512_xor_si512(d0, d2);
            let o_cw = _mm512_xor_si512(c1w, c3w);
            let o_d = _mm512_xor_si512(d1, d3);
            acc[5].mul_acc2(e_aw, e_b, e_cw, e_d);
            acc[6].mul_acc2(o_aw, o_b, o_cw, o_d);
            acc[7].mul_acc2(
                _mm512_xor_si512(e_aw, o_aw),
                _mm512_xor_si512(e_b, o_b),
                _mm512_xor_si512(e_cw, o_cw),
                _mm512_xor_si512(e_d, o_d),
            );
            x_lo += 16;
        }

        if NT_OUT {
            _mm_sfence();
        }
        let lo4 = crate::field::gf2_128::x86_64::f128x4_extract(
            WideGhashX4::fold4_and_reduce(acc[0], acc[1], acc[2], acc[3]),
        );
        let hi4 = crate::field::gf2_128::x86_64::f128x4_extract(
            WideGhashX4::fold4_and_reduce(acc[4], acc[5], acc[6], acc[7]),
        );
        [
            lo4[0], lo4[1], lo4[2], lo4[3], hi4[0], hi4[1], hi4[2], hi4[3],
        ]
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[cfg_attr(
    all(
        target_feature = "avx512bw",
        target_feature = "avx512vbmi",
        target_feature = "gfni"
    ),
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(all(
        target_feature = "avx512bw",
        target_feature = "avx512vbmi",
        target_feature = "gfni"
    )),
    target_feature(enable = "avx512f,vpclmulqdq")
)]
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn fold2_and_message_lookahead_x86_avx512(
    a_in: &[F128],
    b_in: &[F128],
    a_out: &mut [F128],
    b_out: &mut [F128],
    rho_a: F128,
    rho_b: F128,
    eq_lo: &[F128],
    wtab: Option<&[F128]>,
    nt_out: bool,
    in_lm: bool,
    out_lm: bool,
    split: bool,
) -> [F128; 8] {
    if fold2_plain_defer_wtab_route_ok(split, eq_lo.len(), wtab.is_some())
        && let Some(wt) = wtab
    {
        return unsafe {
            let ap = a_in.as_ptr();
            let bp = b_in.as_ptr();
            let aop = a_out.as_mut_ptr();
            let bop = b_out.as_mut_ptr();
            let lo = eq_lo.len();
            match (nt_out, in_lm, out_lm) {
                (false, true, true) => {
                    fold2_and_message_lookahead_defer_wtab_x86::<false, true, true>(
                        ap, bp, aop, bop, rho_a, rho_b, lo, wt,
                    )
                }
                (false, false, true) => {
                    fold2_and_message_lookahead_defer_wtab_x86::<false, false, true>(
                        ap, bp, aop, bop, rho_a, rho_b, lo, wt,
                    )
                }
                (false, true, false) => {
                    fold2_and_message_lookahead_defer_wtab_x86::<false, true, false>(
                        ap, bp, aop, bop, rho_a, rho_b, lo, wt,
                    )
                }
                (false, false, false) => {
                    fold2_and_message_lookahead_defer_wtab_x86::<false, false, false>(
                        ap, bp, aop, bop, rho_a, rho_b, lo, wt,
                    )
                }
                (true, true, true) => {
                    fold2_and_message_lookahead_defer_wtab_x86::<true, true, true>(
                        ap, bp, aop, bop, rho_a, rho_b, lo, wt,
                    )
                }
                (true, false, true) => {
                    fold2_and_message_lookahead_defer_wtab_x86::<true, false, true>(
                        ap, bp, aop, bop, rho_a, rho_b, lo, wt,
                    )
                }
                (true, true, false) => {
                    fold2_and_message_lookahead_defer_wtab_x86::<true, true, false>(
                        ap, bp, aop, bop, rho_a, rho_b, lo, wt,
                    )
                }
                (true, false, false) => {
                    fold2_and_message_lookahead_defer_wtab_x86::<true, false, false>(
                        ap, bp, aop, bop, rho_a, rho_b, lo, wt,
                    )
                }
            }
        };
    }
    unsafe {
        fold2_and_message_lookahead_general_x86_avx512(
            a_in, b_in, a_out, b_out, rho_a, rho_b, eq_lo, wtab, nt_out, in_lm, out_lm, split,
        )
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[cfg_attr(
    all(
        target_feature = "avx512bw",
        target_feature = "avx512vbmi",
        target_feature = "gfni"
    ),
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(all(
        target_feature = "avx512bw",
        target_feature = "avx512vbmi",
        target_feature = "gfni"
    )),
    target_feature(enable = "avx512f,vpclmulqdq")
)]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
unsafe fn fold2_and_message_lookahead_general_x86_avx512(
    a_in: &[F128],
    b_in: &[F128],
    a_out: &mut [F128],
    b_out: &mut [F128],
    rho_a: F128,
    rho_b: F128,
    eq_lo: &[F128],
    wtab: Option<&[F128]>,
    nt_out: bool,
    in_lm: bool,
    out_lm: bool,
    split: bool,
) -> [F128; 8] {
    use crate::field::gf2_128::x86_64::ghash_mul_x4;
    use core::arch::x86_64::*;

    let lo_size = eq_lo.len();
    debug_assert!(!(in_lm || out_lm) || lo_size.is_multiple_of(8));
    debug_assert_eq!(a_in.len(), 4 * a_out.len());
    debug_assert_eq!(b_in.len(), 4 * b_out.len());
    debug_assert_eq!(a_out.len(), 2 * lo_size);
    debug_assert!(lo_size.is_multiple_of(2));

    #[inline(always)]
    unsafe fn fold_regs(
        lo: __m512i,
        hi: __m512i,
        r: __m512i,
        even_idx: __m512i,
        odd_idx: __m512i,
    ) -> __m512i {
        use crate::field::gf2_128::x86_64::ghash_mul_x4;
        use core::arch::x86_64::*;
        unsafe {
            let even = _mm512_permutex2var_epi64(lo, even_idx, hi);
            let odd = _mm512_permutex2var_epi64(lo, odd_idx, hi);
            _mm512_xor_si512(even, ghash_mul_x4(r, _mm512_xor_si512(even, odd)))
        }
    }

    #[inline(always)]
    unsafe fn fold16_to_4(
        src: *const F128,
        ra: __m512i,
        rb: __m512i,
        even_idx: __m512i,
        odd_idx: __m512i,
    ) -> __m512i {
        use core::arch::x86_64::*;
        unsafe {
            let i0 = _mm512_loadu_si512(src.cast::<__m512i>());
            let i1 = _mm512_loadu_si512(src.add(4).cast::<__m512i>());
            let i2 = _mm512_loadu_si512(src.add(8).cast::<__m512i>());
            let i3 = _mm512_loadu_si512(src.add(12).cast::<__m512i>());
            let t0 = fold_regs(i0, i1, ra, even_idx, odd_idx);
            let t1 = fold_regs(i2, i3, ra, even_idx, odd_idx);
            fold_regs(t0, t1, rb, even_idx, odd_idx)
        }
    }

    #[inline(always)]
    unsafe fn transpose4(o0: __m512i, o1: __m512i, o2: __m512i, o3: __m512i) -> [__m512i; 4] {
        use core::arch::x86_64::*;
        unsafe {
            let q0 = _mm512_shuffle_i64x2::<0x44>(o0, o1); // o0.0 o0.1 o1.0 o1.1
            let q1 = _mm512_shuffle_i64x2::<0xEE>(o0, o1); // o0.2 o0.3 o1.2 o1.3
            let q2 = _mm512_shuffle_i64x2::<0x44>(o2, o3);
            let q3 = _mm512_shuffle_i64x2::<0xEE>(o2, o3);
            [
                _mm512_shuffle_i64x2::<0x88>(q0, q2), // o0.0 o1.0 o2.0 o3.0
                _mm512_shuffle_i64x2::<0xDD>(q0, q2), // o0.1 o1.1 o2.1 o3.1
                _mm512_shuffle_i64x2::<0x88>(q1, q3), // o0.2 o1.2 o2.2 o3.2
                _mm512_shuffle_i64x2::<0xDD>(q1, q3), // o0.3 o1.3 o2.3 o3.3
            ]
        }
    }

    unsafe {
        let ra = _mm512_broadcast_i32x4(_mm_set_epi64x(rho_a.hi as i64, rho_a.lo as i64));
        let rb = _mm512_broadcast_i32x4(_mm_set_epi64x(rho_b.hi as i64, rho_b.lo as i64));
        let rho_ab = rho_a * rho_b;
        let rarb = _mm512_broadcast_i32x4(_mm_set_epi64x(rho_ab.hi as i64, rho_ab.lo as i64));
        let defer = zc_fold_defer_enabled();
        debug_assert!(!in_lm || defer, "lane-major input is read by the deferred fold");
        let (ra64, rb64, rarb64) = if defer && split {
            (
                crate::field::gf2_128::x86_64::ghash_shift64_x4(ra),
                crate::field::gf2_128::x86_64::ghash_shift64_x4(rb),
                crate::field::gf2_128::x86_64::ghash_shift64_x4(rarb),
            )
        } else {
            (ra, rb, rarb)
        };
        let even_idx = _mm512_set_epi64(13, 12, 9, 8, 5, 4, 1, 0);
        let odd_idx = _mm512_set_epi64(15, 14, 11, 10, 7, 6, 3, 2);
        let mut acc = [WideGhashX4::zero(); 8];
        let wsplit = zc_wsplit_enabled();
        let mut tail = [F256Unreduced::ZERO; 8];
        let mut x_lo = 0;
        let pf_on = zc_tail_pf_enabled();
        let pf_spread = zc_tail_pf_spread_enabled();
        const PF_OFF: usize = ZC_TAIL_PF_TILES * 64 * core::mem::size_of::<F128>();

        macro_rules! step8 {
            ($x_lo:expr) => {{
                let x = $x_lo;
                let output = 2 * x;
                let input = 4 * output;
                let a_src = a_in.as_ptr().add(input);
                let b_src = b_in.as_ptr().add(input);
                let pa = a_src.cast::<i8>().wrapping_add(PF_OFF);
                let pb = b_src.cast::<i8>().wrapping_add(PF_OFF);
                if pf_on {
                    let hi = if pf_spread { 4 } else { 16 };
                    for l in 0..hi {
                        _mm_prefetch(pa.wrapping_add(64 * l), _MM_HINT_T0);
                        _mm_prefetch(pb.wrapping_add(64 * l), _MM_HINT_T0);
                    }
                }
                let (oa0, oa1, oa2, oa3, ob0, ob1, ob2, ob3) = if defer && (in_lm || split) {
                    macro_rules! fold_gen {
                        ($lm:literal, $sp:literal) => {
                            (
                                fold16_to_4_deferred_gen::<$lm, $sp>(
                                    a_src, ra, rb, rarb, ra64, rb64, rarb64,
                                ),
                                fold16_to_4_deferred_gen::<$lm, $sp>(
                                    a_src.add(16),
                                    ra,
                                    rb,
                                    rarb,
                                    ra64,
                                    rb64,
                                    rarb64,
                                ),
                                fold16_to_4_deferred_gen::<$lm, $sp>(
                                    a_src.add(32),
                                    ra,
                                    rb,
                                    rarb,
                                    ra64,
                                    rb64,
                                    rarb64,
                                ),
                                fold16_to_4_deferred_gen::<$lm, $sp>(
                                    a_src.add(48),
                                    ra,
                                    rb,
                                    rarb,
                                    ra64,
                                    rb64,
                                    rarb64,
                                ),
                                fold16_to_4_deferred_gen::<$lm, $sp>(
                                    b_src, ra, rb, rarb, ra64, rb64, rarb64,
                                ),
                                fold16_to_4_deferred_gen::<$lm, $sp>(
                                    b_src.add(16),
                                    ra,
                                    rb,
                                    rarb,
                                    ra64,
                                    rb64,
                                    rarb64,
                                ),
                                fold16_to_4_deferred_gen::<$lm, $sp>(
                                    b_src.add(32),
                                    ra,
                                    rb,
                                    rarb,
                                    ra64,
                                    rb64,
                                    rarb64,
                                ),
                                fold16_to_4_deferred_gen::<$lm, $sp>(
                                    b_src.add(48),
                                    ra,
                                    rb,
                                    rarb,
                                    ra64,
                                    rb64,
                                    rarb64,
                                ),
                            )
                        };
                    }
                    match (in_lm, split) {
                        (true, true) => fold_gen!(true, true),
                        (true, false) => fold_gen!(true, false),
                        _ => fold_gen!(false, true),
                    }
                } else if defer {
                    (
                        fold16_to_4_deferred(a_src, ra, rb, rarb),
                        fold16_to_4_deferred(a_src.add(16), ra, rb, rarb),
                        fold16_to_4_deferred(a_src.add(32), ra, rb, rarb),
                        fold16_to_4_deferred(a_src.add(48), ra, rb, rarb),
                        fold16_to_4_deferred(b_src, ra, rb, rarb),
                        fold16_to_4_deferred(b_src.add(16), ra, rb, rarb),
                        fold16_to_4_deferred(b_src.add(32), ra, rb, rarb),
                        fold16_to_4_deferred(b_src.add(48), ra, rb, rarb),
                    )
                } else {
                    (
                        fold16_to_4(a_src, ra, rb, even_idx, odd_idx),
                        fold16_to_4(a_src.add(16), ra, rb, even_idx, odd_idx),
                        fold16_to_4(a_src.add(32), ra, rb, even_idx, odd_idx),
                        fold16_to_4(a_src.add(48), ra, rb, even_idx, odd_idx),
                        fold16_to_4(b_src, ra, rb, even_idx, odd_idx),
                        fold16_to_4(b_src.add(16), ra, rb, even_idx, odd_idx),
                        fold16_to_4(b_src.add(32), ra, rb, even_idx, odd_idx),
                        fold16_to_4(b_src.add(48), ra, rb, even_idx, odd_idx),
                    )
                };
                if pf_on && pf_spread {
                    for l in 4..8 {
                        _mm_prefetch(pa.wrapping_add(64 * l), _MM_HINT_T0);
                        _mm_prefetch(pb.wrapping_add(64 * l), _MM_HINT_T0);
                    }
                }
                let ap = a_out.as_mut_ptr().add(output);
                let bp = b_out.as_mut_ptr().add(output);
                let (a0, a1, a2, a3, b0, b1, b2, b3) = if out_lm {
                    let [a0, a1, a2, a3] = transpose4(oa0, oa1, oa2, oa3);
                    let [b0, b1, b2, b3] = transpose4(ob0, ob1, ob2, ob3);
                    if nt_out {
                        stream_tile_as_xmm16(ap, a0, a1, a2, a3);
                        stream_tile_as_xmm16(bp, b0, b1, b2, b3);
                    } else {
                        _mm512_storeu_si512(ap.cast::<__m512i>(), a0);
                        _mm512_storeu_si512(ap.add(4).cast::<__m512i>(), a1);
                        _mm512_storeu_si512(ap.add(8).cast::<__m512i>(), a2);
                        _mm512_storeu_si512(ap.add(12).cast::<__m512i>(), a3);
                        _mm512_storeu_si512(bp.cast::<__m512i>(), b0);
                        _mm512_storeu_si512(bp.add(4).cast::<__m512i>(), b1);
                        _mm512_storeu_si512(bp.add(8).cast::<__m512i>(), b2);
                        _mm512_storeu_si512(bp.add(12).cast::<__m512i>(), b3);
                    }
                    if pf_on && pf_spread {
                        for l in 8..12 {
                            _mm_prefetch(pa.wrapping_add(64 * l), _MM_HINT_T0);
                            _mm_prefetch(pb.wrapping_add(64 * l), _MM_HINT_T0);
                        }
                    }
                    (a0, a1, a2, a3, b0, b1, b2, b3)
                } else {
                    if nt_out {
                        stream_tile_as_xmm16(ap, oa0, oa1, oa2, oa3);
                        stream_tile_as_xmm16(bp, ob0, ob1, ob2, ob3);
                    } else {
                        _mm512_storeu_si512(ap.cast::<__m512i>(), oa0);
                        _mm512_storeu_si512(ap.add(4).cast::<__m512i>(), oa1);
                        _mm512_storeu_si512(ap.add(8).cast::<__m512i>(), oa2);
                        _mm512_storeu_si512(ap.add(12).cast::<__m512i>(), oa3);
                        _mm512_storeu_si512(bp.cast::<__m512i>(), ob0);
                        _mm512_storeu_si512(bp.add(4).cast::<__m512i>(), ob1);
                        _mm512_storeu_si512(bp.add(8).cast::<__m512i>(), ob2);
                        _mm512_storeu_si512(bp.add(12).cast::<__m512i>(), ob3);
                    }
                    if pf_on && pf_spread {
                        for l in 8..12 {
                            _mm_prefetch(pa.wrapping_add(64 * l), _MM_HINT_T0);
                            _mm_prefetch(pb.wrapping_add(64 * l), _MM_HINT_T0);
                        }
                    }
                    let [a0, a1, a2, a3] = transpose4(oa0, oa1, oa2, oa3);
                    let [b0, b1, b2, b3] = transpose4(ob0, ob1, ob2, ob3);
                    (a0, a1, a2, a3, b0, b1, b2, b3)
                };
                if pf_on && pf_spread {
                    for l in 12..16 {
                        _mm_prefetch(pa.wrapping_add(64 * l), _MM_HINT_T0);
                        _mm_prefetch(pb.wrapping_add(64 * l), _MM_HINT_T0);
                    }
                }
                let (a0w, a1w, a2w, a3w) = if let Some(wt) = wtab {
                    let wp = wt.as_ptr().add(x) as *const __m512i;
                    let w = _mm512_loadu_si512(wp);
                    let w64 = _mm512_loadu_si512(wp.add(1));
                    (
                        crate::field::gf2_128::x86_64::ghash_mul_x4_split(a0, w, w64),
                        crate::field::gf2_128::x86_64::ghash_mul_x4_split(a1, w, w64),
                        crate::field::gf2_128::x86_64::ghash_mul_x4_split(a2, w, w64),
                        crate::field::gf2_128::x86_64::ghash_mul_x4_split(a3, w, w64),
                    )
                } else {
                    let e_lo = f128x4_loadu(eq_lo.as_ptr().add(x));
                    let e_hi = f128x4_loadu(eq_lo.as_ptr().add(x + 4));
                    let w = _mm512_permutex2var_epi64(e_lo, odd_idx, e_hi);
                    if wsplit {
                        let w64 = crate::field::gf2_128::x86_64::ghash_shift64_x4(w);
                        (
                            crate::field::gf2_128::x86_64::ghash_mul_x4_split(a0, w, w64),
                            crate::field::gf2_128::x86_64::ghash_mul_x4_split(a1, w, w64),
                            crate::field::gf2_128::x86_64::ghash_mul_x4_split(a2, w, w64),
                            crate::field::gf2_128::x86_64::ghash_mul_x4_split(a3, w, w64),
                        )
                    } else {
                        (
                            ghash_mul_x4(w, a0),
                            ghash_mul_x4(w, a1),
                            ghash_mul_x4(w, a2),
                            ghash_mul_x4(w, a3),
                        )
                    }
                };
                (a0w, a1w, a2w, a3w, b0, b1, b2, b3)
            }};
        }

        while x_lo + 16 <= lo_size {
            let (a0w, a1w, a2w, a3w, b0, b1, b2, b3) = step8!(x_lo);
            let (c0w, c1w, c2w, c3w, d0, d1, d2, d3) = step8!(x_lo + 8);
            acc[0].mul_acc2(a1w, b1, c1w, d1);
            acc[1].mul_acc2(
                _mm512_xor_si512(a0w, a1w),
                _mm512_xor_si512(b0, b1),
                _mm512_xor_si512(c0w, c1w),
                _mm512_xor_si512(d0, d1),
            );
            acc[2].mul_acc2(a3w, b3, c3w, d3);
            acc[3].mul_acc2(
                _mm512_xor_si512(a2w, a3w),
                _mm512_xor_si512(b2, b3),
                _mm512_xor_si512(c2w, c3w),
                _mm512_xor_si512(d2, d3),
            );
            acc[4].mul_acc2(a2w, b2, c2w, d2);
            let e_aw = _mm512_xor_si512(a0w, a2w);
            let e_b = _mm512_xor_si512(b0, b2);
            let o_aw = _mm512_xor_si512(a1w, a3w);
            let o_b = _mm512_xor_si512(b1, b3);
            let e_cw = _mm512_xor_si512(c0w, c2w);
            let e_d = _mm512_xor_si512(d0, d2);
            let o_cw = _mm512_xor_si512(c1w, c3w);
            let o_d = _mm512_xor_si512(d1, d3);
            acc[5].mul_acc2(e_aw, e_b, e_cw, e_d);
            acc[6].mul_acc2(o_aw, o_b, o_cw, o_d);
            acc[7].mul_acc2(
                _mm512_xor_si512(e_aw, o_aw),
                _mm512_xor_si512(e_b, o_b),
                _mm512_xor_si512(e_cw, o_cw),
                _mm512_xor_si512(e_d, o_d),
            );
            x_lo += 16;
        }

        while x_lo + 8 <= lo_size {
            let (a0w, a1w, a2w, a3w, b0, b1, b2, b3) = step8!(x_lo);
            acc[0].mul_acc(a1w, b1);
            acc[1].mul_acc(_mm512_xor_si512(a0w, a1w), _mm512_xor_si512(b0, b1));
            acc[2].mul_acc(a3w, b3);
            acc[3].mul_acc(_mm512_xor_si512(a2w, a3w), _mm512_xor_si512(b2, b3));
            acc[4].mul_acc(a2w, b2);
            let e_aw = _mm512_xor_si512(a0w, a2w);
            let e_b = _mm512_xor_si512(b0, b2);
            let o_aw = _mm512_xor_si512(a1w, a3w);
            let o_b = _mm512_xor_si512(b1, b3);
            acc[5].mul_acc(e_aw, e_b);
            acc[6].mul_acc(o_aw, o_b);
            acc[7].mul_acc(_mm512_xor_si512(e_aw, o_aw), _mm512_xor_si512(e_b, o_b));
            x_lo += 8;
        }

        while x_lo + 2 <= lo_size {
            let output = 2 * x_lo;
            let input = 4 * output;
            let oa = fold16_to_4(a_in.as_ptr().add(input), ra, rb, even_idx, odd_idx);
            let ob = fold16_to_4(b_in.as_ptr().add(input), ra, rb, even_idx, odd_idx);
            _mm512_storeu_si512(a_out.as_mut_ptr().add(output).cast::<__m512i>(), oa);
            _mm512_storeu_si512(b_out.as_mut_ptr().add(output).cast::<__m512i>(), ob);
            let (a0, a1, a2, a3) = (
                a_out[output],
                a_out[output + 1],
                a_out[output + 2],
                a_out[output + 3],
            );
            let (b0, b1, b2, b3) = (
                b_out[output],
                b_out[output + 1],
                b_out[output + 2],
                b_out[output + 3],
            );
            let wt = eq_lo[x_lo + 1];
            let (a0w, a1w, a2w, a3w) = (wt * a0, wt * a1, wt * a2, wt * a3);
            tail[0] ^= a1w.mul_unreduced(b1);
            tail[1] ^= (a0w + a1w).mul_unreduced(b0 + b1);
            tail[2] ^= a3w.mul_unreduced(b3);
            tail[3] ^= (a2w + a3w).mul_unreduced(b2 + b3);
            tail[4] ^= a2w.mul_unreduced(b2);
            let (e_aw, e_b) = (a0w + a2w, b0 + b2);
            let (o_aw, o_b) = (a1w + a3w, b1 + b3);
            tail[5] ^= e_aw.mul_unreduced(e_b);
            tail[6] ^= o_aw.mul_unreduced(o_b);
            tail[7] ^= (e_aw + o_aw).mul_unreduced(e_b + o_b);
            x_lo += 2;
        }

        if nt_out {
            _mm_sfence();
        }
        let mut out = [F128::ZERO; 8];
        for i in 0..8 {
            tail[i] ^= acc[i].fold();
            out[i] = tail[i].reduce();
        }
        out
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
pub(crate) fn zc_fold_nt_enabled() -> bool {
    static ON: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("FLOCK_NO_ZC_FOLD_NT").is_none());
    *ON
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
pub(crate) fn zc_regfold_enabled() -> bool {
    static ON: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("FLOCK_NO_ZC_REGFOLD").is_none());
    *ON
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
pub(crate) fn zc_fold_defer_enabled() -> bool {
    static ON: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("FLOCK_NO_ZC_FOLD_DEFER").is_none());
    *ON
}

pub(crate) fn zc_r2_tr_enabled() -> bool {
    static ON: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("FLOCK_NO_ZC_R2_TR_EMIT").is_none());
    *ON
}

pub(crate) fn zc_r2_bcast_enabled() -> bool {
    static ON: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("FLOCK_NO_ZC_R2_BCAST").is_none());
    *ON
}

pub(crate) fn zc_r34_bcast_enabled() -> bool {
    static ON: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("FLOCK_NO_ZC_R34_BCAST").is_none());
    *ON
}

pub(crate) fn zc_c4_lm_enabled() -> bool {
    static ON: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("FLOCK_NO_ZC_C4_LM").is_none());
    *ON
}

pub(crate) fn zc_lm_handoff_enabled() -> bool {
    static ON: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("FLOCK_NO_ZC_LM_HANDOFF").is_none());
    *ON
}

pub(crate) fn zc_defer_split_enabled() -> bool {
    static ON: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("FLOCK_ZC_DEFER_SPLIT").is_some());
    *ON
}

pub(crate) fn zc_pkt_pf_enabled() -> bool {
    static ON: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("FLOCK_NO_ZC_PKT_PF").is_none());
    *ON
}

const ZC_PKT_PF_TILES: usize = match option_env!("NO_ZC_PKT_PF2") {
    Some(_) => 3,
    None => 2,
};

pub(crate) fn zc_pkt_pf_far_enabled() -> bool {
    static ON: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("FLOCK_NO_ZC_PKT_PF_FAR").is_none());
    *ON
}

pub(crate) fn zc_pkt_pf_spread_enabled() -> bool {
    static ON: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("FLOCK_NO_ZC_PKT_PF_SPREAD").is_none());
    *ON
}

pub(crate) fn zc_tail_pf_enabled() -> bool {
    static ON: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("FLOCK_NO_ZC_TAIL_PF").is_none());
    *ON
}

const ZC_TAIL_PF_TILES: usize = 2;

pub(crate) fn zc_tail_pf_spread_enabled() -> bool {
    static ON: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("FLOCK_NO_ZC_TAIL_PF_SPREAD").is_none());
    *ON
}

pub(crate) fn zc_tail_nt_enabled() -> bool {
    static ON: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("FLOCK_NO_ZC_TAIL_NT").is_none());
    *ON
}

pub(crate) const ZC_TAIL_NT_LOG: u32 = 20;

/// `FLOCK_NO_ZC_R345_B_CANON=1` makes the three-variable composed pass fold
/// the ranked brand's four static B lines again instead of using their
/// constants. Same transcript either way.
pub(crate) fn zc_r345_b_canon_enabled() -> bool {
    static ON: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("FLOCK_NO_ZC_R345_B_CANON").is_none());
    *ON
}

#[cfg(test)]
pub(crate) static R345_B_CANON_HITS: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

pub(crate) fn zc_wtab_enabled() -> bool {
    static ON: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("FLOCK_NO_ZC_WTAB").is_none());
    *ON
}

pub(crate) fn zc_wsplit_enabled() -> bool {
    static ON: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("FLOCK_NO_ZC_WSPLIT").is_none());
    *ON
}

pub(crate) fn zc_r2_eq_bake_enabled() -> bool {
    static ON: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("FLOCK_NO_R2_EQ_BAKE").is_none());
    *ON
}

pub(crate) fn zc_r2_unroll16_enabled() -> bool {
    #[cfg(test)]
    if let Some(on) = R2_UNROLL16_OVERRIDE.with(|c| c.get()) {
        return on;
    }
    static ON: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("FLOCK_NO_R2_UNROLL16").is_none());
    *ON
}

#[cfg(test)]
thread_local! {
    static R2_UNROLL16_OVERRIDE: std::cell::Cell<Option<bool>> =
        const { std::cell::Cell::new(None) };
}

#[cfg(test)]
pub(crate) struct R2Unroll16Override(Option<bool>);

#[cfg(test)]
impl R2Unroll16Override {
    pub(crate) fn set(on: bool) -> Self {
        Self(R2_UNROLL16_OVERRIDE.with(|c| c.replace(Some(on))))
    }
}

#[cfg(test)]
impl Drop for R2Unroll16Override {
    fn drop(&mut self) {
        let prev = self.0;
        R2_UNROLL16_OVERRIDE.with(|c| c.set(prev));
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
pub(crate) fn zc_r2_bake_route_ok(lo_size: usize) -> bool {
    cfg!(all(target_feature = "avx512vbmi", target_feature = "gfni"))
        && zc_r2_eq_bake_enabled()
        && lo_size >= 32
        && lo_size.is_multiple_of(32)
        && zc_regfold_enabled()
        && zc_r2_tr_enabled()
        && zc_r2_bcast_enabled()
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[repr(C, align(64))]
#[derive(Clone, Copy)]
pub(crate) struct R2FoldMats(pub(crate) [u64; 128]);

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
pub(crate) struct R2EqBake {
    pub(crate) a_mats: [R2FoldMats; 4],
    pub(crate) b_mats: Vec<R2FoldMats>,
    pub(crate) b_scale: Vec<F128>,
    pub(crate) lane: [F128; 4],
    pub(crate) canonical_elide: bool,
    /// Octa-major round two only: `a_mats` scaled by `lane[2] / lane[0]`
    /// (the line-parity weight ratio), applied to odd windows so both
    /// windows of a 16-row set share accumulators. Empty when unavailable.
    pub(crate) a_odd: Vec<R2FoldMats>,
    /// Octa-major round two only: [`octa_r2_b_kappa`] of `b_mats` (eight
    /// entries per set). Empty when unavailable.
    pub(crate) b_kappa: Vec<[F128; 8]>,
}

fn zc_fold_split_enabled() -> bool {
    static ON: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("FLOCK_NO_ZC_FOLD_SPLIT").is_none());
    *ON
}

fn luna_foldmsg_reorder_enabled() -> bool {
    static ON: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("FLOCK_NO_LUNA_FOLDMSG_REORDER").is_none());
    *ON
}

#[cfg(test)]
pub(crate) static B_ONES_HITS: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

#[cfg(test)]
pub(crate) static B_SPARSE_HITS: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

#[cfg(test)]
pub(crate) static R2_CANON_ELIDE_HITS: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

pub(crate) fn zc_b_ones_enabled() -> bool {
    static ON: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("FLOCK_NO_ZC_B_ONES").is_none());
    *ON
}

#[inline]
fn zc_b_sparse_enabled() -> bool {
    static ENABLED: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("FLOCK_NO_ZC_B_SPARSE").is_none());
    *ENABLED
}

#[cfg(all(target_feature = "avx512vbmi", target_feature = "gfni"))]
#[inline]
fn zc_b_canonical_prefold_enabled() -> bool {
    static ENABLED: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
        std::env::var_os("FLOCK_NO_ZC_B_CANONICAL_PREFOLD").is_none()
    });
    *ENABLED
}

#[cfg(all(target_feature = "avx512vbmi", target_feature = "gfni"))]
#[inline]
fn zc_b_canonical_direct_enabled() -> bool {
    static ENABLED: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
        std::env::var_os("FLOCK_NO_ZC_B_CANONICAL_DIRECT").is_none()
    });
    *ENABLED
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
unsafe fn fold16_to_4_deferred(
    src: *const F128,
    ra: core::arch::x86_64::__m512i,
    rb: core::arch::x86_64::__m512i,
    rarb: core::arch::x86_64::__m512i,
) -> core::arch::x86_64::__m512i {
    use crate::field::gf2_128::x86_64::WideGhashX4;
    use core::arch::x86_64::*;
    unsafe {
        let i0 = _mm512_loadu_si512(src.cast::<__m512i>());
        let i1 = _mm512_loadu_si512(src.add(4).cast::<__m512i>());
        let i2 = _mm512_loadu_si512(src.add(8).cast::<__m512i>());
        let i3 = _mm512_loadu_si512(src.add(12).cast::<__m512i>());
        let [x0, x1, x2, x3] = transpose4_lanes(i0, i1, i2, i3);
        let x01 = _mm512_xor_si512(x0, x1);
        let x02 = _mm512_xor_si512(x0, x2);
        let x0123 = _mm512_ternarylogic_epi64::<0x96>(x01, x2, x3);
        let mut acc = WideGhashX4::from_mul(ra, x01);
        acc.mul_acc2(rb, x02, rarb, x0123);
        _mm512_xor_si512(x0, acc.reduce_lanes())
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
#[allow(clippy::too_many_arguments)]
unsafe fn fold16_to_4_deferred_gen<const LM_IN: bool, const SPLIT: bool>(
    src: *const F128,
    ra: core::arch::x86_64::__m512i,
    rb: core::arch::x86_64::__m512i,
    rarb: core::arch::x86_64::__m512i,
    ra64: core::arch::x86_64::__m512i,
    rb64: core::arch::x86_64::__m512i,
    rarb64: core::arch::x86_64::__m512i,
) -> core::arch::x86_64::__m512i {
    use crate::field::gf2_128::x86_64::WideGhashX4;
    use core::arch::x86_64::*;
    unsafe {
        let i0 = _mm512_loadu_si512(src.cast::<__m512i>());
        let i1 = _mm512_loadu_si512(src.add(4).cast::<__m512i>());
        let i2 = _mm512_loadu_si512(src.add(8).cast::<__m512i>());
        let i3 = _mm512_loadu_si512(src.add(12).cast::<__m512i>());
        let [x0, x1, x2, x3] = if LM_IN {
            [i0, i1, i2, i3]
        } else {
            transpose4_lanes(i0, i1, i2, i3)
        };
        let x01 = _mm512_xor_si512(x0, x1);
        let x02 = _mm512_xor_si512(x0, x2);
        let x0123 = _mm512_ternarylogic_epi64::<0x96>(x01, x2, x3);
        if SPLIT {
            let lo = _mm512_xor_si512(
                _mm512_ternarylogic_epi64::<0x96>(
                    _mm512_ternarylogic_epi64::<0x96>(
                        _mm512_clmulepi64_epi128::<0x00>(x01, ra),
                        _mm512_clmulepi64_epi128::<0x01>(x01, ra64),
                        _mm512_clmulepi64_epi128::<0x00>(x02, rb),
                    ),
                    _mm512_clmulepi64_epi128::<0x01>(x02, rb64),
                    _mm512_clmulepi64_epi128::<0x00>(x0123, rarb),
                ),
                _mm512_clmulepi64_epi128::<0x01>(x0123, rarb64),
            );
            let hi = _mm512_xor_si512(
                _mm512_ternarylogic_epi64::<0x96>(
                    _mm512_ternarylogic_epi64::<0x96>(
                        _mm512_clmulepi64_epi128::<0x10>(x01, ra),
                        _mm512_clmulepi64_epi128::<0x11>(x01, ra64),
                        _mm512_clmulepi64_epi128::<0x10>(x02, rb),
                    ),
                    _mm512_clmulepi64_epi128::<0x11>(x02, rb64),
                    _mm512_clmulepi64_epi128::<0x10>(x0123, rarb),
                ),
                _mm512_clmulepi64_epi128::<0x11>(x0123, rarb64),
            );
            let poly = _mm512_set_epi64(0, 0x87, 0, 0x87, 0, 0x87, 0, 0x87);
            _mm512_ternarylogic_epi64::<0x96>(
                _mm512_xor_si512(x0, lo),
                _mm512_bslli_epi128::<8>(hi),
                _mm512_clmulepi64_epi128::<0x01>(hi, poly),
            )
        } else {
            let mut acc = WideGhashX4::from_mul(ra, x01);
            acc.mul_acc2(rb, x02, rarb, x0123);
            _mm512_xor_si512(x0, acc.reduce_lanes())
        }
    }
}

/// Split-basis + GFNI-reduced twin of [`fold16_to_4_deferred_gen`]: cuts
/// Port-5 cycles per fold16 from 16 (`12 clmul + 2 vpslldq + 2 clmul-red`)
/// down to 13 (`12 clmul + 1 vpshufd`) and folds `x0` directly into `lo`.
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
#[allow(clippy::too_many_arguments)]
unsafe fn fold16_to_4_deferred_split_gfni<const LM_IN: bool, const GFNI_RED: bool>(
    src: *const F128,
    ra: core::arch::x86_64::__m512i,
    rb: core::arch::x86_64::__m512i,
    rarb: core::arch::x86_64::__m512i,
    ra64: core::arch::x86_64::__m512i,
    rb64: core::arch::x86_64::__m512i,
    rarb64: core::arch::x86_64::__m512i,
) -> core::arch::x86_64::__m512i {
    use core::arch::x86_64::*;
    unsafe {
        let i0 = _mm512_loadu_si512(src.cast::<__m512i>());
        let i1 = _mm512_loadu_si512(src.add(4).cast::<__m512i>());
        let i2 = _mm512_loadu_si512(src.add(8).cast::<__m512i>());
        let i3 = _mm512_loadu_si512(src.add(12).cast::<__m512i>());
        let [x0, x1, x2, x3] = if LM_IN {
            [i0, i1, i2, i3]
        } else {
            transpose4_lanes(i0, i1, i2, i3)
        };
        let x01 = _mm512_xor_si512(x0, x1);
        let x02 = _mm512_xor_si512(x0, x2);
        let x0123 = _mm512_ternarylogic_epi64::<0x96>(x01, x2, x3);
        let lo0 = _mm512_ternarylogic_epi64::<0x96>(
            x0,
            _mm512_clmulepi64_epi128::<0x00>(x01, ra),
            _mm512_clmulepi64_epi128::<0x01>(x01, ra64),
        );
        let lo1 = _mm512_ternarylogic_epi64::<0x96>(
            _mm512_clmulepi64_epi128::<0x00>(x02, rb),
            _mm512_clmulepi64_epi128::<0x01>(x02, rb64),
            lo0,
        );
        let lo = _mm512_ternarylogic_epi64::<0x96>(
            lo1,
            _mm512_clmulepi64_epi128::<0x00>(x0123, rarb),
            _mm512_clmulepi64_epi128::<0x01>(x0123, rarb64),
        );
        let hi0 = _mm512_ternarylogic_epi64::<0x96>(
            _mm512_clmulepi64_epi128::<0x10>(x01, ra),
            _mm512_clmulepi64_epi128::<0x11>(x01, ra64),
            _mm512_clmulepi64_epi128::<0x10>(x02, rb),
        );
        let hi1 = _mm512_ternarylogic_epi64::<0x96>(
            hi0,
            _mm512_clmulepi64_epi128::<0x11>(x02, rb64),
            _mm512_clmulepi64_epi128::<0x10>(x0123, rarb),
        );
        let hi = _mm512_xor_si512(hi1, _mm512_clmulepi64_epi128::<0x11>(x0123, rarb64));
        gf2_128_reduce_x4_sel::<GFNI_RED>(lo, hi)
    }
}

#[cfg(all(target_arch = "x86_64", target_feature = "avx512f"))]
#[inline(always)]
unsafe fn stream_tile_as_xmm16(
    p: *mut F128,
    v0: core::arch::x86_64::__m512i,
    v1: core::arch::x86_64::__m512i,
    v2: core::arch::x86_64::__m512i,
    v3: core::arch::x86_64::__m512i,
) {
    use core::arch::x86_64::*;

    #[inline(always)]
    unsafe fn stream_xmm4(p: *mut F128, v: __m512i) {
        unsafe {
            let d = p.cast::<__m128i>();
            _mm_stream_si128(d, _mm512_extracti32x4_epi32::<0>(v));
            _mm_stream_si128(d.add(1), _mm512_extracti32x4_epi32::<1>(v));
            _mm_stream_si128(d.add(2), _mm512_extracti32x4_epi32::<2>(v));
            _mm_stream_si128(d.add(3), _mm512_extracti32x4_epi32::<3>(v));
        }
    }

    unsafe {
        if p as usize % 64 == 0 {
            _mm512_stream_si512(p.cast::<__m512i>(), v0);
            _mm512_stream_si512(p.add(4).cast::<__m512i>(), v1);
            _mm512_stream_si512(p.add(8).cast::<__m512i>(), v2);
            _mm512_stream_si512(p.add(12).cast::<__m512i>(), v3);
        } else {
            stream_xmm4(p, v0);
            stream_xmm4(p.add(4), v1);
            stream_xmm4(p.add(8), v2);
            stream_xmm4(p.add(12), v3);
        }
    }
}

#[cfg(all(test, target_arch = "x86_64", target_feature = "avx512f"))]
#[test]
fn nt_tile_store_matches_all_alignment_classes() {
    use core::arch::x86_64::*;

    #[repr(align(64))]
    struct Aligned([F128; 24]);

    let guard = F128 {
        lo: 0x1234_5678_9ABC_DEF0,
        hi: 0xFEDC_BA98_7654_3210,
    };
    let values: [F128; 16] = std::array::from_fn(|i| F128 {
        lo: (i as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15),
        hi: (i as u64 + 17).wrapping_mul(0xD6E8_FEB8_6659_FD93),
    });
    for offset in 0..4 {
        let mut dst = Aligned([guard; 24]);
        let start = 4 + offset;
        let ptr = dst.0.as_mut_ptr();
        assert_eq!(ptr as usize % 64, 0);
        unsafe {
            let p = values.as_ptr().cast::<__m512i>();
            stream_tile_as_xmm16(
                ptr.add(start),
                _mm512_loadu_si512(p),
                _mm512_loadu_si512(p.add(1)),
                _mm512_loadu_si512(p.add(2)),
                _mm512_loadu_si512(p.add(3)),
            );
            _mm_sfence();
        }
        assert_eq!(&dst.0[start..start + 16], &values);
        assert!(dst.0[..start].iter().all(|&v| v == guard));
        assert!(dst.0[start + 16..].iter().all(|&v| v == guard));
    }
}

#[cfg(all(target_arch = "x86_64", target_feature = "avx512f"))]
#[inline(always)]
unsafe fn transpose4_lanes(
    o0: core::arch::x86_64::__m512i,
    o1: core::arch::x86_64::__m512i,
    o2: core::arch::x86_64::__m512i,
    o3: core::arch::x86_64::__m512i,
) -> [core::arch::x86_64::__m512i; 4] {
    use core::arch::x86_64::*;
    unsafe {
        let q0 = _mm512_shuffle_i64x2::<0x44>(o0, o1);
        let q1 = _mm512_shuffle_i64x2::<0xEE>(o0, o1);
        let q2 = _mm512_shuffle_i64x2::<0x44>(o2, o3);
        let q3 = _mm512_shuffle_i64x2::<0xEE>(o2, o3);
        [
            _mm512_shuffle_i64x2::<0x88>(q0, q2),
            _mm512_shuffle_i64x2::<0xDD>(q0, q2),
            _mm512_shuffle_i64x2::<0x88>(q1, q3),
            _mm512_shuffle_i64x2::<0xDD>(q1, q3),
        ]
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[inline]
pub(crate) fn fold2_packed_c4_lm_wtab_route_ok(
    has_mats: bool,
    c4_lm: bool,
    lo_size: usize,
    has_cfold: bool,
    has_wtab: bool,
) -> bool {
    has_mats
        && c4_lm
        && has_cfold
        && has_wtab
        && lo_size >= 16
        && lo_size.is_multiple_of(16)
        && zc_regfold_enabled()
        && zc_r34_bcast_enabled()
        && zc_pkt_pf_enabled()
        && zc_pkt_pf_far_enabled()
        && zc_pkt_pf_spread_enabled()
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn fold2_from_packed_lookahead_c4_lm_wtab_x86<
    const NT_OUT: bool,
    const OUT_LM: bool,
>(
    a_pkt: *const u8,
    b_pkt: *const u8,
    out_base: usize,
    a_out: &mut [F128],
    b_out: &mut [F128],
    lo_size: usize,
    cfold: &CFoldMats,
    wt: &[F128],
) -> [F128; 8] {
    use core::arch::x86_64::*;
    debug_assert!(lo_size.is_multiple_of(16));
    debug_assert_eq!(a_out.len(), 2 * lo_size);
    debug_assert_eq!(b_out.len(), 2 * lo_size);

    unsafe {
        let mut acc = [WideGhashX4::zero(); 8];
        let a_out_ptr = a_out.as_mut_ptr();
        let b_out_ptr = b_out.as_mut_ptr();
        let wt_ptr = wt.as_ptr();

        macro_rules! step8_fast {
            ($x_expr:expr) => {{
                let x = $x_expr;
                let ol = 2 * x;
                let xg = out_base + ol;
                let [a0, a1, a2, a3] =
                    gfni_fold64_rows_c4_lm_registers(a_pkt.add(4 * xg * 8), cfold);
                let [b0, b1, b2, b3] =
                    gfni_fold64_rows_c4_lm_registers(b_pkt.add(4 * xg * 8), cfold);
                let next = (4 * xg + 64 * ZC_PKT_PF_TILES) * 8;
                for l in 0..2 {
                    _mm_prefetch(
                        a_pkt.wrapping_add(next + 64 * l).cast::<i8>(),
                        core::arch::x86_64::_MM_HINT_T0,
                    );
                    _mm_prefetch(
                        b_pkt.wrapping_add(next + 64 * l).cast::<i8>(),
                        core::arch::x86_64::_MM_HINT_T0,
                    );
                }
                for l in 2..4 {
                    _mm_prefetch(
                        a_pkt.wrapping_add(next + 64 * l).cast::<i8>(),
                        core::arch::x86_64::_MM_HINT_T0,
                    );
                    _mm_prefetch(
                        b_pkt.wrapping_add(next + 64 * l).cast::<i8>(),
                        core::arch::x86_64::_MM_HINT_T0,
                    );
                }
                let ap = a_out_ptr.add(ol);
                let bp = b_out_ptr.add(ol);
                let (s0, s1, s2, s3, t0, t1, t2, t3) = if OUT_LM {
                    (a0, a1, a2, a3, b0, b1, b2, b3)
                } else {
                    let [s0, s1, s2, s3] = transpose4_lanes(a0, a1, a2, a3);
                    let [t0, t1, t2, t3] = transpose4_lanes(b0, b1, b2, b3);
                    (s0, s1, s2, s3, t0, t1, t2, t3)
                };
                if NT_OUT {
                    stream_tile_as_xmm16(ap, s0, s1, s2, s3);
                    stream_tile_as_xmm16(bp, t0, t1, t2, t3);
                } else {
                    _mm512_storeu_si512(ap.cast::<__m512i>(), s0);
                    _mm512_storeu_si512(ap.add(4).cast::<__m512i>(), s1);
                    _mm512_storeu_si512(ap.add(8).cast::<__m512i>(), s2);
                    _mm512_storeu_si512(ap.add(12).cast::<__m512i>(), s3);
                    _mm512_storeu_si512(bp.cast::<__m512i>(), t0);
                    _mm512_storeu_si512(bp.add(4).cast::<__m512i>(), t1);
                    _mm512_storeu_si512(bp.add(8).cast::<__m512i>(), t2);
                    _mm512_storeu_si512(bp.add(12).cast::<__m512i>(), t3);
                }
                for l in 4..8 {
                    _mm_prefetch(
                        a_pkt.wrapping_add(next + 64 * l).cast::<i8>(),
                        core::arch::x86_64::_MM_HINT_T0,
                    );
                    _mm_prefetch(
                        b_pkt.wrapping_add(next + 64 * l).cast::<i8>(),
                        core::arch::x86_64::_MM_HINT_T0,
                    );
                }
                let wp = wt_ptr.add(x) as *const __m512i;
                let w = _mm512_loadu_si512(wp);
                let w64 = _mm512_loadu_si512(wp.add(1));
                let a0w = crate::field::gf2_128::x86_64::ghash_mul_x4_split(a0, w, w64);
                let a1w = crate::field::gf2_128::x86_64::ghash_mul_x4_split(a1, w, w64);
                let a2w = crate::field::gf2_128::x86_64::ghash_mul_x4_split(a2, w, w64);
                let a3w = crate::field::gf2_128::x86_64::ghash_mul_x4_split(a3, w, w64);
                (a0w, a1w, a2w, a3w, b0, b1, b2, b3)
            }};
        }

        let mut x_lo = 0;
        while x_lo + 16 <= lo_size {
            let (a0w, a1w, a2w, a3w, b0, b1, b2, b3) = step8_fast!(x_lo);
            let (c0w, c1w, c2w, c3w, d0, d1, d2, d3) = step8_fast!(x_lo + 8);
            acc[0].mul_acc2(a1w, b1, c1w, d1);
            acc[1].mul_acc2(
                _mm512_xor_si512(a0w, a1w),
                _mm512_xor_si512(b0, b1),
                _mm512_xor_si512(c0w, c1w),
                _mm512_xor_si512(d0, d1),
            );
            acc[2].mul_acc2(a3w, b3, c3w, d3);
            acc[3].mul_acc2(
                _mm512_xor_si512(a2w, a3w),
                _mm512_xor_si512(b2, b3),
                _mm512_xor_si512(c2w, c3w),
                _mm512_xor_si512(d2, d3),
            );
            acc[4].mul_acc2(a2w, b2, c2w, d2);
            let e_aw = _mm512_xor_si512(a0w, a2w);
            let e_b = _mm512_xor_si512(b0, b2);
            let o_aw = _mm512_xor_si512(a1w, a3w);
            let o_b = _mm512_xor_si512(b1, b3);
            let e_cw = _mm512_xor_si512(c0w, c2w);
            let e_d = _mm512_xor_si512(d0, d2);
            let o_cw = _mm512_xor_si512(c1w, c3w);
            let o_d = _mm512_xor_si512(d1, d3);
            acc[5].mul_acc2(e_aw, e_b, e_cw, e_d);
            acc[6].mul_acc2(o_aw, o_b, o_cw, o_d);
            acc[7].mul_acc2(
                _mm512_xor_si512(e_aw, o_aw),
                _mm512_xor_si512(e_b, o_b),
                _mm512_xor_si512(e_cw, o_cw),
                _mm512_xor_si512(e_d, o_d),
            );
            x_lo += 16;
        }

        if NT_OUT {
            _mm_sfence();
        }
        let lo4 = crate::field::gf2_128::x86_64::f128x4_extract(
            WideGhashX4::fold4_and_reduce(acc[0], acc[1], acc[2], acc[3]),
        );
        let hi4 = crate::field::gf2_128::x86_64::f128x4_extract(
            WideGhashX4::fold4_and_reduce(acc[4], acc[5], acc[6], acc[7]),
        );
        [
            lo4[0], lo4[1], lo4[2], lo4[3], hi4[0], hi4[1], hi4[2], hi4[3],
        ]
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[cfg_attr(
    all(
        target_feature = "avx512bw",
        target_feature = "avx512vbmi",
        target_feature = "gfni"
    ),
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn fold2_from_packed_lookahead_x86_avx512(
    table_data: *const F128,
    mats: Option<&[u64; 128]>,
    a_pkt: *const u8,
    b_pkt: *const u8,
    out_base: usize,
    a_out: &mut [F128],
    b_out: &mut [F128],
    rho1: F128,
    rho2: F128,
    eq_lo: &[F128],
    pair_in_block_mask: usize,
    useful_pairs_inclusive: usize,
    nt_out: bool,
    cfold: Option<&CFoldMats>,
    wtab: Option<&[F128]>,
    c4_lm: bool,
    out_lm: bool,
) -> [F128; 8] {
    #[cfg(all(target_feature = "avx512vbmi", target_feature = "gfni"))]
    if fold2_packed_c4_lm_wtab_route_ok(
        mats.is_some(),
        c4_lm,
        eq_lo.len(),
        cfold.is_some(),
        wtab.is_some(),
    ) && let (Some(c), Some(wt)) = (cfold, wtab)
    {
        return unsafe {
            match (nt_out, out_lm) {
                (true, false) => fold2_from_packed_lookahead_c4_lm_wtab_x86::<true, false>(
                    a_pkt,
                    b_pkt,
                    out_base,
                    a_out,
                    b_out,
                    eq_lo.len(),
                    c,
                    wt,
                ),
                (false, false) => fold2_from_packed_lookahead_c4_lm_wtab_x86::<false, false>(
                    a_pkt,
                    b_pkt,
                    out_base,
                    a_out,
                    b_out,
                    eq_lo.len(),
                    c,
                    wt,
                ),
                (true, true) => fold2_from_packed_lookahead_c4_lm_wtab_x86::<true, true>(
                    a_pkt,
                    b_pkt,
                    out_base,
                    a_out,
                    b_out,
                    eq_lo.len(),
                    c,
                    wt,
                ),
                (false, true) => fold2_from_packed_lookahead_c4_lm_wtab_x86::<false, true>(
                    a_pkt,
                    b_pkt,
                    out_base,
                    a_out,
                    b_out,
                    eq_lo.len(),
                    c,
                    wt,
                ),
            }
        };
    }
    unsafe {
        fold2_from_packed_lookahead_general_x86_avx512(
            table_data,
            mats,
            a_pkt,
            b_pkt,
            out_base,
            a_out,
            b_out,
            rho1,
            rho2,
            eq_lo,
            pair_in_block_mask,
            useful_pairs_inclusive,
            nt_out,
            cfold,
            wtab,
            c4_lm,
            out_lm,
        )
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[cfg_attr(
    all(
        target_feature = "avx512bw",
        target_feature = "avx512vbmi",
        target_feature = "gfni"
    ),
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
unsafe fn fold2_from_packed_lookahead_general_x86_avx512(
    table_data: *const F128,
    mats: Option<&[u64; 128]>,
    a_pkt: *const u8,
    b_pkt: *const u8,
    out_base: usize,
    a_out: &mut [F128],
    b_out: &mut [F128],
    rho1: F128,
    rho2: F128,
    eq_lo: &[F128],
    pair_in_block_mask: usize,
    useful_pairs_inclusive: usize,
    nt_out: bool,
    cfold: Option<&CFoldMats>,
    wtab: Option<&[F128]>,
    c4_lm: bool,
    out_lm: bool,
) -> [F128; 8] {
    use crate::field::gf2_128::x86_64::ghash_mul_x4;
    use core::arch::x86_64::*;

    let lo_size = eq_lo.len();
    debug_assert!(!out_lm || lo_size.is_multiple_of(8));
    debug_assert_eq!(a_out.len(), 2 * lo_size);
    debug_assert_eq!(b_out.len(), 2 * lo_size);
    debug_assert!(lo_size.is_multiple_of(2));

    #[inline(always)]
    unsafe fn fold_regs(
        lo: __m512i,
        hi: __m512i,
        r: __m512i,
        even_idx: __m512i,
        odd_idx: __m512i,
    ) -> __m512i {
        use crate::field::gf2_128::x86_64::ghash_mul_x4;
        use core::arch::x86_64::*;
        unsafe {
            let even = _mm512_permutex2var_epi64(lo, even_idx, hi);
            let odd = _mm512_permutex2var_epi64(lo, odd_idx, hi);
            _mm512_xor_si512(even, ghash_mul_x4(r, _mm512_xor_si512(even, odd)))
        }
    }

    #[inline(always)]
    unsafe fn fold16_to_4(
        src: *const F128,
        ra: __m512i,
        rb: __m512i,
        even_idx: __m512i,
        odd_idx: __m512i,
    ) -> __m512i {
        use core::arch::x86_64::*;
        unsafe {
            let i0 = _mm512_loadu_si512(src.cast::<__m512i>());
            let i1 = _mm512_loadu_si512(src.add(4).cast::<__m512i>());
            let i2 = _mm512_loadu_si512(src.add(8).cast::<__m512i>());
            let i3 = _mm512_loadu_si512(src.add(12).cast::<__m512i>());
            let t0 = fold_regs(i0, i1, ra, even_idx, odd_idx);
            let t1 = fold_regs(i2, i3, ra, even_idx, odd_idx);
            fold_regs(t0, t1, rb, even_idx, odd_idx)
        }
    }

    #[inline(always)]
    unsafe fn transpose4(o0: __m512i, o1: __m512i, o2: __m512i, o3: __m512i) -> [__m512i; 4] {
        use core::arch::x86_64::*;
        unsafe {
            let q0 = _mm512_shuffle_i64x2::<0x44>(o0, o1);
            let q1 = _mm512_shuffle_i64x2::<0xEE>(o0, o1);
            let q2 = _mm512_shuffle_i64x2::<0x44>(o2, o3);
            let q3 = _mm512_shuffle_i64x2::<0xEE>(o2, o3);
            [
                _mm512_shuffle_i64x2::<0x88>(q0, q2),
                _mm512_shuffle_i64x2::<0xDD>(q0, q2),
                _mm512_shuffle_i64x2::<0x88>(q1, q3),
                _mm512_shuffle_i64x2::<0xDD>(q1, q3),
            ]
        }
    }

    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    unsafe fn group_from_packed(
        table_data: *const F128,
        a_pkt: *const u8,
        b_pkt: *const u8,
        x0: usize,
        r1: __m512i,
        r2: __m512i,
        even_idx: __m512i,
        odd_idx: __m512i,
        pair_in_block_mask: usize,
        useful_pairs_inclusive: usize,
        cache: Option<(&[F128; 64], &[F128; 64], usize)>,
    ) -> (__m512i, __m512i) {
        use core::arch::x86_64::*;
        unsafe {
            let mut ae = [F128::ZERO; 8];
            let mut ao = [F128::ZERO; 8];
            let mut be = [F128::ZERO; 8];
            let mut bo = [F128::ZERO; 8];
            for p in 0..8 {
                let pair = 2 * x0 + p;
                if (pair & pair_in_block_mask) >= useful_pairs_inclusive {
                    continue;
                }
                let r0 = 2 * pair;
                let folded = if let Some((fa, fb, cache_base)) = cache {
                    let i = r0 - cache_base;
                    [fa[i], fa[i + 1], fb[i], fb[i + 1]]
                } else {
                    fold_round2_pair_x86_unchecked_8(
                        table_data,
                        a_pkt.add(r0 * 8),
                        a_pkt.add((r0 + 1) * 8),
                        b_pkt.add(r0 * 8),
                        b_pkt.add((r0 + 1) * 8),
                    )
                };
                ae[p] = folded[0];
                ao[p] = folded[1];
                be[p] = folded[2];
                bo[p] = folded[3];
            }
            let ae_lo = f128x4_loadu(ae.as_ptr());
            let ao_lo = f128x4_loadu(ao.as_ptr());
            let ae_hi = f128x4_loadu(ae.as_ptr().add(4));
            let ao_hi = f128x4_loadu(ao.as_ptr().add(4));
            let ta_lo = _mm512_xor_si512(ae_lo, ghash_mul_x4(r1, _mm512_xor_si512(ae_lo, ao_lo)));
            let ta_hi = _mm512_xor_si512(ae_hi, ghash_mul_x4(r1, _mm512_xor_si512(ae_hi, ao_hi)));
            let be_lo = f128x4_loadu(be.as_ptr());
            let bo_lo = f128x4_loadu(bo.as_ptr());
            let be_hi = f128x4_loadu(be.as_ptr().add(4));
            let bo_hi = f128x4_loadu(bo.as_ptr().add(4));
            let tb_lo = _mm512_xor_si512(be_lo, ghash_mul_x4(r1, _mm512_xor_si512(be_lo, bo_lo)));
            let tb_hi = _mm512_xor_si512(be_hi, ghash_mul_x4(r1, _mm512_xor_si512(be_hi, bo_hi)));
            (
                fold_regs(ta_lo, ta_hi, r2, even_idx, odd_idx),
                fold_regs(tb_lo, tb_hi, r2, even_idx, odd_idx),
            )
        }
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    unsafe fn groups_general(
        table_data: *const F128,
        a_pkt: *const u8,
        b_pkt: *const u8,
        xg: usize,
        r1: __m512i,
        r2: __m512i,
        even_idx: __m512i,
        odd_idx: __m512i,
        pair_in_block_mask: usize,
        useful_pairs_inclusive: usize,
        cache: Option<(&[F128; 64], &[F128; 64], usize)>,
    ) -> [__m512i; 8] {
        unsafe {
            let (oa0, ob0) = group_from_packed(
                table_data,
                a_pkt,
                b_pkt,
                xg,
                r1,
                r2,
                even_idx,
                odd_idx,
                pair_in_block_mask,
                useful_pairs_inclusive,
                cache,
            );
            let (oa1, ob1) = group_from_packed(
                table_data,
                a_pkt,
                b_pkt,
                xg + 4,
                r1,
                r2,
                even_idx,
                odd_idx,
                pair_in_block_mask,
                useful_pairs_inclusive,
                cache,
            );
            let (oa2, ob2) = group_from_packed(
                table_data,
                a_pkt,
                b_pkt,
                xg + 8,
                r1,
                r2,
                even_idx,
                odd_idx,
                pair_in_block_mask,
                useful_pairs_inclusive,
                cache,
            );
            let (oa3, ob3) = group_from_packed(
                table_data,
                a_pkt,
                b_pkt,
                xg + 12,
                r1,
                r2,
                even_idx,
                odd_idx,
                pair_in_block_mask,
                useful_pairs_inclusive,
                cache,
            );
            [oa0, ob0, oa1, ob1, oa2, ob2, oa3, ob3]
        }
    }

    unsafe {
        let r1 = _mm512_broadcast_i32x4(_mm_set_epi64x(rho1.hi as i64, rho1.lo as i64));
        let r2 = _mm512_broadcast_i32x4(_mm_set_epi64x(rho2.hi as i64, rho2.lo as i64));
        let rho12 = rho1 * rho2;
        let r12 = _mm512_broadcast_i32x4(_mm_set_epi64x(rho12.hi as i64, rho12.lo as i64));
        let defer = zc_fold_defer_enabled();
        let even_idx = _mm512_set_epi64(13, 12, 9, 8, 5, 4, 1, 0);
        let odd_idx = _mm512_set_epi64(15, 14, 11, 10, 7, 6, 3, 2);
        let mut acc = [WideGhashX4::zero(); 8];
        let wsplit = zc_wsplit_enabled();
        let mut tail = [F256Unreduced::ZERO; 8];
        let mut x_lo = 0;

        let use_batch = cfg!(all(target_feature = "avx512vbmi", target_feature = "gfni"))
            && (mats.is_some() || (cfold.is_some() && zc_regfold_enabled()));
        let use_c4 = use_batch && cfold.is_some() && zc_regfold_enabled();
        #[cfg(all(target_feature = "avx512vbmi", target_feature = "gfni"))]
        let c4_bcast = use_c4 && zc_r34_bcast_enabled();
        #[cfg(all(target_feature = "avx512vbmi", target_feature = "gfni"))]
        let c4_lm_on = c4_bcast && c4_lm;
        #[cfg(not(all(target_feature = "avx512vbmi", target_feature = "gfni")))]
        let c4_lm_on = {
            let _ = c4_lm;
            false
        };
        let pf_tiles = if zc_pkt_pf_far_enabled() {
            ZC_PKT_PF_TILES
        } else {
            1
        };
        let pf_on = zc_pkt_pf_enabled();
        let pf_spread = zc_pkt_pf_spread_enabled();
        let mut fa_store = core::mem::MaybeUninit::<FoldCache>::uninit();
        let mut fb_store = core::mem::MaybeUninit::<FoldCache>::uninit();
        let fa = &mut (*fa_store.as_mut_ptr()).0;
        let fb = &mut (*fb_store.as_mut_ptr()).0;

        macro_rules! step8_packed {
            ($x_expr:expr) => {{
                let x = $x_expr;
                let ol = 2 * x; // local output index of group 0
                let xg = out_base + ol;
                let cache = if use_batch {
                    #[cfg(all(target_feature = "avx512vbmi", target_feature = "gfni"))]
                    {
                        let dead = 0u8;
                        let _ = (pair_in_block_mask, useful_pairs_inclusive);
                        if use_c4 {
                            let c = cfold.unwrap();
                            if c4_lm_on {
                                gfni_fold64_rows_masked_c4_bcast_lm(
                                    a_pkt.add(4 * xg * 8),
                                    c,
                                    fa.as_mut_ptr(),
                                    dead,
                                );
                                gfni_fold64_rows_masked_c4_bcast_lm(
                                    b_pkt.add(4 * xg * 8),
                                    c,
                                    fb.as_mut_ptr(),
                                    dead,
                                );
                            } else if c4_bcast {
                                gfni_fold64_rows_masked_c4_bcast(
                                    a_pkt.add(4 * xg * 8),
                                    c,
                                    fa.as_mut_ptr(),
                                    dead,
                                );
                                gfni_fold64_rows_masked_c4_bcast(
                                    b_pkt.add(4 * xg * 8),
                                    c,
                                    fb.as_mut_ptr(),
                                    dead,
                                );
                            } else {
                                gfni_fold64_rows_masked_c4(
                                    a_pkt.add(4 * xg * 8),
                                    c,
                                    fa.as_mut_ptr(),
                                    dead,
                                );
                                gfni_fold64_rows_masked_c4(
                                    b_pkt.add(4 * xg * 8),
                                    c,
                                    fb.as_mut_ptr(),
                                    dead,
                                );
                            }
                        } else {
                            let m = mats.unwrap();
                            gfni_fold64_rows_masked(
                                a_pkt.add(4 * xg * 8),
                                m,
                                fa.as_mut_ptr(),
                                dead,
                            );
                            gfni_fold64_rows_masked(
                                b_pkt.add(4 * xg * 8),
                                m,
                                fb.as_mut_ptr(),
                                dead,
                            );
                        }
                        if pf_on {
                            let next = (4 * xg + 64 * pf_tiles) * 8;
                            let hi = if pf_spread { 2 } else { 8 };
                            for l in 0..hi {
                                _mm_prefetch(
                                    a_pkt.wrapping_add(next + 64 * l).cast::<i8>(),
                                    core::arch::x86_64::_MM_HINT_T0,
                                );
                                _mm_prefetch(
                                    b_pkt.wrapping_add(next + 64 * l).cast::<i8>(),
                                    core::arch::x86_64::_MM_HINT_T0,
                                );
                            }
                        }
                    }
                    Some((&*fa, &*fb, 4 * xg))
                } else {
                    None
                };
                let cache = cache.map(|(a, b, base)| (&*a, &*b, base));
                let (oa0, ob0, oa1, ob1, oa2, ob2, oa3, ob3) = if use_c4 {
                    let ap = fa.as_ptr();
                    let bp2 = fb.as_ptr();
                    (
                        _mm512_loadu_si512(ap.cast::<__m512i>()),
                        _mm512_loadu_si512(bp2.cast::<__m512i>()),
                        _mm512_loadu_si512(ap.add(4).cast::<__m512i>()),
                        _mm512_loadu_si512(bp2.add(4).cast::<__m512i>()),
                        _mm512_loadu_si512(ap.add(8).cast::<__m512i>()),
                        _mm512_loadu_si512(bp2.add(8).cast::<__m512i>()),
                        _mm512_loadu_si512(ap.add(12).cast::<__m512i>()),
                        _mm512_loadu_si512(bp2.add(12).cast::<__m512i>()),
                    )
                } else if let Some((fa, fb, cache_base)) = cache.filter(|_| zc_regfold_enabled()) {
                    debug_assert_eq!(cache_base, 4 * xg);
                    let _ = cache_base;
                    let ap = fa.as_ptr();
                    let bp2 = fb.as_ptr();
                    if defer {
                        (
                            fold16_to_4_deferred(ap, r1, r2, r12),
                            fold16_to_4_deferred(bp2, r1, r2, r12),
                            fold16_to_4_deferred(ap.add(16), r1, r2, r12),
                            fold16_to_4_deferred(bp2.add(16), r1, r2, r12),
                            fold16_to_4_deferred(ap.add(32), r1, r2, r12),
                            fold16_to_4_deferred(bp2.add(32), r1, r2, r12),
                            fold16_to_4_deferred(ap.add(48), r1, r2, r12),
                            fold16_to_4_deferred(bp2.add(48), r1, r2, r12),
                        )
                    } else {
                        (
                            fold16_to_4(ap, r1, r2, even_idx, odd_idx),
                            fold16_to_4(bp2, r1, r2, even_idx, odd_idx),
                            fold16_to_4(ap.add(16), r1, r2, even_idx, odd_idx),
                            fold16_to_4(bp2.add(16), r1, r2, even_idx, odd_idx),
                            fold16_to_4(ap.add(32), r1, r2, even_idx, odd_idx),
                            fold16_to_4(bp2.add(32), r1, r2, even_idx, odd_idx),
                            fold16_to_4(ap.add(48), r1, r2, even_idx, odd_idx),
                            fold16_to_4(bp2.add(48), r1, r2, even_idx, odd_idx),
                        )
                    }
                } else {
                    let g = groups_general(
                        table_data,
                        a_pkt,
                        b_pkt,
                        xg,
                        r1,
                        r2,
                        even_idx,
                        odd_idx,
                        pair_in_block_mask,
                        useful_pairs_inclusive,
                        cache,
                    );
                    (g[0], g[1], g[2], g[3], g[4], g[5], g[6], g[7])
                };
                if use_batch && pf_on && pf_spread {
                    let next = (4 * xg + 64 * pf_tiles) * 8;
                    for l in 2..4 {
                        _mm_prefetch(
                            a_pkt.wrapping_add(next + 64 * l).cast::<i8>(),
                            core::arch::x86_64::_MM_HINT_T0,
                        );
                        _mm_prefetch(
                            b_pkt.wrapping_add(next + 64 * l).cast::<i8>(),
                            core::arch::x86_64::_MM_HINT_T0,
                        );
                    }
                }
                let ap = a_out.as_mut_ptr().add(ol);
                let bp = b_out.as_mut_ptr().add(ol);
                let (a0, a1, a2, a3, b0, b1, b2, b3) = if c4_lm_on || out_lm {
                    let (a0, a1, a2, a3, b0, b1, b2, b3) = if c4_lm_on {
                        (oa0, oa1, oa2, oa3, ob0, ob1, ob2, ob3)
                    } else {
                        let [a0, a1, a2, a3] = transpose4(oa0, oa1, oa2, oa3);
                        let [b0, b1, b2, b3] = transpose4(ob0, ob1, ob2, ob3);
                        (a0, a1, a2, a3, b0, b1, b2, b3)
                    };
                    let (s0, s1, s2, s3, t0, t1, t2, t3) = if out_lm {
                        (a0, a1, a2, a3, b0, b1, b2, b3)
                    } else {
                        let [s0, s1, s2, s3] = transpose4(a0, a1, a2, a3);
                        let [t0, t1, t2, t3] = transpose4(b0, b1, b2, b3);
                        (s0, s1, s2, s3, t0, t1, t2, t3)
                    };
                    if nt_out {
                        stream_tile_as_xmm16(ap, s0, s1, s2, s3);
                        stream_tile_as_xmm16(bp, t0, t1, t2, t3);
                    } else {
                        _mm512_storeu_si512(ap.cast::<__m512i>(), s0);
                        _mm512_storeu_si512(ap.add(4).cast::<__m512i>(), s1);
                        _mm512_storeu_si512(ap.add(8).cast::<__m512i>(), s2);
                        _mm512_storeu_si512(ap.add(12).cast::<__m512i>(), s3);
                        _mm512_storeu_si512(bp.cast::<__m512i>(), t0);
                        _mm512_storeu_si512(bp.add(4).cast::<__m512i>(), t1);
                        _mm512_storeu_si512(bp.add(8).cast::<__m512i>(), t2);
                        _mm512_storeu_si512(bp.add(12).cast::<__m512i>(), t3);
                    }
                    if use_batch && pf_on && pf_spread {
                        let next = (4 * xg + 64 * pf_tiles) * 8;
                        for l in 4..6 {
                            _mm_prefetch(
                                a_pkt.wrapping_add(next + 64 * l).cast::<i8>(),
                                core::arch::x86_64::_MM_HINT_T0,
                            );
                            _mm_prefetch(
                                b_pkt.wrapping_add(next + 64 * l).cast::<i8>(),
                                core::arch::x86_64::_MM_HINT_T0,
                            );
                        }
                    }
                    (a0, a1, a2, a3, b0, b1, b2, b3)
                } else {
                    if nt_out {
                        stream_tile_as_xmm16(ap, oa0, oa1, oa2, oa3);
                        stream_tile_as_xmm16(bp, ob0, ob1, ob2, ob3);
                    } else {
                        _mm512_storeu_si512(ap.cast::<__m512i>(), oa0);
                        _mm512_storeu_si512(ap.add(4).cast::<__m512i>(), oa1);
                        _mm512_storeu_si512(ap.add(8).cast::<__m512i>(), oa2);
                        _mm512_storeu_si512(ap.add(12).cast::<__m512i>(), oa3);
                        _mm512_storeu_si512(bp.cast::<__m512i>(), ob0);
                        _mm512_storeu_si512(bp.add(4).cast::<__m512i>(), ob1);
                        _mm512_storeu_si512(bp.add(8).cast::<__m512i>(), ob2);
                        _mm512_storeu_si512(bp.add(12).cast::<__m512i>(), ob3);
                    }
                    if use_batch && pf_on && pf_spread {
                        let next = (4 * xg + 64 * pf_tiles) * 8;
                        for l in 4..6 {
                            _mm_prefetch(
                                a_pkt.wrapping_add(next + 64 * l).cast::<i8>(),
                                core::arch::x86_64::_MM_HINT_T0,
                            );
                            _mm_prefetch(
                                b_pkt.wrapping_add(next + 64 * l).cast::<i8>(),
                                core::arch::x86_64::_MM_HINT_T0,
                            );
                        }
                    }
                    let [a0, a1, a2, a3] = transpose4(oa0, oa1, oa2, oa3);
                    let [b0, b1, b2, b3] = transpose4(ob0, ob1, ob2, ob3);
                    (a0, a1, a2, a3, b0, b1, b2, b3)
                };
                if use_batch && pf_on && pf_spread {
                    let next = (4 * xg + 64 * pf_tiles) * 8;
                    for l in 6..8 {
                        _mm_prefetch(
                            a_pkt.wrapping_add(next + 64 * l).cast::<i8>(),
                            core::arch::x86_64::_MM_HINT_T0,
                        );
                        _mm_prefetch(
                            b_pkt.wrapping_add(next + 64 * l).cast::<i8>(),
                            core::arch::x86_64::_MM_HINT_T0,
                        );
                    }
                }
                let (a0w, a1w, a2w, a3w) = if let Some(wt) = wtab {
                    let wp = wt.as_ptr().add(x) as *const __m512i;
                    let w = _mm512_loadu_si512(wp);
                    let w64 = _mm512_loadu_si512(wp.add(1));
                    (
                        crate::field::gf2_128::x86_64::ghash_mul_x4_split(a0, w, w64),
                        crate::field::gf2_128::x86_64::ghash_mul_x4_split(a1, w, w64),
                        crate::field::gf2_128::x86_64::ghash_mul_x4_split(a2, w, w64),
                        crate::field::gf2_128::x86_64::ghash_mul_x4_split(a3, w, w64),
                    )
                } else {
                    let e_lo = f128x4_loadu(eq_lo.as_ptr().add(x));
                    let e_hi = f128x4_loadu(eq_lo.as_ptr().add(x + 4));
                    let w = _mm512_permutex2var_epi64(e_lo, odd_idx, e_hi);
                    if wsplit {
                        let w64 = crate::field::gf2_128::x86_64::ghash_shift64_x4(w);
                        (
                            crate::field::gf2_128::x86_64::ghash_mul_x4_split(a0, w, w64),
                            crate::field::gf2_128::x86_64::ghash_mul_x4_split(a1, w, w64),
                            crate::field::gf2_128::x86_64::ghash_mul_x4_split(a2, w, w64),
                            crate::field::gf2_128::x86_64::ghash_mul_x4_split(a3, w, w64),
                        )
                    } else {
                        (
                            ghash_mul_x4(w, a0),
                            ghash_mul_x4(w, a1),
                            ghash_mul_x4(w, a2),
                            ghash_mul_x4(w, a3),
                        )
                    }
                };
                (a0w, a1w, a2w, a3w, b0, b1, b2, b3)
            }};
        }

        while x_lo + 16 <= lo_size {
            let (a0w, a1w, a2w, a3w, b0, b1, b2, b3) = step8_packed!(x_lo);
            let (c0w, c1w, c2w, c3w, d0, d1, d2, d3) = step8_packed!(x_lo + 8);
            acc[0].mul_acc2(a1w, b1, c1w, d1);
            acc[1].mul_acc2(
                _mm512_xor_si512(a0w, a1w),
                _mm512_xor_si512(b0, b1),
                _mm512_xor_si512(c0w, c1w),
                _mm512_xor_si512(d0, d1),
            );
            acc[2].mul_acc2(a3w, b3, c3w, d3);
            acc[3].mul_acc2(
                _mm512_xor_si512(a2w, a3w),
                _mm512_xor_si512(b2, b3),
                _mm512_xor_si512(c2w, c3w),
                _mm512_xor_si512(d2, d3),
            );
            acc[4].mul_acc2(a2w, b2, c2w, d2);
            let e_aw = _mm512_xor_si512(a0w, a2w);
            let e_b = _mm512_xor_si512(b0, b2);
            let o_aw = _mm512_xor_si512(a1w, a3w);
            let o_b = _mm512_xor_si512(b1, b3);
            let e_cw = _mm512_xor_si512(c0w, c2w);
            let e_d = _mm512_xor_si512(d0, d2);
            let o_cw = _mm512_xor_si512(c1w, c3w);
            let o_d = _mm512_xor_si512(d1, d3);
            acc[5].mul_acc2(e_aw, e_b, e_cw, e_d);
            acc[6].mul_acc2(o_aw, o_b, o_cw, o_d);
            acc[7].mul_acc2(
                _mm512_xor_si512(e_aw, o_aw),
                _mm512_xor_si512(e_b, o_b),
                _mm512_xor_si512(e_cw, o_cw),
                _mm512_xor_si512(e_d, o_d),
            );
            x_lo += 16;
        }

        while x_lo + 8 <= lo_size {
            let (a0w, a1w, a2w, a3w, b0, b1, b2, b3) = step8_packed!(x_lo);
            acc[0].mul_acc(a1w, b1);
            acc[1].mul_acc(_mm512_xor_si512(a0w, a1w), _mm512_xor_si512(b0, b1));
            acc[2].mul_acc(a3w, b3);
            acc[3].mul_acc(_mm512_xor_si512(a2w, a3w), _mm512_xor_si512(b2, b3));
            acc[4].mul_acc(a2w, b2);
            let e_aw = _mm512_xor_si512(a0w, a2w);
            let e_b = _mm512_xor_si512(b0, b2);
            let o_aw = _mm512_xor_si512(a1w, a3w);
            let o_b = _mm512_xor_si512(b1, b3);
            acc[5].mul_acc(e_aw, e_b);
            acc[6].mul_acc(o_aw, o_b);
            acc[7].mul_acc(_mm512_xor_si512(e_aw, o_aw), _mm512_xor_si512(e_b, o_b));
            x_lo += 8;
        }

        while x_lo + 2 <= lo_size {
            let ol = 2 * x_lo;
            let (oa, ob) = group_from_packed(
                table_data,
                a_pkt,
                b_pkt,
                out_base + ol,
                r1,
                r2,
                even_idx,
                odd_idx,
                pair_in_block_mask,
                useful_pairs_inclusive,
                None,
            );
            _mm512_storeu_si512(a_out.as_mut_ptr().add(ol).cast::<__m512i>(), oa);
            _mm512_storeu_si512(b_out.as_mut_ptr().add(ol).cast::<__m512i>(), ob);
            let (a0, a1, a2, a3) = (a_out[ol], a_out[ol + 1], a_out[ol + 2], a_out[ol + 3]);
            let (b0, b1, b2, b3) = (b_out[ol], b_out[ol + 1], b_out[ol + 2], b_out[ol + 3]);
            let wt = eq_lo[x_lo + 1];
            let (a0w, a1w, a2w, a3w) = (wt * a0, wt * a1, wt * a2, wt * a3);
            tail[0] ^= a1w.mul_unreduced(b1);
            tail[1] ^= (a0w + a1w).mul_unreduced(b0 + b1);
            tail[2] ^= a3w.mul_unreduced(b3);
            tail[3] ^= (a2w + a3w).mul_unreduced(b2 + b3);
            tail[4] ^= a2w.mul_unreduced(b2);
            let (e_aw, e_b) = (a0w + a2w, b0 + b2);
            let (o_aw, o_b) = (a1w + a3w, b1 + b3);
            tail[5] ^= e_aw.mul_unreduced(e_b);
            tail[6] ^= o_aw.mul_unreduced(o_b);
            tail[7] ^= (e_aw + o_aw).mul_unreduced(e_b + o_b);
            x_lo += 2;
        }

        if nt_out {
            _mm_sfence();
        }
        let mut out = [F128::ZERO; 8];
        for i in 0..8 {
            tail[i] ^= acc[i].fold();
            out[i] = tail[i].reduce();
        }
        out
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[inline]
pub(crate) fn build_row_fold_mats(data: &[F128]) -> [u64; 128] {
    debug_assert_eq!(data.len(), 8 * 256);
    let cols: [F128; 64] = std::array::from_fn(|i| {
        let byte = i / 8;
        let bit = i % 8;
        data[byte * 256 + (1 << bit)]
    });
    build_row_fold_mats_from_cols(&cols)
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[inline]
pub(crate) fn build_row_fold_mats_from_cols(cols: &[F128]) -> [u64; 128] {
    #[cfg(target_feature = "avx512bw")]
    {
        #[inline]
        #[target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")]
        unsafe fn inner(cols: &[F128]) -> [u64; 128] {
            debug_assert_eq!(cols.len(), 64);
            let mut mats = [0u64; 128];
            for j in 0..8 {
                let basis = &cols[j * 8..j * 8 + 8];
                unsafe {
                    crate::bits::transpose_8_f128_to_16_mats_swapped_gfni(
                        basis,
                        &mut mats[j * 16..j * 16 + 16],
                    );
                }
            }
            mats
        }
        return unsafe { inner(cols) };
    }
    #[cfg(not(target_feature = "avx512bw"))]
    {
        debug_assert_eq!(cols.len(), 64);
        let mut mats = [0u64; 128];
        for j in 0..8 {
            let basis = &cols[j * 8..j * 8 + 8];
            let lo_lanes: [u64; 8] = std::array::from_fn(|b| basis[b].lo);
            let hi_lanes: [u64; 8] = std::array::from_fn(|b| basis[b].hi);
            let mut lo_bytes = [0u8; 64];
            let mut hi_bytes = [0u8; 64];
            crate::bits::transpose_8_u64s_to_64_bytes(&lo_lanes, &mut lo_bytes);
            crate::bits::transpose_8_u64s_to_64_bytes(&hi_lanes, &mut hi_bytes);
            for c in 0..8 {
                let lo: [u8; 8] = lo_bytes[c * 8..c * 8 + 8].try_into().unwrap();
                let hi: [u8; 8] = hi_bytes[c * 8..c * 8 + 8].try_into().unwrap();
                mats[j * 16 + c] = u64::from_le_bytes(lo).swap_bytes();
                mats[j * 16 + c + 8] = u64::from_le_bytes(hi).swap_bytes();
            }
        }
        mats
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) unsafe fn gfni_fold64_rows(rows: *const u8, mats: &[u64; 128], out: *mut F128) {
    use core::arch::x86_64::*;
    unsafe {
        let mut z = [_mm512_setzero_si512(); 8];
        for (i, slot) in z.iter_mut().enumerate() {
            *slot = _mm512_loadu_si512(rows.add(64 * i) as *const __m512i);
        }
        gfni_fold64_regs(z, mats, out);
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[inline(never)]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
pub(crate) unsafe fn gfni_fold64_two_maps<const ADD: bool>(
    rows0: *const u8,
    mats0: &[u64; 128],
    rows1: *const u8,
    mats1: &[u64; 128],
    out: *mut F128,
    add: *const F128,
) {
    use core::arch::x86_64::*;
    unsafe {
        #[rustfmt::skip]
        const BT: [i8; 64] = [
            0, 8, 16, 24, 32, 40, 48, 56, 1, 9, 17, 25, 33, 41, 49, 57,
            2, 10, 18, 26, 34, 42, 50, 58, 3, 11, 19, 27, 35, 43, 51, 59,
            4, 12, 20, 28, 36, 44, 52, 60, 5, 13, 21, 29, 37, 45, 53, 61,
            6, 14, 22, 30, 38, 46, 54, 62, 7, 15, 23, 31, 39, 47, 55, 63,
        ];
        let bt = _mm512_loadu_si512(BT.as_ptr() as *const __m512i);
        let s2_lo = _mm512_setr_epi64(0, 1, 8, 9, 2, 3, 10, 11);
        let s2_hi = _mm512_setr_epi64(4, 5, 12, 13, 6, 7, 14, 15);
        let s3_lo = _mm512_setr_epi64(0, 1, 2, 3, 8, 9, 10, 11);
        let s3_hi = _mm512_setr_epi64(4, 5, 6, 7, 12, 13, 14, 15);
        let qword_transpose = |t: [__m512i; 8]| -> [__m512i; 8] {
            let e01 = _mm512_unpacklo_epi64(t[0], t[1]);
            let o01 = _mm512_unpackhi_epi64(t[0], t[1]);
            let e23 = _mm512_unpacklo_epi64(t[2], t[3]);
            let o23 = _mm512_unpackhi_epi64(t[2], t[3]);
            let e45 = _mm512_unpacklo_epi64(t[4], t[5]);
            let o45 = _mm512_unpackhi_epi64(t[4], t[5]);
            let e67 = _mm512_unpacklo_epi64(t[6], t[7]);
            let o67 = _mm512_unpackhi_epi64(t[6], t[7]);
            let h02_a = _mm512_permutex2var_epi64(e01, s2_lo, e23);
            let h46_a = _mm512_permutex2var_epi64(e01, s2_hi, e23);
            let h13_a = _mm512_permutex2var_epi64(o01, s2_lo, o23);
            let h57_a = _mm512_permutex2var_epi64(o01, s2_hi, o23);
            let h02_b = _mm512_permutex2var_epi64(e45, s2_lo, e67);
            let h46_b = _mm512_permutex2var_epi64(e45, s2_hi, e67);
            let h13_b = _mm512_permutex2var_epi64(o45, s2_lo, o67);
            let h57_b = _mm512_permutex2var_epi64(o45, s2_hi, o67);
            [
                _mm512_permutex2var_epi64(h02_a, s3_lo, h02_b),
                _mm512_permutex2var_epi64(h13_a, s3_lo, h13_b),
                _mm512_permutex2var_epi64(h02_a, s3_hi, h02_b),
                _mm512_permutex2var_epi64(h13_a, s3_hi, h13_b),
                _mm512_permutex2var_epi64(h46_a, s3_lo, h46_b),
                _mm512_permutex2var_epi64(h57_a, s3_lo, h57_b),
                _mm512_permutex2var_epi64(h46_a, s3_hi, h46_b),
                _mm512_permutex2var_epi64(h57_a, s3_hi, h57_b),
            ]
        };
        let input_planes = |rows: *const u8| -> [__m512i; 8] {
            let z: [__m512i; 8] =
                core::array::from_fn(|i| _mm512_loadu_si512(rows.add(64 * i) as *const __m512i));
            let t = z.map(|v| _mm512_permutexvar_epi8(bt, v));
            qword_transpose(t)
        };
        let map_plane = |p: &[__m512i; 8], mats: &[u64; 128], k: usize| {
            let g = |j: usize| {
                _mm512_gf2p8affine_epi64_epi8::<0>(p[j], _mm512_set1_epi64(mats[j * 16 + k] as i64))
            };
            let v1 = _mm512_ternarylogic_epi64::<0x96>(g(0), g(1), g(2));
            let v2 = _mm512_ternarylogic_epi64::<0x96>(g(3), g(4), g(5));
            let v3 = _mm512_ternarylogic_epi64::<0x96>(g(6), g(7), v1);
            _mm512_xor_si512(v2, v3)
        };
        let p0 = input_planes(rows0);
        let p1 = input_planes(rows1);
        let map_pair = |k: usize| {
            _mm512_xor_si512(map_plane(&p0, mats0, k), map_plane(&p1, mats1, k))
        };
        let lo_half = qword_transpose([
            map_pair(0),
            map_pair(1),
            map_pair(2),
            map_pair(3),
            map_pair(4),
            map_pair(5),
            map_pair(6),
            map_pair(7),
        ])
        .map(|v| _mm512_permutexvar_epi8(bt, v));
        let hi_half = qword_transpose([
            map_pair(8),
            map_pair(9),
            map_pair(10),
            map_pair(11),
            map_pair(12),
            map_pair(13),
            map_pair(14),
            map_pair(15),
        ]);
        let il_lo = _mm512_setr_epi64(0, 8, 1, 9, 2, 10, 3, 11);
        let il_hi = _mm512_setr_epi64(4, 12, 5, 13, 6, 14, 7, 15);
        for i in 0..8 {
            let lo = lo_half[i];
            let hi = _mm512_permutexvar_epi8(bt, hi_half[i]);
            let mut v0 = _mm512_permutex2var_epi64(lo, il_lo, hi);
            let mut v1 = _mm512_permutex2var_epi64(lo, il_hi, hi);
            if ADD {
                v0 = _mm512_xor_si512(v0, _mm512_loadu_si512(add.add(8 * i) as *const __m512i));
                v1 = _mm512_xor_si512(v1, _mm512_loadu_si512(add.add(8 * i + 4) as *const __m512i));
            }
            let out_ptr = out.add(8 * i) as *mut __m512i;
            _mm512_storeu_si512(out_ptr, v0);
            _mm512_storeu_si512(out_ptr.add(1), v1);
        }
    }
}


#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
pub(crate) unsafe fn gfni_fold64_two_maps_to_mats(
    rows0: *const u8,
    mats0: &[u64; 128],
    rows1: *const u8,
    mats1: &[u64; 128],
    out: &mut [u64; 128],
) {
    use core::arch::x86_64::*;

    unsafe {
        #[rustfmt::skip]
        const BT: [i8; 64] = [
            0, 8, 16, 24, 32, 40, 48, 56, 1, 9, 17, 25, 33, 41, 49, 57,
            2, 10, 18, 26, 34, 42, 50, 58, 3, 11, 19, 27, 35, 43, 51, 59,
            4, 12, 20, 28, 36, 44, 52, 60, 5, 13, 21, 29, 37, 45, 53, 61,
            6, 14, 22, 30, 38, 46, 54, 62, 7, 15, 23, 31, 39, 47, 55, 63,
        ];
        let bt = _mm512_loadu_si512(BT.as_ptr().cast::<__m512i>());
        let s2_lo = _mm512_setr_epi64(0, 1, 8, 9, 2, 3, 10, 11);
        let s2_hi = _mm512_setr_epi64(4, 5, 12, 13, 6, 7, 14, 15);
        let s3_lo = _mm512_setr_epi64(0, 1, 2, 3, 8, 9, 10, 11);
        let s3_hi = _mm512_setr_epi64(4, 5, 6, 7, 12, 13, 14, 15);
        let qword_transpose = |t: [__m512i; 8]| -> [__m512i; 8] {
            let e01 = _mm512_unpacklo_epi64(t[0], t[1]);
            let o01 = _mm512_unpackhi_epi64(t[0], t[1]);
            let e23 = _mm512_unpacklo_epi64(t[2], t[3]);
            let o23 = _mm512_unpackhi_epi64(t[2], t[3]);
            let e45 = _mm512_unpacklo_epi64(t[4], t[5]);
            let o45 = _mm512_unpackhi_epi64(t[4], t[5]);
            let e67 = _mm512_unpacklo_epi64(t[6], t[7]);
            let o67 = _mm512_unpackhi_epi64(t[6], t[7]);
            let h02_a = _mm512_permutex2var_epi64(e01, s2_lo, e23);
            let h46_a = _mm512_permutex2var_epi64(e01, s2_hi, e23);
            let h13_a = _mm512_permutex2var_epi64(o01, s2_lo, o23);
            let h57_a = _mm512_permutex2var_epi64(o01, s2_hi, o23);
            let h02_b = _mm512_permutex2var_epi64(e45, s2_lo, e67);
            let h46_b = _mm512_permutex2var_epi64(e45, s2_hi, e67);
            let h13_b = _mm512_permutex2var_epi64(o45, s2_lo, o67);
            let h57_b = _mm512_permutex2var_epi64(o45, s2_hi, o67);
            [
                _mm512_permutex2var_epi64(h02_a, s3_lo, h02_b),
                _mm512_permutex2var_epi64(h13_a, s3_lo, h13_b),
                _mm512_permutex2var_epi64(h02_a, s3_hi, h02_b),
                _mm512_permutex2var_epi64(h13_a, s3_hi, h13_b),
                _mm512_permutex2var_epi64(h46_a, s3_lo, h46_b),
                _mm512_permutex2var_epi64(h57_a, s3_lo, h57_b),
                _mm512_permutex2var_epi64(h46_a, s3_hi, h46_b),
                _mm512_permutex2var_epi64(h57_a, s3_hi, h57_b),
            ]
        };
        let input_planes = |rows: *const u8| -> [__m512i; 8] {
            let z: [__m512i; 8] =
                core::array::from_fn(|i| _mm512_loadu_si512(rows.add(64 * i).cast()));
            let t = z.map(|v| _mm512_permutexvar_epi8(bt, v));
            qword_transpose(t)
        };
        let map_plane = |p: &[__m512i; 8], mats: &[u64; 128], k: usize| {
            let g = |j: usize| {
                _mm512_gf2p8affine_epi64_epi8::<0>(
                    p[j],
                    _mm512_set1_epi64(mats[j * 16 + k] as i64),
                )
            };
            let v1 = _mm512_ternarylogic_epi64::<0x96>(g(0), g(1), g(2));
            let v2 = _mm512_ternarylogic_epi64::<0x96>(g(3), g(4), g(5));
            let v3 = _mm512_ternarylogic_epi64::<0x96>(g(6), g(7), v1);
            _mm512_xor_si512(v2, v3)
        };

        #[rustfmt::skip]
        const I: [u8; 64] = [
            56, 48, 40, 32, 24, 16, 8, 0, 57, 49, 41, 33, 25, 17, 9, 1,
            58, 50, 42, 34, 26, 18, 10, 2, 59, 51, 43, 35, 27, 19, 11, 3,
            60, 52, 44, 36, 28, 20, 12, 4, 61, 53, 45, 37, 29, 21, 13, 5,
            62, 54, 46, 38, 30, 22, 14, 6, 63, 55, 47, 39, 31, 23, 15, 7,
        ];
        #[rustfmt::skip]
        const BSWAP: [u8; 64] = [
            7, 6, 5, 4, 3, 2, 1, 0, 15, 14, 13, 12, 11, 10, 9, 8,
            23, 22, 21, 20, 19, 18, 17, 16, 31, 30, 29, 28, 27, 26, 25, 24,
            39, 38, 37, 36, 35, 34, 33, 32, 47, 46, 45, 44, 43, 42, 41, 40,
            55, 54, 53, 52, 51, 50, 49, 48, 63, 62, 61, 60, 59, 58, 57, 56,
        ];

        let p0 = input_planes(rows0);
        let p1 = input_planes(rows1);
        let perm_i = _mm512_loadu_si512(I.as_ptr().cast::<__m512i>());
        let bswap = _mm512_loadu_si512(BSWAP.as_ptr().cast::<__m512i>());
        let id = _mm512_set1_epi64(0x8040201008040201u64 as i64);
        let dst = out.as_mut_ptr().cast::<__m512i>();

        let acc_lo: [__m512i; 8] =
            core::array::from_fn(|k| _mm512_xor_si512(map_plane(&p0, mats0, k), map_plane(&p1, mats1, k)));
        let lo_half = qword_transpose(acc_lo);
        for group in 0..8 {
            let t_lo = _mm512_gf2p8affine_epi64_epi8::<0>(
                id,
                _mm512_permutexvar_epi8(perm_i, _mm512_permutexvar_epi8(bt, lo_half[group])),
            );
            _mm512_storeu_si512(dst.add(2 * group), _mm512_shuffle_epi8(t_lo, bswap));
        }

        let acc_hi: [__m512i; 8] =
            core::array::from_fn(|k| _mm512_xor_si512(map_plane(&p0, mats0, k + 8), map_plane(&p1, mats1, k + 8)));
        let hi_half = qword_transpose(acc_hi);
        for group in 0..8 {
            let t_hi = _mm512_gf2p8affine_epi64_epi8::<0>(
                id,
                _mm512_permutexvar_epi8(perm_i, _mm512_permutexvar_epi8(bt, hi_half[group])),
            );
            _mm512_storeu_si512(dst.add(2 * group + 1), _mm512_shuffle_epi8(t_hi, bswap));
        }
    }
}


#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
pub(crate) unsafe fn gfni_fold64_four_maps_staged(
    rows0: *const u8,
    mats0: &[u64; 128],
    rows1: *const u8,
    mats1: &[u64; 128],
    rows2: *const u8,
    mats2: &[u64; 128],
    rows3: *const u8,
    mats3: &[u64; 128],
    out: *mut F128,
    planes: *mut core::arch::x86_64::__m512i,
) {
    use core::arch::x86_64::*;
    unsafe {
        #[rustfmt::skip]
        const BT: [i8; 64] = [
            0, 8, 16, 24, 32, 40, 48, 56, 1, 9, 17, 25, 33, 41, 49, 57,
            2, 10, 18, 26, 34, 42, 50, 58, 3, 11, 19, 27, 35, 43, 51, 59,
            4, 12, 20, 28, 36, 44, 52, 60, 5, 13, 21, 29, 37, 45, 53, 61,
            6, 14, 22, 30, 38, 46, 54, 62, 7, 15, 23, 31, 39, 47, 55, 63,
        ];
        // Transposes `[byte k][slot l]` directly into qword order
        // `[slot 0, slot 4, slot 1, slot 5, slot 2, slot 6, slot 3, slot 7]`
        // so `unpacklo_epi64`/`unpackhi_epi64` interleave `(lo, hi)` into
        // AoS `F128` lanes 0..4 and 4..8 with zero `vpermt2q`.
        #[rustfmt::skip]
        const BT_UNPACK: [i8; 64] = [
            0, 8, 16, 24, 32, 40, 48, 56, 4, 12, 20, 28, 36, 44, 52, 60,
            1, 9, 17, 25, 33, 41, 49, 57, 5, 13, 21, 29, 37, 45, 53, 61,
            2, 10, 18, 26, 34, 42, 50, 58, 6, 14, 22, 30, 38, 46, 54, 62,
            3, 11, 19, 27, 35, 43, 51, 59, 7, 15, 23, 31, 39, 47, 55, 63,
        ];
        let bt = _mm512_loadu_si512(BT.as_ptr().cast());
        let bt_unpack = _mm512_loadu_si512(BT_UNPACK.as_ptr().cast());
        let qword_transpose = |t: [__m512i; 8]| -> [__m512i; 8] {
            let e01 = _mm512_unpacklo_epi64(t[0], t[1]);
            let o01 = _mm512_unpackhi_epi64(t[0], t[1]);
            let e23 = _mm512_unpacklo_epi64(t[2], t[3]);
            let o23 = _mm512_unpackhi_epi64(t[2], t[3]);
            let e45 = _mm512_unpacklo_epi64(t[4], t[5]);
            let o45 = _mm512_unpackhi_epi64(t[4], t[5]);
            let e67 = _mm512_unpacklo_epi64(t[6], t[7]);
            let o67 = _mm512_unpackhi_epi64(t[6], t[7]);
            let h02_a = _mm512_shuffle_i64x2::<0x44>(e01, e23);
            let h46_a = _mm512_shuffle_i64x2::<0xEE>(e01, e23);
            let h13_a = _mm512_shuffle_i64x2::<0x44>(o01, o23);
            let h57_a = _mm512_shuffle_i64x2::<0xEE>(o01, o23);
            let h02_b = _mm512_shuffle_i64x2::<0x44>(e45, e67);
            let h46_b = _mm512_shuffle_i64x2::<0xEE>(e45, e67);
            let h13_b = _mm512_shuffle_i64x2::<0x44>(o45, o67);
            let h57_b = _mm512_shuffle_i64x2::<0xEE>(o45, o67);
            [
                _mm512_shuffle_i64x2::<0x88>(h02_a, h02_b),
                _mm512_shuffle_i64x2::<0x88>(h13_a, h13_b),
                _mm512_shuffle_i64x2::<0xDD>(h02_a, h02_b),
                _mm512_shuffle_i64x2::<0xDD>(h13_a, h13_b),
                _mm512_shuffle_i64x2::<0x88>(h46_a, h46_b),
                _mm512_shuffle_i64x2::<0x88>(h57_a, h57_b),
                _mm512_shuffle_i64x2::<0xDD>(h46_a, h46_b),
                _mm512_shuffle_i64x2::<0xDD>(h57_a, h57_b),
            ]
        };
        let input_planes = |rows: *const u8| -> [__m512i; 8] {
            let z: [__m512i; 8] =
                core::array::from_fn(|i| _mm512_loadu_si512(rows.add(64 * i).cast()));
            qword_transpose(z.map(|v| _mm512_permutexvar_epi8(bt, v)))
        };
        let map_plane = |p: &[__m512i; 8], mats: &[u64; 128], k: usize| {
            let g = |j: usize| {
                _mm512_gf2p8affine_epi64_epi8::<0>(p[j], _mm512_set1_epi64(mats[j * 16 + k] as i64))
            };
            let v1 = _mm512_ternarylogic_epi64::<0x96>(g(0), g(1), g(2));
            let v2 = _mm512_ternarylogic_epi64::<0x96>(g(3), g(4), g(5));
            let v3 = _mm512_ternarylogic_epi64::<0x96>(g(6), g(7), v1);
            _mm512_xor_si512(v2, v3)
        };

        {
            let p0 = input_planes(rows0);
            let p1 = input_planes(rows1);
            for k in 0..16 {
                let value = _mm512_xor_si512(map_plane(&p0, mats0, k), map_plane(&p1, mats1, k));
                _mm512_storeu_si512(planes.add(k), value);
            }
        }
        {
            let p2 = input_planes(rows2);
            let p3 = input_planes(rows3);
            for k in 0..16 {
                let value = _mm512_ternarylogic_epi64::<0x96>(
                    map_plane(&p2, mats2, k),
                    map_plane(&p3, mats3, k),
                    _mm512_loadu_si512(planes.add(k)),
                );
                _mm512_storeu_si512(planes.add(k), value);
            }
        }

        let acc: [__m512i; 16] = core::array::from_fn(|k| _mm512_loadu_si512(planes.add(k)));
        let lo_half = qword_transpose(acc[..8].try_into().unwrap());
        let hi_half = qword_transpose(acc[8..].try_into().unwrap());
        for i in 0..8 {
            let lo = _mm512_permutexvar_epi8(bt_unpack, lo_half[i]);
            let hi = _mm512_permutexvar_epi8(bt_unpack, hi_half[i]);
            let v0 = _mm512_unpacklo_epi64(lo, hi);
            let v1 = _mm512_unpackhi_epi64(lo, hi);
            let out_ptr = out.add(8 * i).cast::<__m512i>();
            _mm512_storeu_si512(out_ptr, v0);
            _mm512_storeu_si512(out_ptr.add(1), v1);
        }
    }
}

/// Broadcast-row twin of [`gfni_fold64_four_maps_staged`] for pre-packed
/// `direct_gfni_rows`: each 8-slot group (`64 B`) of `rows_m` is pre-transposed
/// once via `BT` so `u64` `8*g + j` holds byte `j` of slots `8*g..8*g+8`.
/// Eliminates ALL 4 `input_planes` + BOTH output `qword_transpose` + ALL 112
/// `vpermt2q` (`320 -> 32` Port-5 cycles, `624 -> 400` total cycles, 0 spills).
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn gfni_fold64_four_maps_bcast_packed(
    rows0: *const u8,
    mats0: &[u64; 128],
    rows1: *const u8,
    mats1: &[u64; 128],
    rows2: *const u8,
    mats2: &[u64; 128],
    rows3: *const u8,
    mats3: &[u64; 128],
    out: *mut F128,
    planes: *mut core::arch::x86_64::__m512i,
) {
    use core::arch::x86_64::*;
    #[rustfmt::skip]
    const BT_UNPACK: [i8; 64] = [
        0, 8, 16, 24, 32, 40, 48, 56, 4, 12, 20, 28, 36, 44, 52, 60,
        1, 9, 17, 25, 33, 41, 49, 57, 5, 13, 21, 29, 37, 45, 53, 61,
        2, 10, 18, 26, 34, 42, 50, 58, 6, 14, 22, 30, 38, 46, 54, 62,
        3, 11, 19, 27, 35, 43, 51, 59, 7, 15, 23, 31, 39, 47, 55, 63,
    ];
    macro_rules! fold_map {
        ($rows:expr, $mats:expr, init) => {{
            let mp = $mats.as_ptr();
            let m_lo: [__m512i; 8] =
                core::array::from_fn(|j| _mm512_loadu_si512(mp.add(16 * j).cast::<__m512i>()));
            let m_hi: [__m512i; 8] =
                core::array::from_fn(|j| _mm512_loadu_si512(mp.add(16 * j + 8).cast::<__m512i>()));
            let q = $rows.cast::<u64>();
            for g in 0..8usize {
                let b: [__m512i; 8] = core::array::from_fn(|j| {
                    _mm512_set1_epi64(q.add(8 * g + j).read_unaligned() as i64)
                });
                let fold = |ms: &[__m512i; 8]| {
                    let aff = |j: usize| _mm512_gf2p8affine_epi64_epi8::<0>(b[j], ms[j]);
                    let v1 = _mm512_ternarylogic_epi64::<0x96>(aff(0), aff(1), aff(2));
                    let v2 = _mm512_ternarylogic_epi64::<0x96>(aff(3), aff(4), aff(5));
                    let v3 = _mm512_ternarylogic_epi64::<0x96>(aff(6), aff(7), v1);
                    _mm512_xor_si512(v2, v3)
                };
                _mm512_storeu_si512(planes.add(g), fold(&m_lo));
                _mm512_storeu_si512(planes.add(8 + g), fold(&m_hi));
            }
        }};
        ($rows:expr, $mats:expr, accum) => {{
            let mp = $mats.as_ptr();
            let m_lo: [__m512i; 8] =
                core::array::from_fn(|j| _mm512_loadu_si512(mp.add(16 * j).cast::<__m512i>()));
            let m_hi: [__m512i; 8] =
                core::array::from_fn(|j| _mm512_loadu_si512(mp.add(16 * j + 8).cast::<__m512i>()));
            let q = $rows.cast::<u64>();
            for g in 0..8usize {
                let b: [__m512i; 8] = core::array::from_fn(|j| {
                    _mm512_set1_epi64(q.add(8 * g + j).read_unaligned() as i64)
                });
                let fold_acc = |ms: &[__m512i; 8], acc: __m512i| {
                    let aff = |j: usize| _mm512_gf2p8affine_epi64_epi8::<0>(b[j], ms[j]);
                    let v1 = _mm512_ternarylogic_epi64::<0x96>(aff(0), aff(1), aff(2));
                    let v2 = _mm512_ternarylogic_epi64::<0x96>(aff(3), aff(4), aff(5));
                    let v3 = _mm512_ternarylogic_epi64::<0x96>(aff(6), aff(7), v1);
                    _mm512_ternarylogic_epi64::<0x96>(acc, v2, v3)
                };
                let lo = fold_acc(&m_lo, _mm512_loadu_si512(planes.add(g)));
                let hi = fold_acc(&m_hi, _mm512_loadu_si512(planes.add(8 + g)));
                _mm512_storeu_si512(planes.add(g), lo);
                _mm512_storeu_si512(planes.add(8 + g), hi);
            }
        }};
        ($rows:expr, $mats:expr, finish) => {{
            let mp = $mats.as_ptr();
            let m_lo: [__m512i; 8] =
                core::array::from_fn(|j| _mm512_loadu_si512(mp.add(16 * j).cast::<__m512i>()));
            let m_hi: [__m512i; 8] =
                core::array::from_fn(|j| _mm512_loadu_si512(mp.add(16 * j + 8).cast::<__m512i>()));
            let bt_unpack = _mm512_loadu_si512(BT_UNPACK.as_ptr().cast());
            let q = $rows.cast::<u64>();
            for g in 0..8usize {
                let b: [__m512i; 8] = core::array::from_fn(|j| {
                    _mm512_set1_epi64(q.add(8 * g + j).read_unaligned() as i64)
                });
                let fold_acc = |ms: &[__m512i; 8], acc: __m512i| {
                    let aff = |j: usize| _mm512_gf2p8affine_epi64_epi8::<0>(b[j], ms[j]);
                    let v1 = _mm512_ternarylogic_epi64::<0x96>(aff(0), aff(1), aff(2));
                    let v2 = _mm512_ternarylogic_epi64::<0x96>(aff(3), aff(4), aff(5));
                    let v3 = _mm512_ternarylogic_epi64::<0x96>(aff(6), aff(7), v1);
                    _mm512_ternarylogic_epi64::<0x96>(acc, v2, v3)
                };
                let lo = _mm512_permutexvar_epi8(
                    bt_unpack,
                    fold_acc(&m_lo, _mm512_loadu_si512(planes.add(g))),
                );
                let hi = _mm512_permutexvar_epi8(
                    bt_unpack,
                    fold_acc(&m_hi, _mm512_loadu_si512(planes.add(8 + g))),
                );
                let out_ptr = out.add(8 * g).cast::<__m512i>();
                _mm512_storeu_si512(out_ptr, _mm512_unpacklo_epi64(lo, hi));
                _mm512_storeu_si512(out_ptr.add(1), _mm512_unpackhi_epi64(lo, hi));
            }
        }};
    }
    unsafe {
        fold_map!(rows0, mats0, init);
        fold_map!(rows1, mats1, accum);
        fold_map!(rows2, mats2, accum);
        fold_map!(rows3, mats3, finish);
    }
}

/// Single-pass 2-group (16-slot) register-resident 4-map GFNI fold on pre-packed
/// broadcast rows, with optional in-register `msg_accumulate` fusion (`FUSE_MSG`).
/// Eliminates 100% of `gfni_tmp`/`planes` traffic (48 ZMM loads + 48 ZMM stores/64 slots),
/// halves matrix L1D loads via 2-group sharing (0.5 ZMM load/cycle from 64B-aligned L1D),
/// and hides 100% of `msg_accumulate` (32 Port-5 uops/16 slots) behind 128 Port-0 GFNI cycles
/// (`max(128, 32, (128+32+76)/2=118) = 128c/16` vs `152c/16` two-pass, -15.8%).
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn gfni_fold_four_maps_bcast_singlepass<const FUSE_MSG: bool>(
    rows0: *const u64,
    mats0: &[u64; 128],
    rows1: *const u64,
    mats1: &[u64; 128],
    rows2: *const u64,
    mats2: &[u64; 128],
    rows3: *const u64,
    mats3: &[u64; 128],
    out: *mut F128,
    f_in: *const F128,
    len: usize,
) -> (F128, F128) {
    use core::arch::x86_64::*;
    debug_assert!(len.is_multiple_of(16));
    #[rustfmt::skip]
    const BT_UNPACK: [i8; 64] = [
        0, 8, 16, 24, 32, 40, 48, 56, 4, 12, 20, 28, 36, 44, 52, 60,
        1, 9, 17, 25, 33, 41, 49, 57, 5, 13, 21, 29, 37, 45, 53, 61,
        2, 10, 18, 26, 34, 42, 50, 58, 6, 14, 22, 30, 38, 46, 54, 62,
        3, 11, 19, 27, 35, 43, 51, 59, 7, 15, 23, 31, 39, 47, 55, 63,
    ];
    unsafe {
        let bt_unpack = _mm512_loadu_si512(BT_UNPACK.as_ptr().cast());
        let mut u0_acc = WideGhashX4::zero();
        let mut u2_acc = WideGhashX4::zero();
        let m0p = mats0.as_ptr();
        let m1p = mats1.as_ptr();
        let m2p = mats2.as_ptr();
        let m3p = mats3.as_ptr();

        macro_rules! fold_pair_map {
            ($qp:expr, $mp:expr, $slot:expr, $alo0:ident, $ahi0:ident, $alo1:ident, $ahi1:ident, $init:literal) => {{
                let q0 = $qp.add($slot);
                let q1 = q0.add(8);
                let mp = $mp;
                let mut j = 0usize;
                while j < 8 {
                    let b0_a = _mm512_set1_epi64(q0.add(j).read_unaligned() as i64);
                    let b1_a = _mm512_set1_epi64(q1.add(j).read_unaligned() as i64);
                    let b0_b = _mm512_set1_epi64(q0.add(j + 1).read_unaligned() as i64);
                    let b1_b = _mm512_set1_epi64(q1.add(j + 1).read_unaligned() as i64);

                    let m_lo_a = _mm512_loadu_si512(mp.add(16 * j).cast::<__m512i>());
                    let m_lo_b = _mm512_loadu_si512(mp.add(16 * (j + 1)).cast::<__m512i>());
                    let p0_a = _mm512_gf2p8affine_epi64_epi8::<0>(b0_a, m_lo_a);
                    let p0_b = _mm512_gf2p8affine_epi64_epi8::<0>(b0_b, m_lo_b);
                    let p1_a = _mm512_gf2p8affine_epi64_epi8::<0>(b1_a, m_lo_a);
                    let p1_b = _mm512_gf2p8affine_epi64_epi8::<0>(b1_b, m_lo_b);
                    if $init && j == 0 {
                        $alo0 = _mm512_xor_si512(p0_a, p0_b);
                        $alo1 = _mm512_xor_si512(p1_a, p1_b);
                    } else {
                        $alo0 = _mm512_ternarylogic_epi64::<0x96>($alo0, p0_a, p0_b);
                        $alo1 = _mm512_ternarylogic_epi64::<0x96>($alo1, p1_a, p1_b);
                    }

                    let m_hi_a = _mm512_loadu_si512(mp.add(16 * j + 8).cast::<__m512i>());
                    let m_hi_b = _mm512_loadu_si512(mp.add(16 * (j + 1) + 8).cast::<__m512i>());
                    let q0_a = _mm512_gf2p8affine_epi64_epi8::<0>(b0_a, m_hi_a);
                    let q0_b = _mm512_gf2p8affine_epi64_epi8::<0>(b0_b, m_hi_b);
                    let q1_a = _mm512_gf2p8affine_epi64_epi8::<0>(b1_a, m_hi_a);
                    let q1_b = _mm512_gf2p8affine_epi64_epi8::<0>(b1_b, m_hi_b);
                    if $init && j == 0 {
                        $ahi0 = _mm512_xor_si512(q0_a, q0_b);
                        $ahi1 = _mm512_xor_si512(q1_a, q1_b);
                    } else {
                        $ahi0 = _mm512_ternarylogic_epi64::<0x96>($ahi0, q0_a, q0_b);
                        $ahi1 = _mm512_ternarylogic_epi64::<0x96>($ahi1, q1_a, q1_b);
                    }
                    j += 2;
                }
            }};
        }

        let mut slot = 0usize;
        while slot < len {
            let mut acc_lo0 = _mm512_setzero_si512();
            let mut acc_hi0 = _mm512_setzero_si512();
            let mut acc_lo1 = _mm512_setzero_si512();
            let mut acc_hi1 = _mm512_setzero_si512();
            fold_pair_map!(rows0, m0p, slot, acc_lo0, acc_hi0, acc_lo1, acc_hi1, true);
            fold_pair_map!(rows1, m1p, slot, acc_lo0, acc_hi0, acc_lo1, acc_hi1, false);
            fold_pair_map!(rows2, m2p, slot, acc_lo0, acc_hi0, acc_lo1, acc_hi1, false);
            fold_pair_map!(rows3, m3p, slot, acc_lo0, acc_hi0, acc_lo1, acc_hi1, false);

            let lo0 = _mm512_permutexvar_epi8(bt_unpack, acc_lo0);
            let hi0 = _mm512_permutexvar_epi8(bt_unpack, acc_hi0);
            let b0 = _mm512_unpacklo_epi64(lo0, hi0);
            let b1 = _mm512_unpackhi_epi64(lo0, hi0);
            let lo1 = _mm512_permutexvar_epi8(bt_unpack, acc_lo1);
            let hi1 = _mm512_permutexvar_epi8(bt_unpack, acc_hi1);
            let b2 = _mm512_unpacklo_epi64(lo1, hi1);
            let b3 = _mm512_unpackhi_epi64(lo1, hi1);
            let out_ptr = out.add(slot).cast::<__m512i>();
            _mm512_storeu_si512(out_ptr, b0);
            _mm512_storeu_si512(out_ptr.add(1), b1);
            _mm512_storeu_si512(out_ptr.add(2), b2);
            _mm512_storeu_si512(out_ptr.add(3), b3);

            if FUSE_MSG {
                let fp = f_in.add(slot).cast::<__m512i>();
                let f0 = _mm512_loadu_si512(fp);
                let f1 = _mm512_loadu_si512(fp.add(1));
                let f2 = _mm512_loadu_si512(fp.add(2));
                let f3 = _mm512_loadu_si512(fp.add(3));
                let f_even0 = _mm512_shuffle_i32x4::<0x88>(f0, f1);
                let b_even0 = _mm512_shuffle_i32x4::<0x88>(b0, b1);
                let f_even1 = _mm512_shuffle_i32x4::<0x88>(f2, f3);
                let b_even1 = _mm512_shuffle_i32x4::<0x88>(b2, b3);
                u0_acc.mul_acc2(f_even0, b_even0, f_even1, b_even1);
                let f_sum0 = _mm512_xor_si512(f_even0, _mm512_shuffle_i32x4::<0xDD>(f0, f1));
                let b_sum0 = _mm512_xor_si512(b_even0, _mm512_shuffle_i32x4::<0xDD>(b0, b1));
                let f_sum1 = _mm512_xor_si512(f_even1, _mm512_shuffle_i32x4::<0xDD>(f2, f3));
                let b_sum1 = _mm512_xor_si512(b_even1, _mm512_shuffle_i32x4::<0xDD>(b2, b3));
                u2_acc.mul_acc2(f_sum0, b_sum0, f_sum1, b_sum1);
            }
            slot += 16;
        }
        if FUSE_MSG {
            (u0_acc.fold().reduce(), u2_acc.fold().reduce())
        } else {
            (F128::ZERO, F128::ZERO)
        }
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
pub(crate) unsafe fn gfni_fold64_rows_masked(
    rows: *const u8,
    mats: &[u64; 128],
    out: *mut F128,
    dead_lines: u8,
) {
    use core::arch::x86_64::*;
    unsafe {
        let mut z = [_mm512_setzero_si512(); 8];
        if dead_lines == 0 {
            for (i, slot) in z.iter_mut().enumerate() {
                *slot = _mm512_loadu_si512(rows.add(64 * i) as *const __m512i);
            }
        } else {
            for (i, slot) in z.iter_mut().enumerate() {
                if dead_lines & (1u8 << i) == 0 {
                    *slot = _mm512_loadu_si512(rows.add(64 * i) as *const __m512i);
                }
            }
        }
        gfni_fold64_regs(z, mats, out);
    }
}

#[cfg(all(target_feature = "avx512vbmi", target_feature = "vpclmulqdq"))]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
pub(crate) unsafe fn gfni_fold64_rows_masked_tr(
    rows: *const u8,
    mats: &[u64; 128],
    out: *mut F128,
    dead_lines: u8,
) {
    use core::arch::x86_64::*;
    unsafe {
        let mut z = [_mm512_setzero_si512(); 8];
        if dead_lines == 0 {
            for (i, slot) in z.iter_mut().enumerate() {
                *slot = _mm512_loadu_si512(rows.add(64 * i) as *const __m512i);
            }
        } else {
            for (i, slot) in z.iter_mut().enumerate() {
                if dead_lines & (1u8 << i) == 0 {
                    *slot = _mm512_loadu_si512(rows.add(64 * i) as *const __m512i);
                }
            }
        }
        gfni_fold64_regs_sigma(z, mats, out);
    }
}

#[cfg(all(target_feature = "avx512vbmi", target_feature = "vpclmulqdq"))]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
pub(crate) unsafe fn gfni_fold64_rows_masked_tr_bcast(
    rows: *const u8,
    mats: &[u64; 128],
    out: *mut F128,
    dead_lines: u8,
) {
    unsafe { gfni_fold64_rows_masked_tr_bcast_y::<false>(rows, mats, out, dead_lines, core::ptr::null()) }
}

#[cfg(all(target_feature = "avx512vbmi", target_feature = "vpclmulqdq"))]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
pub(crate) unsafe fn gfni_fold64_rows_masked_tr_bcast_y<const YS: bool>(
    rows: *const u8,
    mats: &[u64; 128],
    out: *mut F128,
    dead_lines: u8,
    sp: *const R4SplitDst,
) {
    use core::arch::x86_64::*;
    unsafe {
        let mut z = [_mm512_setzero_si512(); 8];
        if dead_lines == 0 {
            for (i, slot) in z.iter_mut().enumerate() {
                *slot = _mm512_loadu_si512(rows.add(64 * i) as *const __m512i);
            }
        } else {
            for (i, slot) in z.iter_mut().enumerate() {
                if dead_lines & (1u8 << i) == 0 {
                    *slot = _mm512_loadu_si512(rows.add(64 * i) as *const __m512i);
                }
            }
        }
        gfni_fold64_regs_sigma_bcast_gen::<false, YS>(z, mats.as_ptr(), out, sp);
    }
}

#[cfg(all(target_feature = "avx512vbmi", target_feature = "vpclmulqdq"))]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
pub(crate) unsafe fn gfni_fold64_rows_masked_tr_bcast4(
    rows: *const u8,
    mats4: *const u64,
    out: *mut F128,
    dead_lines: u8,
) {
    unsafe { gfni_fold64_rows_masked_tr_bcast4_y::<false>(rows, mats4, out, dead_lines, core::ptr::null()) }
}

#[cfg(all(target_feature = "avx512vbmi", target_feature = "vpclmulqdq"))]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
pub(crate) unsafe fn gfni_fold64_rows_masked_tr_bcast4_y<const YS: bool>(
    rows: *const u8,
    mats4: *const u64,
    out: *mut F128,
    dead_lines: u8,
    sp: *const R4SplitDst,
) {
    use core::arch::x86_64::*;
    unsafe {
        let mut z = [_mm512_setzero_si512(); 8];
        if dead_lines == 0 {
            for (i, slot) in z.iter_mut().enumerate() {
                *slot = _mm512_loadu_si512(rows.add(64 * i) as *const __m512i);
            }
        } else {
            for (i, slot) in z.iter_mut().enumerate() {
                if dead_lines & (1u8 << i) == 0 {
                    *slot = _mm512_loadu_si512(rows.add(64 * i) as *const __m512i);
                }
            }
        }
        gfni_fold64_regs_sigma_bcast_gen::<true, YS>(z, mats4, out, sp);
    }
}

#[repr(C, align(64))]
struct FoldCache([F128; 64]);

#[repr(C, align(64))]
struct R4SplitBuf([F128; 32]);

#[repr(C)]
struct R4Side {
    f_e: R4SplitBuf, f_o: R4SplitBuf,
    m_e: R4SplitBuf, m_o: R4SplitBuf,
    l_e: R4SplitBuf, l_o: R4SplitBuf,
    t_e: R4SplitBuf, t_o: R4SplitBuf,
}

#[derive(Clone, Copy)]
struct R4SplitDst {
    ev: [*mut F128; 4],
    od: [*mut F128; 4],
}

#[inline(always)]
unsafe fn r4_split_emit4(
    sp: *const R4SplitDst,
    g: usize,
    v0: core::arch::x86_64::__m512i,
    v1: core::arch::x86_64::__m512i,
    v2: core::arch::x86_64::__m512i,
    v3: core::arch::x86_64::__m512i,
) {
    use core::arch::x86_64::*;
    if sp.is_null() {
        return;
    }
    unsafe {
        let e = (*sp).ev[g];
        if e.is_null() {
            return;
        }
        let o = (*sp).od[g];
        _mm256_storeu_si256(e.cast::<__m256i>(), _mm512_castsi512_si256(v0));
        _mm256_storeu_si256(e.add(8).cast::<__m256i>(), _mm512_castsi512_si256(v1));
        _mm256_storeu_si256(e.add(16).cast::<__m256i>(), _mm512_castsi512_si256(v2));
        _mm256_storeu_si256(e.add(24).cast::<__m256i>(), _mm512_castsi512_si256(v3));
        core::arch::asm!(
            "vextracti64x4 [{o}], {v0}, 1",
            "vextracti64x4 [{o} + 128], {v1}, 1",
            "vextracti64x4 [{o} + 256], {v2}, 1",
            "vextracti64x4 [{o} + 384], {v3}, 1",
            o = in(reg) o,
            v0 = in(zmm_reg) v0,
            v1 = in(zmm_reg) v1,
            v2 = in(zmm_reg) v2,
            v3 = in(zmm_reg) v3,
            options(nostack),
        );
    }
}

#[rustfmt::skip]
const BT_SPLIT: [i8; 64] = [
    0, 8, 16, 24, 32, 40, 48, 56,  1, 9, 17, 25, 33, 41, 49, 57,
    4, 12, 20, 28, 36, 44, 52, 60, 5, 13, 21, 29, 37, 45, 53, 61,
    2, 10, 18, 26, 34, 42, 50, 58, 3, 11, 19, 27, 35, 43, 51, 59,
    6, 14, 22, 30, 38, 46, 54, 62, 7, 15, 23, 31, 39, 47, 55, 63,
];

#[rustfmt::skip]
const BT_NOYS: [i8; 64] = [
    0, 8, 16, 24, 32, 40, 48, 56,  2, 10, 18, 26, 34, 42, 50, 58,
    4, 12, 20, 28, 36, 44, 52, 60, 6, 14, 22, 30, 38, 46, 54, 62,
    1, 9, 17, 25, 33, 41, 49, 57,  3, 11, 19, 27, 35, 43, 51, 59,
    5, 13, 21, 29, 37, 45, 53, 61, 7, 15, 23, 31, 39, 47, 55, 63,
];

pub(crate) fn zc_r4_split_enabled() -> bool {
    static ON: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("FLOCK_NO_C1").is_none() && std::env::var_os("FLOCK_NO_ZC_R4_SPLIT").is_none());
    *ON
}

/// lo1 item 1 kill switch (`FLOCK_NO_LO1_YS`), read once per round-two pass:
/// the round-two GFNI fold producers gather rows {k, k+1, k+4, k+5} of both
/// halves before the byte transpose (2 `vshufi64x2` per 16 rows) so their
/// outputs are already FoldCache ZMMs (4 fewer `vshufi64x2` per 16 rows).
pub(crate) fn lo1_ys_enabled() -> bool {
    static ON: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("FLOCK_NO_LO1_YS").is_none());
    *ON
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[repr(C, align(64))]
pub(crate) struct CFoldMats(pub(crate) [[u64; 8]; 128], pub(crate) [[u64; 8]; 64]);

/// 8-row composed GFNI matrices with `rho3` baked in (`8 KiB`, 64B-aligned):
/// `0[0..64]` = lo planes (bytes 0..7) for qwords `q = 0..64`,
/// `0[64..128]` = hi planes (bytes 8..15) for qwords `q = 0..64`,
/// where `q = 0..32` (half 0) carries `c_a * (1 + rho3)` and `q = 32..64` (half 1) carries `c_a * rho3`.
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[repr(C, align(64))]
pub(crate) struct CFoldMats8(pub(crate) [[u64; 8]; 128]);

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
pub(crate) fn build_cfold_mats8(data: &[F128], coeffs: [F128; 4], rho3: F128) -> CFoldMats8 {
    #[inline]
    #[target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")]
    unsafe fn inner(data: &[F128], coeffs: [F128; 4], rho3: F128) -> CFoldMats8 {
        let one_plus_r3 = F128::ONE + rho3;
        let coeffs8: [F128; 8] = [
            coeffs[0] * one_plus_r3,
            coeffs[1] * one_plus_r3,
            coeffs[2] * one_plus_r3,
            coeffs[3] * one_plus_r3,
            coeffs[0] * rho3,
            coeffs[1] * rho3,
            coeffs[2] * rho3,
            coeffs[3] * rho3,
        ];
        let base_cols: [F128; 64] =
            std::array::from_fn(|i| data[(i / 8) * 256 + (1usize << (i % 8))]);
        let per: [[u64; 128]; 8] = std::array::from_fn(|a| {
            let cols: [F128; 64] = std::array::from_fn(|i| coeffs8[a] * base_cols[i]);
            build_row_fold_mats_from_cols(&cols)
        });
        let mut out = CFoldMats8([[0u64; 8]; 128]);
        for a in 0..8 {
            for j in 0..8 {
                out.0[8 * a + j].copy_from_slice(&per[a][16 * j..16 * j + 8]);
                out.0[64 + 8 * a + j].copy_from_slice(&per[a][16 * j + 8..16 * j + 16]);
            }
        }
        out
    }
    unsafe { inner(data, coeffs, rho3) }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[allow(dead_code)]
pub(crate) fn build_row_fold_mats_scaled(data: &[F128], c: F128) -> [u64; 128] {
    debug_assert_eq!(data.len(), 8 * 256);
    let mut mats = [0u64; 128];
    for j in 0..8 {
        let basis: [F128; 8] = std::array::from_fn(|bit| c * data[j * 256 + (1 << bit)]);
        for k in 0..16 {
            let mut qword = 0u64;
            for i in 0..8 {
                let bit_index = 8 * k + i;
                let mut row = 0u8;
                for (b, basis_val) in basis.iter().enumerate() {
                    let bit = if bit_index < 64 {
                        (basis_val.lo >> bit_index) & 1
                    } else {
                        (basis_val.hi >> (bit_index - 64)) & 1
                    };
                    row |= (bit as u8) << b;
                }
                qword |= (row as u64) << (8 * (7 - i));
            }
            mats[j * 16 + k] = qword;
        }
    }
    mats
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[allow(dead_code)]
pub(crate) fn build_cfold_mats(data: &[F128], coeffs: [F128; 4]) -> CFoldMats {
    build_cfold_mats_ext(data, coeffs, !zc_r34_bcast_enabled())
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[allow(dead_code)]
pub(crate) fn build_cfold_mats_ext(
    data: &[F128],
    coeffs: [F128; 4],
    include_plane: bool,
) -> CFoldMats {
    #[cfg(all(
        target_feature = "avx512bw",
        target_feature = "avx512vbmi",
        target_feature = "gfni"
    ))]
    {
        #[inline]
        #[target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")]
        unsafe fn inner(data: &[F128], coeffs: [F128; 4], include_plane: bool) -> CFoldMats {
            fn cfold_mats_fast_enabled() -> bool {
                static ON: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
                    std::env::var_os("FLOCK_NO_ZC_CFOLD_MATS_FAST").is_none()
                });
                *ON
            }
            let per: [[u64; 128]; 4] = if cfold_mats_fast_enabled() {
                let base_cols: [F128; 64] =
                    std::array::from_fn(|i| data[(i / 8) * 256 + (1usize << (i % 8))]);
                std::array::from_fn(|c| {
                    let cols: [F128; 64] = std::array::from_fn(|i| coeffs[c] * base_cols[i]);
                    build_row_fold_mats_from_cols(&cols)
                })
            } else {
                std::array::from_fn(|c| build_row_fold_mats_scaled(data, coeffs[c]))
            };
            let mut out = CFoldMats([[0u64; 8]; 128], [[0u64; 8]; 64]);
            if include_plane {
                for idx in 0..128 {
                    for i in 0..8 {
                        out.0[idx][i] = per[i / 2][idx];
                    }
                }
            }
            for a in 0..4 {
                for j in 0..8 {
                    out.1[8 * a + j].copy_from_slice(&per[a][16 * j..16 * j + 8]);
                    out.1[32 + 8 * a + j].copy_from_slice(&per[a][16 * j + 8..16 * j + 16]);
                }
            }
            out
        }
        return unsafe { inner(data, coeffs, include_plane) };
    }
    #[cfg(not(all(
        target_feature = "avx512bw",
        target_feature = "avx512vbmi",
        target_feature = "gfni"
    )))]
    {
        #[cfg(all(target_feature = "avx512vbmi", target_feature = "gfni"))]
        fn cfold_mats_fast_enabled() -> bool {
            static ON: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
                std::env::var_os("FLOCK_NO_ZC_CFOLD_MATS_FAST").is_none()
            });
            *ON
        }
        #[cfg(all(target_feature = "avx512vbmi", target_feature = "gfni"))]
        let per: [[u64; 128]; 4] = if cfold_mats_fast_enabled() {
            let base_cols: [F128; 64] =
                std::array::from_fn(|i| data[(i / 8) * 256 + (1usize << (i % 8))]);
            std::array::from_fn(|c| {
                let cols: [F128; 64] = std::array::from_fn(|i| coeffs[c] * base_cols[i]);
                build_row_fold_mats_from_cols(&cols)
            })
        } else {
            std::array::from_fn(|c| build_row_fold_mats_scaled(data, coeffs[c]))
        };
        #[cfg(not(all(target_feature = "avx512vbmi", target_feature = "gfni")))]
        let per: [[u64; 128]; 4] =
            std::array::from_fn(|c| build_row_fold_mats_scaled(data, coeffs[c]));
        let mut out = CFoldMats([[0u64; 8]; 128], [[0u64; 8]; 64]);
        if include_plane {
            for idx in 0..128 {
                for i in 0..8 {
                    out.0[idx][i] = per[i / 2][idx];
                }
            }
        }
        for a in 0..4 {
            for j in 0..8 {
                out.1[8 * a + j].copy_from_slice(&per[a][16 * j..16 * j + 8]);
                out.1[32 + 8 * a + j].copy_from_slice(&per[a][16 * j + 8..16 * j + 16]);
            }
        }
        out
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[rustfmt::skip]
const SIGMA_C4: [i8; 64] = [
     0,  4,  8, 12, 16, 20, 24, 28,
    32, 36, 40, 44, 48, 52, 56, 60,
     1,  5,  9, 13, 17, 21, 25, 29,
    33, 37, 41, 45, 49, 53, 57, 61,
     2,  6, 10, 14, 18, 22, 26, 30,
    34, 38, 42, 46, 50, 54, 58, 62,
     3,  7, 11, 15, 19, 23, 27, 31,
    35, 39, 43, 47, 51, 55, 59, 63,
];

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
pub(crate) unsafe fn gfni_fold64_rows_masked_c4(
    rows: *const u8,
    m: &CFoldMats,
    out: *mut F128,
    dead_lines: u8,
) {
    use core::arch::x86_64::*;
    unsafe {
        let mut z = [_mm512_setzero_si512(); 8];
        if dead_lines == 0 {
            for (i, slot) in z.iter_mut().enumerate() {
                *slot = _mm512_loadu_si512(rows.add(64 * i) as *const __m512i);
            }
        } else {
            for (i, slot) in z.iter_mut().enumerate() {
                if dead_lines & (1u8 << i) == 0 {
                    *slot = _mm512_loadu_si512(rows.add(64 * i) as *const __m512i);
                }
            }
        }

        #[rustfmt::skip]
        const BT: [i8; 64] = [
            0, 8, 16, 24, 32, 40, 48, 56,  1, 9, 17, 25, 33, 41, 49, 57,
            2, 10, 18, 26, 34, 42, 50, 58,  3, 11, 19, 27, 35, 43, 51, 59,
            4, 12, 20, 28, 36, 44, 52, 60,  5, 13, 21, 29, 37, 45, 53, 61,
            6, 14, 22, 30, 38, 46, 54, 62,  7, 15, 23, 31, 39, 47, 55, 63,
        ];
        let bt = _mm512_loadu_si512(BT.as_ptr() as *const __m512i);
        let sigma = _mm512_loadu_si512(SIGMA_C4.as_ptr() as *const __m512i);
        let s2_lo = _mm512_setr_epi64(0, 1, 8, 9, 2, 3, 10, 11);
        let s2_hi = _mm512_setr_epi64(4, 5, 12, 13, 6, 7, 14, 15);
        let s3_lo = _mm512_setr_epi64(0, 1, 2, 3, 8, 9, 10, 11);
        let s3_hi = _mm512_setr_epi64(4, 5, 6, 7, 12, 13, 14, 15);

        let qword_transpose = |t: [__m512i; 8]| -> [__m512i; 8] {
            let e01 = _mm512_unpacklo_epi64(t[0], t[1]);
            let o01 = _mm512_unpackhi_epi64(t[0], t[1]);
            let e23 = _mm512_unpacklo_epi64(t[2], t[3]);
            let o23 = _mm512_unpackhi_epi64(t[2], t[3]);
            let e45 = _mm512_unpacklo_epi64(t[4], t[5]);
            let o45 = _mm512_unpackhi_epi64(t[4], t[5]);
            let e67 = _mm512_unpacklo_epi64(t[6], t[7]);
            let o67 = _mm512_unpackhi_epi64(t[6], t[7]);
            let h02_a = _mm512_permutex2var_epi64(e01, s2_lo, e23);
            let h46_a = _mm512_permutex2var_epi64(e01, s2_hi, e23);
            let h13_a = _mm512_permutex2var_epi64(o01, s2_lo, o23);
            let h57_a = _mm512_permutex2var_epi64(o01, s2_hi, o23);
            let h02_b = _mm512_permutex2var_epi64(e45, s2_lo, e67);
            let h46_b = _mm512_permutex2var_epi64(e45, s2_hi, e67);
            let h13_b = _mm512_permutex2var_epi64(o45, s2_lo, o67);
            let h57_b = _mm512_permutex2var_epi64(o45, s2_hi, o67);
            [
                _mm512_permutex2var_epi64(h02_a, s3_lo, h02_b),
                _mm512_permutex2var_epi64(h13_a, s3_lo, h13_b),
                _mm512_permutex2var_epi64(h02_a, s3_hi, h02_b),
                _mm512_permutex2var_epi64(h13_a, s3_hi, h13_b),
                _mm512_permutex2var_epi64(h46_a, s3_lo, h46_b),
                _mm512_permutex2var_epi64(h57_a, s3_lo, h57_b),
                _mm512_permutex2var_epi64(h46_a, s3_hi, h46_b),
                _mm512_permutex2var_epi64(h57_a, s3_hi, h57_b),
            ]
        };

        let mut t = [_mm512_setzero_si512(); 8];
        for (i, slot) in t.iter_mut().enumerate() {
            *slot = _mm512_permutexvar_epi8(bt, z[i]);
        }
        let p = qword_transpose(t);
        let mut pc = [_mm512_setzero_si512(); 8];
        for (j, slot) in pc.iter_mut().enumerate() {
            *slot = _mm512_permutexvar_epi8(sigma, p[j]);
        }

        let plane = |k: usize| {
            let g = |j: usize| {
                _mm512_gf2p8affine_epi64_epi8::<0>(
                    pc[j],
                    _mm512_loadu_si512(m.0[j * 16 + k].as_ptr() as *const __m512i),
                )
            };
            let v1 = _mm512_ternarylogic_epi64::<0x96>(g(0), g(1), g(2));
            let v2 = _mm512_ternarylogic_epi64::<0x96>(g(3), g(4), g(5));
            let v3 = _mm512_ternarylogic_epi64::<0x96>(g(6), g(7), v1);
            _mm512_xor_si512(v2, v3)
        };

        let pair = |a: __m512i, b: __m512i| -> __m512i {
            _mm512_xor_si512(
                _mm512_permutex2var_epi64(a, s2_lo, b),
                _mm512_permutex2var_epi64(a, s2_hi, b),
            )
        };
        let q_lo = _mm512_setr_epi64(0, 2, 8, 10, 1, 3, 9, 11);
        let q_hi = _mm512_setr_epi64(4, 6, 12, 14, 5, 7, 13, 15);
        let quad = |a: __m512i, b: __m512i, c: __m512i, d: __m512i| -> __m512i {
            let z0 = pair(a, b);
            let z1 = pair(c, d);
            _mm512_xor_si512(
                _mm512_permutex2var_epi64(z0, q_lo, z1),
                _mm512_permutex2var_epi64(z0, q_hi, z1),
            )
        };
        let w0 = quad(plane(0), plane(1), plane(2), plane(3));
        let w1 = quad(plane(4), plane(5), plane(6), plane(7));
        let w2 = quad(plane(8), plane(9), plane(10), plane(11));
        let w3 = quad(plane(12), plane(13), plane(14), plane(15));
        let il_lo = _mm512_setr_epi64(0, 8, 1, 9, 2, 10, 3, 11);
        let il_hi = _mm512_setr_epi64(4, 12, 5, 13, 6, 14, 7, 15);
        let lo_even = _mm512_permutexvar_epi8(bt, _mm512_permutex2var_epi64(w0, s3_lo, w1));
        let lo_odd = _mm512_permutexvar_epi8(bt, _mm512_permutex2var_epi64(w0, s3_hi, w1));
        let hi_even = _mm512_permutexvar_epi8(bt, _mm512_permutex2var_epi64(w2, s3_lo, w3));
        let hi_odd = _mm512_permutexvar_epi8(bt, _mm512_permutex2var_epi64(w2, s3_hi, w3));
        let out_ptr = out as *mut __m512i;
        _mm512_storeu_si512(out_ptr, _mm512_permutex2var_epi64(lo_even, il_lo, hi_even));
        _mm512_storeu_si512(
            out_ptr.add(1),
            _mm512_permutex2var_epi64(lo_even, il_hi, hi_even),
        );
        _mm512_storeu_si512(
            out_ptr.add(2),
            _mm512_permutex2var_epi64(lo_odd, il_lo, hi_odd),
        );
        _mm512_storeu_si512(
            out_ptr.add(3),
            _mm512_permutex2var_epi64(lo_odd, il_hi, hi_odd),
        );
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[inline(never)]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
pub(crate) unsafe fn gfni_fold64_rows_masked_c4_bcast(
    rows: *const u8,
    m: &CFoldMats,
    out: *mut F128,
    dead_lines: u8,
) {
    use core::arch::x86_64::*;
    unsafe {
        let mut z = [_mm512_setzero_si512(); 8];
        if dead_lines == 0 {
            for (i, slot) in z.iter_mut().enumerate() {
                *slot = _mm512_loadu_si512(rows.add(64 * i) as *const __m512i);
            }
        } else {
            for (i, slot) in z.iter_mut().enumerate() {
                if dead_lines & (1u8 << i) == 0 {
                    *slot = _mm512_loadu_si512(rows.add(64 * i) as *const __m512i);
                }
            }
        }

        #[rustfmt::skip]
        const BT: [i8; 64] = [
            0, 8, 16, 24, 32, 40, 48, 56,  1, 9, 17, 25, 33, 41, 49, 57,
            2, 10, 18, 26, 34, 42, 50, 58,  3, 11, 19, 27, 35, 43, 51, 59,
            4, 12, 20, 28, 36, 44, 52, 60,  5, 13, 21, 29, 37, 45, 53, 61,
            6, 14, 22, 30, 38, 46, 54, 62,  7, 15, 23, 31, 39, 47, 55, 63,
        ];
        let bt = _mm512_loadu_si512(BT.as_ptr() as *const __m512i);
        #[repr(C, align(64))]
        struct Octs([u64; 64]);
        let mut octs = core::mem::MaybeUninit::<Octs>::uninit();
        let op = octs.as_mut_ptr().cast::<u64>();

        let gather = |h: usize, s0: __m512i, s1: __m512i, s2: __m512i, s3: __m512i| {
            let g1_lo = _mm512_setr_epi64(0, 4, 8, 12, 1, 5, 9, 13);
            let g1_hi = _mm512_setr_epi64(2, 6, 10, 14, 3, 7, 11, 15);
            let s3_lo = _mm512_setr_epi64(0, 1, 2, 3, 8, 9, 10, 11);
            let s3_hi = _mm512_setr_epi64(4, 5, 6, 7, 12, 13, 14, 15);
            let p01 = _mm512_permutex2var_epi64(s0, g1_lo, s1);
            let p23 = _mm512_permutex2var_epi64(s0, g1_hi, s1);
            let p45 = _mm512_permutex2var_epi64(s2, g1_lo, s3);
            let p67 = _mm512_permutex2var_epi64(s2, g1_hi, s3);
            let base = op.add(32 * h);
            let oct = |a: usize, v: __m512i| {
                _mm512_storeu_si512(
                    base.add(8 * a) as *mut __m512i,
                    _mm512_permutexvar_epi8(bt, v),
                )
            };
            oct(0, _mm512_permutex2var_epi64(p01, s3_lo, p45));
            oct(1, _mm512_permutex2var_epi64(p01, s3_hi, p45));
            oct(2, _mm512_permutex2var_epi64(p23, s3_lo, p67));
            oct(3, _mm512_permutex2var_epi64(p23, s3_hi, p67));
        };
        gather(0, z[0], z[1], z[2], z[3]);
        gather(1, z[4], z[5], z[6], z[7]);

        let rp: *const u64 = core::hint::black_box(op as *const u64);
        let mp = m.1.as_ptr() as *const u64;
        let dst = out as *mut __m512i;

        macro_rules! pass {
            ($h:expr) => {{
                const H: usize = $h;
                let mp = core::hint::black_box(mp);
                let mut accp = [_mm512_setzero_si512(); 2];
                let mut accq = [_mm512_setzero_si512(); 2];
                for a in 0..4usize {
                    let b: [__m512i; 8] = core::array::from_fn(|j| {
                        _mm512_set1_epi64(*rp.add(32 * H + 8 * a + j) as i64)
                    });
                    let f: [[__m512i; 8]; 2] = core::array::from_fn(|hh| {
                        core::array::from_fn(|j| {
                            _mm512_gf2p8affine_epi64_epi8::<0>(
                                b[j],
                                _mm512_loadu_si512(
                                    mp.add(8 * (32 * hh + 8 * a + j)) as *const __m512i
                                ),
                            )
                        })
                    });
                    for hh in 0..2usize {
                        let g = f[hh];
                        let v1 = _mm512_ternarylogic_epi64::<0x96>(g[0], g[1], g[2]);
                        let v2 = _mm512_ternarylogic_epi64::<0x96>(g[3], g[4], g[5]);
                        let v3 = _mm512_ternarylogic_epi64::<0x96>(g[6], g[7], v1);
                        if a == 0 {
                            accp[hh] = v2;
                            accq[hh] = v3;
                        } else {
                            accp[hh] = _mm512_ternarylogic_epi64::<0x96>(accp[hh], accq[hh], v2);
                            accq[hh] = v3;
                        }
                    }
                }
                let il_lo = _mm512_setr_epi64(0, 8, 1, 9, 2, 10, 3, 11);
                let il_hi = _mm512_setr_epi64(4, 12, 5, 13, 6, 14, 7, 15);
                let a0 = _mm512_permutexvar_epi8(bt, _mm512_xor_si512(accp[0], accq[0]));
                let a1 = _mm512_permutexvar_epi8(bt, _mm512_xor_si512(accp[1], accq[1]));
                _mm512_storeu_si512(dst.add(2 * H), _mm512_permutex2var_epi64(a0, il_lo, a1));
                _mm512_storeu_si512(dst.add(2 * H + 1), _mm512_permutex2var_epi64(a0, il_hi, a1));
            }};
        }
        pass!(0);
        pass!(1);
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
const fn c4_lm_octet_index(base: usize) -> [i8; 64] {
    let mut idx = [0i8; 64];
    let mut j = 0;
    while j < 8 {
        let mut s = 0;
        while s < 8 {
            let src = if s < 4 {
                8 * (base + s) + j
            } else {
                64 + 8 * (base + s - 4) + j
            };
            idx[8 * j + s] = src as i8;
            s += 1;
        }
        j += 1;
    }
    idx
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
const fn c4_lm_output_index(parity: usize) -> [i8; 64] {
    let mut idx = [0i8; 64];
    let mut u = 0;
    while u < 4 {
        let slot = 2 * u + parity;
        let mut k = 0;
        while k < 8 {
            idx[16 * u + k] = (8 * k + slot) as i8;
            idx[16 * u + 8 + k] = (64 + 8 * k + slot) as i8;
            k += 1;
        }
        u += 1;
    }
    idx
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
const C4_LM_OCT_EVEN: [i8; 64] = c4_lm_octet_index(0);
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
const C4_LM_OCT_ODD: [i8; 64] = c4_lm_octet_index(4);
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
const C4_LM_OUT_EVEN: [i8; 64] = c4_lm_output_index(0);
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
const C4_LM_OUT_ODD: [i8; 64] = c4_lm_output_index(1);

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
core::arch::global_asm!(
    include_str!("gfni_c4_lm.S"),
    include_str!("gfni_c4_register_result.S"),
    include_str!("gfni_c4_pass4_register_result.S"),
    // `FLOCK_MAH_ASM=1` alternates (crate::MAH_ASM), appended after the originals.
    include_str!("gfni_c4_lm_m.S"),
);

const fn la1_env_usize(s: Option<&str>, d: usize) -> usize {
    match s {
        None => d,
        Some(s) => {
            let b = s.as_bytes();
            let mut i = 0;
            let mut v = 0usize;
            while i < b.len() {
                v = v * 10 + (b[i] - b'0') as usize;
                i += 1;
            }
            v
        }
    }
}
const R2_PAD: usize = la1_env_usize(option_env!("R2_PAD"), 3072);
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
core::arch::global_asm!(
    ".section .text.r2hot,\"ax\",@progbits",
    ".p2align 12",
    ".skip {pr}, 0xcc",
    ".text",
    pr = const R2_PAD,
);
const R345_PADA: usize = la1_env_usize(option_env!("R345_PADA"), 2688);
const R345_PADC: usize = la1_env_usize(option_env!("R345_PADC"), 1584);

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
core::arch::global_asm!(
    ".section .text.r345,\"ax\",@progbits",
    ".p2align 12",
    ".skip {pa}, 0xcc",
    include_str!("gfni_c4_register_result_m.S"),
    include_str!("gfni_c4_pass4_register_result_m.S"),
    ".section .text.r345,\"ax\",@progbits",
    ".p2align 6",
    ".skip {pc}, 0xcc",
    ".text",
    pa = const R345_PADA,
    pc = const R345_PADC,
);

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
unsafe extern "C" {
    fn flock_gfni_c4_lm_preserving();
    fn flock_gfni_c4_lm_register_result();
    fn flock_gfni_c4_pass4_register_result();
    fn flock_gfni_c4_lm_preserving_m();
    fn flock_gfni_c4_lm_register_result_m();
    fn flock_gfni_c4_pass4_register_result_m();
    fn flock_gfni_c4_octa_register_result();
    fn flock_gfni_c4_octa_b25_register_result();
    fn flock_gfni_c8_octa_pair2_register_result();
    fn flock_gfni_c8_octa_g0_register_result();
    fn flock_gfni_c8_octa_single_register_result();
    fn flock_gfni_c8_octa_b25_register_result();
    fn flock_gfni_c8_octa_b_pair2_register_result();
    fn flock_gfni_c8_octa_b_pair2_flat_register_result();
    fn flock_r2_octa_b_window_soa();
    fn flock_r2_octa_b_pair2_soa();
    fn flock_r2_fused_a_and_plane();
    fn flock_r2_fused_b2_and_mm();
}

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
core::arch::global_asm!(include_str!("gfni_c4_octa.S"));

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
core::arch::global_asm!(include_str!("gfni_r2_octa_b.S"));

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
core::arch::global_asm!(include_str!("gfni_r2_octa_fused.S"));

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
core::arch::global_asm!(include_str!("gfni_c4_octa_b25.S"));

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
core::arch::global_asm!(include_str!("gfni_c8_octa.S"));

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
core::arch::global_asm!(include_str!("gfni_c8_octa_b25.S"));

/// Composed fold of one octa-major window block (see `gfni_c4_octa.S`):
/// `block` holds 64 qwords, qword `8 * (4h + m) + j` = byte `j` of row-group
/// `4h + m` across the eight compressions of an octa. Returns
/// `[h0 lanes 0..3, h0 lanes 4..7, h1 lanes 0..3, h1 lanes 4..7]`, one F128
/// per compression: the values `gfni_fold64_rows_c4_lm_registers` returns for
/// the same row-groups, with no input gather.
///
/// # Safety
/// `block` is readable for 512 bytes; AVX-512F/VBMI and GFNI are enabled.
#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[inline(always)]
pub(crate) unsafe fn gfni_fold_octa_block_c4_registers(
    block: *const u8,
    m: &CFoldMats,
) -> [core::arch::x86_64::__m512i; 4] {
    use core::arch::x86_64::*;
    unsafe {
        let a: __m512i;
        let b: __m512i;
        let c: __m512i;
        let d: __m512i;
        core::arch::asm!(
            "call {kernel}",
            kernel = sym flock_gfni_c4_octa_register_result,
            in("rdi") block,
            in("rsi") m.1.as_ptr(),
            out("zmm0") _, out("zmm1") _, out("zmm2") _, out("zmm3") _,
            out("zmm4") _, out("zmm5") _, out("zmm6") _, out("zmm7") _,
            out("zmm8") a, out("zmm9") b, out("zmm10") c, out("zmm11") d,
            // The kernel writes no memory; the block and matrices are read-only.
            options(pure, readonly),
        );
        [a, b, c, d]
    }
}

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
/// Matrix byte offsets of the stored B window slots for
/// `flock_gfni_c4_octa_b25_register_result`: `[w - 2][s]` = 64 * the in-half
/// qword index of slot `s` (zero pads name matrix 0; their data is zero).
static OCTA_B25_C4_OFFS: [[u16; 50]; 28] = {
    use crate::zerocheck::octa_layout::B_SLOT_Q;
    let mut t = [[0u16; 50]; 28];
    let mut w = 0;
    while w < 28 {
        let mut i = 0;
        while i < 50 {
            if B_SLOT_Q[w][i] != 0xff {
                t[w][i] = 64 * B_SLOT_Q[w][i] as u16;
            }
            i += 1;
        }
        w += 1;
    }
    t
};

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
/// Plane constants of B's structurally all-ones qwords under one composed
/// matrix set: `[w - 2] = [h0 low, h0 high, h1 low, h1 high]`.
#[repr(C, align(64))]
pub(crate) struct OctaBC4Kappa(pub(crate) [[[u64; 8]; 4]; 28]);

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
impl OctaBC4Kappa {
    /// The constants for `m`: for each window and half, the XOR over its
    /// known-one qwords of the matrices' images of an all-ones byte.
    pub(crate) fn new(m: &CFoldMats) -> Box<Self> {
        use crate::zerocheck::octa_layout::B_KNOWN_ONES;
        use core::arch::x86_64::*;
        let mut k = Box::new(Self([[[0u64; 8]; 4]; 28]));
        // SAFETY: the cfg guarantees AVX-512F and GFNI.
        unsafe {
            let ones = _mm512_set1_epi8(-1);
            for w in 2..30usize {
                for h in 0..2usize {
                    let (mut lo, mut hi) = (_mm512_setzero_si512(), _mm512_setzero_si512());
                    for q in 0..32usize {
                        if (B_KNOWN_ONES[w] >> (32 * h + q)) & 1 == 1 {
                            lo = _mm512_xor_si512(lo, _mm512_gf2p8affine_epi64_epi8::<0>(ones, _mm512_loadu_si512(m.1[q].as_ptr().cast())));
                            hi = _mm512_xor_si512(hi, _mm512_gf2p8affine_epi64_epi8::<0>(ones, _mm512_loadu_si512(m.1[32 + q].as_ptr().cast())));
                        }
                    }
                    _mm512_storeu_si512(k.0[w - 2][2 * h].as_mut_ptr().cast(), lo);
                    _mm512_storeu_si512(k.0[w - 2][2 * h + 1].as_mut_ptr().cast(), hi);
                }
            }
        }
        k
    }
}

/// Composed fold of one stored B window `w` (2..=29) of the octa-major
/// stream: the values [`gfni_fold_octa_block_c4_registers`] returns for the
/// window's full block, from its 400 stored bytes and the constants of its
/// all-ones qwords.
///
/// # Safety
/// `win` is readable for 400 bytes; `kappa` was built from `m`; AVX-512F/VBMI
/// and GFNI are enabled.
#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[inline(always)]
pub(crate) unsafe fn gfni_fold_octa_b25_c4_registers(
    win: *const u8,
    w: usize,
    m: &CFoldMats,
    kappa: &OctaBC4Kappa,
) -> [core::arch::x86_64::__m512i; 4] {
    use core::arch::x86_64::*;
    debug_assert!((2..30).contains(&w));
    unsafe {
        let a: __m512i;
        let b: __m512i;
        let c: __m512i;
        let d: __m512i;
        core::arch::asm!(
            "call {kernel}",
            kernel = sym flock_gfni_c4_octa_b25_register_result,
            in("rdi") win,
            in("rsi") m.1.as_ptr(),
            in("rdx") OCTA_B25_C4_OFFS.as_ptr().add(w - 2),
            in("rcx") kappa.0.as_ptr().add(w - 2),
            out("rax") _, out("r8") _,
            out("zmm0") _, out("zmm1") _, out("zmm2") _, out("zmm3") _,
            out("zmm4") _, out("zmm5") _, out("zmm6") _, out("zmm7") _,
            out("zmm8") a, out("zmm9") b, out("zmm10") c, out("zmm11") d,
            // The kernel writes no memory; every input is read-only.
            options(pure, readonly),
        );
        [a, b, c, d]
    }
}

/// Composed 8-row (`rho3`-baked) fold of two consecutive 512-byte octa-major
/// window blocks: returns `[blk0 lanes 0..3, blk0 lanes 4..7, blk1 lanes 0..3, blk1 lanes 4..7]`.
#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[inline(always)]
pub(crate) unsafe fn gfni_fold_octa_block_pair2_c8_registers(
    blocks: *const u8,
    m: &CFoldMats8,
) -> [core::arch::x86_64::__m512i; 4] {
    use core::arch::x86_64::*;
    unsafe {
        let a: __m512i;
        let b: __m512i;
        let c: __m512i;
        let d: __m512i;
        core::arch::asm!(
            "call {kernel}",
            kernel = sym flock_gfni_c8_octa_pair2_register_result,
            in("rdi") blocks,
            in("rsi") m.0.as_ptr(),
            out("rax") _, out("rcx") _, out("rdx") _,
            out("zmm0") _, out("zmm1") _, out("zmm2") _, out("zmm3") _,
            out("zmm4") _, out("zmm5") _, out("zmm6") _, out("zmm7") _,
            out("zmm8") a, out("zmm9") b, out("zmm10") c, out("zmm11") d,
            options(pure, readonly),
        );
        [a, b, c, d]
    }
}

/// Composed 8-row (`rho3`-baked) fold of one 512-byte octa-major window block:
/// returns `[lanes 0..3, lanes 4..7]`.
/// Composed 8-row GFNI fold of row-group 0 (first 64 bytes) of one octa block
/// (window 30 of A, where row-groups 1..7 are structurally zero).
#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[inline(always)]
pub(crate) unsafe fn gfni_fold_octa_block_g0_c8_registers(
    block: *const u8,
    m: &CFoldMats8,
) -> [core::arch::x86_64::__m512i; 2] {
    use core::arch::x86_64::*;
    unsafe {
        let a: __m512i;
        let b: __m512i;
        core::arch::asm!(
            "call {kernel}",
            kernel = sym flock_gfni_c8_octa_g0_register_result,
            in("rdi") block,
            in("rsi") m.0.as_ptr(),
            out("rax") _, out("rcx") _, out("rdx") _,
            out("zmm0") _, out("zmm1") _, out("zmm2") _, out("zmm3") _,
            out("zmm4") _, out("zmm5") _, out("zmm6") _, out("zmm7") _,
            out("zmm8") a, out("zmm9") b,
            options(pure, readonly),
        );
        [a, b]
    }
}

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[inline(always)]
pub(crate) unsafe fn gfni_fold_octa_block_single_c8_registers(
    block: *const u8,
    m: &CFoldMats8,
) -> [core::arch::x86_64::__m512i; 2] {
    use core::arch::x86_64::*;
    unsafe {
        let a: __m512i;
        let b: __m512i;
        core::arch::asm!(
            "call {kernel}",
            kernel = sym flock_gfni_c8_octa_single_register_result,
            in("rdi") block,
            in("rsi") m.0.as_ptr(),
            out("rax") _, out("rcx") _, out("rdx") _,
            out("zmm0") _, out("zmm1") _, out("zmm2") _, out("zmm3") _,
            out("zmm4") _, out("zmm5") _, out("zmm6") _, out("zmm7") _,
            out("zmm8") a, out("zmm9") b,
            options(pure, readonly),
        );
        [a, b]
    }
}

/// Matrix byte offsets of the stored B window slots for
/// `flock_gfni_c8_octa_b25_register_result`:
/// `t[w - 2][s] = 64 * B_SLOT_Q[w - 2][s]` (0..4032) for live slots `0..B_WIN_SLOTS[w - 2]`.
#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
static OCTA_B25_C8_OFFS: [[u16; 50]; 28] = {
    use crate::zerocheck::octa_layout::B_SLOT_Q;
    let mut t = [[0u16; 50]; 28];
    let mut w = 0;
    while w < 28 {
        let mut i = 0;
        while i < 50 {
            if B_SLOT_Q[w][i] != 0xff {
                t[w][i] = 64 * B_SLOT_Q[w][i] as u16;
            }
            i += 1;
        }
        w += 1;
    }
    t
};

/// `rho3`-baked plane constants of B's structurally all-ones qwords:
/// `[w - 2] = [lo, hi]` (3.5 KiB total).
#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[repr(C, align(64))]
pub(crate) struct OctaBC8Kappa(pub(crate) [[[u64; 8]; 2]; 28]);

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
impl OctaBC8Kappa {
    pub(crate) fn new(m: &CFoldMats8) -> Box<Self> {
        use crate::zerocheck::octa_layout::B_KNOWN_ONES;
        use core::arch::x86_64::*;
        let mut k = Box::new(Self([[[0u64; 8]; 2]; 28]));
        unsafe {
            let ones = _mm512_set1_epi8(-1);
            for w in 2..30usize {
                let (mut lo, mut hi) = (_mm512_setzero_si512(), _mm512_setzero_si512());
                for q in 0..64usize {
                    if (B_KNOWN_ONES[w] >> q) & 1 == 1 {
                        lo = _mm512_xor_si512(
                            lo,
                            _mm512_gf2p8affine_epi64_epi8::<0>(ones, _mm512_loadu_si512(m.0[q].as_ptr().cast())),
                        );
                        hi = _mm512_xor_si512(
                            hi,
                            _mm512_gf2p8affine_epi64_epi8::<0>(ones, _mm512_loadu_si512(m.0[64 + q].as_ptr().cast())),
                        );
                    }
                }
                _mm512_storeu_si512(k.0[w - 2][0].as_mut_ptr().cast(), lo);
                _mm512_storeu_si512(k.0[w - 2][1].as_mut_ptr().cast(), hi);
            }
        }
        k
    }
}

/// Composed 8-row (`rho3`-baked) fold of one stored B window `w` (2..=29) of
/// the octa-major stream: returns `[lanes 0..3, lanes 4..7]`.
#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[inline(always)]
pub(crate) unsafe fn gfni_fold_octa_b25_c8_registers(
    win: *const u8,
    w: usize,
    m: &CFoldMats8,
    kappa: &OctaBC8Kappa,
) -> [core::arch::x86_64::__m512i; 2] {
    use crate::zerocheck::octa_layout::B_WIN_SLOTS;
    use core::arch::x86_64::*;
    debug_assert!((2..30).contains(&w));
    unsafe {
        let a: __m512i;
        let b: __m512i;
        core::arch::asm!(
            "call {kernel}",
            kernel = sym flock_gfni_c8_octa_b25_register_result,
            in("rdi") win,
            in("rsi") m.0.as_ptr(),
            in("rdx") OCTA_B25_C8_OFFS.as_ptr().add(w - 2),
            in("rcx") kappa.0.as_ptr().add(w - 2),
            inout("r9") B_WIN_SLOTS[w - 2] => _,
            out("rax") _, out("r8") _, out("r10") _, out("r11") _,
            out("zmm0") _, out("zmm1") _, out("zmm2") _, out("zmm3") _,
            out("zmm4") _, out("zmm5") _,
            out("zmm8") a, out("zmm9") b,
            options(pure, readonly),
        );
        [a, b]
    }
}

/// Cache-line-aligned 3-phase run plan for `flock_gfni_c8_octa_b_pair2_register_result`:
/// for each even B window pair `(w0, w0 + 1)` (`p = (w0 - 2) / 2 in 0..14`), packs
/// `[q0: u8, d0: u8, d1: u8, n: u8]` descriptors in three `n == 0`-terminated phases:
/// (1) shared `(w0, w0 + 1)` runs, (2) `w0`-only runs, (3) `w1`-only runs.
#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[repr(C, align(64))]
struct OctaBPairPlan([[u32; 16]; 14]);

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
static OCTA_B_PAIR_PLAN: OctaBPairPlan = {
    use crate::zerocheck::octa_layout::B_KNOWN_ONES;
    let mut plan = [[0u32; 16]; 14];
    let mut p = 0usize;
    while p < 14 {
        let w0 = 2 + 2 * p;
        let w1 = w0 + 1;
        let l0 = !B_KNOWN_ONES[w0];
        let l1 = !B_KNOWN_ONES[w1];
        let mut s0 = [0u8; 64];
        let mut s1 = [0u8; 64];
        let mut c0 = 0u8;
        let mut c1 = 0u8;
        let mut q = 0usize;
        while q < 64 {
            if ((l0 >> q) & 1) != 0 {
                s0[q] = c0;
                c0 += 1;
            }
            if ((l1 >> q) & 1) != 0 {
                s1[q] = c1;
                c1 += 1;
            }
            q += 1;
        }
        let mut out = 0usize;
        let wants = [3u64, 1u64, 2u64];
        let mut ph = 0usize;
        while ph < 3 {
            let want = wants[ph];
            let mut qq = 0usize;
            while qq < 64 {
                let m = ((l0 >> qq) & 1) | (((l1 >> qq) & 1) << 1);
                if m != want {
                    qq += 1;
                    continue;
                }
                let q0 = qq;
                while qq < 64 && (((l0 >> qq) & 1) | (((l1 >> qq) & 1) << 1)) == want {
                    qq += 1;
                }
                let ln = (qq - q0) as u32;
                let d0 = s0[q0] as u32;
                let d1 = s1[q0] as u32;
                plan[p][out] = (q0 as u32) | (d0 << 8) | (d1 << 16) | (ln << 24);
                out += 1;
            }
            plan[p][out] = 0;
            out += 1;
            ph += 1;
        }
        assert!(out <= 16);
        p += 1;
    }
    OctaBPairPlan(plan)
};

/// Composed 8-row (`rho3`-baked) fold of TWO consecutive stored B windows
/// `(w0, w0 + 1)` (`w0` even in `2..=28`) sharing `CFoldMats8` across all
/// common live qwords (~91.2% of slots): returns `[w0_lo, w0_hi, w1_lo, w1_hi]`.
#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[inline(always)]
pub(crate) unsafe fn gfni_fold_octa_b_pair2_c8_registers(
    win0: *const u8,
    win1: *const u8,
    w0: usize,
    m: &CFoldMats8,
    kappa: &OctaBC8Kappa,
) -> [core::arch::x86_64::__m512i; 4] {
    use core::arch::x86_64::*;
    debug_assert!((2..30).contains(&w0) && w0.is_multiple_of(2));
    unsafe {
        let a: __m512i;
        let b: __m512i;
        let c: __m512i;
        let d: __m512i;
        core::arch::asm!(
            "call {kernel}",
            kernel = sym flock_gfni_c8_octa_b_pair2_register_result,
            in("rdi") win0,
            in("rsi") m.0.as_ptr(),
            inout("rdx") OCTA_B_PAIR_PLAN.0.as_ptr().add((w0 - 2) / 2) => _,
            inout("rcx") kappa.0.as_ptr().add(w0 - 2) => _,
            in("r9") win1,
            out("rax") _, out("r8") _, out("r10") _, out("r11") _,
            out("zmm0") _, out("zmm1") _, out("zmm2") _, out("zmm3") _,
            out("zmm4") _, out("zmm5") _, out("zmm6") _, out("zmm7") _,
            out("zmm8") a, out("zmm9") b, out("zmm10") c, out("zmm11") d,
            options(pure, readonly),
        );
        [a, b, c, d]
    }
}

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[repr(C, align(64))]
struct OctaBPairFlatPlan([[u32; 24]; 14]);

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
static OCTA_B_PAIR_FLAT_PLAN: OctaBPairFlatPlan = {
    use crate::zerocheck::octa_layout::B_KNOWN_ONES;
    let mut plan = [[0u32; 24]; 14];
    let mut p = 0usize;
    while p < 14 {
        let w0 = 2 + 2 * p;
        let w1 = w0 + 1;
        let l0 = !B_KNOWN_ONES[w0];
        let l1 = !B_KNOWN_ONES[w1];
        let mut s0 = [0u8; 64];
        let mut s1 = [0u8; 64];
        let mut c0 = 0u8;
        let mut c1 = 0u8;
        let mut q = 0usize;
        while q < 64 {
            if ((l0 >> q) & 1) != 0 {
                s0[q] = c0;
                c0 += 1;
            }
            if ((l1 >> q) & 1) != 0 {
                s1[q] = c1;
                c1 += 1;
            }
            q += 1;
        }
        let mut out = 0usize;
        let mut b_odds = [(0u8, 0u8, 0u8); 8];
        let mut n_b_odds = 0usize;
        let mut qq = 0usize;
        while qq < 64 {
            if (((l0 >> qq) & 1) & ((l1 >> qq) & 1)) == 0 {
                qq += 1;
                continue;
            }
            let q0 = qq;
            while qq < 64 && (((l0 >> qq) & 1) & ((l1 >> qq) & 1)) != 0 {
                qq += 1;
            }
            let ln = qq - q0;
            if ln >= 2 {
                let np = (ln >> 1) as u32;
                plan[p][out] = (q0 as u32)
                    | ((s0[q0] as u32) << 8)
                    | ((s1[q0] as u32) << 16)
                    | (np << 24);
                out += 1;
            }
            if (ln & 1) != 0 {
                let qo = qq - 1;
                b_odds[n_b_odds] = (qo as u8, s0[qo], s1[qo]);
                n_b_odds += 1;
            }
        }
        plan[p][out] = 0;
        out += 1;
        assert!(n_b_odds <= 3);
        if n_b_odds >= 2 {
            let (qa, d0a, d1a) = b_odds[0];
            let (qb, d0b, d1b) = b_odds[1];
            plan[p][out] =
                (qa as u32) | ((d0a as u32) << 8) | ((d1a as u32) << 16) | (1u32 << 24);
            out += 1;
            plan[p][out] = (qb as u32) | ((d0b as u32) << 8) | ((d1b as u32) << 16);
            out += 1;
        } else {
            plan[p][out] = 0;
            out += 1;
        }
        let mut w0_q = [(0u8, 0u8); 32];
        let mut n_w0 = 0usize;
        let mut w1_q = [(0u8, 0u8); 32];
        let mut n_w1 = 0usize;
        let mut k = 0usize;
        while k < 64 {
            let m = ((l0 >> k) & 1) | (((l1 >> k) & 1) << 1);
            if m == 1 {
                w0_q[n_w0] = (k as u8, s0[k]);
                n_w0 += 1;
            } else if m == 2 {
                w1_q[n_w1] = (k as u8, s1[k]);
                n_w1 += 1;
            }
            k += 1;
        }
        if (n_b_odds & 1) != 0 {
            let (qo, d0o, d1o) = b_odds[n_b_odds - 1];
            w0_q[n_w0] = (qo, d0o);
            n_w0 += 1;
            w1_q[n_w1] = (qo, d1o);
            n_w1 += 1;
        }
        let mut i = 0usize;
        while i + 1 < n_w0 {
            plan[p][out] = (w0_q[i].0 as u32)
                | ((w0_q[i].1 as u32) << 8)
                | ((w0_q[i + 1].0 as u32) << 16)
                | ((w0_q[i + 1].1 as u32) << 24);
            out += 1;
            i += 2;
        }
        if i < n_w0 {
            plan[p][out] = (w0_q[i].0 as u32) | ((w0_q[i].1 as u32) << 8) | (0xffu32 << 16);
            out += 1;
        } else {
            plan[p][out] = 0xffu32;
            out += 1;
        }
        let mut j = 0usize;
        while j + 1 < n_w1 {
            plan[p][out] = (w1_q[j].0 as u32)
                | ((w1_q[j].1 as u32) << 8)
                | ((w1_q[j + 1].0 as u32) << 16)
                | ((w1_q[j + 1].1 as u32) << 24);
            out += 1;
            j += 2;
        }
        if j < n_w1 {
            plan[p][out] = (w1_q[j].0 as u32) | ((w1_q[j].1 as u32) << 8) | (0xffu32 << 16);
            out += 1;
        } else {
            plan[p][out] = 0xffu32;
            out += 1;
        }
        assert!(out <= 24);
        p += 1;
    }
    OctaBPairFlatPlan(plan)
};

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[inline(always)]
fn r345_b_pair2_flat_enabled() -> bool {
    false
}

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[inline(always)]
pub(crate) unsafe fn gfni_fold_octa_b_pair2_flat_c8_registers(
    win0: *const u8,
    win1: *const u8,
    w0: usize,
    m: &CFoldMats8,
    kappa: &OctaBC8Kappa,
) -> [core::arch::x86_64::__m512i; 4] {
    use core::arch::x86_64::*;
    debug_assert!((2..30).contains(&w0) && w0.is_multiple_of(2));
    unsafe {
        let a: __m512i;
        let b: __m512i;
        let c: __m512i;
        let d: __m512i;
        core::arch::asm!(
            "call {kernel}",
            kernel = sym flock_gfni_c8_octa_b_pair2_flat_register_result,
            in("rdi") win0,
            in("rsi") m.0.as_ptr(),
            inout("rdx") OCTA_B_PAIR_FLAT_PLAN.0.as_ptr().add((w0 - 2) / 2) => _,
            inout("rcx") kappa.0.as_ptr().add(w0 - 2) => _,
            in("r9") win1,
            out("rax") _, out("r8") _, out("r10") _, out("r11") _,
            out("zmm0") _, out("zmm1") _, out("zmm2") _, out("zmm3") _,
            out("zmm4") _, out("zmm5") _, out("zmm6") _, out("zmm7") _,
            out("zmm8") a, out("zmm9") b, out("zmm10") c, out("zmm11") d,
            options(pure, readonly),
        );
        [a, b, c, d]
    }
}

/// Byte index that turns one canonical 64-byte line (qword g = row-group g,
/// byte j) of each of eight compressions into the octa-major block is not a
/// single permutation; tests build blocks with this scalar reference instead.
#[cfg(test)]
pub(crate) fn octa_block_from_lines(lines: &[[u8; 64]; 8]) -> [u8; 512] {
    let mut block = [0u8; 512];
    for (c, line) in lines.iter().enumerate() {
        for g in 0..8 {
            for j in 0..8 {
                block[8 * (8 * g + j) + c] = line[8 * g + j];
            }
        }
    }
    block
}

#[cfg(all(
    test,
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
mod octa_block_tests {
    use super::*;
    fn next(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

    /// The octa kernel must return, for compression c and half h, exactly what
    /// the gathering kernel returns for line c and half h when the eight lines
    /// it folds are those eight compressions' lines.
    #[test]
    fn octa_block_kernel_matches_gathering_kernel() {
        use crate::field::gf2_128::x86_64::f128x4_extract;
        let mut s = 0x9d2c_5680_1f3a_77b1u64;
        for case in 0..64 {
            let data: Vec<F128> = (0..2048).map(|_| F128::new(next(&mut s), next(&mut s))).collect();
            let coeffs: [F128; 4] = std::array::from_fn(|_| F128::new(next(&mut s), next(&mut s)));
            let mats = build_cfold_mats(&data, coeffs);
            let mut lines = [[0u8; 64]; 8];
            for line in lines.iter_mut() { for b in line.iter_mut() { *b = next(&mut s) as u8; } }
            #[repr(C, align(64))]
            struct A512([u8; 512]);
            let mut canon = A512([0; 512]);
            for (l, line) in lines.iter().enumerate() { canon.0[64 * l..64 * l + 64].copy_from_slice(line); }
            let block = A512(octa_block_from_lines(&lines));
            unsafe {
                // Gathering kernel: [pass 0 h0 (lines 0,2,4,6), pass 0 h1, pass 1 h0 (lines 1,3,5,7), pass 1 h1].
                let want = gfni_fold64_rows_c4_lm_registers(canon.0.as_ptr(), &mats);
                let got = gfni_fold_octa_block_c4_registers(block.0.as_ptr(), &mats);
                let want: [[F128; 4]; 4] = std::array::from_fn(|i| f128x4_extract(want[i]));
                let got: [[F128; 4]; 4] = std::array::from_fn(|i| f128x4_extract(got[i]));
                for h in 0..2 {
                    for c in 0..8 {
                        assert_eq!(got[2 * h + c / 4][c % 4], want[2 * (c & 1) + h][c >> 1], "case={case} h={h} c={c}");
                    }
                }
            }
        }
    }
}

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[inline(always)]
unsafe fn gfni_fold64_rows_c4_lm_registers_k<const MAH: bool>(
    rows: *const u8,
    m: &CFoldMats,
) -> [core::arch::x86_64::__m512i; 4] {
    use core::arch::x86_64::*;
    let a: __m512i;
    let b: __m512i;
    let c: __m512i;
    let d: __m512i;
    unsafe {
        if MAH {
            core::arch::asm!(
                "call {kernel}",
                kernel = sym flock_gfni_c4_lm_register_result_m,
                in("rdi") rows,
                in("rsi") m.1.as_ptr(),
                lateout("rax") _,
                out("zmm0") _, out("zmm1") _, out("zmm2") _, out("zmm3") _,
                out("zmm4") _, out("zmm5") _, out("zmm6") _, out("zmm7") _,
                out("zmm8") a, out("zmm9") b, out("zmm10") c, out("zmm11") d,
                options(pure,readonly),
            );
        } else {
            core::arch::asm!(
                "call {kernel}",
                kernel = sym flock_gfni_c4_lm_register_result,
                in("rdi") rows,
                in("rsi") m.1.as_ptr(),
                lateout("rax") _,
                out("zmm0") _, out("zmm1") _, out("zmm2") _, out("zmm3") _,
                out("zmm4") _, out("zmm5") _, out("zmm6") _, out("zmm7") _,
                out("zmm8") a, out("zmm9") b, out("zmm10") c, out("zmm11") d,
                options(pure,readonly),
            );
        }
    }
    [a, b, c, d]
}

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[inline(always)]
unsafe fn gfni_fold32_rows_c4_lm_registers_k<const MAH: bool>(
    rows: *const u8,
    m: &CFoldMats,
) -> [core::arch::x86_64::__m512i; 2] {
    use core::arch::x86_64::*;
    let lo: __m512i;
    let hi: __m512i;
    unsafe {
        if MAH {
            core::arch::asm!(
                "call {kernel}",
                kernel = sym flock_gfni_c4_pass4_register_result_m,
                in("rdi") rows,
                in("rsi") m.1.as_ptr(),
                lateout("rax") _,
                out("zmm0") _, out("zmm1") _, out("zmm2") _, out("zmm3") _,
                out("zmm4") _, out("zmm5") _, out("zmm6") _, out("zmm7") _,
                out("zmm8") lo, out("zmm9") hi,
                options(pure,readonly),
            );
        } else {
            core::arch::asm!(
                "call {kernel}",
                kernel = sym flock_gfni_c4_pass4_register_result,
                in("rdi") rows,
                in("rsi") m.1.as_ptr(),
                lateout("rax") _,
                out("zmm0") _, out("zmm1") _, out("zmm2") _, out("zmm3") _,
                out("zmm4") _, out("zmm5") _, out("zmm6") _, out("zmm7") _,
                out("zmm8") lo, out("zmm9") hi,
                options(pure,readonly),
            );
        }
    }
    [lo, hi]
}

pub(crate) fn zc_r5_pfd() -> u8 {
    static PFD: std::sync::LazyLock<u8> = std::sync::LazyLock::new(|| {
        if std::env::var_os("FLOCK_NO_R5_PF1").is_some() {
            return 3;
        }
        match std::env::var("FLOCK_R5_PFD").as_deref() {
            Ok("2") => 2,
            Ok("3") => 3,
            _ => 1,
        }
    });
    *PFD
}

pub(crate) fn zc_r5_mahk_enabled() -> bool {
    static ON: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
        cfg!(target_os = "linux") && std::env::var_os("FLOCK_NO_R5_MAHK").is_none()
    });
    *ON
}

/// One pass of [`gfni_fold64_rows_c4_lm_registers`] over four contiguous
/// lines (32 packed rows): `[rows 0..4 folds, rows 4..8 folds]` of each line,
/// lane `t` = line `t`. Half the two-pass kernel's GFNI work.
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[inline(always)]
unsafe fn gfni_fold32_rows_c4_lm_registers(
    rows: *const u8,
    m: &CFoldMats,
) -> [core::arch::x86_64::__m512i; 2] {
    use core::arch::x86_64::*;
    #[cfg(target_os = "linux")]
    unsafe {
        if *crate::MAH_ASM_C4 {
            let lo: __m512i;
            let hi: __m512i;
            core::arch::asm!(
                "call {kernel}",
                kernel = sym flock_gfni_c4_pass4_register_result_m,
                in("rdi") rows,
                in("rsi") m.1.as_ptr(),
                lateout("rax") _,
                out("zmm0") _, out("zmm1") _, out("zmm2") _, out("zmm3") _,
                out("zmm4") _, out("zmm5") _, out("zmm6") _, out("zmm7") _,
                out("zmm8") lo, out("zmm9") hi,
                options(pure,readonly),
            );
            return [lo, hi];
        }
        let lo: __m512i;
        let hi: __m512i;
        core::arch::asm!(
            "call {kernel}",
            kernel = sym flock_gfni_c4_pass4_register_result,
            in("rdi") rows,
            in("rsi") m.1.as_ptr(),
            lateout("rax") _,
            out("zmm0") _, out("zmm1") _, out("zmm2") _, out("zmm3") _,
            out("zmm4") _, out("zmm5") _, out("zmm6") _, out("zmm7") _,
            out("zmm8") lo, out("zmm9") hi,
            // Only the private return stack is written; rows and matrices are read-only.
            options(pure,readonly),
        );
        [lo, hi]
    }
    // Same definition through the two-pass fold: its even line slots are one pass.
    #[cfg(not(target_os = "linux"))]
    unsafe {
        let mut wide = [0u8; 512];
        for t in 0..4 {
            core::ptr::copy_nonoverlapping(rows.add(64 * t), wide.as_mut_ptr().add(128 * t), 64);
        }
        let [lo, hi, _, _] = gfni_fold64_rows_c4_lm_registers(wide.as_ptr(), m);
        [lo, hi]
    }
}


#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[inline(always)]
unsafe fn gfni_fold64_rows_c4_lm_registers(
    rows: *const u8,
    m: &CFoldMats,
) -> [core::arch::x86_64::__m512i; 4] {
    use core::arch::x86_64::*;
    #[cfg(target_os = "linux")]
    unsafe {
        if *crate::MAH_ASM_C4 {
            let a: __m512i;
            let b: __m512i;
            let c: __m512i;
            let d: __m512i;
            core::arch::asm!(
                "call {kernel}",
                kernel = sym flock_gfni_c4_lm_register_result_m,
                in("rdi") rows,
                in("rsi") m.1.as_ptr(),
                lateout("rax") _,
                out("zmm0") _, out("zmm1") _, out("zmm2") _, out("zmm3") _,
                out("zmm4") _, out("zmm5") _, out("zmm6") _, out("zmm7") _,
                out("zmm8") a, out("zmm9") b, out("zmm10") c, out("zmm11") d,
                options(pure,readonly),
            );
            return [a, b, c, d];
        }
        let a: __m512i;
        let b: __m512i;
        let c: __m512i;
        let d: __m512i;
        core::arch::asm!(
            "call {kernel}",
            kernel = sym flock_gfni_c4_lm_register_result,
            in("rdi") rows,
            in("rsi") m.1.as_ptr(),
            lateout("rax") _,
            out("zmm0") _, out("zmm1") _, out("zmm2") _, out("zmm3") _,
            out("zmm4") _, out("zmm5") _, out("zmm6") _, out("zmm7") _,
            out("zmm8") a, out("zmm9") b, out("zmm10") c, out("zmm11") d,
            // Only the private return stack is written; rows and matrices are read-only.
            options(pure,readonly),
        );
        [a, b, c, d]
    }
    #[cfg(not(target_os = "linux"))]
    unsafe {
        let mut result = [_mm512_setzero_si512(); 4];
        gfni_fold64_rows_masked_c4_bcast_lm_rust(rows, m, result.as_mut_ptr().cast(), 0);
        result
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[inline]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
pub(crate) unsafe fn gfni_fold64_rows_masked_c4_bcast_lm(
    rows: *const u8,
    m: &CFoldMats,
    out: *mut F128,
    dead_lines: u8,
) {
    #[cfg(target_os = "linux")]
    if dead_lines == 0 {
        if *crate::MAH_ASM_C4 {
            unsafe {
                core::arch::asm!(
                    "call {kernel}",
                    kernel = sym flock_gfni_c4_lm_preserving_m,
                    in("rdi") rows,
                    in("rsi") m.1.as_ptr(),
                    in("rdx") out,
                    lateout("rax") _,
                    out("zmm0") _, out("zmm1") _, out("zmm2") _, out("zmm3") _,
                    out("zmm4") _, out("zmm5") _, out("zmm6") _, out("zmm7") _,
                    out("zmm8") _, out("zmm9") _, out("zmm10") _, out("zmm11") _,
                );
            }
            return;
        }
        unsafe {
            core::arch::asm!(
                "call {kernel}",
                kernel = sym flock_gfni_c4_lm_preserving,
                in("rdi") rows,
                in("rsi") m.1.as_ptr(),
                in("rdx") out,
                lateout("rax") _,
                out("zmm0") _,
                out("zmm1") _,
                out("zmm2") _,
                out("zmm3") _,
                out("zmm4") _,
                out("zmm5") _,
                out("zmm6") _,
                out("zmm7") _,
                out("zmm8") _,
                out("zmm9") _,
                out("zmm10") _,
                out("zmm11") _,
            );
        }
        return;
    }
    unsafe { gfni_fold64_rows_masked_c4_bcast_lm_rust(rows, m, out, dead_lines) }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[inline(never)]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
unsafe fn gfni_fold64_rows_masked_c4_bcast_lm_rust(
    rows: *const u8,
    m: &CFoldMats,
    out: *mut F128,
    dead_lines: u8,
) {
    use core::arch::x86_64::*;
    unsafe {
        let mut z = [_mm512_setzero_si512(); 8];
        if dead_lines == 0 {
            for (i, slot) in z.iter_mut().enumerate() {
                *slot = _mm512_loadu_si512(rows.add(64 * i) as *const __m512i);
            }
        } else {
            for (i, slot) in z.iter_mut().enumerate() {
                if dead_lines & (1u8 << i) == 0 {
                    *slot = _mm512_loadu_si512(rows.add(64 * i) as *const __m512i);
                }
            }
        }

        #[repr(C, align(64))]
        struct Octs([u64; 64]);
        let mut octs = core::mem::MaybeUninit::<Octs>::uninit();
        let op = octs.as_mut_ptr().cast::<u64>();
        let oct_even = _mm512_loadu_si512(C4_LM_OCT_EVEN.as_ptr() as *const __m512i);
        let oct_odd = _mm512_loadu_si512(C4_LM_OCT_ODD.as_ptr() as *const __m512i);

        let gather = |p: usize, s0: __m512i, s1: __m512i, s2: __m512i, s3: __m512i| {
            let g1_lo = _mm512_setr_epi64(0, 4, 8, 12, 1, 5, 9, 13);
            let g1_hi = _mm512_setr_epi64(2, 6, 10, 14, 3, 7, 11, 15);
            let p01 = _mm512_permutex2var_epi64(s0, g1_lo, s1);
            let p23 = _mm512_permutex2var_epi64(s0, g1_hi, s1);
            let p45 = _mm512_permutex2var_epi64(s2, g1_lo, s3);
            let p67 = _mm512_permutex2var_epi64(s2, g1_hi, s3);
            let base = op.add(32 * p);
            let oct = |a: usize, v: __m512i| {
                _mm512_storeu_si512(base.add(8 * a) as *mut __m512i, v)
            };
            oct(0, _mm512_permutex2var_epi8(p01, oct_even, p45));
            oct(1, _mm512_permutex2var_epi8(p01, oct_odd, p45));
            oct(2, _mm512_permutex2var_epi8(p23, oct_even, p67));
            oct(3, _mm512_permutex2var_epi8(p23, oct_odd, p67));
        };
        gather(0, z[0], z[2], z[4], z[6]);
        gather(1, z[1], z[3], z[5], z[7]);

        let rp: *const u64 = core::hint::black_box(op as *const u64);
        let mp = m.1.as_ptr() as *const u64;
        let dst = out as *mut __m512i;
        let out_even = _mm512_loadu_si512(C4_LM_OUT_EVEN.as_ptr() as *const __m512i);
        let out_odd = _mm512_loadu_si512(C4_LM_OUT_ODD.as_ptr() as *const __m512i);

        macro_rules! pass {
            ($p:expr) => {{
                const P: usize = $p;
                let mp = core::hint::black_box(mp);
                let mut accp = [_mm512_setzero_si512(); 2];
                let mut accq = [_mm512_setzero_si512(); 2];
                for a in 0..4usize {
                    let b: [__m512i; 8] = core::array::from_fn(|j| {
                        _mm512_set1_epi64(*rp.add(32 * P + 8 * a + j) as i64)
                    });
                    let f: [[__m512i; 8]; 2] = core::array::from_fn(|hh| {
                        core::array::from_fn(|j| {
                            _mm512_gf2p8affine_epi64_epi8::<0>(
                                b[j],
                                _mm512_loadu_si512(
                                    mp.add(8 * (32 * hh + 8 * a + j)) as *const __m512i
                                ),
                            )
                        })
                    });
                    for hh in 0..2usize {
                        let g = f[hh];
                        let v1 = _mm512_ternarylogic_epi64::<0x96>(g[0], g[1], g[2]);
                        let v2 = _mm512_ternarylogic_epi64::<0x96>(g[3], g[4], g[5]);
                        let v3 = _mm512_ternarylogic_epi64::<0x96>(g[6], g[7], v1);
                        if a == 0 {
                            accp[hh] = v2;
                            accq[hh] = v3;
                        } else {
                            accp[hh] = _mm512_ternarylogic_epi64::<0x96>(accp[hh], accq[hh], v2);
                            accq[hh] = v3;
                        }
                    }
                }
                let r0 = _mm512_xor_si512(accp[0], accq[0]);
                let r1 = _mm512_xor_si512(accp[1], accq[1]);
                _mm512_storeu_si512(dst.add(2 * P), _mm512_permutex2var_epi8(r0, out_even, r1));
                _mm512_storeu_si512(dst.add(2 * P + 1), _mm512_permutex2var_epi8(r0, out_odd, r1));
            }};
        }
        pass!(0);
        pass!(1);
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
pub(crate) unsafe fn gfni_fold64_regs(
    z: [core::arch::x86_64::__m512i; 8],
    mats: &[u64; 128],
    out: *mut F128,
) {
    unsafe { gfni_fold64_regs_impl::<false>(z, mats, out) }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
unsafe fn gfni_fold64_regs_sigma(
    z: [core::arch::x86_64::__m512i; 8],
    mats: &[u64; 128],
    out: *mut F128,
) {
    unsafe { gfni_fold64_regs_impl::<true>(z, mats, out) }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "gfni"
))]
#[target_feature(enable = "avx512f,gfni")]
#[inline]
unsafe fn gfni_fold64_regs_impl<const SIGMA: bool>(
    z: [core::arch::x86_64::__m512i; 8],
    mats: &[u64; 128],
    out: *mut F128,
) {
    use core::arch::x86_64::*;
    unsafe {
        #[rustfmt::skip]
        const BT: [i8; 64] = [
            0, 8, 16, 24, 32, 40, 48, 56,  1, 9, 17, 25, 33, 41, 49, 57,
            2, 10, 18, 26, 34, 42, 50, 58,  3, 11, 19, 27, 35, 43, 51, 59,
            4, 12, 20, 28, 36, 44, 52, 60,  5, 13, 21, 29, 37, 45, 53, 61,
            6, 14, 22, 30, 38, 46, 54, 62,  7, 15, 23, 31, 39, 47, 55, 63,
        ];
        let bt = _mm512_loadu_si512(BT.as_ptr() as *const __m512i);
        let s2_lo = _mm512_setr_epi64(0, 1, 8, 9, 2, 3, 10, 11);
        let s2_hi = _mm512_setr_epi64(4, 5, 12, 13, 6, 7, 14, 15);
        let s3_lo = _mm512_setr_epi64(0, 1, 2, 3, 8, 9, 10, 11);
        let s3_hi = _mm512_setr_epi64(4, 5, 6, 7, 12, 13, 14, 15);

        let qword_transpose = |t: [__m512i; 8]| -> [__m512i; 8] {
            let e01 = _mm512_unpacklo_epi64(t[0], t[1]);
            let o01 = _mm512_unpackhi_epi64(t[0], t[1]);
            let e23 = _mm512_unpacklo_epi64(t[2], t[3]);
            let o23 = _mm512_unpackhi_epi64(t[2], t[3]);
            let e45 = _mm512_unpacklo_epi64(t[4], t[5]);
            let o45 = _mm512_unpackhi_epi64(t[4], t[5]);
            let e67 = _mm512_unpacklo_epi64(t[6], t[7]);
            let o67 = _mm512_unpackhi_epi64(t[6], t[7]);
            let h02_a = _mm512_permutex2var_epi64(e01, s2_lo, e23);
            let h46_a = _mm512_permutex2var_epi64(e01, s2_hi, e23);
            let h13_a = _mm512_permutex2var_epi64(o01, s2_lo, o23);
            let h57_a = _mm512_permutex2var_epi64(o01, s2_hi, o23);
            let h02_b = _mm512_permutex2var_epi64(e45, s2_lo, e67);
            let h46_b = _mm512_permutex2var_epi64(e45, s2_hi, e67);
            let h13_b = _mm512_permutex2var_epi64(o45, s2_lo, o67);
            let h57_b = _mm512_permutex2var_epi64(o45, s2_hi, o67);
            [
                _mm512_permutex2var_epi64(h02_a, s3_lo, h02_b), // plane 0
                _mm512_permutex2var_epi64(h13_a, s3_lo, h13_b), // plane 1
                _mm512_permutex2var_epi64(h02_a, s3_hi, h02_b), // plane 2
                _mm512_permutex2var_epi64(h13_a, s3_hi, h13_b), // plane 3
                _mm512_permutex2var_epi64(h46_a, s3_lo, h46_b), // plane 4
                _mm512_permutex2var_epi64(h57_a, s3_lo, h57_b), // plane 5
                _mm512_permutex2var_epi64(h46_a, s3_hi, h46_b), // plane 6
                _mm512_permutex2var_epi64(h57_a, s3_hi, h57_b), // plane 7
            ]
        };

        let mut t = [_mm512_setzero_si512(); 8];
        for (i, slot) in t.iter_mut().enumerate() {
            *slot = _mm512_permutexvar_epi8(bt, z[i]);
        }
        let mut p = qword_transpose(t);
        #[cfg(all(target_feature = "avx512vbmi", target_feature = "vpclmulqdq"))]
        if SIGMA {
            let sigma = _mm512_loadu_si512(SIGMA_C4.as_ptr() as *const __m512i);
            for slot in p.iter_mut() {
                *slot = _mm512_permutexvar_epi8(sigma, *slot);
            }
        }

        let plane = |k: usize| {
            let g = |j: usize| {
                _mm512_gf2p8affine_epi64_epi8::<0>(p[j], _mm512_set1_epi64(mats[j * 16 + k] as i64))
            };
            let v1 = _mm512_ternarylogic_epi64::<0x96>(g(0), g(1), g(2));
            let v2 = _mm512_ternarylogic_epi64::<0x96>(g(3), g(4), g(5));
            let v3 = _mm512_ternarylogic_epi64::<0x96>(g(6), g(7), v1);
            _mm512_xor_si512(v2, v3)
        };

        let lo_half = qword_transpose([
            plane(0),
            plane(1),
            plane(2),
            plane(3),
            plane(4),
            plane(5),
            plane(6),
            plane(7),
        ]);
        let hi_half = qword_transpose([
            plane(8),
            plane(9),
            plane(10),
            plane(11),
            plane(12),
            plane(13),
            plane(14),
            plane(15),
        ]);
        let il_lo = _mm512_setr_epi64(0, 8, 1, 9, 2, 10, 3, 11);
        let il_hi = _mm512_setr_epi64(4, 12, 5, 13, 6, 14, 7, 15);
        for i in 0..8 {
            let lo = _mm512_permutexvar_epi8(bt, lo_half[i]);
            let hi = _mm512_permutexvar_epi8(bt, hi_half[i]);
            let out_ptr = (out as *mut u8).add(128 * i) as *mut __m512i;
            _mm512_storeu_si512(out_ptr, _mm512_permutex2var_epi64(lo, il_lo, hi));
            _mm512_storeu_si512(out_ptr.add(1), _mm512_permutex2var_epi64(lo, il_hi, hi));
        }
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
unsafe fn gfni_fold64_regs_sigma_bcast(
    z: [core::arch::x86_64::__m512i; 8],
    mats: &[u64; 128],
    out: *mut F128,
) {
    unsafe { gfni_fold64_regs_sigma_bcast_gen::<false, false>(z, mats.as_ptr(), out, core::ptr::null()) }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
unsafe fn gfni_fold64_regs_sigma_bcast_gen<const MULTI: bool, const YS: bool>(
    z: [core::arch::x86_64::__m512i; 8],
    mats: *const u64,
    out: *mut F128,
    sp: *const R4SplitDst,
) {
    use core::arch::x86_64::*;
    unsafe {
        #[rustfmt::skip]
        const BT: [i8; 64] = [
            0, 8, 16, 24, 32, 40, 48, 56,  1, 9, 17, 25, 33, 41, 49, 57,
            2, 10, 18, 26, 34, 42, 50, 58,  3, 11, 19, 27, 35, 43, 51, 59,
            4, 12, 20, 28, 36, 44, 52, 60,  5, 13, 21, 29, 37, 45, 53, 61,
            6, 14, 22, 30, 38, 46, 54, 62,  7, 15, 23, 31, 39, 47, 55, 63,
        ];
        let bt = _mm512_loadu_si512(BT.as_ptr() as *const __m512i);
        #[repr(C, align(64))]
        struct Octs([u64; 64]);
        let mut octs = core::mem::MaybeUninit::<Octs>::uninit();
        let op = octs.as_mut_ptr().cast::<u64>();
        if YS {
            for g in 0..4 {
                let (z0, z1) = (z[2 * g], z[2 * g + 1]);
                _mm512_storeu_si512(
                    op.add(16 * g) as *mut __m512i,
                    _mm512_permutexvar_epi8(bt, _mm512_shuffle_i64x2::<0x88>(z0, z1)),
                );
                _mm512_storeu_si512(
                    op.add(16 * g + 8) as *mut __m512i,
                    _mm512_permutexvar_epi8(bt, _mm512_shuffle_i64x2::<0xDD>(z0, z1)),
                );
            }
        } else {
        for (i, zi) in z.iter().enumerate() {
            _mm512_storeu_si512(
                op.add(8 * i) as *mut __m512i,
                _mm512_permutexvar_epi8(bt, *zi),
            );
        }
        }
        let mp = mats;
        // lo1 (YS): each 8-row set holds rows {k, k+1, k+4, k+5} of both
        // halves, so its two outputs are already FoldCache ZMMs.
        let split = YS && !sp.is_null();
        let bt_out = if split {
            _mm512_loadu_si512(BT_SPLIT.as_ptr().cast::<__m512i>())
        } else if YS {
            bt
        } else {
            _mm512_loadu_si512(BT_NOYS.as_ptr().cast::<__m512i>())
        };
        for g in 0..4 {
            let mut a01 = [_mm512_setzero_si512(); 2];
            let mut a23 = [_mm512_setzero_si512(); 2];
            for half in 0..2 {
                let i = 2 * g + half;
                let b: [__m512i; 8] =
                    core::array::from_fn(|j| _mm512_set1_epi64(*op.add(8 * i + j) as i64));
                let mi = if MULTI { mp.add(128 * (i >> 1)) } else { mp };
                let plane = |h: usize| {
                    let aff = |j: usize| {
                        _mm512_gf2p8affine_epi64_epi8::<0>(
                            b[j],
                            _mm512_loadu_si512(mi.add(16 * j + 8 * h) as *const __m512i),
                        )
                    };
                    let v1 = _mm512_ternarylogic_epi64::<0x96>(aff(0), aff(1), aff(2));
                    let v2 = _mm512_ternarylogic_epi64::<0x96>(aff(3), aff(4), aff(5));
                    let v3 = _mm512_ternarylogic_epi64::<0x96>(aff(6), aff(7), v1);
                    _mm512_xor_si512(v2, v3)
                };
                let l = _mm512_permutexvar_epi8(bt_out, plane(0));
                let hh = _mm512_permutexvar_epi8(bt_out, plane(1));
                a01[half] = _mm512_unpacklo_epi64(l, hh);
                a23[half] = _mm512_unpackhi_epi64(l, hh);
            }
            let dst = (out as *mut __m512i).add(g);
            if YS {
                _mm512_storeu_si512(dst, a01[0]);
                _mm512_storeu_si512(dst.add(4), a23[0]);
                _mm512_storeu_si512(dst.add(8), a01[1]);
                _mm512_storeu_si512(dst.add(12), a23[1]);
                r4_split_emit4(sp, g, a01[0], a23[0], a01[1], a23[1]);
            } else {
                _mm512_storeu_si512(dst, _mm512_shuffle_i64x2::<0x44>(a01[0], a01[1]));
                _mm512_storeu_si512(dst.add(4), _mm512_shuffle_i64x2::<0xEE>(a01[0], a01[1]));
                _mm512_storeu_si512(dst.add(8), _mm512_shuffle_i64x2::<0x44>(a23[0], a23[1]));
                _mm512_storeu_si512(dst.add(12), _mm512_shuffle_i64x2::<0xEE>(a23[0], a23[1]));
            }
        }
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[inline]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
pub(crate) unsafe fn gfni_fold64_rows_tr_bcast_b_canonical(
    rows: *const u8,
    mats: &[u64; 128],
    out: *mut F128,
    group: u8,
    folded: F128,
) -> bool {
    unsafe { gfni_fold64_rows_tr_bcast_b_canonical_impl::<true>(rows, mats, out, group, folded) }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[inline]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
unsafe fn gfni_fold64_rows_tr_bcast_b_canonical_impl<const WRITE_CANONICAL: bool>(
    rows: *const u8,
    mats: &[u64; 128],
    out: *mut F128,
    group: u8,
    folded: F128,
) -> bool {
    use core::arch::x86_64::*;
    unsafe {
        let matches = match group {
            0 => {
                let z0 = _mm512_loadu_si512(rows.cast::<__m512i>());
                let z1 = _mm512_loadu_si512(rows.add(64).cast::<__m512i>());
                let ones = _mm512_set1_epi64(-1);
                _mm512_cmpeq_epi64_mask(_mm512_and_si512(z0, z1), ones) == 0xff
            }
            3 => {
                let z0 = _mm512_loadu_si512(rows.add(384).cast::<__m512i>());
                let z1 = _mm512_loadu_si512(rows.add(448).cast::<__m512i>());
                let expected = _mm512_setr_epi64(0x0001_ffff_ffff_ffff, 0, 0, 0, 0, 0, 0, 0);
                let different = _mm512_or_si512(_mm512_xor_si512(z0, expected), z1);
                _mm512_cmpeq_epi64_mask(different, _mm512_setzero_si512()) == 0xff
            }
            _ => false,
        };
        if !matches {
            gfni_fold64_rows_masked_tr_bcast(rows, mats, out, 0);
            return false;
        }
        gfni_fold64_rows_tr_bcast_b_canonical_readonly_leaf::<WRITE_CANONICAL, false>(
            rows,
            mats,
            out,
            group,
            folded,
            core::ptr::null(),
        );
        true
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[inline(never)]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
unsafe fn gfni_fold64_rows_tr_bcast_b_canonical_readonly_leaf<const WRITE_CANONICAL: bool, const YS: bool>(
    rows: *const u8,
    mats: &[u64; 128],
    out: *mut F128,
    group: u8,
    folded: F128,
    sp: *const R4SplitDst,
) {
    use core::arch::x86_64::*;
    debug_assert!(group == 0 || group == 3);
    unsafe {
        #[rustfmt::skip]
        const BT: [i8; 64] = [
            0, 8, 16, 24, 32, 40, 48, 56,  1, 9, 17, 25, 33, 41, 49, 57,
            2, 10, 18, 26, 34, 42, 50, 58,  3, 11, 19, 27, 35, 43, 51, 59,
            4, 12, 20, 28, 36, 44, 52, 60,  5, 13, 21, 29, 37, 45, 53, 61,
            6, 14, 22, 30, 38, 46, 54, 62,  7, 15, 23, 31, 39, 47, 55, 63,
        ];
        let bt = _mm512_loadu_si512(BT.as_ptr().cast::<__m512i>());
        #[repr(C, align(64))]
        struct Octs([u64; 64]);
        let mut octs = core::mem::MaybeUninit::<Octs>::uninit();
        let op = octs.as_mut_ptr().cast::<u64>();
        let skipped = usize::from(group);
        let first_g = if group == 0 { 1 } else { 0 };
        if YS {
            for relative in 0..3 {
                let g = first_g + relative;
                let z0 = _mm512_loadu_si512(rows.add(128 * g).cast::<__m512i>());
                let z1 = _mm512_loadu_si512(rows.add(128 * g + 64).cast::<__m512i>());
                _mm512_storeu_si512(
                    op.add(16 * g).cast::<__m512i>(),
                    _mm512_permutexvar_epi8(bt, _mm512_shuffle_i64x2::<0x88>(z0, z1)),
                );
                _mm512_storeu_si512(
                    op.add(16 * g + 8).cast::<__m512i>(),
                    _mm512_permutexvar_epi8(bt, _mm512_shuffle_i64x2::<0xDD>(z0, z1)),
                );
            }
        } else {
        for relative in 0..6 {
            let i = 2 * first_g + relative;
            let z = _mm512_loadu_si512(rows.add(64 * i).cast::<__m512i>());
            _mm512_storeu_si512(
                op.add(8 * i).cast::<__m512i>(),
                _mm512_permutexvar_epi8(bt, z),
            );
        }
        }

        let mp = mats.as_ptr();
        // lo1 (YS): each 8-row set holds rows {k, k+1, k+4, k+5} of both
        // halves, so its two outputs are already FoldCache ZMMs.
        let split = YS && !sp.is_null();
        let bt_out = if split {
            _mm512_loadu_si512(BT_SPLIT.as_ptr().cast::<__m512i>())
        } else if YS {
            bt
        } else {
            _mm512_loadu_si512(BT_NOYS.as_ptr().cast::<__m512i>())
        };
        for relative in 0..3 {
            let g = first_g + relative;
            let mi = mp;
            let mut a01 = [_mm512_setzero_si512(); 2];
            let mut a23 = [_mm512_setzero_si512(); 2];
            for half in 0..2 {
                let i = 2 * g + half;
                let b: [__m512i; 8] =
                    core::array::from_fn(|j| _mm512_set1_epi64(*op.add(8 * i + j) as i64));
                let plane = |h: usize| {
                    let aff = |j: usize| {
                        _mm512_gf2p8affine_epi64_epi8::<0>(
                            b[j],
                            _mm512_loadu_si512(mi.add(16 * j + 8 * h).cast::<__m512i>()),
                        )
                    };
                    let v1 = _mm512_ternarylogic_epi64::<0x96>(aff(0), aff(1), aff(2));
                    let v2 = _mm512_ternarylogic_epi64::<0x96>(aff(3), aff(4), aff(5));
                    let v3 = _mm512_ternarylogic_epi64::<0x96>(aff(6), aff(7), v1);
                    _mm512_xor_si512(v2, v3)
                };
                let l = _mm512_permutexvar_epi8(bt_out, plane(0));
                let hh = _mm512_permutexvar_epi8(bt_out, plane(1));
                a01[half] = _mm512_unpacklo_epi64(l, hh);
                a23[half] = _mm512_unpackhi_epi64(l, hh);
            }
            let dst = out.cast::<__m512i>().add(g);
            if YS {
                _mm512_storeu_si512(dst, a01[0]);
                _mm512_storeu_si512(dst.add(4), a23[0]);
                _mm512_storeu_si512(dst.add(8), a01[1]);
                _mm512_storeu_si512(dst.add(12), a23[1]);
                r4_split_emit4(sp, g, a01[0], a23[0], a01[1], a23[1]);
            } else {
                _mm512_storeu_si512(dst, _mm512_shuffle_i64x2::<0x44>(a01[0], a01[1]));
                _mm512_storeu_si512(dst.add(4), _mm512_shuffle_i64x2::<0xEE>(a01[0], a01[1]));
                _mm512_storeu_si512(dst.add(8), _mm512_shuffle_i64x2::<0x44>(a23[0], a23[1]));
                _mm512_storeu_si512(dst.add(12), _mm512_shuffle_i64x2::<0xEE>(a23[0], a23[1]));
            }
        }

        if WRITE_CANONICAL {
            let dst = out.cast::<__m512i>().add(skipped);
            let value = _mm512_broadcast_i32x4(_mm_set_epi64x(folded.hi as i64, folded.lo as i64));
            if group == 0 {
                _mm512_storeu_si512(dst, value);
                _mm512_storeu_si512(dst.add(4), value);
                _mm512_storeu_si512(dst.add(8), value);
                _mm512_storeu_si512(dst.add(12), value);
            } else {
                let zero = _mm512_setzero_si512();
                _mm512_storeu_si512(dst, _mm512_maskz_mov_epi64(0x03, value));
                _mm512_storeu_si512(dst.add(4), zero);
                _mm512_storeu_si512(dst.add(8), zero);
                _mm512_storeu_si512(dst.add(12), zero);
            }
        }
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[inline(never)]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
unsafe fn gfni_fold64_rows_tr_bcast_b_canonical_leaf<
    const WRITE_CANONICAL: bool,
    const MULTI: bool,
    const YS: bool,
>(
    rows: *const u8,
    mats: *const u64,
    out: *mut F128,
    group: u8,
    folded: F128,
    sp: *const R4SplitDst,
) {
    use core::arch::x86_64::*;
    debug_assert!(group == 0 || group == 3);
    unsafe {
        #[rustfmt::skip]
        const BT: [i8; 64] = [
            0, 8, 16, 24, 32, 40, 48, 56,  1, 9, 17, 25, 33, 41, 49, 57,
            2, 10, 18, 26, 34, 42, 50, 58,  3, 11, 19, 27, 35, 43, 51, 59,
            4, 12, 20, 28, 36, 44, 52, 60,  5, 13, 21, 29, 37, 45, 53, 61,
            6, 14, 22, 30, 38, 46, 54, 62,  7, 15, 23, 31, 39, 47, 55, 63,
        ];
        let bt = _mm512_loadu_si512(BT.as_ptr().cast::<__m512i>());
        #[repr(C, align(64))]
        struct Octs([u64; 64]);
        let mut octs = core::mem::MaybeUninit::<Octs>::uninit();
        let op = octs.as_mut_ptr().cast::<u64>();
        let skipped = usize::from(group);
        let first_g = if group == 0 { 1 } else { 0 };
        if YS {
            for relative in 0..3 {
                let g = first_g + relative;
                let z0 = _mm512_loadu_si512(rows.add(128 * g).cast::<__m512i>());
                let z1 = _mm512_loadu_si512(rows.add(128 * g + 64).cast::<__m512i>());
                _mm512_storeu_si512(
                    op.add(16 * g).cast::<__m512i>(),
                    _mm512_permutexvar_epi8(bt, _mm512_shuffle_i64x2::<0x88>(z0, z1)),
                );
                _mm512_storeu_si512(
                    op.add(16 * g + 8).cast::<__m512i>(),
                    _mm512_permutexvar_epi8(bt, _mm512_shuffle_i64x2::<0xDD>(z0, z1)),
                );
            }
        } else {
        for relative in 0..6 {
            let i = 2 * first_g + relative;
            let z = _mm512_loadu_si512(rows.add(64 * i).cast::<__m512i>());
            _mm512_storeu_si512(
                op.add(8 * i).cast::<__m512i>(),
                _mm512_permutexvar_epi8(bt, z),
            );
        }
        }

        let mp = mats;
        // lo1 (YS): each 8-row set holds rows {k, k+1, k+4, k+5} of both
        // halves, so its two outputs are already FoldCache ZMMs.
        let split = YS && !sp.is_null();
        let bt_out = if split {
            _mm512_loadu_si512(BT_SPLIT.as_ptr().cast::<__m512i>())
        } else if YS {
            bt
        } else {
            _mm512_loadu_si512(BT_NOYS.as_ptr().cast::<__m512i>())
        };
        for relative in 0..3 {
            let g = first_g + relative;
            let mi = if MULTI { mp.add(128 * g) } else { mp };
            let mut a01 = [_mm512_setzero_si512(); 2];
            let mut a23 = [_mm512_setzero_si512(); 2];
            for half in 0..2 {
                let i = 2 * g + half;
                let b: [__m512i; 8] =
                    core::array::from_fn(|j| _mm512_set1_epi64(*op.add(8 * i + j) as i64));
                let plane = |h: usize| {
                    let aff = |j: usize| {
                        _mm512_gf2p8affine_epi64_epi8::<0>(
                            b[j],
                            _mm512_loadu_si512(mi.add(16 * j + 8 * h).cast::<__m512i>()),
                        )
                    };
                    let v1 = _mm512_ternarylogic_epi64::<0x96>(aff(0), aff(1), aff(2));
                    let v2 = _mm512_ternarylogic_epi64::<0x96>(aff(3), aff(4), aff(5));
                    let v3 = _mm512_ternarylogic_epi64::<0x96>(aff(6), aff(7), v1);
                    _mm512_xor_si512(v2, v3)
                };
                let l = _mm512_permutexvar_epi8(bt_out, plane(0));
                let hh = _mm512_permutexvar_epi8(bt_out, plane(1));
                a01[half] = _mm512_unpacklo_epi64(l, hh);
                a23[half] = _mm512_unpackhi_epi64(l, hh);
            }
            let dst = out.cast::<__m512i>().add(g);
            if YS {
                _mm512_storeu_si512(dst, a01[0]);
                _mm512_storeu_si512(dst.add(4), a23[0]);
                _mm512_storeu_si512(dst.add(8), a01[1]);
                _mm512_storeu_si512(dst.add(12), a23[1]);
                r4_split_emit4(sp, g, a01[0], a23[0], a01[1], a23[1]);
            } else {
                _mm512_storeu_si512(dst, _mm512_shuffle_i64x2::<0x44>(a01[0], a01[1]));
                _mm512_storeu_si512(dst.add(4), _mm512_shuffle_i64x2::<0xEE>(a01[0], a01[1]));
                _mm512_storeu_si512(dst.add(8), _mm512_shuffle_i64x2::<0x44>(a23[0], a23[1]));
                _mm512_storeu_si512(dst.add(12), _mm512_shuffle_i64x2::<0xEE>(a23[0], a23[1]));
            }
        }

        if WRITE_CANONICAL {
            let dst = out.cast::<__m512i>().add(skipped);
            let value = _mm512_broadcast_i32x4(_mm_set_epi64x(folded.hi as i64, folded.lo as i64));
            if group == 0 {
                _mm512_storeu_si512(dst, value);
                _mm512_storeu_si512(dst.add(4), value);
                _mm512_storeu_si512(dst.add(8), value);
                _mm512_storeu_si512(dst.add(12), value);
            } else {
                let zero = _mm512_setzero_si512();
                _mm512_storeu_si512(dst, _mm512_maskz_mov_epi64(0x03, value));
                _mm512_storeu_si512(dst.add(4), zero);
                _mm512_storeu_si512(dst.add(8), zero);
                _mm512_storeu_si512(dst.add(12), zero);
            }
        }
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[inline]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
pub(crate) unsafe fn gfni_fold64_rows_tr_bcast_skip_group<const MULTI: bool>(
    rows: *const u8,
    mats: *const u64,
    out: *mut F128,
    group: u8,
) {
    unsafe { gfni_fold64_rows_tr_bcast_skip_group_y::<MULTI, false>(rows, mats, out, group, core::ptr::null()) }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "vpclmulqdq",
    target_feature = "gfni"
))]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
pub(crate) unsafe fn gfni_fold64_rows_tr_bcast_skip_group_y<const MULTI: bool, const YS: bool>(
    rows: *const u8,
    mats: *const u64,
    out: *mut F128,
    group: u8,
    sp: *const R4SplitDst,
) {
    debug_assert!(group == 0 || group == 3);
    unsafe {
        if MULTI {
            gfni_fold64_rows_tr_bcast_b_canonical_leaf::<false, true, YS>(
                rows,
                mats,
                out,
                group,
                F128::ZERO,
                sp,
            );
        } else {
            let b_mats = &*mats.cast::<[u64; 128]>();
            gfni_fold64_rows_tr_bcast_b_canonical_readonly_leaf::<false, YS>(
                rows,
                b_mats,
                out,
                group,
                F128::ZERO,
                sp,
            );
        }
    }
}

#[cfg(all(test, target_feature = "avx512f", target_feature = "vpclmulqdq"))]
mod cfold_initialized_checks {
    use super::*;

    fn bitwise_mul(a: F128, b: F128) -> F128 {
        let mut x = (a.lo as u128) | ((a.hi as u128) << 64);
        let mut y = (b.lo as u128) | ((b.hi as u128) << 64);
        let mut z = 0u128;
        for _ in 0..128 {
            if y & 1 != 0 { z ^= x; }
            let carry = x >> 127;
            x <<= 1;
            if carry != 0 { x ^= 0x87; }
            y >>= 1;
        }
        F128 { lo: z as u64, hi: (z >> 64) as u64 }
    }

    fn next(seed: &mut u64) -> u64 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        *seed
    }

    #[test]
    fn cfold_initialized_matrices_match_bitwise() {
        let mut rng = 0x6b5c_92ae_830d_712fu64;
        let mut checks = 0;
        for case in 0..16 {
            let data: Vec<F128> = (0..2048).map(|_| F128 {
                lo: next(&mut rng), hi: next(&mut rng),
            }).collect();
            let saved = data.clone();
            let coeffs: [F128; 4] = std::array::from_fn(|i| {
                match (case + i) % 8 {
                    0 => F128::ZERO,
                    1 => F128::ONE,
                    2 => F128 { lo: u64::MAX, hi: u64::MAX },
                    3 => F128 { lo: 0, hi: 1 << 63 },
                    4 => F128 { lo: 1 << ((case + i) % 64), hi: 0 },
                    _ => F128 { lo: next(&mut rng), hi: next(&mut rng) },
                }
            });
            let mut expected = [[0u64; 128]; 4];
            for a in 0..4 {
                for chunk in 0..8 {
                    for input_bit in 0..8 {
                        let scaled = bitwise_mul(coeffs[a], data[256 * chunk + (1 << input_bit)]);
                        let bits = scaled.lo as u128 | ((scaled.hi as u128) << 64);
                        for byte in 0..16 {
                            for output_bit in 0..8 {
                                let value = ((bits >> (8 * byte + output_bit)) & 1) as u64;
                                expected[a][16 * chunk + byte] |= value << (8 * (7 - output_bit) + input_bit);
                            }
                        }
                    }
                }
            }
            for include_plane in [false, true] {
                let got = build_cfold_mats_ext(std::hint::black_box(&data), coeffs, include_plane);
                for idx in 0..128 {
                    for lane in 0..8 {
                        assert_eq!(got.0[idx][lane],
                            if include_plane { expected[lane / 2][idx] } else { 0 },
                            "plane case={case} include={include_plane} index={idx} lane={lane}");
                    }
                }
                for half in 0..2 {
                    for a in 0..4 {
                        for chunk in 0..8 {
                            for byte in 0..8 {
                                assert_eq!(got.1[32 * half + 8 * a + chunk][byte],
                                    expected[a][16 * chunk + 8 * half + byte],
                                    "broadcast case={case} include={include_plane}");
                            }
                        }
                    }
                }
                assert_eq!(data, saved);
                checks += 1;
            }
        }
        assert_eq!(checks, 32);
        println!("32 actual CFoldMats constructors match independent bitwise matrices, initialized optional planes and immutable inputs");
    }
}

// ---------------------------------------------------------------------------
// ZC-3VAR kernels (see `multilinear::three_var`).
// ---------------------------------------------------------------------------

/// Post-loop lane weights for the round-four lookahead in the baked sweep:
/// `lv4` for the cross-lane (`shuffle_i64x2` 0x88/0xDD) accumulators, lane `L`
/// ↔ `f_{r3}(L & 1)`; `lv4_odd` re-weights the incumbent per-lane accumulators
/// (odd `u` only) by `f_{r3}(l >> 1)`.
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
pub(crate) struct R4LaneWeights {
    pub(crate) lv4: [F128; 4],
    pub(crate) lv4_odd: [F128; 4],
}

/// Round-four products of one 64-row batch (four groups in the transposed
/// fold cache): for group pairs (0,1), (2,3), 0x88 gathers the X3 = 0 member of
/// each w-pair and 0xDD the X3 = 1 member. `skip` names an elided canonical
/// group (treated as zero), or 255. Kept out of line so the incumbent
/// accumulate loop keeps its register allocation.
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
#[inline(never)]
unsafe fn r4_round4_batch(fa: *const F128, fb: *const F128, acc4: &mut [WideGhashX4; 10], skip: u8) {
    static OFF: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
        std::env::var_os("FLOCK_NO_ZC_R4_STREAM").is_some()
    });
    unsafe {
        if *OFF {
            return r4_round4_batch_staged(fa, fb, acc4, skip);
        }
        match skip {
            0 => r4_round4_batch_stream::<0>(fa, fb, acc4),
            3 => r4_round4_batch_stream::<3>(fa, fb, acc4),
            255 => r4_round4_batch_stream::<255>(fa, fb, acc4),
            _ => r4_round4_batch_staged(fa, fb, acc4, skip),
        }
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
#[inline(never)]
unsafe fn r4_round4_batch_stream<const SKIP: u8>(
    fa: *const F128, fb: *const F128, acc4: &mut [WideGhashX4; 10],
) {
    use core::arch::x86_64::*;
    unsafe {
        let ld = |p: *const F128, g: usize, k: usize| {
            if g as u8 == SKIP { _mm512_setzero_si512() }
            else { _mm512_loadu_si512(p.add(16 * k + 4 * g).cast::<__m512i>()) }
        };
        // Only the four canonical corners survive. Consume all product
        // corners as they are formed instead of storing 40 operand ZMMs
        // and loading them in a second sweep. Literal indices also let
        // each canonical-skip variant discard its dead cache reads.
        macro_rules! corner {
            ($k:literal) => {{
                let (x0, x1, x2, x3) = (ld(fa, 0, $k), ld(fa, 1, $k), ld(fa, 2, $k), ld(fa, 3, $k));
                let (y0, y1, y2, y3) = (ld(fb, 0, $k), ld(fb, 1, $k), ld(fb, 2, $k), ld(fb, 3, $k));
                let a = _mm512_shuffle_i64x2::<0xDD>(x0, x1);
                let b = _mm512_shuffle_i64x2::<0xDD>(y0, y1);
                let c = _mm512_shuffle_i64x2::<0xDD>(x2, x3);
                let d = _mm512_shuffle_i64x2::<0xDD>(y2, y3);
                if $k == 0 { acc4[0].mul_acc2(a, b, c, d); }
                (
                    _mm512_xor_si512(_mm512_shuffle_i64x2::<0x88>(x0, x1), a),
                    _mm512_xor_si512(_mm512_shuffle_i64x2::<0x88>(y0, y1), b),
                    _mm512_xor_si512(_mm512_shuffle_i64x2::<0x88>(x2, x3), c),
                    _mm512_xor_si512(_mm512_shuffle_i64x2::<0x88>(y2, y3), d),
                )
            }};
        }
        macro_rules! product {
            ($i:literal, $q:expr) => {{ let (a,b,c,d)=$q; acc4[$i].mul_acc2(a,b,c,d); }};
        }
        macro_rules! plus {
            ($x:expr, $y:expr) => {{
                let (a,b,c,d)=$x; let (e,f,g,h)=$y;
                (_mm512_xor_si512(a,e), _mm512_xor_si512(b,f),
                 _mm512_xor_si512(c,g), _mm512_xor_si512(d,h))
            }};
        }
        let q0=corner!(0); product!(1,q0);
        let q1=corner!(1); product!(2,q1);
        let q2=corner!(2); product!(4,q2);
        let q3=corner!(3); product!(5,q3);
        let e=plus!(q0,q1); product!(3,e);
        let f=plus!(q2,q3); product!(6,f);
        product!(7,plus!(q0,q2));
        product!(8,plus!(q1,q3));
        product!(9,plus!(e,f));
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
#[inline(never)]
unsafe fn r4_round4_batch_staged(fa: *const F128, fb: *const F128, acc4: &mut [WideGhashX4; 10], skip: u8) {
    use core::arch::x86_64::*;
    unsafe {
        let ld = |p: *const F128, g: usize, k: usize| -> __m512i {
            if g as u8 == skip {
                _mm512_setzero_si512()
            } else {
                _mm512_loadu_si512(p.add(16 * k + 4 * g).cast::<__m512i>())
            }
        };
        let mut ops = [[_mm512_setzero_si512(); 20]; 2];
        for set in 0..2 {
            let (g0, g1) = (2 * set, 2 * set + 1);
            let st = &mut ops[set];
            let mut ca = [_mm512_setzero_si512(); 4];
            let mut cb = [_mm512_setzero_si512(); 4];
            for k in 0..4 {
                let (xa, ya) = (ld(fa, g0, k), ld(fa, g1, k));
                let (xb, yb) = (ld(fb, g0, k), ld(fb, g1, k));
                let ao = _mm512_shuffle_i64x2::<0xDD>(xa, ya);
                let bo = _mm512_shuffle_i64x2::<0xDD>(xb, yb);
                if k == 0 {
                    st[0] = ao;
                    st[1] = bo;
                }
                ca[k] = _mm512_xor_si512(_mm512_shuffle_i64x2::<0x88>(xa, ya), ao);
                cb[k] = _mm512_xor_si512(_mm512_shuffle_i64x2::<0x88>(xb, yb), bo);
            }
            let a01 = _mm512_xor_si512(ca[0], ca[1]);
            let b01 = _mm512_xor_si512(cb[0], cb[1]);
            let a23 = _mm512_xor_si512(ca[2], ca[3]);
            let b23 = _mm512_xor_si512(cb[2], cb[3]);
            st[2] = ca[0];
            st[3] = cb[0];
            st[4] = ca[1];
            st[5] = cb[1];
            st[6] = a01;
            st[7] = b01;
            st[8] = ca[2];
            st[9] = cb[2];
            st[10] = ca[3];
            st[11] = cb[3];
            st[12] = a23;
            st[13] = b23;
            st[14] = _mm512_xor_si512(ca[0], ca[2]);
            st[15] = _mm512_xor_si512(cb[0], cb[2]);
            st[16] = _mm512_xor_si512(ca[1], ca[3]);
            st[17] = _mm512_xor_si512(cb[1], cb[3]);
            st[18] = _mm512_xor_si512(a01, a23);
            st[19] = _mm512_xor_si512(b01, b23);
        }
        let (s0, s1) = (&ops[0], &ops[1]);
        for k in 0..10 {
            acc4[k].mul_acc2(s0[2 * k], s0[2 * k + 1], s1[2 * k], s1[2 * k + 1]);
        }
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
#[inline(never)]
unsafe fn r4_canonical_set(
    fa0: *const F128, fb0: *const F128, g0: usize,
    fa1: *const F128, fb1: *const F128, g1: usize,
    acc: &mut [WideGhashX4; 10],
) {
    use core::arch::x86_64::*;
    unsafe {
        macro_rules! product {
            ($i:literal,$q:expr) => {{
                let (a,b)=$q; let dst=&mut acc[$i];
                dst.lo=_mm512_xor_si512(dst.lo,_mm512_clmulepi64_epi128::<0x00>(a,b));
                dst.hi=_mm512_xor_si512(dst.hi,_mm512_clmulepi64_epi128::<0x11>(a,b));
                dst.mid=_mm512_ternarylogic_epi64::<0x96>(dst.mid,
                    _mm512_clmulepi64_epi128::<0x01>(a,b),
                    _mm512_clmulepi64_epi128::<0x10>(a,b));
            }};
        }
        macro_rules! corner {
            ($k:literal) => {{
                let x = _mm512_loadu_si512(fa0.add(16*$k+4*g0).cast::<__m512i>());
                let y = _mm512_loadu_si512(fa1.add(16*$k+4*g1).cast::<__m512i>());
                let u = _mm512_loadu_si512(fb0.add(16*$k+4*g0).cast::<__m512i>());
                let v = _mm512_loadu_si512(fb1.add(16*$k+4*g1).cast::<__m512i>());
                let a = _mm512_shuffle_i64x2::<0xDD>(x,y);
                let b = _mm512_shuffle_i64x2::<0xDD>(u,v);
                if $k == 0 { product!(0,(a,b)); }
                (_mm512_xor_si512(_mm512_shuffle_i64x2::<0x88>(x,y),a),
                 _mm512_xor_si512(_mm512_shuffle_i64x2::<0x88>(u,v),b))
            }};
        }
        macro_rules! plus {
            ($x:expr,$y:expr) => {{ let (a,b)=$x;let (c,d)=$y;
                (_mm512_xor_si512(a,c),_mm512_xor_si512(b,d)) }};
        }
        let q0=corner!(0);product!(1,q0);
        let q1=corner!(1);product!(2,q1);
        let q2=corner!(2);product!(4,q2);
        let q3=corner!(3);product!(5,q3);
        let e=plus!(q0,q1);product!(3,e);
        let f=plus!(q2,q3);product!(6,f);
        product!(7,plus!(q0,q2));product!(8,plus!(q1,q3));product!(9,plus!(e,f));
    }
}

/// Two [`r4_canonical_set`] calls in one pass: the same ten products of each
/// set, merged into each accumulator two at a time (`mul_acc2`), so the
/// unreduced sums are the XOR of the same partials.
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
unsafe fn r4_canonical_set2(
    sa0: *const F128, sb0: *const F128, sg0: usize,
    sa1: *const F128, sb1: *const F128, sg1: usize,
    ta0: *const F128, tb0: *const F128, tg0: usize,
    ta1: *const F128, tb1: *const F128, tg1: usize,
    acc: &mut [WideGhashX4; 10],
) {
    use core::arch::x86_64::*;
    unsafe {
        macro_rules! corner {
            ($fa0:expr,$fb0:expr,$g0:expr,$fa1:expr,$fb1:expr,$g1:expr,$k:literal) => {{
                let x = _mm512_loadu_si512($fa0.add(16*$k+4*$g0).cast::<__m512i>());
                let y = _mm512_loadu_si512($fa1.add(16*$k+4*$g1).cast::<__m512i>());
                let u = _mm512_loadu_si512($fb0.add(16*$k+4*$g0).cast::<__m512i>());
                let v = _mm512_loadu_si512($fb1.add(16*$k+4*$g1).cast::<__m512i>());
                let a = _mm512_shuffle_i64x2::<0xDD>(x,y);
                let b = _mm512_shuffle_i64x2::<0xDD>(u,v);
                ((a, b),
                 (_mm512_xor_si512(_mm512_shuffle_i64x2::<0x88>(x,y),a),
                  _mm512_xor_si512(_mm512_shuffle_i64x2::<0x88>(u,v),b)))
            }};
        }
        macro_rules! cs { ($k:literal) => { corner!(sa0,sb0,sg0,sa1,sb1,sg1,$k) } }
        macro_rules! ct { ($k:literal) => { corner!(ta0,tb0,tg0,ta1,tb1,tg1,$k) } }
        macro_rules! plus {
            ($x:expr,$y:expr) => {{ let (a,b)=$x;let (c,d)=$y;
                (_mm512_xor_si512(a,c),_mm512_xor_si512(b,d)) }};
        }
        macro_rules! product2 {
            ($i:literal,$p:expr,$q:expr) => {{ let (a,b)=$p; let (c,d)=$q; acc[$i].mul_acc2(a,b,c,d); }};
        }
        let (o_s, q0s) = cs!(0);
        let (o_t, q0t) = ct!(0);
        product2!(0, o_s, o_t);
        product2!(1, q0s, q0t);
        let (_, q1s) = cs!(1);
        let (_, q1t) = ct!(1);
        product2!(2, q1s, q1t);
        let (es, et) = (plus!(q0s, q1s), plus!(q0t, q1t));
        product2!(3, es, et);
        let (_, q2s) = cs!(2);
        let (_, q2t) = ct!(2);
        product2!(4, q2s, q2t);
        let (_, q3s) = cs!(3);
        let (_, q3t) = ct!(3);
        product2!(5, q3s, q3t);
        let (fs, ft) = (plus!(q2s, q3s), plus!(q2t, q3t));
        product2!(6, fs, ft);
        product2!(7, plus!(q0s, q2s), plus!(q0t, q2t));
        product2!(8, plus!(q1s, q3s), plus!(q1t, q3t));
        product2!(9, plus!(es, fs), plus!(et, ft));
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
#[inline(never)]
unsafe fn r4_round4_batch_split(
    ea: *const F128, oa: *const F128, eb: *const F128, ob: *const F128,
    acc4: &mut [WideGhashX4; 10],
) {
    use core::arch::x86_64::*;
    unsafe {
        let ld = |p: *const F128, off: usize| _mm512_loadu_si512(p.add(off).cast::<__m512i>());
        macro_rules! corner {
            ($k:literal) => {{
                let a = ld(oa, 8 * $k);
                let b = ld(ob, 8 * $k);
                let c = ld(oa, 8 * $k + 4);
                let d = ld(ob, 8 * $k + 4);
                if $k == 0 { acc4[0].mul_acc2(a, b, c, d); }
                (
                    _mm512_xor_si512(ld(ea, 8 * $k), a),
                    _mm512_xor_si512(ld(eb, 8 * $k), b),
                    _mm512_xor_si512(ld(ea, 8 * $k + 4), c),
                    _mm512_xor_si512(ld(eb, 8 * $k + 4), d),
                )
            }};
        }
        macro_rules! product {
            ($i:literal, $q:expr) => {{ let (a,b,c,d)=$q; acc4[$i].mul_acc2(a,b,c,d); }};
        }
        macro_rules! plus {
            ($x:expr, $y:expr) => {{
                let (a,b,c,d)=$x; let (e,f,g,h)=$y;
                (_mm512_xor_si512(a,e), _mm512_xor_si512(b,f),
                 _mm512_xor_si512(c,g), _mm512_xor_si512(d,h))
            }};
        }
        let q0=corner!(0); product!(1,q0);
        let q1=corner!(1); product!(2,q1);
        let q2=corner!(2); product!(4,q2);
        let q3=corner!(3); product!(5,q3);
        let e=plus!(q0,q1); product!(3,e);
        let f=plus!(q2,q3); product!(6,f);
        product!(7,plus!(q0,q2));
        product!(8,plus!(q1,q3));
        product!(9,plus!(e,f));
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
#[inline(never)]
unsafe fn r4_split_set(
    ea: *const F128, oa: *const F128, eb: *const F128, ob: *const F128,
    acc: &mut [WideGhashX4; 10],
) {
    use core::arch::x86_64::*;
    unsafe {
        let ld = |p: *const F128, off: usize| _mm512_loadu_si512(p.add(off).cast::<__m512i>());
        macro_rules! product {
            ($i:literal,$q:expr) => {{
                let (a,b)=$q; let dst=&mut acc[$i];
                dst.lo=_mm512_xor_si512(dst.lo,_mm512_clmulepi64_epi128::<0x00>(a,b));
                dst.hi=_mm512_xor_si512(dst.hi,_mm512_clmulepi64_epi128::<0x11>(a,b));
                dst.mid=_mm512_ternarylogic_epi64::<0x96>(dst.mid,
                    _mm512_clmulepi64_epi128::<0x01>(a,b),
                    _mm512_clmulepi64_epi128::<0x10>(a,b));
            }};
        }
        macro_rules! corner {
            ($k:literal) => {{
                let a = ld(oa, 8 * $k);
                let b = ld(ob, 8 * $k);
                if $k == 0 { product!(0,(a,b)); }
                (_mm512_xor_si512(ld(ea, 8 * $k), a), _mm512_xor_si512(ld(eb, 8 * $k), b))
            }};
        }
        macro_rules! plus {
            ($x:expr,$y:expr) => {{ let (a,b)=$x;let (c,d)=$y;
                (_mm512_xor_si512(a,c),_mm512_xor_si512(b,d)) }};
        }
        let q0=corner!(0);product!(1,q0);
        let q1=corner!(1);product!(2,q1);
        let q2=corner!(2);product!(4,q2);
        let q3=corner!(3);product!(5,q3);
        let e=plus!(q0,q1);product!(3,e);
        let f=plus!(q2,q3);product!(6,f);
        product!(7,plus!(q0,q2));product!(8,plus!(q1,q3));product!(9,plus!(e,f));
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
unsafe fn r4_split_set2(
    sea: *const F128, soa: *const F128, seb: *const F128, sob: *const F128,
    tea: *const F128, toa: *const F128, teb: *const F128, tob: *const F128,
    acc: &mut [WideGhashX4; 10],
) {
    use core::arch::x86_64::*;
    unsafe {
        let ld = |p: *const F128, off: usize| _mm512_loadu_si512(p.add(off).cast::<__m512i>());
        macro_rules! corner {
            ($ea:expr,$oa:expr,$eb:expr,$ob:expr,$k:literal) => {{
                let a = ld($oa, 8 * $k);
                let b = ld($ob, 8 * $k);
                ((a, b), (_mm512_xor_si512(ld($ea, 8 * $k), a), _mm512_xor_si512(ld($eb, 8 * $k), b)))
            }};
        }
        macro_rules! cs { ($k:literal) => { corner!(sea,soa,seb,sob,$k) } }
        macro_rules! ct { ($k:literal) => { corner!(tea,toa,teb,tob,$k) } }
        macro_rules! plus {
            ($x:expr,$y:expr) => {{ let (a,b)=$x;let (c,d)=$y;
                (_mm512_xor_si512(a,c),_mm512_xor_si512(b,d)) }};
        }
        macro_rules! product2 {
            ($i:literal,$p:expr,$q:expr) => {{ let (a,b)=$p; let (c,d)=$q; acc[$i].mul_acc2(a,b,c,d); }};
        }
        let (o_s, q0s) = cs!(0);
        let (o_t, q0t) = ct!(0);
        product2!(0, o_s, o_t);
        product2!(1, q0s, q0t);
        let (_, q1s) = cs!(1);
        let (_, q1t) = ct!(1);
        product2!(2, q1s, q1t);
        let (es, et) = (plus!(q0s, q1s), plus!(q0t, q1t));
        product2!(3, es, et);
        let (_, q2s) = cs!(2);
        let (_, q2t) = ct!(2);
        product2!(4, q2s, q2t);
        let (_, q3s) = cs!(3);
        let (_, q3t) = ct!(3);
        product2!(5, q3s, q3t);
        let (fs, ft) = (plus!(q2s, q3s), plus!(q2t, q3t));
        product2!(6, fs, ft);
        product2!(7, plus!(q0s, q2s), plus!(q0t, q2t));
        product2!(8, plus!(q1s, q3s), plus!(q1t, q3t));
        product2!(9, plus!(es, fs), plus!(et, ft));
    }
}

/// [`round2_lookahead_chunk_baked_elide_x86`] plus the deferred round-four
/// biquadratic: returns the incumbent eight sums and the 18 round-four sums
/// `[v1; 9] ++ [vinf; 9]` (on `S·Etop·f_{r3}` weights; the driver applies
/// `eq_hi`). Elided canonical groups contribute nothing here; the driver adds
/// `round4_canonical_window_deltas`.
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
/// [`round2_lookahead_chunk_baked_elide_r4_x86`] without the per-chunk lane
/// sums: the chunk's reduced accumulators, for callers that weight them once.
pub(crate) unsafe fn round2_lookahead_chunk_baked_elide_r4_red_x86(
    a_pkt: *const u8,
    b_pkt: *const u8,
    row_base: usize,
    lo_size: usize,
    bk: &R2EqBake,
    lw: &R4LaneWeights,
    ys: bool,
) -> ([core::arch::x86_64::__m512i; 8], [core::arch::x86_64::__m512i; 10]) {
    static OFF: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
        std::env::var_os("FLOCK_NO_ZC_R4_CANON_PAIR").is_some()
    });
    let pair = !*OFF && lw.lv4[0] == lw.lv4[2] && lw.lv4[1] == lw.lv4[3];
    unsafe {
        macro_rules! go { ($p:literal,$a:literal,$b:literal) => {
            round2_lookahead_chunk_baked_elide_r4_impl::<$p, $a, $b, false, false>(a_pkt,b_pkt,row_base,lo_size,bk,lw) } }
        macro_rules! go_m { ($a:literal,$b:literal) => {
            if $a && $b && zc_r4_split_enabled() {
                round2_lookahead_chunk_baked_elide_r4_impl::<true, true, true, true, true>(a_pkt,b_pkt,row_base,lo_size,bk,lw)
            } else {
                round2_lookahead_chunk_baked_elide_r4_impl::<true, $a, $b, true, false>(a_pkt,b_pkt,row_base,lo_size,bk,lw)
            } } }
        match (pair, ys) {
            (true, true) if zc_r2_merge_enabled() => go_m!(true, true),
            (true, false) if zc_r2_merge_enabled() => go_m!(false, false),
            (true, true) => go!(true, true, true),
            (false, true) => go!(false, true, true),
            (true, false) => go!(true, false, false),
            (false, false) => go!(false, false, false),
        }
    }
}

/// `FLOCK_NO_ZC_R2_MERGE=1` restores the round-two leaf's two single-group
/// `accum1` passes and its three separate canonical round-four sets. Read
/// once per process.
pub(crate) fn zc_r2_merge_enabled() -> bool {
    static ON: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("FLOCK_NO_ZC_R2_MERGE").is_none());
    *ON
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
/// Lane weighting of reduced round-two accumulators: the message terms with
/// `bk.lane`, the round-four corners with `lw.lv4` / `lw.lv4_odd`.
pub(crate) unsafe fn r2_r4_finish(
    red: &[core::arch::x86_64::__m512i; 8],
    red4: &[core::arch::x86_64::__m512i; 10],
    bk: &R2EqBake,
    lw: &R4LaneWeights,
) -> ([F128; 8], [F128; 18]) {
    use crate::field::gf2_128::x86_64::{f128x4_extract, ghash_mul_x4_split, ghash_shift64_x4};
    unsafe {
        let lane_sum = |v: core::arch::x86_64::__m512i, w, w64| -> F128 {
            let l = f128x4_extract(ghash_mul_x4_split(v, w, w64));
            l[0] + l[1] + l[2] + l[3]
        };
        let lane_w = f128x4_loadu(bk.lane.as_ptr());
        let lane_w64 = ghash_shift64_x4(lane_w);
        let out: [F128; 8] = core::array::from_fn(|i| lane_sum(red[i], lane_w, lane_w64));
        let lv4 = f128x4_loadu(lw.lv4.as_ptr());
        let lv4_64 = ghash_shift64_x4(lv4);
        let lvo = f128x4_loadu(lw.lv4_odd.as_ptr());
        let lvo_64 = ghash_shift64_x4(lvo);
        let mut r4 = [F128::ZERO; 18];
        const MAP: [usize; 9] = [usize::MAX, 0, 1, 4, 2, 3, 5, 6, 7];
        r4[0] = lane_sum(red4[0], lv4, lv4_64);
        for k in 1..9 {
            r4[k] = lane_sum(red[MAP[k]], lvo, lvo_64);
        }
        for k in 0..9 {
            r4[9 + k] = lane_sum(red4[1 + k], lv4, lv4_64);
        }
        (out, r4)
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
#[inline(never)]
pub(crate) unsafe fn round2_lookahead_chunk_baked_elide_r4_x86(
    a_pkt: *const u8,
    b_pkt: *const u8,
    row_base: usize,
    lo_size: usize,
    bk: &R2EqBake,
    lw: &R4LaneWeights,
    ys: bool,
) -> ([F128; 8], [F128; 18]) {
    static OFF: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
        std::env::var_os("FLOCK_NO_ZC_R4_CANON_PAIR").is_some()
    });
    // The contraction moves each partial set by two F128 lanes. It is
    // valid exactly when the final lane weights repeat after two lanes.
    let pair = !*OFF && lw.lv4[0] == lw.lv4[2] && lw.lv4[1] == lw.lv4[3];
    unsafe {
        macro_rules! go { ($p:literal,$a:literal,$b:literal) => {
            round2_lookahead_chunk_baked_elide_r4_impl::<$p, $a, $b, false, false>(a_pkt,b_pkt,row_base,lo_size,bk,lw) } }
        macro_rules! go_m { ($a:literal,$b:literal) => {
            if $a && $b && zc_r4_split_enabled() {
                round2_lookahead_chunk_baked_elide_r4_impl::<true, true, true, true, true>(a_pkt,b_pkt,row_base,lo_size,bk,lw)
            } else {
                round2_lookahead_chunk_baked_elide_r4_impl::<true, $a, $b, true, false>(a_pkt,b_pkt,row_base,lo_size,bk,lw)
            } } }
        let (red, red4) = match (pair, ys) {
            (true, true) if zc_r2_merge_enabled() => go_m!(true, true),
            (true, false) if zc_r2_merge_enabled() => go_m!(false, false),
            (true, true) => go!(true, true, true),
            (false, true) => go!(false, true, true),
            (true, false) => go!(true, false, false),
            (false, false) => go!(false, false, false),
        };
        r2_r4_finish(&red, &red4, bk, lw)
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
#[inline(never)]
#[unsafe(link_section = ".text.r2hot")]
unsafe fn round2_lookahead_chunk_baked_elide_r4_impl<const PAIR: bool, const YA: bool, const YB: bool, const MERGE: bool, const SPLIT: bool>(
    a_pkt: *const u8,
    b_pkt: *const u8,
    row_base: usize,
    lo_size: usize,
    bk: &R2EqBake,
    _lw: &R4LaneWeights,
) -> ([core::arch::x86_64::__m512i; 8], [core::arch::x86_64::__m512i; 10]) {
    use core::arch::x86_64::*;
    debug_assert!(lo_size >= 128 && lo_size.is_multiple_of(128));
    debug_assert_eq!(row_base & 255, 0);

    unsafe {
        let mut acc = [WideGhashX4::zero(); 8];
        let mut acc4 = [WideGhashX4::zero(); 10];
        let mut fa_store = core::mem::MaybeUninit::<FoldCache>::uninit();
        let mut fb_store = core::mem::MaybeUninit::<FoldCache>::uninit();
        let fa_work = (*fa_store.as_mut_ptr()).0.as_mut_ptr();
        let fb_work = (*fb_store.as_mut_ptr()).0.as_mut_ptr();
        // A distinct first-quarter cache survives until the last quarter.
        // PAIR=false leaves these unused and removes them at compile time.
        let mut fa_first_store = core::mem::MaybeUninit::<FoldCache>::uninit();
        let mut fb_first_store = core::mem::MaybeUninit::<FoldCache>::uninit();
        let fa_first = core::ptr::addr_of_mut!((*fa_first_store.as_mut_ptr()).0).cast::<F128>();
        let fb_first = core::ptr::addr_of_mut!((*fb_first_store.as_mut_ptr()).0).cast::<F128>();
        let mut fa = fa_work;
        let mut fb = fb_work;
        let mut sides = core::mem::MaybeUninit::<[R4Side; 2]>::uninit();
        let nul = core::ptr::null_mut::<F128>();
        let (mut dst_a, mut dst_b) = ([R4SplitDst { ev: [nul; 4], od: [nul; 4] }; 3], [R4SplitDst { ev: [nul; 4], od: [nul; 4] }; 3]);
        let (sa_p, sb_p);
        if SPLIT {
            let base = sides.as_mut_ptr().cast::<R4Side>();
            sa_p = base;
            sb_p = base.add(1);
            for (side, dst) in [(sa_p, &mut dst_a), (sb_p, &mut dst_b)] {
                let (fe, fo) = ((*side).f_e.0.as_mut_ptr(), (*side).f_o.0.as_mut_ptr());
                let (me, mo) = ((*side).m_e.0.as_mut_ptr(), (*side).m_o.0.as_mut_ptr());
                let (le, lo) = ((*side).l_e.0.as_mut_ptr(), (*side).l_o.0.as_mut_ptr());
                let (te, to) = ((*side).t_e.0.as_mut_ptr(), (*side).t_o.0.as_mut_ptr());
                dst[0].ev[1] = te;
                dst[0].od[1] = to;
                dst[0].ev[2] = fe.add(4);
                dst[0].od[2] = fo.add(4);
                dst[0].ev[3] = fe.add(6);
                dst[0].od[3] = fo.add(6);
                for g in 0..4usize {
                    dst[1].ev[g] = me.add(4 * (g >> 1) + 2 * (g & 1));
                    dst[1].od[g] = mo.add(4 * (g >> 1) + 2 * (g & 1));
                }
                dst[2].ev[0] = le;
                dst[2].od[0] = lo;
                dst[2].ev[1] = le.add(2);
                dst[2].od[1] = lo.add(2);
                dst[2].ev[2] = te.add(2);
                dst[2].od[2] = to.add(2);
            }
        } else {
            sa_p = core::ptr::null_mut();
            sb_p = core::ptr::null_mut();
        }
        let nsp = core::ptr::null::<R4SplitDst>();
        let (pa0, pa1, pa2, pb0, pb1, pb2) = if SPLIT {
            (&dst_a[0] as *const R4SplitDst, &dst_a[1] as *const R4SplitDst, &dst_a[2] as *const R4SplitDst,
             &dst_b[0] as *const R4SplitDst, &dst_b[1] as *const R4SplitDst, &dst_b[2] as *const R4SplitDst)
        } else { (nsp, nsp, nsp, nsp, nsp, nsp) };
        let a_mats_ptr = bk.a_mats.as_ptr().cast::<u64>();
        let b_mats_slice = bk.b_mats.as_ptr();

        macro_rules! pf_quarter {
            ($g0:expr, $q:expr) => {{
                let next = ($g0 + 64 * ZC_PKT_PF_TILES) * 8;
                let l0 = 2 * ($q as usize);
                for l in l0..l0 + 2 {
                    _mm_prefetch(
                        a_pkt.wrapping_add(next + 64 * l).cast::<i8>(),
                        core::arch::x86_64::_MM_HINT_T0,
                    );
                    _mm_prefetch(
                        b_pkt.wrapping_add(next + 64 * l).cast::<i8>(),
                        core::arch::x86_64::_MM_HINT_T0,
                    );
                }
                if PAIR && MERGE && SPLIT {
                    let bm_idx = (($g0 - row_base) >> 6) + 1;
                    let bp = b_mats_slice
                        .wrapping_add(bm_idx)
                        .cast::<i8>()
                        .wrapping_add(256 * ($q as usize));
                    _mm_prefetch(bp, core::arch::x86_64::_MM_HINT_T0);
                    _mm_prefetch(bp.wrapping_add(64), core::arch::x86_64::_MM_HINT_T0);
                    _mm_prefetch(bp.wrapping_add(128), core::arch::x86_64::_MM_HINT_T0);
                    _mm_prefetch(bp.wrapping_add(192), core::arch::x86_64::_MM_HINT_T0);
                }
            }};
        }

        macro_rules! ld_group {
            ($g:expr) => {{
                let g_off = 4 * ($g as usize);
                (
                    _mm512_loadu_si512(fa.add(g_off).cast::<__m512i>()),
                    _mm512_loadu_si512(fa.add(16 + g_off).cast::<__m512i>()),
                    _mm512_loadu_si512(fa.add(32 + g_off).cast::<__m512i>()),
                    _mm512_loadu_si512(fa.add(48 + g_off).cast::<__m512i>()),
                    _mm512_loadu_si512(fb.add(g_off).cast::<__m512i>()),
                    _mm512_loadu_si512(fb.add(16 + g_off).cast::<__m512i>()),
                    _mm512_loadu_si512(fb.add(32 + g_off).cast::<__m512i>()),
                    _mm512_loadu_si512(fb.add(48 + g_off).cast::<__m512i>()),
                )
            }};
        }

        macro_rules! accum1 {
            ($g0:expr, $grp:expr) => {{
                pf_quarter!($g0, $grp);
                let (a0w, a1w, a2w, a3w, b0, b1, b2, b3) = ld_group!($grp);
                acc[0].mul_acc(a1w, b1);
                acc[1].mul_acc(_mm512_xor_si512(a0w, a1w), _mm512_xor_si512(b0, b1));
                acc[2].mul_acc(a3w, b3);
                acc[3].mul_acc(_mm512_xor_si512(a2w, a3w), _mm512_xor_si512(b2, b3));
                acc[4].mul_acc(a2w, b2);
                let e_aw = _mm512_xor_si512(a0w, a2w);
                let e_b = _mm512_xor_si512(b0, b2);
                let o_aw = _mm512_xor_si512(a1w, a3w);
                let o_b = _mm512_xor_si512(b1, b3);
                acc[5].mul_acc(e_aw, e_b);
                acc[6].mul_acc(o_aw, o_b);
                acc[7].mul_acc(_mm512_xor_si512(e_aw, o_aw), _mm512_xor_si512(e_b, o_b));
            }};
        }

        macro_rules! accum2 {
            ($g0:expr, $grp0:expr, $grp1:expr) => {{
                pf_quarter!($g0, $grp0);
                let (a0w, a1w, a2w, a3w, b0, b1, b2, b3) = ld_group!($grp0);
                pf_quarter!($g0, $grp1);
                let (c0w, c1w, c2w, c3w, d0, d1, d2, d3) = ld_group!($grp1);
                acc[0].mul_acc2(a1w, b1, c1w, d1);
                acc[1].mul_acc2(
                    _mm512_xor_si512(a0w, a1w),
                    _mm512_xor_si512(b0, b1),
                    _mm512_xor_si512(c0w, c1w),
                    _mm512_xor_si512(d0, d1),
                );
                acc[2].mul_acc2(a3w, b3, c3w, d3);
                acc[3].mul_acc2(
                    _mm512_xor_si512(a2w, a3w),
                    _mm512_xor_si512(b2, b3),
                    _mm512_xor_si512(c2w, c3w),
                    _mm512_xor_si512(d2, d3),
                );
                acc[4].mul_acc2(a2w, b2, c2w, d2);
                let e_aw = _mm512_xor_si512(a0w, a2w);
                let e_b = _mm512_xor_si512(b0, b2);
                let o_aw = _mm512_xor_si512(a1w, a3w);
                let o_b = _mm512_xor_si512(b1, b3);
                let e_cw = _mm512_xor_si512(c0w, c2w);
                let e_d = _mm512_xor_si512(d0, d2);
                let o_cw = _mm512_xor_si512(c1w, c3w);
                let o_d = _mm512_xor_si512(d1, d3);
                acc[5].mul_acc2(e_aw, e_b, e_cw, e_d);
                acc[6].mul_acc2(o_aw, o_b, o_cw, o_d);
                acc[7].mul_acc2(
                    _mm512_xor_si512(e_aw, o_aw),
                    _mm512_xor_si512(e_b, o_b),
                    _mm512_xor_si512(e_cw, o_cw),
                    _mm512_xor_si512(e_d, o_d),
                );
            }};
        }

        macro_rules! ld_group2 {
            ($fa:expr, $fb:expr, $g:expr) => {{
                let g_off = 4 * ($g as usize);
                (
                    _mm512_loadu_si512($fa.add(g_off).cast::<__m512i>()),
                    _mm512_loadu_si512($fa.add(16 + g_off).cast::<__m512i>()),
                    _mm512_loadu_si512($fa.add(32 + g_off).cast::<__m512i>()),
                    _mm512_loadu_si512($fa.add(48 + g_off).cast::<__m512i>()),
                    _mm512_loadu_si512($fb.add(g_off).cast::<__m512i>()),
                    _mm512_loadu_si512($fb.add(16 + g_off).cast::<__m512i>()),
                    _mm512_loadu_si512($fb.add(32 + g_off).cast::<__m512i>()),
                    _mm512_loadu_si512($fb.add(48 + g_off).cast::<__m512i>()),
                )
            }};
        }

        // MERGE: one `accum2` body over a group of each of two caches (the
        // first quarter's group 1 and the last quarter's group 2, the two
        // groups `accum1` handles alone), instead of two `accum1` passes.
        macro_rules! accum2x {
            ($fa:expr, $fb:expr, $grp0:expr, $fc:expr, $fd:expr, $grp1:expr) => {{
                let (a0w, a1w, a2w, a3w, b0, b1, b2, b3) = ld_group2!($fa, $fb, $grp0);
                let (c0w, c1w, c2w, c3w, d0, d1, d2, d3) = ld_group2!($fc, $fd, $grp1);
                acc[0].mul_acc2(a1w, b1, c1w, d1);
                acc[1].mul_acc2(
                    _mm512_xor_si512(a0w, a1w),
                    _mm512_xor_si512(b0, b1),
                    _mm512_xor_si512(c0w, c1w),
                    _mm512_xor_si512(d0, d1),
                );
                acc[2].mul_acc2(a3w, b3, c3w, d3);
                acc[3].mul_acc2(
                    _mm512_xor_si512(a2w, a3w),
                    _mm512_xor_si512(b2, b3),
                    _mm512_xor_si512(c2w, c3w),
                    _mm512_xor_si512(d2, d3),
                );
                acc[4].mul_acc2(a2w, b2, c2w, d2);
                let e_aw = _mm512_xor_si512(a0w, a2w);
                let e_b = _mm512_xor_si512(b0, b2);
                let o_aw = _mm512_xor_si512(a1w, a3w);
                let o_b = _mm512_xor_si512(b1, b3);
                let e_cw = _mm512_xor_si512(c0w, c2w);
                let e_d = _mm512_xor_si512(d0, d2);
                let o_cw = _mm512_xor_si512(c1w, c3w);
                let o_d = _mm512_xor_si512(d1, d3);
                acc[5].mul_acc2(e_aw, e_b, e_cw, e_d);
                acc[6].mul_acc2(o_aw, o_b, o_cw, o_d);
                acc[7].mul_acc2(
                    _mm512_xor_si512(e_aw, o_aw),
                    _mm512_xor_si512(e_b, o_b),
                    _mm512_xor_si512(e_cw, o_cw),
                    _mm512_xor_si512(e_d, o_d),
                );
            }};
        }

        let mut x_lo = 0;
        while x_lo + 128 <= lo_size {
            let batch_base = x_lo >> 5;
            if PAIR { fa=fa_first; fb=fb_first; }
            {
                let g0 = row_base + 2 * x_lo;
                let bm = &(*b_mats_slice.add(batch_base)).0;
                gfni_fold64_rows_tr_bcast_skip_group_y::<true, YA>(a_pkt.add(g0 * 8), a_mats_ptr, fa, 0, pa0);
                gfni_fold64_rows_tr_bcast_skip_group_y::<false, YB>(b_pkt.add(g0 * 8), bm.as_ptr(), fb, 0, pb0);
                pf_quarter!(g0, 0);
                #[cfg(test)]
                R2_CANON_ELIDE_HITS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                // MERGE defers group 1's products to the last quarter
                // (`fa_first` survives until then).
                if PAIR && MERGE { pf_quarter!(g0, 1); } else { accum1!(g0, 1); }
                accum2!(g0, 2, 3);
                if !PAIR { r4_round4_batch(fa, fb, &mut acc4, 0); }
            }
            fa=fa_work; fb=fb_work;
            {
                let g0 = row_base + 2 * (x_lo + 32);
                let bm = &(*b_mats_slice.add(batch_base + 1)).0;
                gfni_fold64_rows_masked_tr_bcast4_y::<YA>(a_pkt.add(g0 * 8), a_mats_ptr, fa, 0, pa1);
                gfni_fold64_rows_masked_tr_bcast_y::<YB>(b_pkt.add(g0 * 8), bm, fb, 0, pb1);
                accum2!(g0, 0, 1);
                accum2!(g0, 2, 3);
                if SPLIT {
                    r4_round4_batch_split((*sa_p).m_e.0.as_ptr(), (*sa_p).m_o.0.as_ptr().wrapping_add(0), (*sb_p).m_e.0.as_ptr(), (*sb_p).m_o.0.as_ptr(), &mut acc4);
                } else { r4_round4_batch(fa, fb, &mut acc4, 255); }
            }
            {
                let g0 = row_base + 2 * (x_lo + 64);
                let bm = &(*b_mats_slice.add(batch_base + 2)).0;
                gfni_fold64_rows_masked_tr_bcast4_y::<YA>(a_pkt.add(g0 * 8), a_mats_ptr, fa, 0, pa1);
                gfni_fold64_rows_masked_tr_bcast_y::<YB>(b_pkt.add(g0 * 8), bm, fb, 0, pb1);
                accum2!(g0, 0, 1);
                accum2!(g0, 2, 3);
                if SPLIT {
                    r4_round4_batch_split((*sa_p).m_e.0.as_ptr(), (*sa_p).m_o.0.as_ptr().wrapping_add(0), (*sb_p).m_e.0.as_ptr(), (*sb_p).m_o.0.as_ptr(), &mut acc4);
                } else { r4_round4_batch(fa, fb, &mut acc4, 255); }
            }
            {
                let g0 = row_base + 2 * (x_lo + 96);
                let bm = &(*b_mats_slice.add(batch_base + 3)).0;
                gfni_fold64_rows_tr_bcast_skip_group_y::<true, YA>(a_pkt.add(g0 * 8), a_mats_ptr, fa, 3, pa2);
                gfni_fold64_rows_tr_bcast_skip_group_y::<false, YB>(b_pkt.add(g0 * 8), bm.as_ptr(), fb, 3, pb2);
                accum2!(g0, 0, 1);
                if PAIR && MERGE {
                    pf_quarter!(g0, 2);
                    accum2x!(fa_first, fb_first, 1, fa, fb, 2);
                } else {
                    accum1!(g0, 2);
                }
                if PAIR {
                    // First-quarter group 0 and last-quarter group 3
                    // were elided by the GFNI producers. Read only the
                    // initialized groups: the two full sets plus one set
                    // combining the two surviving partial halves.
                    // This replaces four sets of ten products with three.
                    if SPLIT {
                        let (a, b) = (&*sa_p, &*sb_p);
                        r4_split_set2(
                            a.f_e.0.as_ptr().add(4), a.f_o.0.as_ptr().add(4), b.f_e.0.as_ptr().add(4), b.f_o.0.as_ptr().add(4),
                            a.t_e.0.as_ptr(), a.t_o.0.as_ptr(), b.t_e.0.as_ptr(), b.t_o.0.as_ptr(),
                            &mut acc4);
                        r4_split_set(a.l_e.0.as_ptr(), a.l_o.0.as_ptr(), b.l_e.0.as_ptr(), b.l_o.0.as_ptr(), &mut acc4);
                    } else if MERGE {
                        r4_canonical_set2(fa_first,fb_first,2,fa_first,fb_first,3,fa_first,fb_first,1,fa,fb,2,&mut acc4);
                    } else {
                        r4_canonical_set(fa_first,fb_first,2,fa_first,fb_first,3,&mut acc4);
                        r4_canonical_set(fa_first,fb_first,1,fa,fb,2,&mut acc4);
                    }
                    if !SPLIT { r4_canonical_set(fa,fb,0,fa,fb,1,&mut acc4); }
                } else { r4_round4_batch(fa, fb, &mut acc4, 3); }
                pf_quarter!(g0, 3);
                #[cfg(test)]
                R2_CANON_ELIDE_HITS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
            x_lo += 128;
        }

        let red: [__m512i; 8] = if SPLIT {
            core::array::from_fn(|i| { let v = acc[i].reduce_lanes(); _mm512_shuffle_i64x2::<0xD8>(v, v) })
        } else { core::array::from_fn(|i| acc[i].reduce_lanes()) };
        let red4: [__m512i; 10] = core::array::from_fn(|i| acc4[i].reduce_lanes());
        (red, red4)
    }
}

/// Three-variable composed pass leaf: [`fold2_from_packed_lookahead_c4_lm_wtab_x86`]
/// with each step consuming 128 packed rows (two c4 register folds at
/// `ρ₁, ρ₂`) and applying the `ρ₃` level in registers, so a step yields one
/// 16-output lane-major tile of the eighth-size table.
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn fold3_from_packed_lookahead_c4_lm_wtab_x86<
    const NT_OUT: bool,
    const OUT_LM: bool,
>(
    a_pkt: *const u8,
    b_pkt: *const u8,
    out_base: usize,
    a_out: &mut [F128],
    b_out: &mut [F128],
    lo_size: usize,
    cfold: &CFoldMats,
    rho3: F128,
    wt: &[F128],
) -> [F128; 8] {
    use crate::field::gf2_128::x86_64::{ghash_broadcast_split, ghash_mul_x4_split};
    use core::arch::x86_64::*;
    debug_assert!(lo_size.is_multiple_of(16));
    debug_assert_eq!(a_out.len(), 2 * lo_size);
    debug_assert_eq!(b_out.len(), 2 * lo_size);

    unsafe {
        let mut acc = [WideGhashX4::zero(); 8];
        let a_out_ptr = a_out.as_mut_ptr();
        let b_out_ptr = b_out.as_mut_ptr();
        let wt_ptr = wt.as_ptr();
        let (r3, r3_64) = ghash_broadcast_split(rho3);

        macro_rules! fold_side {
            ($pkt:expr, $row0:expr) => {{
                let [q0, q1, q2, q3] = gfni_fold64_rows_c4_lm_registers($pkt.add($row0 * 8), cfold);
                let [p0, p1, p2, p3] =
                    gfni_fold64_rows_c4_lm_registers($pkt.add($row0 * 8 + 512), cfold);
                let oe1 = _mm512_xor_si512(q0, ghash_mul_x4_split(_mm512_xor_si512(q0, q1), r3, r3_64));
                let oo1 = _mm512_xor_si512(q2, ghash_mul_x4_split(_mm512_xor_si512(q2, q3), r3, r3_64));
                let oe2 = _mm512_xor_si512(p0, ghash_mul_x4_split(_mm512_xor_si512(p0, p1), r3, r3_64));
                let oo2 = _mm512_xor_si512(p2, ghash_mul_x4_split(_mm512_xor_si512(p2, p3), r3, r3_64));
                [
                    _mm512_shuffle_i64x2::<0x88>(oe1, oe2),
                    _mm512_shuffle_i64x2::<0x88>(oo1, oo2),
                    _mm512_shuffle_i64x2::<0xDD>(oe1, oe2),
                    _mm512_shuffle_i64x2::<0xDD>(oo1, oo2),
                ]
            }};
        }

        macro_rules! step16 {
            ($x_expr:expr) => {{
                let x = $x_expr;
                let ol = 2 * x;
                let xg = out_base + ol;
                let row0 = 8 * xg;
                let next = (row0 + 128 * ZC_PKT_PF_TILES) * 8;
                for l in 0..8 {
                    _mm_prefetch(a_pkt.wrapping_add(next + 64 * l).cast::<i8>(), _MM_HINT_T0);
                    _mm_prefetch(b_pkt.wrapping_add(next + 64 * l).cast::<i8>(), _MM_HINT_T0);
                }
                let [a0, a1, a2, a3] = fold_side!(a_pkt, row0);
                for l in 8..16 {
                    _mm_prefetch(a_pkt.wrapping_add(next + 64 * l).cast::<i8>(), _MM_HINT_T0);
                    _mm_prefetch(b_pkt.wrapping_add(next + 64 * l).cast::<i8>(), _MM_HINT_T0);
                }
                let [b0, b1, b2, b3] = fold_side!(b_pkt, row0);
                let ap = a_out_ptr.add(ol);
                let bp = b_out_ptr.add(ol);
                let (s0, s1, s2, s3, t0, t1, t2, t3) = if OUT_LM {
                    (a0, a1, a2, a3, b0, b1, b2, b3)
                } else {
                    let [s0, s1, s2, s3] = transpose4_lanes(a0, a1, a2, a3);
                    let [t0, t1, t2, t3] = transpose4_lanes(b0, b1, b2, b3);
                    (s0, s1, s2, s3, t0, t1, t2, t3)
                };
                if NT_OUT {
                    stream_tile_as_xmm16(ap, s0, s1, s2, s3);
                    stream_tile_as_xmm16(bp, t0, t1, t2, t3);
                } else {
                    _mm512_storeu_si512(ap.cast::<__m512i>(), s0);
                    _mm512_storeu_si512(ap.add(4).cast::<__m512i>(), s1);
                    _mm512_storeu_si512(ap.add(8).cast::<__m512i>(), s2);
                    _mm512_storeu_si512(ap.add(12).cast::<__m512i>(), s3);
                    _mm512_storeu_si512(bp.cast::<__m512i>(), t0);
                    _mm512_storeu_si512(bp.add(4).cast::<__m512i>(), t1);
                    _mm512_storeu_si512(bp.add(8).cast::<__m512i>(), t2);
                    _mm512_storeu_si512(bp.add(12).cast::<__m512i>(), t3);
                }
                let wp = wt_ptr.add(x) as *const __m512i;
                let w = _mm512_loadu_si512(wp);
                let w64 = _mm512_loadu_si512(wp.add(1));
                let a0w = ghash_mul_x4_split(a0, w, w64);
                let a1w = ghash_mul_x4_split(a1, w, w64);
                let a2w = ghash_mul_x4_split(a2, w, w64);
                let a3w = ghash_mul_x4_split(a3, w, w64);
                (a0w, a1w, a2w, a3w, b0, b1, b2, b3)
            }};
        }

        let mut x_lo = 0;
        while x_lo + 16 <= lo_size {
            let (a0w, a1w, a2w, a3w, b0, b1, b2, b3) = step16!(x_lo);
            let (c0w, c1w, c2w, c3w, d0, d1, d2, d3) = step16!(x_lo + 8);
            acc[0].mul_acc2(a1w, b1, c1w, d1);
            acc[1].mul_acc2(
                _mm512_xor_si512(a0w, a1w),
                _mm512_xor_si512(b0, b1),
                _mm512_xor_si512(c0w, c1w),
                _mm512_xor_si512(d0, d1),
            );
            acc[2].mul_acc2(a3w, b3, c3w, d3);
            acc[3].mul_acc2(
                _mm512_xor_si512(a2w, a3w),
                _mm512_xor_si512(b2, b3),
                _mm512_xor_si512(c2w, c3w),
                _mm512_xor_si512(d2, d3),
            );
            acc[4].mul_acc2(a2w, b2, c2w, d2);
            let e_aw = _mm512_xor_si512(a0w, a2w);
            let e_b = _mm512_xor_si512(b0, b2);
            let o_aw = _mm512_xor_si512(a1w, a3w);
            let o_b = _mm512_xor_si512(b1, b3);
            let e_cw = _mm512_xor_si512(c0w, c2w);
            let e_d = _mm512_xor_si512(d0, d2);
            let o_cw = _mm512_xor_si512(c1w, c3w);
            let o_d = _mm512_xor_si512(d1, d3);
            acc[5].mul_acc2(e_aw, e_b, e_cw, e_d);
            acc[6].mul_acc2(o_aw, o_b, o_cw, o_d);
            acc[7].mul_acc2(
                _mm512_xor_si512(e_aw, o_aw),
                _mm512_xor_si512(e_b, o_b),
                _mm512_xor_si512(e_cw, o_cw),
                _mm512_xor_si512(e_d, o_d),
            );
            x_lo += 16;
        }

        if NT_OUT {
            _mm_sfence();
        }
        let lo4 = crate::field::gf2_128::x86_64::f128x4_extract(
            WideGhashX4::fold4_and_reduce(acc[0], acc[1], acc[2], acc[3]),
        );
        let hi4 = crate::field::gf2_128::x86_64::f128x4_extract(
            WideGhashX4::fold4_and_reduce(acc[4], acc[5], acc[6], acc[7]),
        );
        [
            lo4[0], lo4[1], lo4[2], lo4[3], hi4[0], hi4[1], hi4[2], hi4[3],
        ]
    }
}

/// [`fold3_from_packed_lookahead_c4_lm_wtab_x86`] for the ranked witness
/// brand, whose B side is static on four of every block's 32 lines: lines 0
/// and 1 (rows 0..16) are all ones, line 30 is the static row-240 word over
/// zero rows, and line 31 is zero. Their three-variable folds are the
/// per-pass constants `b_canon` (lines 0, 1, 30, 31; see
/// `three_var::fold3_b_canonical_lines`), so B folds lines 2..30 only: three
/// two-pass calls and one single pass, seven passes for the incumbent's
/// eight, and the four static lines are never loaded.
///
/// One loop iteration is one 256-row block, so `out_base` must be a multiple
/// of 32 (it is: the driver's chunks hold `2·lo_size` outputs).
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
#[inline]
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn fold3_from_packed_lookahead_c4_lm_wtab_b_canon_x86<
    const NT_OUT: bool,
    const OUT_LM: bool,
>(
    a_pkt: *const u8,
    b_pkt: *const u8,
    out_base: usize,
    a_out: &mut [F128],
    b_out: &mut [F128],
    lo_size: usize,
    cfold: &CFoldMats,
    rho3: F128,
    wt: &[F128],
    b_canon: &[F128; 4],
) -> [F128; 8] {
    let mut unused = [F128::ZERO; 18];
    unsafe {
        fold3_from_packed_lookahead_c4_lm_wtab_b_canon_casc_x86::<NT_OUT, OUT_LM, false, false, 0, ZC_PKT_PF_TILES, false>(
            a_pkt, b_pkt, out_base, a_out, b_out, lo_size, cfold, rho3, wt, b_canon, &mut unused,
            F128::ZERO,
        )
    }
}

/// B7 packed layout of one octet-layout B block of the ranked brand. ZMM `j`
/// lane `g` holds line `8g + j`; lines 0 and 1 (ZMM 0/1, lane 0) and 30 and
/// 31 (ZMM 6/7, lane 3) are the per-pass constants `b_canon`, so only the 28
/// live lanes are stored: `[Z2, Z3, Z4, Z5, P0, P1, P2]` with
/// `P0 = [Z0.1, Z0.2, Z0.3, Z6.0]`, `P1 = [Z1.1, Z1.2, Z1.3, Z7.0]`,
/// `P2 = [Z6.1, Z6.2, Z7.1, Z7.2]` (448 bytes, seven cache lines).
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
unsafe fn b7_pack(
    eb: [core::arch::x86_64::__m512i; 4],
    ob: [core::arch::x86_64::__m512i; 4],
) -> [core::arch::x86_64::__m512i; 7] {
    use super::super::lane_select;
    use core::arch::x86_64::*;
    const P01: [u64; 8] = lane_select([(0, 1), (0, 2), (0, 3), (1, 0)]);
    const P2: [u64; 8] = lane_select([(0, 1), (0, 2), (1, 1), (1, 2)]);
    unsafe {
        let ix = |t: &[u64; 8]| _mm512_loadu_si512(t.as_ptr().cast::<__m512i>());
        let (i01, i2) = (ix(&P01), ix(&P2));
        [
            eb[2],
            eb[3],
            ob[0],
            ob[1],
            _mm512_permutex2var_epi64(eb[0], i01, ob[2]),
            _mm512_permutex2var_epi64(eb[1], i01, ob[3]),
            _mm512_permutex2var_epi64(ob[2], i2, ob[3]),
        ]
    }
}

/// Zero-`.rodata`, zero-`vpermt2q` twin of [`b7_pack`]: 2× 1-uop `valignq` +
/// 1× 1-uop `vshufi64x2` (saving 3 Port-5 uops, 2 × 64B `.rodata` loads, and 2 ZMMs).
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
unsafe fn b7_pack_fast(
    eb: [core::arch::x86_64::__m512i; 4],
    ob: [core::arch::x86_64::__m512i; 4],
) -> [core::arch::x86_64::__m512i; 7] {
    use core::arch::x86_64::*;
    unsafe {
        [
            eb[2],
            eb[3],
            ob[0],
            ob[1],
            _mm512_alignr_epi64::<2>(ob[2], eb[0]),
            _mm512_alignr_epi64::<2>(ob[3], eb[1]),
            _mm512_shuffle_i64x2::<0x99>(ob[2], ob[3]),
        ]
    }
}

/// Inverse of [`b7_pack`]: the eight octet ZMMs of a B7 block at `src`. The
/// static lanes come from `kv` (lane `i` = `b_canon[i]`, for ZMM 0/1 lane 0)
/// and from `kv6`/`kv7` (lane 3 = `b_canon[2]` / `b_canon[3]`).
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
unsafe fn b7_unpack(
    src: *const F128,
    kv: core::arch::x86_64::__m512i,
    kv6: core::arch::x86_64::__m512i,
    kv7: core::arch::x86_64::__m512i,
) -> [core::arch::x86_64::__m512i; 8] {
    use super::super::lane_select;
    use core::arch::x86_64::*;
    const X0: [u64; 8] = lane_select([(1, 0), (0, 0), (0, 1), (0, 2)]);
    const X1: [u64; 8] = lane_select([(1, 1), (0, 0), (0, 1), (0, 2)]);
    const X67: [u64; 8] = lane_select([(0, 3), (1, 0), (1, 1), (1, 1)]);
    const X7: [u64; 8] = lane_select([(0, 3), (1, 2), (1, 3), (1, 3)]);
    unsafe {
        let ix = |t: &[u64; 8]| _mm512_loadu_si512(t.as_ptr().cast::<__m512i>());
        let ld = |k: usize| _mm512_loadu_si512(src.add(4 * k).cast::<__m512i>());
        let (z2, z3, z4, z5) = (ld(0), ld(1), ld(2), ld(3));
        let (p0, p1, p2) = (ld(4), ld(5), ld(6));
        let z0 = _mm512_permutex2var_epi64(p0, ix(&X0), kv);
        let z1 = _mm512_permutex2var_epi64(p1, ix(&X1), kv);
        let z6 = _mm512_mask_blend_epi64(0xC0, _mm512_permutex2var_epi64(p0, ix(&X67), p2), kv6);
        let z7 = _mm512_mask_blend_epi64(0xC0, _mm512_permutex2var_epi64(p1, ix(&X7), p2), kv7);
        [z0, z1, z2, z3, z4, z5, z6, z7]
    }
}

/// Zero-`.rodata`, zero-`vpermt2q` twin of [`b7_unpack`]: uses 1-uop 1-cycle
/// `valignq` + `vshufi64x2` + 1 `vpblendmq` (saving 3 Port-5 uops, 1 p05 uop,
/// and 4 × 64B `.rodata` index loads per block).
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
unsafe fn b7_unpack_fast(
    src: *const F128,
    kv0: core::arch::x86_64::__m512i,
    kv1: core::arch::x86_64::__m512i,
    kv6: core::arch::x86_64::__m512i,
    kv7: core::arch::x86_64::__m512i,
) -> [core::arch::x86_64::__m512i; 8] {
    use core::arch::x86_64::*;
    unsafe {
        let ld = |k: usize| _mm512_loadu_si512(src.add(4 * k).cast::<__m512i>());
        let (z2, z3, z4, z5) = (ld(0), ld(1), ld(2), ld(3));
        let (p0, p1, p2) = (ld(4), ld(5), ld(6));
        let z0 = _mm512_alignr_epi64::<6>(p0, kv0);
        let z1 = _mm512_alignr_epi64::<6>(p1, kv1);
        let z6 = _mm512_mask_blend_epi64(0xC0, _mm512_alignr_epi64::<6>(p2, p0), kv6);
        let z7 = _mm512_alignr_epi64::<2>(kv7, _mm512_shuffle_i64x2::<0xEC>(p1, p2));
        [z0, z1, z2, z3, z4, z5, z6, z7]
    }
}

/// Three-ZMM [`stream_tile_as_xmm16`].
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
unsafe fn stream_tile3_as_xmm12(
    p: *mut F128,
    v0: core::arch::x86_64::__m512i,
    v1: core::arch::x86_64::__m512i,
    v2: core::arch::x86_64::__m512i,
) {
    use core::arch::x86_64::*;
    unsafe {
        if p as usize % 64 == 0 {
            _mm512_stream_si512(p.cast::<__m512i>(), v0);
            _mm512_stream_si512(p.add(4).cast::<__m512i>(), v1);
            _mm512_stream_si512(p.add(8).cast::<__m512i>(), v2);
        } else {
            for (k, v) in [v0, v1, v2].into_iter().enumerate() {
                let d = p.add(4 * k).cast::<__m128i>();
                _mm_stream_si128(d, _mm512_extracti32x4_epi32::<0>(v));
                _mm_stream_si128(d.add(1), _mm512_extracti32x4_epi32::<1>(v));
                _mm_stream_si128(d.add(2), _mm512_extracti32x4_epi32::<2>(v));
                _mm_stream_si128(d.add(3), _mm512_extracti32x4_epi32::<3>(v));
            }
        }
    }
}

/// One 32-output block of the deeper-cascade (`CASC`) message pass, shared by
/// the rounds 3+4+5 pass and the plain two-variable level. Inputs are the
/// block's two lane-major tiles (`t0` = outputs 0..16, `t1` = 16..32; ZMM `k`
/// lane `i` = output `16·tile + 4i + k`), the weighted `k = 0` operands, and
/// each tile's `(w, w·x⁶⁴)` lane weights. Stores the block in octet layout
/// (ZMM `j = x_a + 2x_b + 4x_c`, lane = eight-group) and accumulates the
/// deferred two-round-ahead biquadratic: `acc7[0]` = corner (0,0) at `t = 1`
/// (odd lanes packed), `acc7[1 + k]` = corner `k` at `t = ∞`, on the odd
/// lane weight.
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
#[allow(clippy::too_many_arguments)]
unsafe fn casc_block<const NT_OUT: bool, const B7: bool, const A31: bool, const FAST_PACK_NT: bool>(
    a_t0: [core::arch::x86_64::__m512i; 4],
    a_t1: [core::arch::x86_64::__m512i; 4],
    aw_t0: [core::arch::x86_64::__m512i; 4],
    aw_t1: [core::arch::x86_64::__m512i; 4],
    b_t0: [core::arch::x86_64::__m512i; 4],
    b_t1: [core::arch::x86_64::__m512i; 4],
    ap: *mut F128,
    bp: *mut F128,
    acc7: &mut [WideGhashX4; 10],
) -> core::arch::x86_64::__m512i {
    use core::arch::x86_64::*;
    unsafe {
        let ev = |p: __m512i, q: __m512i| _mm512_shuffle_i64x2::<0x88>(p, q);
        let od = |p: __m512i, q: __m512i| _mm512_shuffle_i64x2::<0xDD>(p, q);
        let eb: [__m512i; 4] = core::array::from_fn(|k| ev(b_t0[k], b_t1[k]));
        let ob: [__m512i; 4] = core::array::from_fn(|k| od(b_t0[k], b_t1[k]));
        let a_z7 = od(a_t0[3], a_t1[3]);
        if A31 {
            if NT_OUT {
                if FAST_PACK_NT {
                    for k in 0..4 {
                        _mm512_stream_si512(ap.add(4 * k).cast::<__m512i>(), ev(a_t0[k], a_t1[k]));
                    }
                    for k in 0..3 {
                        _mm512_stream_si512(
                            ap.add(16 + 4 * k).cast::<__m512i>(),
                            od(a_t0[k], a_t1[k]),
                        );
                    }
                } else {
                    stream_tile_as_xmm16(
                        ap,
                        ev(a_t0[0], a_t1[0]),
                        ev(a_t0[1], a_t1[1]),
                        ev(a_t0[2], a_t1[2]),
                        ev(a_t0[3], a_t1[3]),
                    );
                    stream_tile3_as_xmm12(
                        ap.add(16),
                        od(a_t0[0], a_t1[0]),
                        od(a_t0[1], a_t1[1]),
                        od(a_t0[2], a_t1[2]),
                    );
                }
            } else {
                for k in 0..4 {
                    _mm512_storeu_si512(ap.add(4 * k).cast::<__m512i>(), ev(a_t0[k], a_t1[k]));
                }
                for k in 0..3 {
                    _mm512_storeu_si512(ap.add(16 + 4 * k).cast::<__m512i>(), od(a_t0[k], a_t1[k]));
                }
            }
        }
        if A31 {
        } else if NT_OUT {
            if FAST_PACK_NT {
                for k in 0..4 {
                    _mm512_stream_si512(ap.add(4 * k).cast::<__m512i>(), ev(a_t0[k], a_t1[k]));
                    _mm512_stream_si512(
                        ap.add(16 + 4 * k).cast::<__m512i>(),
                        od(a_t0[k], a_t1[k]),
                    );
                }
                if !B7 {
                    for k in 0..4 {
                        _mm512_stream_si512(bp.add(4 * k).cast::<__m512i>(), eb[k]);
                        _mm512_stream_si512(bp.add(16 + 4 * k).cast::<__m512i>(), ob[k]);
                    }
                }
            } else {
                stream_tile_as_xmm16(
                    ap,
                    ev(a_t0[0], a_t1[0]),
                    ev(a_t0[1], a_t1[1]),
                    ev(a_t0[2], a_t1[2]),
                    ev(a_t0[3], a_t1[3]),
                );
                stream_tile_as_xmm16(
                    ap.add(16),
                    od(a_t0[0], a_t1[0]),
                    od(a_t0[1], a_t1[1]),
                    od(a_t0[2], a_t1[2]),
                    od(a_t0[3], a_t1[3]),
                );
                if !B7 {
                    stream_tile_as_xmm16(bp, eb[0], eb[1], eb[2], eb[3]);
                    stream_tile_as_xmm16(bp.add(16), ob[0], ob[1], ob[2], ob[3]);
                }
            }
        } else {
            for k in 0..4 {
                _mm512_storeu_si512(ap.add(4 * k).cast::<__m512i>(), ev(a_t0[k], a_t1[k]));
                _mm512_storeu_si512(ap.add(16 + 4 * k).cast::<__m512i>(), od(a_t0[k], a_t1[k]));
            }
        }
        const { assert!(!A31 || B7) };
        if !A31 && !NT_OUT {
            for k in 0..4 {
                if !B7 {
                    _mm512_storeu_si512(bp.add(4 * k).cast::<__m512i>(), eb[k]);
                    _mm512_storeu_si512(bp.add(16 + 4 * k).cast::<__m512i>(), ob[k]);
                }
            }
        }
        if B7 {
            // B7: the block's four static B lanes (ZMM 0/1 lane 0, ZMM 6/7
            // lane 3) are dropped and the 28 live lanes stored in 7 ZMMs.
            let p = if FAST_PACK_NT {
                b7_pack_fast(eb, ob)
            } else {
                b7_pack(eb, ob)
            };
            if NT_OUT {
                if FAST_PACK_NT {
                    for (k, v) in p.iter().enumerate() {
                        _mm512_stream_si512(bp.add(4 * k).cast::<__m512i>(), *v);
                    }
                } else {
                    stream_tile_as_xmm16(bp, p[0], p[1], p[2], p[3]);
                    stream_tile3_as_xmm12(bp.add(16), p[4], p[5], p[6]);
                }
            } else {
                for (k, v) in p.iter().enumerate() {
                    _mm512_storeu_si512(bp.add(4 * k).cast::<__m512i>(), *v);
                }
            }
        }
        // Both lanes of an eight-group carry the same (odd-lane) weight, so
        // the weighted x_c = 0 and x_c = 1 halves add up to the weighted
        // t = ∞ operand without another multiplication.
        let aw_o0 = od(aw_t0[0], aw_t1[0]);
        // t = 1 corner (0, 0) on the packed odd lanes.
        acc7[0].mul_acc(aw_o0, ob[0]);
        let z0 = _mm512_xor_si512(ev(aw_t0[0], aw_t1[0]), aw_o0);
        let z1 = _mm512_xor_si512(ev(aw_t0[1], aw_t1[1]), od(aw_t0[1], aw_t1[1]));
        let z2 = _mm512_xor_si512(ev(aw_t0[2], aw_t1[2]), od(aw_t0[2], aw_t1[2]));
        let z3 = _mm512_xor_si512(ev(aw_t0[3], aw_t1[3]), od(aw_t0[3], aw_t1[3]));
        let y0 = _mm512_xor_si512(eb[0], ob[0]);
        let y1 = _mm512_xor_si512(eb[1], ob[1]);
        let y2 = _mm512_xor_si512(eb[2], ob[2]);
        let y3 = _mm512_xor_si512(eb[3], ob[3]);
        let z01 = _mm512_xor_si512(z0, z1);
        let z23 = _mm512_xor_si512(z2, z3);
        let y01 = _mm512_xor_si512(y0, y1);
        let y23 = _mm512_xor_si512(y2, y3);
        // acc7[1 + k] = corner k in [i + 3j] order: (0,0) (1,0) (∞,0)
        // (0,1) (1,1) (∞,1) (0,∞) (1,∞) (∞,∞).
        acc7[1].mul_acc(z0, y0);
        acc7[2].mul_acc(z1, y1);
        acc7[3].mul_acc(z01, y01);
        acc7[4].mul_acc(z2, y2);
        acc7[5].mul_acc(z3, y3);
        acc7[6].mul_acc(z23, y23);
        acc7[7].mul_acc(_mm512_xor_si512(z0, z2), _mm512_xor_si512(y0, y2));
        acc7[8].mul_acc(_mm512_xor_si512(z1, z3), _mm512_xor_si512(y1, y3));
        acc7[9].mul_acc(_mm512_xor_si512(z01, z23), _mm512_xor_si512(y01, y23));
        a_z7
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
unsafe fn a31_pack(z: [core::arch::x86_64::__m512i; 4]) -> [core::arch::x86_64::__m512i; 3] {
    use super::super::lane_select;
    use core::arch::x86_64::*;
    const P0: [u64; 8] = lane_select([(0, 0), (0, 1), (0, 2), (1, 0)]);
    const P1: [u64; 8] = lane_select([(0, 1), (0, 2), (1, 0), (1, 1)]);
    const P2: [u64; 8] = lane_select([(0, 2), (1, 0), (1, 1), (1, 2)]);
    unsafe {
        let ix = |t: &[u64; 8]| _mm512_loadu_si512(t.as_ptr().cast::<__m512i>());
        [
            _mm512_permutex2var_epi64(z[0], ix(&P0), z[1]),
            _mm512_permutex2var_epi64(z[1], ix(&P1), z[2]),
            _mm512_permutex2var_epi64(z[2], ix(&P2), z[3]),
        ]
    }
}

/// Zero-`.rodata`, zero-`vpermt2q` twin of [`a31_pack`].
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
unsafe fn a31_pack_fast(
    z: [core::arch::x86_64::__m512i; 4],
) -> [core::arch::x86_64::__m512i; 3] {
    use core::arch::x86_64::*;
    unsafe {
        [
            _mm512_mask_blend_epi64(0xC0, z[0], _mm512_alignr_epi64::<2>(z[1], z[1])),
            _mm512_shuffle_i64x2::<0x49>(z[1], z[2]),
            _mm512_alignr_epi64::<6>(z[3], _mm512_alignr_epi64::<6>(z[2], z[2])),
        ]
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
unsafe fn a31_unpack(src: *const F128) -> [core::arch::x86_64::__m512i; 4] {
    use core::arch::x86_64::*;
    unsafe {
        core::array::from_fn(|k| _mm512_maskz_loadu_epi64(0x3F, src.add(3 * k).cast::<i64>()))
    }
}

/// Finish a `CASC` pass. Its weight table gives both lanes of an eight-group
/// the odd lane's weight (`build_w_pair_table_casc`), so the eight message
/// sums are `odd + κ·even` with `κ = (1 + r_c)/r_c` restoring the even
/// lanes' own weight; the deferred biquadratic (Round4Lookahead flat layout
/// `[v1; 9] ++ [vinf; 9]`) takes the `t = 1` corners other than (0,0) from
/// the odd lanes of the eight message accumulators.
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
unsafe fn casc_finish(
    acc: &[WideGhashX4; 8],
    acc7: &[WideGhashX4; 10],
    kappa: F128,
) -> ([F128; 8], [F128; 18]) {
    use crate::field::gf2_128::x86_64::f128x4_extract;
    use core::arch::x86_64::*;
    unsafe {
        let lanes = |v: WideGhashX4, m: u8| WideGhashX4 {
            lo: _mm512_maskz_mov_epi64(m, v.lo),
            hi: _mm512_maskz_mov_epi64(m, v.hi),
            mid: _mm512_maskz_mov_epi64(m, v.mid),
        };
        let sums = |m: u8| -> [F128; 8] {
            let x = f128x4_extract(WideGhashX4::fold4_and_reduce(
                lanes(acc[0], m),
                lanes(acc[1], m),
                lanes(acc[2], m),
                lanes(acc[3], m),
            ));
            let y = f128x4_extract(WideGhashX4::fold4_and_reduce(
                lanes(acc[4], m),
                lanes(acc[5], m),
                lanes(acc[6], m),
                lanes(acc[7], m),
            ));
            [x[0], x[1], x[2], x[3], y[0], y[1], y[2], y[3]]
        };
        let odd = sums(0xCC);
        let even = sums(0x33);
        let msg: [F128; 8] = core::array::from_fn(|k| odd[k] + kappa * even[k]);
        let z = WideGhashX4::zero();
        let q0 = f128x4_extract(WideGhashX4::fold4_and_reduce(acc7[0], acc7[1], acc7[2], acc7[3]));
        let q1 = f128x4_extract(WideGhashX4::fold4_and_reduce(acc7[4], acc7[5], acc7[6], acc7[7]));
        let q2 = f128x4_extract(WideGhashX4::fold4_and_reduce(acc7[8], acc7[9], z, z));
        // t = 1 corners [i + 3j] (i ↔ x_a, j ↔ x_b), then t = ∞.
        (
            msg,
            [
                q0[0], odd[0], odd[1], odd[4], odd[2], odd[3], odd[5], odd[6], odd[7],
                q0[1], q0[2], q0[3], q1[0], q1[1], q1[2], q1[3], q2[0], q2[1],
            ],
        )
    }
}

/// `FLOCK_NO_ZC_C3=1` turns off the deeper tail cascade: the rounds 3+4+5
/// pass no longer emits the round-seven biquadratic, and the first plain
/// cascade level folds two variables instead of three.
pub(crate) fn zc_c3_enabled() -> bool {
    static ON: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("FLOCK_NO_ZC_C3").is_none());
    *ON
}

/// [`fold3_from_packed_lookahead_c4_lm_wtab_b_canon_x86`] with the deeper
/// tail cascade (`CASC`): besides the round-five message and round-six
/// lookahead it accumulates the **round-seven** message as a biquadratic in
/// `(ρ₄, ρ₅)` (Round4Lookahead layout `[v1; 9] ++ [vinf; 9]`, per chunk,
/// reduced, on the odd lane weight `r₅·r₆·ω`) into `la7`, and stores the
/// tables in the octet layout the three-variable plain cascade level reads:
/// per 32-output block, ZMM `j` (`j = x₄ + 2x₅ + 4x₆`) holds element `j` of the
/// block's four eight-groups (lane `g` = group `g`).
///
/// Round-seven terms, per eight-group `(x₄, x₅, x₆)` with `x₆` the lane
/// parity of the message tiles: `t = 1` uses the `x₆ = 1` lanes, whose eight
/// products the round-five/six accumulators already hold per lane (plus
/// `A(0,0,1)·B(0,0,1)`); `t = ∞` takes the nine `{0,1,∞}²` corner products of
/// `A(·,·,0) + A(·,·,1)` weighted by the `x₆ = 1` weight.
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[cfg_attr(
    target_feature = "avx512bw",
    target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")
)]
#[cfg_attr(
    not(target_feature = "avx512bw"),
    target_feature(enable = "avx512f,avx512vbmi,gfni,vpclmulqdq")
)]
#[inline(never)]
#[unsafe(link_section = ".text.r345")]
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn fold3_from_packed_lookahead_c4_lm_wtab_b_canon_casc_x86<
    const NT_OUT: bool,
    const OUT_LM: bool,
    const CASC: bool,
    const B7: bool,
    const MAHK: u8,
    const PFD: usize,
    const A31: bool,
>(
    a_pkt: *const u8,
    b_pkt: *const u8,
    out_base: usize,
    a_out: &mut [F128],
    b_out: &mut [F128],
    lo_size: usize,
    cfold: &CFoldMats,
    rho3: F128,
    wt: &[F128],
    b_canon: &[F128; 4],
    la7: &mut [F128; 18],
    kappa6: F128,
) -> [F128; 8] {
    crate::realign_frame64!();
    use crate::field::gf2_128::x86_64::{ghash_broadcast_split, ghash_mul_x4_split};
    use core::arch::x86_64::*;
    debug_assert!(lo_size.is_multiple_of(16));
    debug_assert!(out_base.is_multiple_of(32));
    debug_assert!(!B7 || CASC, "the B7 layout is the cascade's octet layout");
    debug_assert_eq!(a_out.len(), if A31 { 31 * lo_size / 16 } else { 2 * lo_size });
    debug_assert!(!A31 || (CASC && B7 && lo_size.is_multiple_of(64)));
    debug_assert_eq!(b_out.len(), if B7 { 7 * lo_size / 4 } else { 2 * lo_size });
    #[cfg(test)]
    R345_B_CANON_HITS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);

    // Prefetch targets sit `ZC_PKT_PF_TILES` half-blocks ahead, so an odd
    // lead makes a block's first half prefetch a second half and vice versa.
    let pf_flips_half: bool = PFD % 2 == 1;

    unsafe {
        let mut acc = [WideGhashX4::zero(); 8];
        let a_out_ptr = a_out.as_mut_ptr();
        let b_out_ptr = b_out.as_mut_ptr();
        let wt_ptr = wt.as_ptr();
        let (r3, r3_64) = ghash_broadcast_split(rho3);
        let (c0, _) = ghash_broadcast_split(b_canon[0]);
        let (c1, _) = ghash_broadcast_split(b_canon[1]);
        let (c30, _) = ghash_broadcast_split(b_canon[2]);
        let (c31, _) = ghash_broadcast_split(b_canon[3]);

        macro_rules! g64 {
            ($p:expr) => {{
                #[cfg(target_os = "linux")]
                let r = match MAHK {
                    1 => gfni_fold64_rows_c4_lm_registers_k::<true>($p, cfold),
                    2 => gfni_fold64_rows_c4_lm_registers_k::<false>($p, cfold),
                    _ => gfni_fold64_rows_c4_lm_registers($p, cfold),
                };
                #[cfg(not(target_os = "linux"))]
                let r = gfni_fold64_rows_c4_lm_registers($p, cfold);
                r
            }};
        }
        macro_rules! g32 {
            ($p:expr) => {{
                #[cfg(target_os = "linux")]
                let r = match MAHK {
                    1 => gfni_fold32_rows_c4_lm_registers_k::<true>($p, cfold),
                    2 => gfni_fold32_rows_c4_lm_registers_k::<false>($p, cfold),
                    _ => gfni_fold32_rows_c4_lm_registers($p, cfold),
                };
                #[cfg(not(target_os = "linux"))]
                let r = gfni_fold32_rows_c4_lm_registers($p, cfold);
                r
            }};
        }

        // The rho3 level: (rows 0..4 fold) + rho3·(rows 0..4 fold + rows 4..8 fold).
        macro_rules! fold_r3 {
            ($e:expr, $o:expr) => {{
                let e = $e;
                _mm512_xor_si512(e, ghash_mul_x4_split(_mm512_xor_si512(e, $o), r3, r3_64))
            }};
        }

        // A: the incumbent's 16-line half-block, lane-major [4i, 4i+1, 4i+2, 4i+3].
        macro_rules! fold_a_half {
            ($row0:expr) => {{
                let [q0, q1, q2, q3] = g64!(a_pkt.add($row0 * 8));
                let [p0, p1, p2, p3] = g64!(a_pkt.add($row0 * 8 + 512));
                let oe1 = fold_r3!(q0, q1);
                let oo1 = fold_r3!(q2, q3);
                let oe2 = fold_r3!(p0, p1);
                let oo2 = fold_r3!(p2, p3);
                [
                    _mm512_shuffle_i64x2::<0x88>(oe1, oe2),
                    _mm512_shuffle_i64x2::<0x88>(oo1, oo2),
                    _mm512_shuffle_i64x2::<0xDD>(oe1, oe2),
                    _mm512_shuffle_i64x2::<0xDD>(oo1, oo2),
                ]
            }};
        }

        // B: eight lines from `$row`; returns the folds of its lines
        // (0, 2, 4, 6) and (1, 3, 5, 7).
        macro_rules! fold_b_window {
            ($row:expr) => {{
                let [q0, q1, q2, q3] = g64!(b_pkt.add($row * 8));
                (fold_r3!(q0, q1), fold_r3!(q2, q3))
            }};
        }

        // `$b_first..$b_last` are the half-block lines of B worth prefetching.
        macro_rules! prefetch_half {
            ($next:expr, $lines:expr, $b_first:expr, $b_last:expr) => {{
                for l in if PFD == 0 { 0..0 } else { $lines } {
                    _mm_prefetch(a_pkt.wrapping_add($next + 64 * l).cast::<i8>(), _MM_HINT_T0);
                    if l >= $b_first && l < $b_last {
                        _mm_prefetch(b_pkt.wrapping_add($next + 64 * l).cast::<i8>(), _MM_HINT_T0);
                    }
                }
            }};
        }

        // Store one 16-output tile and return its message operands. With
        // CASC the store waits for the block's second tile (octet layout).
        macro_rules! emit_tile {
            ($x:expr, $a:expr, $b:expr) => {{
                let x = $x;
                let ol = 2 * x;
                let [a0, a1, a2, a3] = $a;
                let [b0, b1, b2, b3] = $b;
                if !CASC {
                    let ap = a_out_ptr.add(ol);
                    let bp = b_out_ptr.add(ol);
                    let (s0, s1, s2, s3, t0, t1, t2, t3) = if OUT_LM {
                        (a0, a1, a2, a3, b0, b1, b2, b3)
                    } else {
                        let [s0, s1, s2, s3] = transpose4_lanes(a0, a1, a2, a3);
                        let [t0, t1, t2, t3] = transpose4_lanes(b0, b1, b2, b3);
                        (s0, s1, s2, s3, t0, t1, t2, t3)
                    };
                    if NT_OUT {
                        stream_tile_as_xmm16(ap, s0, s1, s2, s3);
                        stream_tile_as_xmm16(bp, t0, t1, t2, t3);
                    } else {
                        _mm512_storeu_si512(ap.cast::<__m512i>(), s0);
                        _mm512_storeu_si512(ap.add(4).cast::<__m512i>(), s1);
                        _mm512_storeu_si512(ap.add(8).cast::<__m512i>(), s2);
                        _mm512_storeu_si512(ap.add(12).cast::<__m512i>(), s3);
                        _mm512_storeu_si512(bp.cast::<__m512i>(), t0);
                        _mm512_storeu_si512(bp.add(4).cast::<__m512i>(), t1);
                        _mm512_storeu_si512(bp.add(8).cast::<__m512i>(), t2);
                        _mm512_storeu_si512(bp.add(12).cast::<__m512i>(), t3);
                    }
                }
                let wp = wt_ptr.add(x) as *const __m512i;
                let w = _mm512_loadu_si512(wp);
                let w64 = _mm512_loadu_si512(wp.add(1));
                let a0w = ghash_mul_x4_split(a0, w, w64);
                let a1w = ghash_mul_x4_split(a1, w, w64);
                let a2w = ghash_mul_x4_split(a2, w, w64);
                let a3w = ghash_mul_x4_split(a3, w, w64);
                (a0w, a1w, a2w, a3w, b0, b1, b2, b3, w, w64)
            }};
        }
        // Round-seven accumulators (CASC only): [0] = A(0,0,1)·B(0,0,1) on
        // packed odd lanes, [1..10] = the t = ∞ corner products.
        let mut acc7 = [WideGhashX4::zero(); 10];
        let mut a7s = [_mm512_setzero_si512(); 4];

        let mut x_lo = 0;
        while x_lo + 16 <= lo_size {
            // First packed row of this block; B's live lines are 2..30.
            let row0 = 8 * (out_base + 2 * x_lo);
            debug_assert!(row0.is_multiple_of(256));
            let (pf1_first, pf1_last, pf2_first, pf2_last) = if pf_flips_half {
                (0, 14, 2, 16)
            } else {
                (2, 16, 0, 14)
            };

            // Lines 0..16.
            let next = (row0 + 128 * PFD) * 8;
            prefetch_half!(next, 0..8, pf1_first, pf1_last);
            let a_tile = fold_a_half!(row0);
            prefetch_half!(next, 8..16, pf1_first, pf1_last);
            let (e1, o1) = fold_b_window!(row0 + 16); // lines 2,4,6,8 / 3,5,7,9
            let (e2, o2) = fold_b_window!(row0 + 80); // lines 10,12,14,16 / 11,13,15,17
            let te = _mm512_shuffle_i64x2::<0xDD>(e1, e2); // lines 4, 8, 12, 16
            let to = _mm512_shuffle_i64x2::<0xDD>(o1, o2); // lines 5, 9, 13, 17
            let b_tile = [
                _mm512_alignr_epi64::<6>(te, c0),     // lines 0, 4, 8, 12
                _mm512_alignr_epi64::<6>(to, c1),     // lines 1, 5, 9, 13
                _mm512_shuffle_i64x2::<0x88>(e1, e2), // lines 2, 6, 10, 14
                _mm512_shuffle_i64x2::<0x88>(o1, o2), // lines 3, 7, 11, 15
            ];
            let (a0w, a1w, a2w, a3w, b0, b1, b2, b3, wa, wa64) = emit_tile!(x_lo, a_tile, b_tile);

            // Lines 16..32.
            let next = (row0 + 128 + 128 * PFD) * 8;
            prefetch_half!(next, 0..8, pf2_first, pf2_last);
            let c_tile = fold_a_half!(row0 + 128);
            prefetch_half!(next, 8..16, pf2_first, pf2_last);
            let (e3, o3) = fold_b_window!(row0 + 144); // lines 18,20,22,24 / 19,21,23,25
            let [h0, h1] = g32!(b_pkt.add((row0 + 208) * 8));
            let f4 = fold_r3!(h0, h1); // lines 26, 27, 28, 29
            let d_tile = [
                // lines 16, 20, 24, 28
                _mm512_alignr_epi64::<6>(_mm512_shuffle_i64x2::<0xAD>(e3, f4), te),
                // lines 17, 21, 25, 29
                _mm512_alignr_epi64::<6>(_mm512_shuffle_i64x2::<0xFD>(o3, f4), to),
                // lines 18, 22, 26, 30
                _mm512_mask_blend_epi64(0xC0, _mm512_shuffle_i64x2::<0x08>(e3, f4), c30),
                // lines 19, 23, 27, 31
                _mm512_mask_blend_epi64(0xC0, _mm512_shuffle_i64x2::<0x58>(o3, f4), c31),
            ];
            let (c0w, c1w, c2w, c3w, d0, d1, d2, d3, wc, wc64) =
                emit_tile!(x_lo + 8, c_tile, d_tile);

            if CASC {
                let _ = (wa, wa64, wc, wc64);
                let j = (x_lo / 16) % 4;
                let group = a_out_ptr.add(124 * (x_lo / 64));
                let z7 = casc_block::<NT_OUT, B7, A31, false>(
                    a_tile, c_tile, [a0w, a1w, a2w, a3w], [c0w, c1w, c2w, c3w],
                    [b0, b1, b2, b3], [d0, d1, d2, d3],
                    if A31 { group.add(28 * j) } else { a_out_ptr.add(2 * x_lo) },
                    if B7 { b_out_ptr.add(7 * x_lo / 4) } else { b_out_ptr.add(2 * x_lo) },
                    &mut acc7,
                );
                if A31 {
                    a7s[j] = z7;
                    if j == 3 {
                        let p = a31_pack(a7s);
                        if NT_OUT {
                            stream_tile3_as_xmm12(group.add(112), p[0], p[1], p[2]);
                        } else {
                            for (k, v) in p.iter().enumerate() {
                                _mm512_storeu_si512(group.add(112 + 4 * k).cast::<__m512i>(), *v);
                            }
                        }
                    }
                }
            }

            acc[0].mul_acc2(a1w, b1, c1w, d1);
            acc[1].mul_acc2(
                _mm512_xor_si512(a0w, a1w),
                _mm512_xor_si512(b0, b1),
                _mm512_xor_si512(c0w, c1w),
                _mm512_xor_si512(d0, d1),
            );
            acc[2].mul_acc2(a3w, b3, c3w, d3);
            acc[3].mul_acc2(
                _mm512_xor_si512(a2w, a3w),
                _mm512_xor_si512(b2, b3),
                _mm512_xor_si512(c2w, c3w),
                _mm512_xor_si512(d2, d3),
            );
            acc[4].mul_acc2(a2w, b2, c2w, d2);
            let e_aw = _mm512_xor_si512(a0w, a2w);
            let e_b = _mm512_xor_si512(b0, b2);
            let o_aw = _mm512_xor_si512(a1w, a3w);
            let o_b = _mm512_xor_si512(b1, b3);
            let e_cw = _mm512_xor_si512(c0w, c2w);
            let e_d = _mm512_xor_si512(d0, d2);
            let o_cw = _mm512_xor_si512(c1w, c3w);
            let o_d = _mm512_xor_si512(d1, d3);
            acc[5].mul_acc2(e_aw, e_b, e_cw, e_d);
            acc[6].mul_acc2(o_aw, o_b, o_cw, o_d);
            acc[7].mul_acc2(
                _mm512_xor_si512(e_aw, o_aw),
                _mm512_xor_si512(e_b, o_b),
                _mm512_xor_si512(e_cw, o_cw),
                _mm512_xor_si512(e_d, o_d),
            );
            x_lo += 16;
        }

        if NT_OUT {
            _mm_sfence();
        }
        if CASC {
            let (sums, l7) = casc_finish(&acc, &acc7, kappa6);
            *la7 = l7;
            return sums;
        }
        let lo4 = crate::field::gf2_128::x86_64::f128x4_extract(
            WideGhashX4::fold4_and_reduce(acc[0], acc[1], acc[2], acc[3]),
        );
        let hi4 = crate::field::gf2_128::x86_64::f128x4_extract(
            WideGhashX4::fold4_and_reduce(acc[4], acc[5], acc[6], acc[7]),
        );
        [
            lo4[0], lo4[1], lo4[2], lo4[3], hi4[0], hi4[1], hi4[2], hi4[3],
        ]
    }
}

/// Byte index turning two GFNI plane vectors (lane `k` = output byte plane,
/// byte `c` = compression) into F128s through `unpack{lo,hi}_epi64`: after
/// the permute, qword `q` holds planes 0..7 of compression `[0,4,1,5,2,6,3,7][q]`,
/// so `unpacklo` yields compressions 0..3 and `unpackhi` compressions 4..7.
#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
const OCTA_PLANE_OUT: [i8; 64] = {
    const PI: [usize; 8] = [0, 4, 1, 5, 2, 6, 3, 7];
    let mut a = [0i8; 64];
    let mut q = 0;
    while q < 8 {
        let mut k = 0;
        while k < 8 {
            a[8 * q + k] = (8 * k + PI[q]) as i8;
            k += 1;
        }
        q += 1;
    }
    a
};

/// Round-two row fold of one octa-major window block: for each row-group
/// `g` of the window, `out[g] = [lanes 0..3, lanes 4..7]`, one F128 per
/// compression, i.e. what [`gfni_fold64_regs_sigma_bcast_gen`] yields for
/// that row-group of each compression's line with the same matrix set, with
/// no input transpose (the block's qword `8g + j` already is byte `j` of
/// row-group `g` across the eight compressions).
#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
unsafe fn gfni_fold_octa_block_rows(
    block: *const u8,
    mats: *const u64,
    out: &mut [[core::arch::x86_64::__m512i; 2]; 8],
) {
    use core::arch::x86_64::*;
    unsafe {
        let bt = _mm512_loadu_si512(OCTA_PLANE_OUT.as_ptr().cast::<__m512i>());
        let q = block.cast::<u64>();
        for (g, slot) in out.iter_mut().enumerate() {
            let b: [__m512i; 8] =
                core::array::from_fn(|j| _mm512_set1_epi64(q.add(8 * g + j).read_unaligned() as i64));
            let plane = |h: usize| {
                let aff = |j: usize| {
                    _mm512_gf2p8affine_epi64_epi8::<0>(
                        b[j],
                        _mm512_loadu_si512(mats.add(16 * j + 8 * h).cast::<__m512i>()),
                    )
                };
                let v1 = _mm512_ternarylogic_epi64::<0x96>(aff(0), aff(1), aff(2));
                let v2 = _mm512_ternarylogic_epi64::<0x96>(aff(3), aff(4), aff(5));
                let v3 = _mm512_ternarylogic_epi64::<0x96>(aff(6), aff(7), v1);
                _mm512_xor_si512(v2, v3)
            };
            let l = _mm512_permutexvar_epi8(bt, plane(0));
            let hh = _mm512_permutexvar_epi8(bt, plane(1));
            *slot = [_mm512_unpacklo_epi64(l, hh), _mm512_unpackhi_epi64(l, hh)];
        }
    }
}

/// Round-two fold of `N` consecutive stored qwords of one row-group (bytes
/// `j0..j0 + N` of the group across the octa's eight compressions; `mats`
/// already points at byte `j0`'s matrices): `[lanes 0..3, lanes 4..7]`, one
/// F128 per compression, the group's sum over those bytes.
#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
unsafe fn gfni_fold_octa_run<const N: usize>(
    q: *const u64,
    mats: *const u64,
    bt: core::arch::x86_64::__m512i,
) -> [core::arch::x86_64::__m512i; 2] {
    use core::arch::x86_64::*;
    unsafe {
        let b: [__m512i; N] = core::array::from_fn(|i| _mm512_set1_epi64(q.add(i).read_unaligned() as i64));
        let plane = |h: usize| {
            let aff = |i: usize| {
                _mm512_gf2p8affine_epi64_epi8::<0>(b[i], _mm512_loadu_si512(mats.add(16 * i + 8 * h).cast::<__m512i>()))
            };
            let mut acc = aff(0);
            let mut i = 1;
            while i + 1 < N {
                acc = _mm512_ternarylogic_epi64::<0x96>(acc, aff(i), aff(i + 1));
                i += 2;
            }
            if i < N {
                acc = _mm512_xor_si512(acc, aff(i));
            }
            acc
        };
        let l = _mm512_permutexvar_epi8(bt, plane(0));
        let hh = _mm512_permutexvar_epi8(bt, plane(1));
        [_mm512_unpacklo_epi64(l, hh), _mm512_unpackhi_epi64(l, hh)]
    }
}

/// Round-two row fold of one stored B window `w` of the octa-major stream
/// (`crate::zerocheck::octa_layout`): what [`gfni_fold_octa_block_rows`]
/// yields for the window's full block. Only the live qwords are read and
/// folded; `kappa[g]` is the fold of row-group `g`'s all-ones bytes under the
/// same matrix set ([`octa_r2_b_kappa`]).
#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")]
#[inline(never)]
unsafe fn gfni_fold_octa_b_window_rows(
    win: *const u8,
    w: usize,
    mats: *const u64,
    kappa: *const F128,
    out: &mut [[core::arch::x86_64::__m512i; 2]; 8],
) {
    use core::arch::x86_64::*;
    // One row-group with its literal layout `(slot, n, j0)`, checked against
    // `octa_layout::B_GROUPS` at compile time. `n` is a literal so that the
    // fold is straight-line code: a run length read from the table at run
    // time costs a nine-way dispatch per row-group (224 per octa).
    macro_rules! octa_b_group {
        ($w:literal, $g:literal; $q:ident, $mats:ident, $bt:ident, $kappa:ident; ($slot:literal, 8, $j0:literal)) => {{
            const _: () = {
                let d = crate::zerocheck::octa_layout::B_GROUPS[$w - 2][$g];
                assert!(d.slot == $slot && d.n == 8 && d.j0 == $j0);
            };
            gfni_fold_octa_run::<8>($q.add($slot), $mats.add(16 * $j0), $bt)
        }};
        ($w:literal, $g:literal; $q:ident, $mats:ident, $bt:ident, $kappa:ident; ($slot:literal, 0, $j0:literal)) => {{
            const _: () = {
                let d = crate::zerocheck::octa_layout::B_GROUPS[$w - 2][$g];
                assert!(d.slot == $slot && d.n == 0 && d.j0 == $j0);
            };
            let k = _mm512_broadcast_i32x4(_mm_loadu_si128($kappa.add($g).cast::<__m128i>()));
            [k, k]
        }};
        ($w:literal, $g:literal; $q:ident, $mats:ident, $bt:ident, $kappa:ident; ($slot:literal, $n:literal, $j0:literal)) => {{
            const _: () = {
                let d = crate::zerocheck::octa_layout::B_GROUPS[$w - 2][$g];
                assert!(d.slot == $slot && d.n == $n && d.j0 == $j0);
            };
            let v = gfni_fold_octa_run::<$n>($q.add($slot), $mats.add(16 * $j0), $bt);
            let k = _mm512_broadcast_i32x4(_mm_loadu_si128($kappa.add($g).cast::<__m128i>()));
            [_mm512_xor_si512(v[0], k), _mm512_xor_si512(v[1], k)]
        }};
    }
    macro_rules! octa_b_window {
        ($w:literal; $q:ident, $mats:ident, $bt:ident, $kappa:ident, $out:ident;
         $g0:tt $g1:tt $g2:tt $g3:tt $g4:tt $g5:tt $g6:tt $g7:tt) => {{
            $out[0] = octa_b_group!($w, 0; $q, $mats, $bt, $kappa; $g0);
            $out[1] = octa_b_group!($w, 1; $q, $mats, $bt, $kappa; $g1);
            $out[2] = octa_b_group!($w, 2; $q, $mats, $bt, $kappa; $g2);
            $out[3] = octa_b_group!($w, 3; $q, $mats, $bt, $kappa; $g3);
            $out[4] = octa_b_group!($w, 4; $q, $mats, $bt, $kappa; $g4);
            $out[5] = octa_b_group!($w, 5; $q, $mats, $bt, $kappa; $g5);
            $out[6] = octa_b_group!($w, 6; $q, $mats, $bt, $kappa; $g6);
            $out[7] = octa_b_group!($w, 7; $q, $mats, $bt, $kappa; $g7);
        }};
    }
    unsafe {
        let bt = _mm512_loadu_si512(OCTA_PLANE_OUT.as_ptr().cast::<__m512i>());
        let q = win.cast::<u64>();
        // (slot, n, j0) per row-group, one arm per stored window.
        match w {
            2 => octa_b_window!(2; q, mats, bt, kappa, out; (0, 0, 0) (0, 0, 0) (0, 8, 0) (8, 8, 0) (16, 8, 0) (24, 1, 7) (25, 8, 0) (33, 8, 0)),
            3 => octa_b_window!(3; q, mats, bt, kappa, out; (0, 7, 0) (7, 2, 6) (9, 8, 0) (17, 8, 0) (25, 6, 0) (31, 3, 5) (34, 8, 0) (42, 8, 0)),
            4 => octa_b_window!(4; q, mats, bt, kappa, out; (0, 6, 0) (6, 3, 5) (9, 8, 0) (17, 8, 0) (25, 5, 0) (30, 4, 4) (34, 8, 0) (42, 8, 0)),
            5 => octa_b_window!(5; q, mats, bt, kappa, out; (0, 4, 0) (4, 5, 3) (9, 8, 0) (17, 8, 0) (25, 3, 0) (28, 6, 2) (34, 8, 0) (42, 8, 0)),
            6 => octa_b_window!(6; q, mats, bt, kappa, out; (0, 3, 0) (3, 6, 2) (9, 8, 0) (17, 8, 0) (25, 2, 0) (27, 7, 1) (34, 8, 0) (42, 8, 0)),
            7 => octa_b_window!(7; q, mats, bt, kappa, out; (0, 1, 0) (1, 8, 0) (9, 8, 0) (17, 8, 0) (25, 1, 7) (26, 8, 0) (34, 8, 0) (42, 8, 0)),
            8 => octa_b_window!(8; q, mats, bt, kappa, out; (0, 1, 7) (1, 8, 0) (9, 8, 0) (17, 7, 0) (24, 2, 6) (26, 8, 0) (34, 8, 0) (42, 6, 0)),
            9 => octa_b_window!(9; q, mats, bt, kappa, out; (0, 3, 5) (3, 8, 0) (11, 8, 0) (19, 5, 0) (24, 4, 4) (28, 8, 0) (36, 8, 0) (44, 5, 0)),
            10 => octa_b_window!(10; q, mats, bt, kappa, out; (0, 4, 4) (4, 8, 0) (12, 8, 0) (20, 4, 0) (24, 5, 3) (29, 8, 0) (37, 8, 0) (45, 3, 0)),
            11 => octa_b_window!(11; q, mats, bt, kappa, out; (0, 6, 2) (6, 8, 0) (14, 8, 0) (22, 2, 0) (24, 7, 1) (31, 8, 0) (39, 8, 0) (47, 2, 0)),
            12 => octa_b_window!(12; q, mats, bt, kappa, out; (0, 7, 1) (7, 8, 0) (15, 8, 0) (23, 1, 0) (24, 8, 0) (32, 8, 0) (40, 8, 0) (48, 1, 7)),
            13 => octa_b_window!(13; q, mats, bt, kappa, out; (0, 8, 0) (8, 8, 0) (16, 7, 0) (23, 2, 6) (25, 8, 0) (33, 8, 0) (41, 7, 0) (48, 2, 6)),
            14 => octa_b_window!(14; q, mats, bt, kappa, out; (0, 8, 0) (8, 8, 0) (16, 6, 0) (22, 3, 5) (25, 8, 0) (33, 8, 0) (41, 5, 0) (46, 4, 4)),
            15 => octa_b_window!(15; q, mats, bt, kappa, out; (0, 8, 0) (8, 8, 0) (16, 4, 0) (20, 5, 3) (25, 8, 0) (33, 8, 0) (41, 4, 0) (45, 5, 3)),
            16 => octa_b_window!(16; q, mats, bt, kappa, out; (0, 8, 0) (8, 8, 0) (16, 3, 0) (19, 6, 2) (25, 8, 0) (33, 8, 0) (41, 2, 0) (43, 7, 1)),
            17 => octa_b_window!(17; q, mats, bt, kappa, out; (0, 8, 0) (8, 8, 0) (16, 1, 0) (17, 8, 0) (25, 8, 0) (33, 8, 0) (41, 1, 0) (42, 8, 0)),
            18 => octa_b_window!(18; q, mats, bt, kappa, out; (0, 8, 0) (8, 8, 0) (16, 1, 7) (17, 8, 0) (25, 8, 0) (33, 7, 0) (40, 2, 6) (42, 8, 0)),
            19 => octa_b_window!(19; q, mats, bt, kappa, out; (0, 8, 0) (8, 6, 0) (14, 3, 5) (17, 8, 0) (25, 8, 0) (33, 6, 0) (39, 3, 5) (42, 8, 0)),
            20 => octa_b_window!(20; q, mats, bt, kappa, out; (0, 8, 0) (8, 5, 0) (13, 4, 4) (17, 8, 0) (25, 8, 0) (33, 4, 0) (37, 5, 3) (42, 8, 0)),
            21 => octa_b_window!(21; q, mats, bt, kappa, out; (0, 8, 0) (8, 3, 0) (11, 6, 2) (17, 8, 0) (25, 8, 0) (33, 3, 0) (36, 6, 2) (42, 8, 0)),
            22 => octa_b_window!(22; q, mats, bt, kappa, out; (0, 8, 0) (8, 2, 0) (10, 7, 1) (17, 8, 0) (25, 8, 0) (33, 1, 0) (34, 8, 0) (42, 8, 0)),
            23 => octa_b_window!(23; q, mats, bt, kappa, out; (0, 8, 0) (8, 1, 7) (9, 8, 0) (17, 8, 0) (25, 8, 0) (33, 1, 7) (34, 8, 0) (42, 8, 0)),
            24 => octa_b_window!(24; q, mats, bt, kappa, out; (0, 7, 0) (7, 2, 6) (9, 8, 0) (17, 8, 0) (25, 6, 0) (31, 3, 5) (34, 8, 0) (42, 8, 0)),
            25 => octa_b_window!(25; q, mats, bt, kappa, out; (0, 5, 0) (5, 4, 4) (9, 8, 0) (17, 8, 0) (25, 5, 0) (30, 4, 4) (34, 8, 0) (42, 8, 0)),
            26 => octa_b_window!(26; q, mats, bt, kappa, out; (0, 4, 0) (4, 5, 3) (9, 8, 0) (17, 8, 0) (25, 3, 0) (28, 6, 2) (34, 8, 0) (42, 8, 0)),
            27 => octa_b_window!(27; q, mats, bt, kappa, out; (0, 2, 0) (2, 7, 1) (9, 8, 0) (17, 8, 0) (25, 2, 0) (27, 7, 1) (34, 8, 0) (42, 8, 0)),
            28 => octa_b_window!(28; q, mats, bt, kappa, out; (0, 1, 0) (1, 8, 0) (9, 8, 0) (17, 8, 0) (25, 1, 7) (26, 8, 0) (34, 8, 0) (42, 7, 0)),
            29 => octa_b_window!(29; q, mats, bt, kappa, out; (0, 2, 6) (2, 8, 0) (10, 8, 0) (18, 7, 0) (25, 0, 0) (25, 0, 0) (25, 0, 0) (25, 0, 0)),
            // SAFETY: callers pass stored windows only (2..=29).
            _ => core::hint::unreachable_unchecked(),
        }
    }
}

/// Round-two constants of B's structurally all-ones bytes, for matrix sets
/// built from `c * cols` (`cols[8j + bit]` = the fold image of bit `bit` of
/// row-group byte `j`): entry `8 * set + (w & 7)` holds, per row-group of
/// window `w = 8 * (set & 3) + (w & 7)`, `scale[set]` times the sum of the
/// images of the group's known-one bytes. Zero where nothing is known.
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
pub(crate) fn octa_r2_b_kappa_base(cols: &[F128; 64]) -> [[F128; 8]; 28] {
    use crate::zerocheck::octa_layout::B_KNOWN_ONES;
    let mut c = [[F128::ZERO; 8]; 28];
    for w in 2..30usize {
        for q in 0..64usize {
            if (B_KNOWN_ONES[w] >> q) & 1 == 1 {
                for bit in 0..8 {
                    c[w - 2][q / 8] = c[w - 2][q / 8] + cols[8 * (q % 8) + bit];
                }
            }
        }
    }
    c
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
#[inline]
pub(crate) fn octa_r2_b_kappa_fill_set(
    base: &[[F128; 8]; 28],
    set: usize,
    e: F128,
    dst: &mut [core::mem::MaybeUninit<[F128; 8]>; 8],
) {
    for wl in 0..8usize {
        let w = 8 * (set & 3) + wl;
        let mut row = [F128::ZERO; 8];
        if (2..30).contains(&w) {
            for g in 0..8 {
                let v = base[w - 2][g];
                if v != F128::ZERO {
                    row[g] = e * v;
                }
            }
        }
        dst[wl].write(row);
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "vpclmulqdq"
))]
pub(crate) fn octa_r2_b_kappa(cols: &[F128; 64], scale: &[F128]) -> Vec<[F128; 8]> {
    let base = octa_r2_b_kappa_base(cols);
    let n = scale.len();
    let mut out: Vec<core::mem::MaybeUninit<[F128; 8]>> = Vec::with_capacity(8 * n);
    unsafe { out.set_len(8 * n) };
    for (set, e) in scale.iter().enumerate() {
        let dst: &mut [core::mem::MaybeUninit<[F128; 8]>; 8] =
            (&mut out[8 * set..8 * set + 8]).try_into().unwrap();
        octa_r2_b_kappa_fill_set(&base, set, *e, dst);
    }
    unsafe { core::mem::transmute::<_, Vec<[F128; 8]>>(out) }
}

/// Octa-major form of [`round2_lookahead_chunk_baked_elide_r4_red_x86`] for
/// EIGHT incumbent chunks in lockstep (one per lane; octa `t` of the call is
/// compression `t` of every lane's chunk). The packed rows arrive as
/// octa-major window blocks, so each fold broadcasts straight from the stream
/// and its sixteen results per side are one F128 per compression: the
/// incumbent's products run unchanged with zmm lanes = compressions.
///
/// The incumbent's zmm lanes are (row-quad `h`, line parity `p`) of a 16-row
/// set with lane weights `lane[h + 2p]`, `lv4[p]` and `lv4_odd[h + 2p]`. In
/// production all three carry the same parity factor (`lane[h + 2] / lane[h]
/// == lv4[1] / lv4[0] == lv4_odd[3] / lv4_odd[1]`, the caller checks it), so
/// the odd window is folded with `bk.a_odd` (`a_mats` times that ratio) and
/// shares the even window's accumulators. The result is returned in the
/// incumbent's lane layout, already weighted by each lane's `eq_hi`:
/// `red[i]` lanes 0, 1 = row-quads 0, 1 and `red4[i]` lane 0, the rest zero,
/// so the incumbent's `r2_r4_finish` yields the same sums.
/// Windows 0, 1, 30, 31 are the canonical-elision windows and are not read.
///
/// # Safety
/// `a_blk` is readable for `lo_size / 128` octas of `A_OCTA_BYTES`, `b_blk`
/// for as many of `B_OCTA_BYTES` (`crate::zerocheck::octa_layout`);
/// `bk.b_mats` has `lo_size / 32` sets and `bk.b_kappa` eight entries per set.
#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")]
#[inline(never)]
unsafe fn round2_octa_blocks_r4_red_schoolbook(
    a_blk: *const u8,
    b_blk: *const u8,
    lo_size: usize,
    first_octa: usize,
    bk: &R2EqBake,
    eq_hi: &[F128; 8],
) -> ([core::arch::x86_64::__m512i; 8], [core::arch::x86_64::__m512i; 10]) {
    crate::realign_frame64!();
    use crate::field::gf2_128::x86_64::{f128x4_extract, ghash_mul_x4_split, ghash_shift64_x4};
    use core::arch::x86_64::*;
    debug_assert!(lo_size >= 128 && lo_size.is_multiple_of(128));
    debug_assert!(bk.b_mats.len() >= 4 * first_octa + lo_size / 32);
    assert_eq!(bk.a_odd.len(), 4, "octa-major round two needs the odd-window matrix sets");
    assert!(bk.b_kappa.len() >= 32 * first_octa + lo_size / 4, "octa-major round two needs the B constants");
    use crate::zerocheck::octa_layout::{A_OCTA_BYTES, B_OCTA_BYTES, B_WIN_OFF};
    unsafe {
        // [lane half][row-quad h][accumulator]: both windows of a 16-row set
        // land in the same accumulators (the odd one pre-scaled).
        let mut acc = [[[WideGhashX4::zero(); 8]; 2]; 2];
        let mut acc4 = [[WideGhashX4::zero(); 10]; 2];
        let a_even = bk.a_mats.as_ptr().cast::<u64>();
        let a_odd = bk.a_odd.as_ptr().cast::<u64>();
        let b_mats = bk.b_mats.as_ptr().add(4 * first_octa);
        let b_kappa = bk.b_kappa.as_ptr().add(32 * first_octa);
        let zero = _mm512_setzero_si512();
        // [window parity][row-group][lane half]
        let mut ra = [[[zero; 2]; 8]; 2];
        let mut rb = [[[zero; 2]; 8]; 2];
        for t in 0..lo_size / 128 {
            let ab = a_blk.add(t * A_OCTA_BYTES);
            let bb = b_blk.add(t * B_OCTA_BYTES);
            let mut w = 2usize;
            while w < 30 {
                // Two window pairs ahead, one block (eight lines) per fold: a
                // burst of misses larger than the line-fill buffers stalls.
                let ahead = if w + 4 >= 30 { A_OCTA_BYTES + (w + 4 - 28) * 512 } else { (w + 4) * 512 };
                // B's stored windows are tightly packed across octas: two pairs
                // ahead, seven lines per window.
                macro_rules! pf_b {
                    ($win:expr) => {{
                        let wf = $win + 4;
                        let off = if wf >= 30 { B_OCTA_BYTES + B_WIN_OFF[wf - 30] } else { B_WIN_OFF[wf - 2] };
                        for l in 0..7usize {
                            _mm_prefetch(bb.wrapping_add(off + 64 * l).cast::<i8>(), _MM_HINT_T0);
                        }
                    }};
                }
                macro_rules! pf_block {
                    ($base:expr, $o:expr) => {
                        for l in 0..8usize {
                            _mm_prefetch($base.wrapping_add($o + 64 * l).cast::<i8>(), _MM_HINT_T0);
                        }
                    };
                }
                let set = 128 * ((w >> 1) & 3);
                let bm = (*b_mats.add(4 * t + (w >> 3))).0.as_ptr();
                gfni_fold_octa_block_rows(ab.add(w * 512), a_even.add(set), &mut ra[0]);
                pf_block!(ab, ahead);
                gfni_fold_octa_block_rows(ab.add((w + 1) * 512), a_odd.add(set), &mut ra[1]);
                pf_block!(ab, ahead + 512);
                let kp = b_kappa.add(8 * (4 * t + (w >> 3)) + (w & 7));
                gfni_fold_octa_b_window_rows(bb.add(B_WIN_OFF[w - 2]), w, bm, kp.cast::<F128>(), &mut rb[0]);
                pf_b!(w);
                gfni_fold_octa_b_window_rows(bb.add(B_WIN_OFF[w - 1]), w + 1, bm, kp.add(1).cast::<F128>(), &mut rb[1]);
                pf_b!(w + 1);
                for ch in 0..2usize {
                    for h in 0..2usize {
                        let acc = &mut acc[ch][h];
                        let (a0w, a1w, a2w, a3w) =
                            (ra[0][4 * h][ch], ra[0][4 * h + 1][ch], ra[0][4 * h + 2][ch], ra[0][4 * h + 3][ch]);
                        let (b0, b1, b2, b3) =
                            (rb[0][4 * h][ch], rb[0][4 * h + 1][ch], rb[0][4 * h + 2][ch], rb[0][4 * h + 3][ch]);
                        let (c0w, c1w, c2w, c3w) =
                            (ra[1][4 * h][ch], ra[1][4 * h + 1][ch], ra[1][4 * h + 2][ch], ra[1][4 * h + 3][ch]);
                        let (d0, d1, d2, d3) =
                            (rb[1][4 * h][ch], rb[1][4 * h + 1][ch], rb[1][4 * h + 2][ch], rb[1][4 * h + 3][ch]);
                        acc[0].mul_acc2(a1w, b1, c1w, d1);
                        acc[1].mul_acc2(
                            _mm512_xor_si512(a0w, a1w),
                            _mm512_xor_si512(b0, b1),
                            _mm512_xor_si512(c0w, c1w),
                            _mm512_xor_si512(d0, d1),
                        );
                        acc[2].mul_acc2(a3w, b3, c3w, d3);
                        acc[3].mul_acc2(
                            _mm512_xor_si512(a2w, a3w),
                            _mm512_xor_si512(b2, b3),
                            _mm512_xor_si512(c2w, c3w),
                            _mm512_xor_si512(d2, d3),
                        );
                        acc[4].mul_acc2(a2w, b2, c2w, d2);
                        let e_aw = _mm512_xor_si512(a0w, a2w);
                        let e_b = _mm512_xor_si512(b0, b2);
                        let o_aw = _mm512_xor_si512(a1w, a3w);
                        let o_b = _mm512_xor_si512(b1, b3);
                        let e_cw = _mm512_xor_si512(c0w, c2w);
                        let e_d = _mm512_xor_si512(d0, d2);
                        let o_cw = _mm512_xor_si512(c1w, c3w);
                        let o_d = _mm512_xor_si512(d1, d3);
                        acc[5].mul_acc2(e_aw, e_b, e_cw, e_d);
                        acc[6].mul_acc2(o_aw, o_b, o_cw, o_d);
                        acc[7].mul_acc2(
                            _mm512_xor_si512(e_aw, o_aw),
                            _mm512_xor_si512(e_b, o_b),
                            _mm512_xor_si512(e_cw, o_cw),
                            _mm512_xor_si512(e_d, o_d),
                        );
                    }
                    // Round-four corners: X4 is the row-quad (h) of a window.
                    let acc4 = &mut acc4[ch];
                    acc4[0].mul_acc2(ra[0][4][ch], rb[0][4][ch], ra[1][4][ch], rb[1][4][ch]);
                    let q = |r: &[[[__m512i; 2]; 8]; 2], p: usize| -> [__m512i; 4] {
                        core::array::from_fn(|m| _mm512_xor_si512(r[p][m][ch], r[p][4 + m][ch]))
                    };
                    let (qa, qb, qc, qd) = (q(&ra, 0), q(&rb, 0), q(&ra, 1), q(&rb, 1));
                    let x = |u: __m512i, v: __m512i| _mm512_xor_si512(u, v);
                    acc4[1].mul_acc2(qa[0], qb[0], qc[0], qd[0]);
                    acc4[2].mul_acc2(qa[1], qb[1], qc[1], qd[1]);
                    acc4[4].mul_acc2(qa[2], qb[2], qc[2], qd[2]);
                    acc4[5].mul_acc2(qa[3], qb[3], qc[3], qd[3]);
                    let (ea, eb, ec, ed) = (x(qa[0], qa[1]), x(qb[0], qb[1]), x(qc[0], qc[1]), x(qd[0], qd[1]));
                    let (fa, fb, fc, fd) = (x(qa[2], qa[3]), x(qb[2], qb[3]), x(qc[2], qc[3]), x(qd[2], qd[3]));
                    acc4[3].mul_acc2(ea, eb, ec, ed);
                    acc4[6].mul_acc2(fa, fb, fc, fd);
                    acc4[7].mul_acc2(x(qa[0], qa[2]), x(qb[0], qb[2]), x(qc[0], qc[2]), x(qd[0], qd[2]));
                    acc4[8].mul_acc2(x(qa[1], qa[3]), x(qb[1], qb[3]), x(qc[1], qc[3]), x(qd[1], qd[3]));
                    acc4[9].mul_acc2(x(ea, fa), x(eb, fb), x(ec, fc), x(ed, fd));
                }
                w += 2;
            }
        }
        let wv = [f128x4_loadu(eq_hi.as_ptr()), f128x4_loadu(eq_hi.as_ptr().add(4))];
        let wv64 = [ghash_shift64_x4(wv[0]), ghash_shift64_x4(wv[1])];
        let lane_sum = |lo: WideGhashX4, hi: WideGhashX4| -> F128 {
            let v = _mm512_xor_si512(
                ghash_mul_x4_split(lo.reduce_lanes(), wv[0], wv64[0]),
                ghash_mul_x4_split(hi.reduce_lanes(), wv[1], wv64[1]),
            );
            let l = f128x4_extract(v);
            l[0] + l[1] + l[2] + l[3]
        };
        let red: [__m512i; 8] = core::array::from_fn(|i| {
            let lanes = [lane_sum(acc[0][0][i], acc[1][0][i]), lane_sum(acc[0][1][i], acc[1][1][i]), F128::ZERO, F128::ZERO];
            f128x4_loadu(lanes.as_ptr())
        });
        let red4: [__m512i; 10] = core::array::from_fn(|i| {
            let lanes = [lane_sum(acc4[0][i], acc4[1][i]), F128::ZERO, F128::ZERO, F128::ZERO];
            f128x4_loadu(lanes.as_ptr())
        });
        (red, red4)
    }
}

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
unsafe fn clmul_acc2_dual(
    acc: &mut [core::arch::x86_64::__m512i; 2],
    a: core::arch::x86_64::__m512i,
    b: core::arch::x86_64::__m512i,
    c: core::arch::x86_64::__m512i,
    d: core::arch::x86_64::__m512i,
) {
    use core::arch::x86_64::*;
    unsafe {
        let p0 = _mm512_clmulepi64_epi128::<0x00>(a, b);
        let q0 = _mm512_clmulepi64_epi128::<0x00>(c, d);
        acc[0] = _mm512_ternarylogic_epi64::<0x96>(acc[0], p0, q0);
        let p1 = _mm512_clmulepi64_epi128::<0x11>(a, b);
        let q1 = _mm512_clmulepi64_epi128::<0x11>(c, d);
        acc[1] = _mm512_ternarylogic_epi64::<0x96>(acc[1], p1, q1);
    }
}

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
unsafe fn r2_accum_quad_soa(
    acc_h: &mut [[core::arch::x86_64::__m512i; 2]; 8],
    a: [core::arch::x86_64::__m512i; 4],
    b: [core::arch::x86_64::__m512i; 4],
    c: [core::arch::x86_64::__m512i; 4],
    d: [core::arch::x86_64::__m512i; 4],
) {
    use core::arch::x86_64::*;
    unsafe {
        let x = |u: __m512i, v: __m512i| _mm512_xor_si512(u, v);
        clmul_acc2_dual(&mut acc_h[0], a[1], b[1], c[1], d[1]);
        clmul_acc2_dual(&mut acc_h[1], x(a[0], a[1]), x(b[0], b[1]), x(c[0], c[1]), x(d[0], d[1]));
        clmul_acc2_dual(&mut acc_h[2], a[3], b[3], c[3], d[3]);
        clmul_acc2_dual(&mut acc_h[3], x(a[2], a[3]), x(b[2], b[3]), x(c[2], c[3]), x(d[2], d[3]));
        clmul_acc2_dual(&mut acc_h[4], a[2], b[2], c[2], d[2]);
        let (e_a, e_b, o_a, o_b) = (x(a[0], a[2]), x(b[0], b[2]), x(a[1], a[3]), x(b[1], b[3]));
        let (e_c, e_d, o_c, o_d) = (x(c[0], c[2]), x(d[0], d[2]), x(c[1], c[3]), x(d[1], d[3]));
        clmul_acc2_dual(&mut acc_h[5], e_a, e_b, e_c, e_d);
        clmul_acc2_dual(&mut acc_h[6], o_a, o_b, o_c, o_d);
        clmul_acc2_dual(&mut acc_h[7], x(e_a, o_a), x(e_b, o_b), x(e_c, o_c), x(e_d, o_d));
    }
}

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
unsafe fn r2_accum_soa_plane(
    ra: &[[core::arch::x86_64::__m512i; 8]; 2],
    rb: &[[core::arch::x86_64::__m512i; 8]; 2],
    acc: &mut [[[core::arch::x86_64::__m512i; 2]; 8]; 2],
    acc4: &mut [[core::arch::x86_64::__m512i; 2]; 10],
) {
    use core::arch::x86_64::*;
    unsafe {
        let x = |u: __m512i, v: __m512i| _mm512_xor_si512(u, v);
        let a0: [__m512i; 4] = [ra[0][0], ra[0][1], ra[0][2], ra[0][3]];
        let b0: [__m512i; 4] = [rb[0][0], rb[0][1], rb[0][2], rb[0][3]];
        let c0: [__m512i; 4] = [ra[1][0], ra[1][1], ra[1][2], ra[1][3]];
        let d0: [__m512i; 4] = [rb[1][0], rb[1][1], rb[1][2], rb[1][3]];
        r2_accum_quad_soa(&mut acc[0], a0, b0, c0, d0);
        let a1: [__m512i; 4] = [ra[0][4], ra[0][5], ra[0][6], ra[0][7]];
        let b1: [__m512i; 4] = [rb[0][4], rb[0][5], rb[0][6], rb[0][7]];
        let c1: [__m512i; 4] = [ra[1][4], ra[1][5], ra[1][6], ra[1][7]];
        let d1: [__m512i; 4] = [rb[1][4], rb[1][5], rb[1][6], rb[1][7]];
        clmul_acc2_dual(&mut acc4[0], a1[0], b1[0], c1[0], d1[0]);
        r2_accum_quad_soa(&mut acc[1], a1, b1, c1, d1);
        let qa: [__m512i; 4] = core::array::from_fn(|m| x(ra[0][m], a1[m]));
        let qb: [__m512i; 4] = core::array::from_fn(|m| x(rb[0][m], b1[m]));
        let qc: [__m512i; 4] = core::array::from_fn(|m| x(ra[1][m], c1[m]));
        let qd: [__m512i; 4] = core::array::from_fn(|m| x(rb[1][m], d1[m]));
        clmul_acc2_dual(&mut acc4[1], qa[0], qb[0], qc[0], qd[0]);
        clmul_acc2_dual(&mut acc4[2], qa[1], qb[1], qc[1], qd[1]);
        clmul_acc2_dual(&mut acc4[4], qa[2], qb[2], qc[2], qd[2]);
        clmul_acc2_dual(&mut acc4[5], qa[3], qb[3], qc[3], qd[3]);
        let (ea, eb, ec, ed) = (x(qa[0], qa[1]), x(qb[0], qb[1]), x(qc[0], qc[1]), x(qd[0], qd[1]));
        let (fa, fb, fc, fd) = (x(qa[2], qa[3]), x(qb[2], qb[3]), x(qc[2], qc[3]), x(qd[2], qd[3]));
        clmul_acc2_dual(&mut acc4[3], ea, eb, ec, ed);
        clmul_acc2_dual(&mut acc4[6], fa, fb, fc, fd);
        clmul_acc2_dual(&mut acc4[7], x(qa[0], qa[2]), x(qb[0], qb[2]), x(qc[0], qc[2]), x(qd[0], qd[2]));
        clmul_acc2_dual(&mut acc4[8], x(qa[1], qa[3]), x(qb[1], qb[3]), x(qc[1], qc[3]), x(qd[1], qd[3]));
        clmul_acc2_dual(&mut acc4[9], x(ea, fa), x(eb, fb), x(ec, fc), x(ed, fd));
    }
}

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct R2PairBuf {
    ra_lo: [[core::arch::x86_64::__m512i; 8]; 2],
    ra_hi: [[core::arch::x86_64::__m512i; 8]; 2],
    rb_lo: [[core::arch::x86_64::__m512i; 8]; 2],
    rb_hi: [[core::arch::x86_64::__m512i; 8]; 2],
}

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
unsafe fn gfni_fold_octa_block_rows_soa_lohi(
    block: *const u8,
    mats: *const u64,
    bt: core::arch::x86_64::__m512i,
    out_lo: &mut [core::arch::x86_64::__m512i; 8],
    out_hi: &mut [core::arch::x86_64::__m512i; 8],
) {
    use core::arch::x86_64::*;
    unsafe {
        let m_lo: [__m512i; 8] =
            core::array::from_fn(|j| _mm512_loadu_si512(mats.add(16 * j).cast::<__m512i>()));
        let m_hi: [__m512i; 8] =
            core::array::from_fn(|j| _mm512_loadu_si512(mats.add(16 * j + 8).cast::<__m512i>()));
        let q = block.cast::<u64>();
        for g in 0..8usize {
            let b: [__m512i; 8] =
                core::array::from_fn(|j| _mm512_set1_epi64(q.add(8 * g + j).read_unaligned() as i64));
            let fold = |ms: &[__m512i; 8]| {
                let aff = |j: usize| _mm512_gf2p8affine_epi64_epi8::<0>(b[j], ms[j]);
                let v1 = _mm512_ternarylogic_epi64::<0x96>(aff(0), aff(1), aff(2));
                let v2 = _mm512_ternarylogic_epi64::<0x96>(aff(3), aff(4), aff(5));
                let v3 = _mm512_ternarylogic_epi64::<0x96>(aff(6), aff(7), v1);
                _mm512_permutexvar_epi8(bt, _mm512_xor_si512(v2, v3))
            };
            out_lo[g] = fold(&m_lo);
            out_hi[g] = fold(&m_hi);
        }
    }
}

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
unsafe fn gfni_fold_octa_b_window_rows_soa_v2(
    win: *const u8,
    w: usize,
    mats: *const u64,
    kappa: *const F128,
    bt: core::arch::x86_64::__m512i,
    out_lo: *mut core::arch::x86_64::__m512i,
    out_hi: *mut core::arch::x86_64::__m512i,
) {
    debug_assert!((2..30).contains(&w));
    unsafe {
        core::arch::asm!(
            "call {kernel}",
            kernel = sym flock_r2_octa_b_window_soa,
            inout("rdi") win => _,
            inout("rsi") (w - 2) => _,
            in("rdx") mats,
            inout("rcx") kappa => _,
            inout("r8") out_lo => _,
            inout("r9") out_hi => _,
            out("rax") _,
            in("zmm16") bt,
            out("zmm0") _, out("zmm1") _, out("zmm2") _, out("zmm3") _,
            out("zmm4") _, out("zmm5") _, out("zmm6") _, out("zmm7") _,
            out("zmm8") _, out("zmm9") _, out("zmm10") _, out("zmm11") _,
            out("zmm12") _, out("zmm13") _, out("zmm14") _, out("zmm15") _,
            out("zmm17") _, out("zmm18") _, out("zmm19") _, out("zmm20") _,
            out("zmm21") _, out("zmm22") _, out("zmm23") _, out("zmm24") _,
            out("zmm25") _, out("zmm26") _, out("zmm27") _, out("zmm28") _,
            out("zmm29") _, out("zmm30") _, out("zmm31") _,
        );
    }
}

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
unsafe fn gfni_fold_octa_b_pair2_rows_soa_v2(
    win: *const u8,
    w: usize,
    mats: *const u64,
    kappa: *const F128,
    bt: core::arch::x86_64::__m512i,
    out_lo: *mut core::arch::x86_64::__m512i,
    out_hi: *mut core::arch::x86_64::__m512i,
) {
    debug_assert!((2..30).contains(&w) && (w & 1) == 0);
    unsafe {
        core::arch::asm!(
            "call {kernel}",
            kernel = sym flock_r2_octa_b_pair2_soa,
            inout("rdi") win => _,
            inout("rsi") ((w - 2) >> 1) => _,
            in("rdx") mats,
            inout("rcx") kappa => _,
            inout("r8") out_lo => _,
            inout("r9") out_hi => _,
            out("rax") _,
            in("zmm16") bt,
            out("zmm0") _, out("zmm1") _, out("zmm2") _, out("zmm3") _,
            out("zmm4") _, out("zmm5") _, out("zmm6") _, out("zmm7") _,
            out("zmm8") _, out("zmm9") _, out("zmm10") _, out("zmm11") _,
            out("zmm12") _, out("zmm13") _, out("zmm14") _, out("zmm15") _,
            out("zmm17") _, out("zmm18") _, out("zmm19") _, out("zmm20") _,
            out("zmm21") _, out("zmm22") _, out("zmm23") _, out("zmm24") _,
            out("zmm25") _, out("zmm26") _, out("zmm27") _, out("zmm28") _,
            out("zmm29") _, out("zmm30") _, out("zmm31") _,
        );
    }
}

/// Slice O16 (`R2_B_PAIR_SOA`): fused `comp = 2` (`mm = lo ^ hi`) accumulation
/// for `h = 0`, `h = 1`, and `acc4` in one pass with `vpternlogq 0x96` eliding
/// explicit `mm[0]` XOR + store + reload (-4 XORs, -4 stores, -4 reloads/pair).
#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
unsafe fn r2_accum_soa_plane_mm_fused(
    buf: &mut R2PairBuf,
    acc: &mut [[[core::arch::x86_64::__m512i; 2]; 8]; 2],
    acc4: &mut [[core::arch::x86_64::__m512i; 2]; 10],
) {
    use core::arch::x86_64::*;
    unsafe {
        let x = |u: __m512i, v: __m512i| _mm512_xor_si512(u, v);
        let t3 = |u: __m512i, v: __m512i, w: __m512i| _mm512_ternarylogic_epi64::<0x96>(u, v, w);
        // Compute mm[1..4] and save into now-dead lo[1..4]; keep lo[0]/hi[0] intact for 3-way ternlog.
        let a1_3: [__m512i; 3] = core::array::from_fn(|k| {
            let v = x(buf.ra_lo[0][k + 1], buf.ra_hi[0][k + 1]);
            buf.ra_lo[0][k + 1] = v;
            v
        });
        let b1_3: [__m512i; 3] = core::array::from_fn(|k| {
            let v = x(buf.rb_lo[0][k + 1], buf.rb_hi[0][k + 1]);
            buf.rb_lo[0][k + 1] = v;
            v
        });
        let c1_3: [__m512i; 3] = core::array::from_fn(|k| {
            let v = x(buf.ra_lo[1][k + 1], buf.ra_hi[1][k + 1]);
            buf.ra_lo[1][k + 1] = v;
            v
        });
        let d1_3: [__m512i; 3] = core::array::from_fn(|k| {
            let v = x(buf.rb_lo[1][k + 1], buf.rb_hi[1][k + 1]);
            buf.rb_lo[1][k + 1] = v;
            v
        });
        let (al0, ah0) = (buf.ra_lo[0][0], buf.ra_hi[0][0]);
        let (bl0, bh0) = (buf.rb_lo[0][0], buf.rb_hi[0][0]);
        let (cl0, ch0) = (buf.ra_lo[1][0], buf.ra_hi[1][0]);
        let (dl0, dh0) = (buf.rb_lo[1][0], buf.rb_hi[1][0]);
        clmul_acc2_dual(&mut acc[0][0], a1_3[0], b1_3[0], c1_3[0], d1_3[0]);
        clmul_acc2_dual(
            &mut acc[0][1],
            t3(al0, ah0, a1_3[0]),
            t3(bl0, bh0, b1_3[0]),
            t3(cl0, ch0, c1_3[0]),
            t3(dl0, dh0, d1_3[0]),
        );
        clmul_acc2_dual(&mut acc[0][2], a1_3[2], b1_3[2], c1_3[2], d1_3[2]);
        clmul_acc2_dual(
            &mut acc[0][3],
            x(a1_3[1], a1_3[2]),
            x(b1_3[1], b1_3[2]),
            x(c1_3[1], c1_3[2]),
            x(d1_3[1], d1_3[2]),
        );
        clmul_acc2_dual(&mut acc[0][4], a1_3[1], b1_3[1], c1_3[1], d1_3[1]);
        let (e_a, e_b) = (t3(al0, ah0, a1_3[1]), t3(bl0, bh0, b1_3[1]));
        let (o_a, o_b) = (x(a1_3[0], a1_3[2]), x(b1_3[0], b1_3[2]));
        let (e_c, e_d) = (t3(cl0, ch0, c1_3[1]), t3(dl0, dh0, d1_3[1]));
        let (o_c, o_d) = (x(c1_3[0], c1_3[2]), x(d1_3[0], d1_3[2]));
        clmul_acc2_dual(&mut acc[0][5], e_a, e_b, e_c, e_d);
        clmul_acc2_dual(&mut acc[0][6], o_a, o_b, o_c, o_d);
        clmul_acc2_dual(&mut acc[0][7], x(e_a, o_a), x(e_b, o_b), x(e_c, o_c), x(e_d, o_d));

        let a1: [__m512i; 4] = core::array::from_fn(|m| x(buf.ra_lo[0][4 + m], buf.ra_hi[0][4 + m]));
        let b1: [__m512i; 4] = core::array::from_fn(|m| x(buf.rb_lo[0][4 + m], buf.rb_hi[0][4 + m]));
        let c1: [__m512i; 4] = core::array::from_fn(|m| x(buf.ra_lo[1][4 + m], buf.ra_hi[1][4 + m]));
        let d1: [__m512i; 4] = core::array::from_fn(|m| x(buf.rb_lo[1][4 + m], buf.rb_hi[1][4 + m]));
        clmul_acc2_dual(&mut acc4[0], a1[0], b1[0], c1[0], d1[0]);
        r2_accum_quad_soa(&mut acc[1], a1, b1, c1, d1);

        let qa: [__m512i; 4] = [
            t3(buf.ra_lo[0][0], buf.ra_hi[0][0], a1[0]),
            x(buf.ra_lo[0][1], a1[1]),
            x(buf.ra_lo[0][2], a1[2]),
            x(buf.ra_lo[0][3], a1[3]),
        ];
        let qb: [__m512i; 4] = [
            t3(buf.rb_lo[0][0], buf.rb_hi[0][0], b1[0]),
            x(buf.rb_lo[0][1], b1[1]),
            x(buf.rb_lo[0][2], b1[2]),
            x(buf.rb_lo[0][3], b1[3]),
        ];
        let qc: [__m512i; 4] = [
            t3(buf.ra_lo[1][0], buf.ra_hi[1][0], c1[0]),
            x(buf.ra_lo[1][1], c1[1]),
            x(buf.ra_lo[1][2], c1[2]),
            x(buf.ra_lo[1][3], c1[3]),
        ];
        let qd: [__m512i; 4] = [
            t3(buf.rb_lo[1][0], buf.rb_hi[1][0], d1[0]),
            x(buf.rb_lo[1][1], d1[1]),
            x(buf.rb_lo[1][2], d1[2]),
            x(buf.rb_lo[1][3], d1[3]),
        ];
        clmul_acc2_dual(&mut acc4[1], qa[0], qb[0], qc[0], qd[0]);
        clmul_acc2_dual(&mut acc4[2], qa[1], qb[1], qc[1], qd[1]);
        clmul_acc2_dual(&mut acc4[4], qa[2], qb[2], qc[2], qd[2]);
        clmul_acc2_dual(&mut acc4[5], qa[3], qb[3], qc[3], qd[3]);
        let (ea, eb, ec, ed) = (x(qa[0], qa[1]), x(qb[0], qb[1]), x(qc[0], qc[1]), x(qd[0], qd[1]));
        let (fa, fb, fc, fd) = (x(qa[2], qa[3]), x(qb[2], qb[3]), x(qc[2], qc[3]), x(qd[2], qd[3]));
        clmul_acc2_dual(&mut acc4[3], ea, eb, ec, ed);
        clmul_acc2_dual(&mut acc4[6], fa, fb, fc, fd);
        clmul_acc2_dual(&mut acc4[7], x(qa[0], qa[2]), x(qb[0], qb[2]), x(qc[0], qc[2]), x(qd[0], qd[2]));
        clmul_acc2_dual(&mut acc4[8], x(qa[1], qa[3]), x(qb[1], qb[3]), x(qc[1], qc[3]), x(qd[1], qd[3]));
        clmul_acc2_dual(&mut acc4[9], x(ea, fa), x(eb, fb), x(ec, fc), x(ed, fd));
    }
}

/// Computes `comp = 2` (`mm = lo ^ hi`) for row-quad `h = 0`, saving `mm[0..4]`
/// into the now-dead `lo[0..4]` slots so `r2_accum_soa_plane_mm_h1_acc4` can
/// reuse them for `acc4` with a single load and zero extra XORs.
#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
unsafe fn r2_accum_soa_plane_mm_h0(
    buf: &mut R2PairBuf,
    acc_h0: &mut [[core::arch::x86_64::__m512i; 2]; 8],
) {
    use core::arch::x86_64::*;
    unsafe {
        let a0: [__m512i; 4] = core::array::from_fn(|m| {
            let v = _mm512_xor_si512(buf.ra_lo[0][m], buf.ra_hi[0][m]);
            buf.ra_lo[0][m] = v;
            v
        });
        let b0: [__m512i; 4] = core::array::from_fn(|m| {
            let v = _mm512_xor_si512(buf.rb_lo[0][m], buf.rb_hi[0][m]);
            buf.rb_lo[0][m] = v;
            v
        });
        let c0: [__m512i; 4] = core::array::from_fn(|m| {
            let v = _mm512_xor_si512(buf.ra_lo[1][m], buf.ra_hi[1][m]);
            buf.ra_lo[1][m] = v;
            v
        });
        let d0: [__m512i; 4] = core::array::from_fn(|m| {
            let v = _mm512_xor_si512(buf.rb_lo[1][m], buf.rb_hi[1][m]);
            buf.rb_lo[1][m] = v;
            v
        });
        r2_accum_quad_soa(acc_h0, a0, b0, c0, d0);
    }
}

/// Completes `comp = 2` (`mm`) for row-quad `h = 1` and `acc4`, reading
/// `mm[0..4]` from `buf.ra_lo`/`buf.rb_lo` (saved by `r2_accum_soa_plane_mm_h0`).
#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
unsafe fn r2_accum_soa_plane_mm_h1_acc4(
    buf: &R2PairBuf,
    acc_h1: &mut [[core::arch::x86_64::__m512i; 2]; 8],
    acc4: &mut [[core::arch::x86_64::__m512i; 2]; 10],
) {
    use core::arch::x86_64::*;
    unsafe {
        let x = |u: __m512i, v: __m512i| _mm512_xor_si512(u, v);
        let a1: [__m512i; 4] = core::array::from_fn(|m| x(buf.ra_lo[0][4 + m], buf.ra_hi[0][4 + m]));
        let b1: [__m512i; 4] = core::array::from_fn(|m| x(buf.rb_lo[0][4 + m], buf.rb_hi[0][4 + m]));
        let c1: [__m512i; 4] = core::array::from_fn(|m| x(buf.ra_lo[1][4 + m], buf.ra_hi[1][4 + m]));
        let d1: [__m512i; 4] = core::array::from_fn(|m| x(buf.rb_lo[1][4 + m], buf.rb_hi[1][4 + m]));
        clmul_acc2_dual(&mut acc4[0], a1[0], b1[0], c1[0], d1[0]);
        r2_accum_quad_soa(acc_h1, a1, b1, c1, d1);
        let qa: [__m512i; 4] = core::array::from_fn(|m| x(buf.ra_lo[0][m], a1[m]));
        let qb: [__m512i; 4] = core::array::from_fn(|m| x(buf.rb_lo[0][m], b1[m]));
        let qc: [__m512i; 4] = core::array::from_fn(|m| x(buf.ra_lo[1][m], c1[m]));
        let qd: [__m512i; 4] = core::array::from_fn(|m| x(buf.rb_lo[1][m], d1[m]));
        clmul_acc2_dual(&mut acc4[1], qa[0], qb[0], qc[0], qd[0]);
        clmul_acc2_dual(&mut acc4[2], qa[1], qb[1], qc[1], qd[1]);
        clmul_acc2_dual(&mut acc4[4], qa[2], qb[2], qc[2], qd[2]);
        clmul_acc2_dual(&mut acc4[5], qa[3], qb[3], qc[3], qd[3]);
        let (ea, eb, ec, ed) = (x(qa[0], qa[1]), x(qb[0], qb[1]), x(qc[0], qc[1]), x(qd[0], qd[1]));
        let (fa, fb, fc, fd) = (x(qa[2], qa[3]), x(qb[2], qb[3]), x(qc[2], qc[3]), x(qd[2], qd[3]));
        clmul_acc2_dual(&mut acc4[3], ea, eb, ec, ed);
        clmul_acc2_dual(&mut acc4[6], fa, fb, fc, fd);
        clmul_acc2_dual(&mut acc4[7], x(qa[0], qa[2]), x(qb[0], qb[2]), x(qc[0], qc[2]), x(qd[0], qd[2]));
        clmul_acc2_dual(&mut acc4[8], x(qa[1], qa[3]), x(qb[1], qb[3]), x(qc[1], qc[3]), x(qd[1], qd[3]));
        clmul_acc2_dual(&mut acc4[9], x(ea, fa), x(eb, fb), x(ec, fc), x(ed, fd));
    }
}

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
#[allow(clippy::too_many_arguments)]
unsafe fn r2_kara_v2_pipe_step<const B_PAIR: bool>(
    cur: &mut R2PairBuf,
    nxt: &mut R2PairBuf,
    ab_nxt: *const u8,
    bb_nxt: *const u8,
    t_nxt: usize,
    w_nxt: usize,
    a_even: *const u64,
    a_odd: *const u64,
    b_mats: *const R2FoldMats,
    b_kappa: *const [F128; 8],
    bt: core::arch::x86_64::__m512i,
    acc: &mut [[[[core::arch::x86_64::__m512i; 2]; 8]; 2]; 3],
    acc4: &mut [[[core::arch::x86_64::__m512i; 2]; 10]; 3],
) {
    use crate::zerocheck::octa_layout::{A_OCTA_BYTES, B_OCTA_BYTES, B_WIN_OFF};
    use core::arch::x86_64::*;
    unsafe {
        let ahead = if w_nxt + 4 >= 30 { A_OCTA_BYTES + (w_nxt + 4 - 28) * 512 } else { (w_nxt + 4) * 512 };
        let set = 128 * ((w_nxt >> 1) & 3);
        let bm_idx = 4 * t_nxt + (w_nxt >> 3);
        let bm = (*b_mats.add(bm_idx)).0.as_ptr();
        let kp = b_kappa.add(8 * bm_idx + (w_nxt & 7));
        macro_rules! pf_b {
            ($win:expr) => {{
                let wf = $win + 4;
                let off = if wf >= 30 {
                    B_OCTA_BYTES + *B_WIN_OFF.get_unchecked(wf - 30)
                } else {
                    *B_WIN_OFF.get_unchecked(wf - 2)
                };
                let lines = if wf == 29 { 4usize } else { 7usize };
                for l in 0..lines {
                    _mm_prefetch(bb_nxt.wrapping_add(off + 64 * l).cast::<i8>(), _MM_HINT_T0);
                }
            }};
        }

        // Stage 1: A(w_nxt) fold (128 p0 GFNI) <-> comp=0 lo accum (104 p5 clmul)
        gfni_fold_octa_block_rows_soa_lohi(ab_nxt.add(w_nxt * 512), a_even.add(set), bt, &mut nxt.ra_lo[0], &mut nxt.ra_hi[0]);
        for l in 0..8usize {
            _mm_prefetch(ab_nxt.wrapping_add(ahead + 64 * l).cast::<i8>(), _MM_HINT_T0);
        }
        r2_accum_soa_plane(&cur.ra_lo, &cur.rb_lo, &mut acc[0], &mut acc4[0]);

        // Stage 2: A(w_nxt+1) fold (128 p0 GFNI) <-> comp=1 hi accum (104 p5 clmul)
        gfni_fold_octa_block_rows_soa_lohi(ab_nxt.add((w_nxt + 1) * 512), a_odd.add(set), bt, &mut nxt.ra_lo[1], &mut nxt.ra_hi[1]);
        for l in 0..8usize {
            _mm_prefetch(ab_nxt.wrapping_add(ahead + 512 + 64 * l).cast::<i8>(), _MM_HINT_T0);
        }
        r2_accum_soa_plane(&cur.ra_hi, &cur.rb_hi, &mut acc[1], &mut acc4[1]);

        if B_PAIR {
            // Stage 3 (Slice O16): pair-fused B(w_nxt, w_nxt+1) (1x bm load, 14-way jump)
            // <-> fused comp=2 mm accum (104 p5 clmul, -4 XOR/-4 store/-4 reload via ternlog).
            gfni_fold_octa_b_pair2_rows_soa_v2(
                bb_nxt.add(*B_WIN_OFF.get_unchecked(w_nxt - 2)),
                w_nxt,
                bm,
                kp.cast::<F128>(),
                bt,
                nxt.rb_lo[0].as_mut_ptr(),
                nxt.rb_hi[0].as_mut_ptr(),
            );
            pf_b!(w_nxt);
            pf_b!(w_nxt + 1);
            r2_accum_soa_plane_mm_fused(cur, &mut acc[2], &mut acc4[2]);
        } else {
            // Stage 3: B(w_nxt) fold (~97 p0 GFNI, 0 vzeroupper, 4.5 KiB DSB) <-> comp=2 mm h=0 accum (32 p5 clmul)
            gfni_fold_octa_b_window_rows_soa_v2(
                bb_nxt.add(*B_WIN_OFF.get_unchecked(w_nxt - 2)),
                w_nxt,
                bm,
                kp.cast::<F128>(),
                bt,
                nxt.rb_lo[0].as_mut_ptr(),
                nxt.rb_hi[0].as_mut_ptr(),
            );
            pf_b!(w_nxt);
            r2_accum_soa_plane_mm_h0(cur, &mut acc[2][0]);

            // Stage 4: B(w_nxt+1) fold (~97 p0 GFNI) <-> comp=2 mm h=1+acc4 accum (72 p5 clmul)
            gfni_fold_octa_b_window_rows_soa_v2(
                bb_nxt.add(*B_WIN_OFF.get_unchecked(w_nxt - 1)),
                w_nxt + 1,
                bm,
                kp.add(1).cast::<F128>(),
                bt,
                nxt.rb_lo[1].as_mut_ptr(),
                nxt.rb_hi[1].as_mut_ptr(),
            );
            pf_b!(w_nxt + 1);
            r2_accum_soa_plane_mm_h1_acc4(cur, &mut acc[2][1], &mut acc4[2]);
        }
    }
}

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")]
#[inline(never)]
unsafe fn round2_octa_blocks_r4_red_kara_v2_impl<const B_PAIR: bool>(
    a_blk: *const u8,
    b_blk: *const u8,
    lo_size: usize,
    first_octa: usize,
    bk: &R2EqBake,
    eq_hi: &[F128; 8],
) -> ([core::arch::x86_64::__m512i; 8], [core::arch::x86_64::__m512i; 10]) {
    crate::realign_frame64!();
    use crate::field::gf2_128::x86_64::{KaraGhashX4, f128x4_extract, ghash_mul_x4_split, ghash_shift64_x4};
    use crate::zerocheck::octa_layout::{A_OCTA_BYTES, B_OCTA_BYTES, B_WIN_OFF};
    use core::arch::x86_64::*;
    debug_assert!(lo_size >= 128 && lo_size.is_multiple_of(128));
    debug_assert!(bk.b_mats.len() >= 4 * first_octa + lo_size / 32);
    assert_eq!(bk.a_odd.len(), 4, "octa-major round two needs the odd-window matrix sets");
    assert!(bk.b_kappa.len() >= 32 * first_octa + lo_size / 4, "octa-major round two needs the B constants");
    unsafe {
        let zero = _mm512_setzero_si512();
        let mut acc = [[[[zero; 2]; 8]; 2]; 3];
        let mut acc4 = [[[zero; 2]; 10]; 3];
        let a_even = bk.a_mats.as_ptr().cast::<u64>();
        let a_odd = bk.a_odd.as_ptr().cast::<u64>();
        let b_mats = bk.b_mats.as_ptr().add(4 * first_octa);
        let b_kappa = bk.b_kappa.as_ptr().add(32 * first_octa);
        let n_octas = lo_size / 128;
        if n_octas > 0 {
            let bt = _mm512_loadu_si512(OCTA_PLANE_OUT.as_ptr().cast::<__m512i>());
            let mut bufs = [R2PairBuf {
                ra_lo: [[zero; 8]; 2],
                ra_hi: [[zero; 8]; 2],
                rb_lo: [[zero; 8]; 2],
                rb_hi: [[zero; 8]; 2],
            }; 2];
            let (b0, b1) = bufs.split_at_mut(1);
            let mut cur: &mut R2PairBuf = &mut b0[0];
            let mut nxt: &mut R2PairBuf = &mut b1[0];
            // Prologue: fold (t = 0, w = 2..3) into `cur`.
            {
                let bm0 = (*b_mats).0.as_ptr();
                let kp0 = b_kappa.add(2);
                gfni_fold_octa_block_rows_soa_lohi(a_blk.add(2 * 512), a_even.add(128), bt, &mut cur.ra_lo[0], &mut cur.ra_hi[0]);
                for l in 0..8usize {
                    _mm_prefetch(a_blk.wrapping_add(6 * 512 + 64 * l).cast::<i8>(), _MM_HINT_T0);
                }
                gfni_fold_octa_block_rows_soa_lohi(a_blk.add(3 * 512), a_odd.add(128), bt, &mut cur.ra_lo[1], &mut cur.ra_hi[1]);
                for l in 0..8usize {
                    _mm_prefetch(a_blk.wrapping_add(7 * 512 + 64 * l).cast::<i8>(), _MM_HINT_T0);
                }
                if B_PAIR {
                    gfni_fold_octa_b_pair2_rows_soa_v2(
                        b_blk,
                        2,
                        bm0,
                        kp0.cast::<F128>(),
                        bt,
                        cur.rb_lo[0].as_mut_ptr(),
                        cur.rb_hi[0].as_mut_ptr(),
                    );
                } else {
                    gfni_fold_octa_b_window_rows_soa_v2(
                        b_blk,
                        2,
                        bm0,
                        kp0.cast::<F128>(),
                        bt,
                        cur.rb_lo[0].as_mut_ptr(),
                        cur.rb_hi[0].as_mut_ptr(),
                    );
                    gfni_fold_octa_b_window_rows_soa_v2(
                        b_blk.add(B_WIN_OFF[1]),
                        3,
                        bm0,
                        kp0.add(1).cast::<F128>(),
                        bt,
                        cur.rb_lo[1].as_mut_ptr(),
                        cur.rb_hi[1].as_mut_ptr(),
                    );
                }
                for l in 0..7usize {
                    _mm_prefetch(b_blk.wrapping_add(B_WIN_OFF[4] + 64 * l).cast::<i8>(), _MM_HINT_T0);
                    _mm_prefetch(b_blk.wrapping_add(B_WIN_OFF[5] + 64 * l).cast::<i8>(), _MM_HINT_T0);
                }
            }
            let mut t_nxt = 0usize;
            let mut w_nxt = 4usize;
            let mut ab = a_blk;
            let mut bb = b_blk;
            loop {
                r2_kara_v2_pipe_step::<B_PAIR>(
                    cur, nxt, ab, bb, t_nxt, w_nxt, a_even, a_odd, b_mats, b_kappa, bt, &mut acc, &mut acc4,
                );
                core::mem::swap(&mut cur, &mut nxt);
                w_nxt += 2;
                if w_nxt == 30 {
                    t_nxt += 1;
                    if t_nxt == n_octas {
                        break;
                    }
                    w_nxt = 2;
                    ab = ab.add(A_OCTA_BYTES);
                    bb = bb.add(B_OCTA_BYTES);
                }
            }
            // Epilogue: accumulate the final pair (n_octas - 1, w = 28..29).
            r2_accum_soa_plane(&cur.ra_lo, &cur.rb_lo, &mut acc[0], &mut acc4[0]);
            r2_accum_soa_plane(&cur.ra_hi, &cur.rb_hi, &mut acc[1], &mut acc4[1]);
            if B_PAIR {
                r2_accum_soa_plane_mm_fused(cur, &mut acc[2], &mut acc4[2]);
            } else {
                r2_accum_soa_plane_mm_h0(cur, &mut acc[2][0]);
                r2_accum_soa_plane_mm_h1_acc4(cur, &mut acc[2][1], &mut acc4[2]);
            }
        }
        let wv = [f128x4_loadu(eq_hi.as_ptr()), f128x4_loadu(eq_hi.as_ptr().add(4))];
        let wv64 = [ghash_shift64_x4(wv[0]), ghash_shift64_x4(wv[1])];
        let lane_sum = |lo: KaraGhashX4, hi: KaraGhashX4| -> F128 {
            let v = _mm512_xor_si512(
                ghash_mul_x4_split(lo.reduce_lanes(), wv[0], wv64[0]),
                ghash_mul_x4_split(hi.reduce_lanes(), wv[1], wv64[1]),
            );
            let l = f128x4_extract(v);
            l[0] + l[1] + l[2] + l[3]
        };
        let red: [__m512i; 8] = core::array::from_fn(|i| {
            let k = |h: usize, ch: usize| KaraGhashX4::from_limbs(acc[0][h][i][ch], acc[1][h][i][ch], acc[2][h][i][ch]);
            let lanes = [lane_sum(k(0, 0), k(0, 1)), lane_sum(k(1, 0), k(1, 1)), F128::ZERO, F128::ZERO];
            f128x4_loadu(lanes.as_ptr())
        });
        let red4: [__m512i; 10] = core::array::from_fn(|i| {
            let k = |ch: usize| KaraGhashX4::from_limbs(acc4[0][i][ch], acc4[1][i][ch], acc4[2][i][ch]);
            let lanes = [lane_sum(k(0), k(1)), F128::ZERO, F128::ZERO, F128::ZERO];
            f128x4_loadu(lanes.as_ptr())
        });
        (red, red4)
    }
}

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct R2PlaneAcc {
    h: [[[core::arch::x86_64::__m512i; 2]; 8]; 2],
    a4: [[core::arch::x86_64::__m512i; 2]; 10],
}

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
#[allow(clippy::too_many_arguments)]
unsafe fn r2_fused_a_and_plane_call(
    ab_win: *const u8,
    mats: *const u64,
    out_lo: *mut core::arch::x86_64::__m512i,
    out_hi: *mut core::arch::x86_64::__m512i,
    cur_ra: *const core::arch::x86_64::__m512i,
    cur_rb: *const core::arch::x86_64::__m512i,
    acc_plane: *mut R2PlaneAcc,
    bt: core::arch::x86_64::__m512i,
) {
    unsafe {
        core::arch::asm!(
            "call {kernel}",
            kernel = sym flock_r2_fused_a_and_plane,
            in("rdi") ab_win,
            in("rsi") mats,
            in("rdx") out_lo,
            in("rcx") out_hi,
            in("r8") cur_ra,
            in("r9") cur_rb,
            in("r10") acc_plane,
            in("zmm16") bt,
            out("zmm0") _, out("zmm1") _, out("zmm2") _, out("zmm3") _,
            out("zmm4") _, out("zmm5") _, out("zmm6") _, out("zmm7") _,
            out("zmm8") _, out("zmm9") _, out("zmm10") _, out("zmm11") _,
            out("zmm12") _, out("zmm13") _, out("zmm14") _, out("zmm15") _,
            out("zmm17") _, out("zmm18") _, out("zmm19") _, out("zmm20") _,
            out("zmm21") _, out("zmm22") _, out("zmm23") _, out("zmm24") _,
            out("zmm25") _, out("zmm26") _, out("zmm27") _, out("zmm28") _,
            out("zmm29") _, out("zmm30") _, out("zmm31") _,
        );
    }
}

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[inline(always)]
#[allow(clippy::too_many_arguments)]
unsafe fn r2_fused_b2_and_mm_call(
    bb_win0: *const u8,
    pair_idx: usize,
    bm: *const u64,
    kp: *const F128,
    nxt_rb_lo: *mut core::arch::x86_64::__m512i,
    nxt_rb_hi: *mut core::arch::x86_64::__m512i,
    cur: *mut R2PairBuf,
    acc_mm: *mut R2PlaneAcc,
    bt: core::arch::x86_64::__m512i,
) {
    debug_assert!(pair_idx < 14);
    unsafe {
        core::arch::asm!(
            "call {kernel}",
            kernel = sym flock_r2_fused_b2_and_mm,
            inout("rdi") bb_win0 => _,
            inout("rsi") pair_idx => _,
            in("rdx") bm,
            inout("rcx") kp => _,
            inout("r8") nxt_rb_lo => _,
            inout("r9") nxt_rb_hi => _,
            in("r10") cur,
            in("r11") acc_mm,
            out("rax") _,
            in("zmm16") bt,
            out("zmm0") _, out("zmm1") _, out("zmm2") _, out("zmm3") _,
            out("zmm4") _, out("zmm5") _, out("zmm6") _, out("zmm7") _,
            out("zmm8") _, out("zmm9") _, out("zmm10") _, out("zmm11") _,
            out("zmm12") _, out("zmm13") _, out("zmm14") _, out("zmm15") _,
            out("zmm17") _, out("zmm18") _, out("zmm19") _, out("zmm20") _,
            out("zmm21") _, out("zmm22") _, out("zmm23") _, out("zmm24") _,
            out("zmm25") _, out("zmm26") _, out("zmm27") _, out("zmm28") _,
            out("zmm29") _, out("zmm30") _, out("zmm31") _,
        );
    }
}

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")]
#[inline(never)]
unsafe fn round2_octa_blocks_r4_red_fused(
    a_blk: *const u8,
    b_blk: *const u8,
    lo_size: usize,
    first_octa: usize,
    bk: &R2EqBake,
    eq_hi: &[F128; 8],
) -> ([core::arch::x86_64::__m512i; 8], [core::arch::x86_64::__m512i; 10]) {
    crate::realign_frame64!();
    use crate::field::gf2_128::x86_64::{KaraGhashX4, f128x4_extract, ghash_mul_x4_split, ghash_shift64_x4};
    use crate::zerocheck::octa_layout::{A_OCTA_BYTES, B_OCTA_BYTES, B_WIN_OFF};
    use core::arch::x86_64::*;
    debug_assert!(lo_size >= 128 && lo_size.is_multiple_of(128));
    debug_assert!(bk.b_mats.len() >= 4 * first_octa + lo_size / 32);
    assert_eq!(bk.a_odd.len(), 4, "octa-major round two needs the odd-window matrix sets");
    assert!(bk.b_kappa.len() >= 32 * first_octa + lo_size / 4, "octa-major round two needs the B constants");
    unsafe {
        let zero = _mm512_setzero_si512();
        let mut planes = [R2PlaneAcc {
            h: [[[zero; 2]; 8]; 2],
            a4: [[zero; 2]; 10],
        }; 3];
        let a_even = bk.a_mats.as_ptr().cast::<u64>();
        let a_odd = bk.a_odd.as_ptr().cast::<u64>();
        let b_mats = bk.b_mats.as_ptr().add(4 * first_octa);
        let b_kappa = bk.b_kappa.as_ptr().add(32 * first_octa);
        let n_octas = lo_size / 128;
        if n_octas > 0 {
            let bt = _mm512_loadu_si512(OCTA_PLANE_OUT.as_ptr().cast::<__m512i>());
            let mut bufs = [R2PairBuf {
                ra_lo: [[zero; 8]; 2],
                ra_hi: [[zero; 8]; 2],
                rb_lo: [[zero; 8]; 2],
                rb_hi: [[zero; 8]; 2],
            }; 2];
            let (b0, b1) = bufs.split_at_mut(1);
            let mut cur: &mut R2PairBuf = &mut b0[0];
            let mut nxt: &mut R2PairBuf = &mut b1[0];
            // Prologue: fold (t = 0, w = 2..3) into `cur`.
            {
                let bm0 = (*b_mats).0.as_ptr();
                let kp0 = b_kappa.add(2);
                gfni_fold_octa_block_rows_soa_lohi(a_blk.add(2 * 512), a_even.add(128), bt, &mut cur.ra_lo[0], &mut cur.ra_hi[0]);
                for l in 0..8usize {
                    _mm_prefetch(a_blk.wrapping_add(6 * 512 + 64 * l).cast::<i8>(), _MM_HINT_T0);
                }
                gfni_fold_octa_block_rows_soa_lohi(a_blk.add(3 * 512), a_odd.add(128), bt, &mut cur.ra_lo[1], &mut cur.ra_hi[1]);
                for l in 0..8usize {
                    _mm_prefetch(a_blk.wrapping_add(7 * 512 + 64 * l).cast::<i8>(), _MM_HINT_T0);
                }
                gfni_fold_octa_b_window_rows_soa_v2(
                    b_blk,
                    2,
                    bm0,
                    kp0.cast::<F128>(),
                    bt,
                    cur.rb_lo[0].as_mut_ptr(),
                    cur.rb_hi[0].as_mut_ptr(),
                );
                for l in 0..7usize {
                    _mm_prefetch(b_blk.wrapping_add(B_WIN_OFF[4] + 64 * l).cast::<i8>(), _MM_HINT_T0);
                }
                gfni_fold_octa_b_window_rows_soa_v2(
                    b_blk.add(B_WIN_OFF[1]),
                    3,
                    bm0,
                    kp0.add(1).cast::<F128>(),
                    bt,
                    cur.rb_lo[1].as_mut_ptr(),
                    cur.rb_hi[1].as_mut_ptr(),
                );
                for l in 0..7usize {
                    _mm_prefetch(b_blk.wrapping_add(B_WIN_OFF[5] + 64 * l).cast::<i8>(), _MM_HINT_T0);
                }
            }
            let mut t_nxt = 0usize;
            let mut w_nxt = 4usize;
            let mut ab = a_blk;
            let mut bb = b_blk;
            let planes_ptr = planes.as_mut_ptr();
            loop {
                let ahead = if w_nxt + 4 >= 30 { A_OCTA_BYTES + (w_nxt + 4 - 28) * 512 } else { (w_nxt + 4) * 512 };
                let set = 128 * ((w_nxt >> 1) & 3);
                let bm_idx = 4 * t_nxt + (w_nxt >> 3);
                let bm = (*b_mats.add(bm_idx)).0.as_ptr();
                let kp = b_kappa.add(8 * bm_idx + (w_nxt & 7));

                // Stage 1: A(w_nxt) interleaved with cur.lo -> planes[0]
                r2_fused_a_and_plane_call(
                    ab.add(w_nxt * 512),
                    a_even.add(set),
                    nxt.ra_lo[0].as_mut_ptr(),
                    nxt.ra_hi[0].as_mut_ptr(),
                    cur.ra_lo.as_ptr().cast::<__m512i>(),
                    cur.rb_lo.as_ptr().cast::<__m512i>(),
                    planes_ptr,
                    bt,
                );
                for l in 0..8usize {
                    _mm_prefetch(ab.wrapping_add(ahead + 64 * l).cast::<i8>(), _MM_HINT_T0);
                }

                // Stage 2: A(w_nxt+1) interleaved with cur.hi -> planes[1]
                r2_fused_a_and_plane_call(
                    ab.add((w_nxt + 1) * 512),
                    a_odd.add(set),
                    nxt.ra_lo[1].as_mut_ptr(),
                    nxt.ra_hi[1].as_mut_ptr(),
                    cur.ra_hi.as_ptr().cast::<__m512i>(),
                    cur.rb_hi.as_ptr().cast::<__m512i>(),
                    planes_ptr.add(1),
                    bt,
                );
                for l in 0..8usize {
                    _mm_prefetch(ab.wrapping_add(ahead + 512 + 64 * l).cast::<i8>(), _MM_HINT_T0);
                }

                // Stage 3: B(w_nxt) + B(w_nxt+1) sharing bm ONCE, interleaved with cur.mm -> planes[2]
                r2_fused_b2_and_mm_call(
                    bb.add(*B_WIN_OFF.get_unchecked(w_nxt - 2)),
                    (w_nxt - 2) >> 1,
                    bm,
                    kp.cast::<F128>(),
                    nxt.rb_lo.as_mut_ptr().cast::<__m512i>(),
                    nxt.rb_hi.as_mut_ptr().cast::<__m512i>(),
                    cur as *mut R2PairBuf,
                    planes_ptr.add(2),
                    bt,
                );
                for dw in 0..2usize {
                    let wf = w_nxt + dw + 4;
                    let off = if wf >= 30 {
                        B_OCTA_BYTES + *B_WIN_OFF.get_unchecked(wf - 30)
                    } else {
                        *B_WIN_OFF.get_unchecked(wf - 2)
                    };
                    let lines = if wf == 29 { 4usize } else { 7usize };
                    for l in 0..lines {
                        _mm_prefetch(bb.wrapping_add(off + 64 * l).cast::<i8>(), _MM_HINT_T0);
                    }
                }

                core::mem::swap(&mut cur, &mut nxt);
                w_nxt += 2;
                if w_nxt == 30 {
                    t_nxt += 1;
                    if t_nxt == n_octas {
                        break;
                    }
                    w_nxt = 2;
                    ab = ab.add(A_OCTA_BYTES);
                    bb = bb.add(B_OCTA_BYTES);
                }
            }
            // Epilogue: accumulate final pair (n_octas - 1, w = 28..29).
            r2_accum_soa_plane(&cur.ra_lo, &cur.rb_lo, &mut planes[0].h, &mut planes[0].a4);
            r2_accum_soa_plane(&cur.ra_hi, &cur.rb_hi, &mut planes[1].h, &mut planes[1].a4);
            r2_accum_soa_plane_mm_h0(cur, &mut planes[2].h[0]);
            r2_accum_soa_plane_mm_h1_acc4(cur, &mut planes[2].h[1], &mut planes[2].a4);
        }
        let wv = [f128x4_loadu(eq_hi.as_ptr()), f128x4_loadu(eq_hi.as_ptr().add(4))];
        let wv64 = [ghash_shift64_x4(wv[0]), ghash_shift64_x4(wv[1])];
        let lane_sum = |lo: KaraGhashX4, hi: KaraGhashX4| -> F128 {
            let v = _mm512_xor_si512(
                ghash_mul_x4_split(lo.reduce_lanes(), wv[0], wv64[0]),
                ghash_mul_x4_split(hi.reduce_lanes(), wv[1], wv64[1]),
            );
            let l = f128x4_extract(v);
            l[0] + l[1] + l[2] + l[3]
        };
        let red: [__m512i; 8] = core::array::from_fn(|i| {
            let k = |h: usize, ch: usize| KaraGhashX4::from_limbs(planes[0].h[h][i][ch], planes[1].h[h][i][ch], planes[2].h[h][i][ch]);
            let lanes = [lane_sum(k(0, 0), k(0, 1)), lane_sum(k(1, 0), k(1, 1)), F128::ZERO, F128::ZERO];
            f128x4_loadu(lanes.as_ptr())
        });
        let red4: [__m512i; 10] = core::array::from_fn(|i| {
            let k = |ch: usize| KaraGhashX4::from_limbs(planes[0].a4[i][ch], planes[1].a4[i][ch], planes[2].a4[i][ch]);
            let lanes = [lane_sum(k(0), k(1)), F128::ZERO, F128::ZERO, F128::ZERO];
            f128x4_loadu(lanes.as_ptr())
        });
        (red, red4)
    }
}

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")]
unsafe fn round2_octa_blocks_r4_red_kara_v2(
    a_blk: *const u8,
    b_blk: *const u8,
    lo_size: usize,
    first_octa: usize,
    bk: &R2EqBake,
    eq_hi: &[F128; 8],
) -> ([core::arch::x86_64::__m512i; 8], [core::arch::x86_64::__m512i; 10]) {
    static USE_B_PAIR: crate::KFlag = crate::KFlag(false);
    unsafe {
        if *USE_B_PAIR {
            round2_octa_blocks_r4_red_kara_v2_impl::<true>(a_blk, b_blk, lo_size, first_octa, bk, eq_hi)
        } else {
            round2_octa_blocks_r4_red_kara_v2_impl::<false>(a_blk, b_blk, lo_size, first_octa, bk, eq_hi)
        }
    }
}

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")]
pub(crate) unsafe fn round2_octa_blocks_r4_red_x86(
    a_blk: *const u8,
    b_blk: *const u8,
    lo_size: usize,
    first_octa: usize,
    bk: &R2EqBake,
    eq_hi: &[F128; 8],
) -> ([core::arch::x86_64::__m512i; 8], [core::arch::x86_64::__m512i; 10]) {
    static USE_KARA_V2: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("FLOCK_NO_R2_KARA_V2").is_none());
    static USE_FUSED: crate::KFlag = crate::KFlag(false);
    unsafe {
        if *USE_KARA_V2 {
            if *USE_FUSED {
                round2_octa_blocks_r4_red_fused(a_blk, b_blk, lo_size, first_octa, bk, eq_hi)
            } else {
                round2_octa_blocks_r4_red_kara_v2(a_blk, b_blk, lo_size, first_octa, bk, eq_hi)
            }
        } else {
            round2_octa_blocks_r4_red_schoolbook(a_blk, b_blk, lo_size, first_octa, bk, eq_hi)
        }
    }
}

#[cfg(all(
    test,
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
mod octa_round2_tests {
    use super::*;
    use crate::zerocheck::octa_layout::{A_OCTA_BYTES, B_KNOWN_ONES, B_OCTA_BYTES, B_WIN_BYTES, B_WIN_OFF, b_window_compact};
    fn next(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

    /// The constants by definition: the full-block fold of a block whose
    /// known-one qwords are all ones and whose other qwords are zero.
    fn octa_r2_b_kappa_ref(b_mats: &[R2FoldMats]) -> Vec<[F128; 8]> {
        use crate::field::gf2_128::x86_64::f128x4_extract;
        use core::arch::x86_64::*;
        #[repr(C, align(64))]
        struct A512([u8; 512]);
        let mut out = vec![[F128::ZERO; 8]; 8 * b_mats.len()];
        for (set, m) in b_mats.iter().enumerate() {
            for wl in 0..8 {
                let w = 8 * (set & 3) + wl;
                if !(2..30).contains(&w) { continue; }
                let mut block = A512([0; 512]);
                for q in 0..64 {
                    if (B_KNOWN_ONES[w] >> q) & 1 == 1 { block.0[8 * q..8 * q + 8].fill(0xff); }
                }
                unsafe {
                    let mut r = [[_mm512_setzero_si512(); 2]; 8];
                    gfni_fold_octa_block_rows(block.0.as_ptr(), m.0.as_ptr(), &mut r);
                    for g in 0..8 {
                        let (lo, hi) = (f128x4_extract(r[g][0]), f128x4_extract(r[g][1]));
                        assert!(lo.iter().chain(hi.iter()).all(|v| *v == lo[0]), "constant differs across lanes");
                        out[8 * set + wl][g] = lo[0];
                    }
                }
            }
        }
        out
    }

    /// The production constants (scaled column sums) are the full-block fold
    /// of the known-one qwords under the matrices built from the same columns.
    #[test]
    fn octa_r2_b_kappa_matches_definition() {
        let mut s = 0x3c5e_19a7_d0b2_48f6u64;
        let mut field = || F128::new(next(&mut s), next(&mut s));
        let cols: [F128; 64] = std::array::from_fn(|_| field());
        let scale: Vec<F128> = (0..8).map(|_| field()).collect();
        let mats: Vec<R2FoldMats> = scale
            .iter()
            .map(|c| {
                let sc: [F128; 64] = std::array::from_fn(|i| *c * cols[i]);
                R2FoldMats(build_row_fold_mats_from_cols(&sc))
            })
            .collect();
        assert_eq!(octa_r2_b_kappa(&cols, &scale), octa_r2_b_kappa_ref(&mats));
    }

    /// Eight canonical chunks through the incumbent round-two leaf, weighted
    /// by eq_hi and summed, against the same rows as octa-major blocks
    /// through the octa leaf: the finished message and round-four sums agree.
    #[test]
    fn octa_round2_matches_incumbent_per_lane() {
        use crate::field::gf2_128::x86_64::{ghash_mul_x4_split, ghash_shift64_x4};
        use core::arch::x86_64::*;
        let mut s = 0x7b1d_44e9_02c6_f35au64;
        for (case, lo) in [128usize, 256, 1024].into_iter().enumerate() {
            let comps = lo / 128;
            let mut field = || F128::new(next(&mut s), next(&mut s));
            // Production structure: every lane weight carries the same parity factor.
            let (even, odd, q0, q1) = (field(), field(), field(), field());
            let lane = [q0 * even, q1 * even, q0 * odd, q1 * odd];
            let lw = R4LaneWeights { lv4: [even, odd, even, odd], lv4_odd: [F128::ZERO, even, F128::ZERO, odd] };
            let rho = odd * even.inv();
            let eq_hi: [F128; 8] = std::array::from_fn(|_| field());
            let cols: [[F128; 64]; 4] = std::array::from_fn(|_| std::array::from_fn(|_| field()));
            let am = std::array::from_fn(|g| R2FoldMats(build_row_fold_mats_from_cols(&cols[g])));
            let a_odd = (0..4)
                .map(|g| {
                    let sc: [F128; 64] = std::array::from_fn(|i| rho * cols[g][i]);
                    R2FoldMats(build_row_fold_mats_from_cols(&sc))
                })
                .collect();
            let bm: Vec<R2FoldMats> = (0..lo / 32).map(|_| R2FoldMats(std::array::from_fn(|_| next(&mut s)))).collect();
            let b_kappa = octa_r2_b_kappa_ref(&bm);
            let bk = R2EqBake { a_mats: am, b_mats: bm, b_scale: vec![F128::ONE; lo / 32], lane, canonical_elide: true, a_odd, b_kappa };
            let bytes = comps * 2048;
            let mut canon_a = vec![vec![0u8; bytes + 8192]; 8];
            let mut canon_b = vec![vec![0u8; bytes + 8192]; 8];
            for l in 0..8 {
                for i in 0..bytes {
                    canon_a[l][i] = next(&mut s) as u8;
                    // The circuit's constant-one B bytes are not stored in the stream.
                    let (w, q) = ((i % 2048) / 64, i % 64);
                    canon_b[l][i] = if (B_KNOWN_ONES[w] >> q) & 1 == 1 { 0xff } else { next(&mut s) as u8 };
                }
            }
            let mut blk_a = vec![0u8; comps * A_OCTA_BYTES + 8192];
            let mut blk_b = vec![0u8; comps * B_OCTA_BYTES + 8192];
            for t in 0..comps {
                for w in 0..31 {
                    let la: [[u8; 64]; 8] = std::array::from_fn(|l| {
                        canon_a[l][t * 2048 + 64 * w..t * 2048 + 64 * w + 64].try_into().unwrap()
                    });
                    let lb: [[u8; 64]; 8] = std::array::from_fn(|l| {
                        canon_b[l][t * 2048 + 64 * w..t * 2048 + 64 * w + 64].try_into().unwrap()
                    });
                    let ablock = octa_block_from_lines(&la);
                    if w < 30 {
                        blk_a[t * A_OCTA_BYTES + w * 512..t * A_OCTA_BYTES + (w + 1) * 512].copy_from_slice(&ablock);
                    } else {
                        blk_a[t * A_OCTA_BYTES + 30 * 512..t * A_OCTA_BYTES + 30 * 512 + 64].copy_from_slice(&ablock[..64]);
                    }
                    if (2..30).contains(&w) {
                        let o = t * B_OCTA_BYTES + B_WIN_OFF[w - 2];
                        blk_b[o..o + B_WIN_BYTES[w - 2]].copy_from_slice(&b_window_compact(w, &octa_block_from_lines(&lb)));
                    }
                }
            }
            unsafe {
                let mut want = [_mm512_setzero_si512(); 8];
                let mut want4 = [_mm512_setzero_si512(); 10];
                for l in 0..8 {
                    for ys in [false, true] {
                        let (red, red4) = round2_lookahead_chunk_baked_elide_r4_red_x86(
                            canon_a[l].as_ptr(), canon_b[l].as_ptr(), 0, lo, &bk, &lw, ys,
                        );
                        if ys { continue; }
                        let w = f128x4_loadu([eq_hi[l]; 4].as_ptr());
                        let w64 = ghash_shift64_x4(w);
                        for i in 0..8 { want[i] = _mm512_xor_si512(want[i], ghash_mul_x4_split(red[i], w, w64)); }
                        for i in 0..10 { want4[i] = _mm512_xor_si512(want4[i], ghash_mul_x4_split(red4[i], w, w64)); }
                    }
                }
                let (got, got4) = round2_octa_blocks_r4_red_schoolbook(blk_a.as_ptr(), blk_b.as_ptr(), lo, 0, &bk, &eq_hi);
                assert_eq!(r2_r4_finish(&got, &got4, &bk, &lw), r2_r4_finish(&want, &want4, &bk, &lw), "schoolbook case={case}");
                let (got_v2_off, got4_v2_off) = round2_octa_blocks_r4_red_kara_v2_impl::<false>(blk_a.as_ptr(), blk_b.as_ptr(), lo, 0, &bk, &eq_hi);
                assert_eq!(r2_r4_finish(&got_v2_off, &got4_v2_off, &bk, &lw), r2_r4_finish(&want, &want4, &bk, &lw), "kara_v2(B_PAIR=false) case={case}");
                let (got_v2, got4_v2) = round2_octa_blocks_r4_red_kara_v2_impl::<true>(blk_a.as_ptr(), blk_b.as_ptr(), lo, 0, &bk, &eq_hi);
                assert_eq!(r2_r4_finish(&got_v2, &got4_v2, &bk, &lw), r2_r4_finish(&want, &want4, &bk, &lw), "kara_v2(B_PAIR=true) case={case}");
                let (got_f, got4_f) = round2_octa_blocks_r4_red_fused(blk_a.as_ptr(), blk_b.as_ptr(), lo, 0, &bk, &eq_hi);
                assert_eq!(r2_r4_finish(&got_f, &got4_f, &bk, &lw), r2_r4_finish(&want, &want4, &bk, &lw), "fused case={case}");
                if comps >= 4 && comps % 4 == 0 {
                    let q = comps / 4;
                    let mut split = [_mm512_setzero_si512(); 8];
                    let mut split4 = [_mm512_setzero_si512(); 10];
                    let mut split_f = [_mm512_setzero_si512(); 8];
                    let mut split4_f = [_mm512_setzero_si512(); 10];
                    for part in 0..4 {
                        let first = part * q;
                        let (p, p4) = round2_octa_blocks_r4_red_kara_v2(
                            blk_a.as_ptr().add(first * A_OCTA_BYTES),
                            blk_b.as_ptr().add(first * B_OCTA_BYTES),
                            q * 128,
                            first,
                            &bk,
                            &eq_hi,
                        );
                        let (pf, pf4) = round2_octa_blocks_r4_red_fused(
                            blk_a.as_ptr().add(first * A_OCTA_BYTES),
                            blk_b.as_ptr().add(first * B_OCTA_BYTES),
                            q * 128,
                            first,
                            &bk,
                            &eq_hi,
                        );
                        for i in 0..8 {
                            split[i] = _mm512_xor_si512(split[i], p[i]);
                            split_f[i] = _mm512_xor_si512(split_f[i], pf[i]);
                        }
                        for i in 0..10 {
                            split4[i] = _mm512_xor_si512(split4[i], p4[i]);
                            split4_f[i] = _mm512_xor_si512(split4_f[i], pf4[i]);
                        }
                    }
                    assert_eq!(r2_r4_finish(&split, &split4, &bk, &lw), r2_r4_finish(&want, &want4, &bk, &lw), "kara_v2 quarter-split case={case}");
                    assert_eq!(r2_r4_finish(&split_f, &split4_f, &bk, &lw), r2_r4_finish(&want, &want4, &bk, &lw), "fused quarter-split case={case}");
                }
            }
        }
    }
}

/// Octa-major form of [`fold3_from_packed_lookahead_c4_lm_wtab_b_canon_casc_x86`]
/// (`OUT_LM`, `CASC`): the packed A/B rows arrive as octa-major window blocks
/// (512 bytes per (octa, window): qword `8g + j` = byte `j` of row-group `g`
/// across the octa's eight compressions; 32 blocks per octa, octas contiguous),
/// so the composed GFNI fold broadcasts straight from the stream
/// ([`gfni_fold_octa_block_c4_registers`]) with no input gather.
///
/// One call advances EIGHT of the incumbent's chunks in lockstep, one per
/// lane: octa `t` of the call holds compression `t` of every lane's chunk. A
/// 4x4 lane transpose turns the per-window results (one F128 per compression)
/// into the incumbent's per-compression lane-major tiles, and the rest of the
/// per-compression body is the incumbent's, run once per lane with that
/// lane's output pointers. `outs[lane]` are the lane's `(a_out, b_out)` chunk
/// starts in the incumbent's `A31`/`B7` (or plain) layouts. Returns the sum
/// over the eight lanes of `eq_hi[lane] *` what the incumbent returns for
/// that lane's chunk.
///
/// # Safety
/// `a_blk`/`b_blk` are readable for `lo_size / 16 * 16384` bytes (B's blocks
/// of windows 0, 1, 30, 31 are never read); every `outs` pair is writable for
/// the incumbent's chunk lengths, 64-byte aligned when `NT_OUT`, and the
/// sixteen output chunks are disjoint; `wt` has `lo_size` elements.
#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[repr(C, align(64))]
struct R345AccBuf {
    acc: [WideGhashX4; 8],
    acc7: [WideGhashX4; 10],
}

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
unsafe fn fold3_octa_blocks_casc_x86_impl<
    const NT_OUT: bool,
    const B7: bool,
    const A31: bool,
    const B_PAIR2: bool,
    const INTERLEAVE: bool,
    const FAST_CLEAN: bool,
    const INTERLEAVE4: bool,
    const B_FLAT: bool,
>(
    a_blk: *const u8,
    b_blk: *const u8,
    outs: &[(*mut F128, *mut F128); 8],
    eq_hi: &[F128; 8],
    lo_size: usize,
    cfold8: &CFoldMats8,
    b_kappa8: &OctaBC8Kappa,
    wt: &[F128],
    b_canon: &[F128; 4],
    kappa6: F128,
) -> ([F128; 8], [F128; 18]) {
    crate::realign_frame64!();
    use crate::field::gf2_128::x86_64::{ghash_broadcast_split, ghash_mul_x4_split, ghash_shift64_x4};
    use crate::zerocheck::octa_layout::{A_OCTA_BYTES, B_OCTA_BYTES, B_WIN_OFF};
    use core::arch::x86_64::*;
    debug_assert!(lo_size.is_multiple_of(16));
    debug_assert!(!A31 || (B7 && lo_size.is_multiple_of(64)));
    debug_assert_eq!(wt.len(), lo_size);
    const {
        assert!(core::mem::size_of::<R345AccBuf>() == 54 * 64);
    }
    unsafe {
        // Every accumulated product is linear in the tile weight, so each
        // lane's chunk weight `eq_hi` is folded into that weight and all
        // eight chunks share one accumulator set.
        let mut acc_uninit = core::mem::MaybeUninit::<R345AccBuf>::uninit();
        let acc_ptr = acc_uninit.as_mut_ptr();
        if B_PAIR2 {
            // Zero 54 ZMMs (3,456 B) directly without vzeroupper / glibc memset.
            core::arch::asm!(
                "vpxord zmm0, zmm0, zmm0",
                "mov {cnt}, 27",
                "2:",
                "vmovdqa64 [{p}], zmm0",
                "vmovdqa64 [{p} + 64], zmm0",
                "add {p}, 128",
                "dec {cnt}",
                "jnz 2b",
                p = inout(reg) acc_ptr.cast::<u8>() => _,
                cnt = out(reg) _,
                out("zmm0") _,
            );
        } else {
            acc_ptr.write(R345AccBuf {
                acc: [WideGhashX4::zero(); 8],
                acc7: [WideGhashX4::zero(); 10],
            });
        }
        let acc_buf = acc_uninit.assume_init_mut();
        let acc = &mut acc_buf.acc;
        let acc7 = &mut acc_buf.acc7;
        let mut a7s_uninit = core::mem::MaybeUninit::<[[__m512i; 4]; 8]>::uninit();
        let a7s = a7s_uninit.as_mut_ptr();
        let eqs: [(__m512i, __m512i); 8] = core::array::from_fn(|lane| ghash_broadcast_split(eq_hi[lane]));
        let wt_ptr = wt.as_ptr();
        let (bc0, _) = ghash_broadcast_split(b_canon[0]);
        let (bc1, _) = ghash_broadcast_split(b_canon[1]);
        let (bc30, _) = ghash_broadcast_split(b_canon[2]);
        let (bc31, _) = ghash_broadcast_split(b_canon[3]);
        // Per-window folds of the octa being read, [w][0] = lanes 0..3,
        // [w][1] = lanes 4..7 (rho3 already baked into CFoldMats8 / OctaBC8Kappa).
        // B's windows 0, 1, 30, 31 are the canonical constants and A's window
        // 31 is never produced (its rows are zero).
        let zero2 = [_mm512_setzero_si512(); 2];
        let mut ra_uninit = core::mem::MaybeUninit::<[[__m512i; 2]; 32]>::uninit();
        let mut rb_uninit = core::mem::MaybeUninit::<[[__m512i; 2]; 32]>::uninit();
        let ra = ra_uninit.as_mut_ptr();
        let rb = rb_uninit.as_mut_ptr();
        (*ra)[31] = zero2;
        (*rb)[0] = [bc0, bc0];
        (*rb)[1] = [bc1, bc1];
        (*rb)[30] = [bc30, bc30];
        (*rb)[31] = [bc31, bc31];
        // Windows are folded in stream order, four per message body of the
        // previous octa, with A folded in pairs via CFoldMats8 and B folded
        // either in pairs (`B_PAIR2`: sharing CFoldMats8 across common qwords,
        // zero movzx per qword, zero indexed AVX-512 loads) or singly (`b25`).
        macro_rules! fold_b_win {
            ($bb:expr, $w:expr) => {{
                let w = $w;
                if (2..30).contains(&w) {
                    let wf = w + 4;
                    let pf_off = if wf >= 30 {
                        B_OCTA_BYTES + *B_WIN_OFF.get_unchecked(wf - 30)
                    } else {
                        *B_WIN_OFF.get_unchecked(wf - 2)
                    };
                    for l in 0..7usize {
                        _mm_prefetch($bb.wrapping_add(pf_off + 64 * l).cast::<i8>(), _MM_HINT_T0);
                    }
                    (*rb)[w] = gfni_fold_octa_b25_c8_registers(
                        $bb.add(*B_WIN_OFF.get_unchecked(w - 2)),
                        w,
                        cfold8,
                        b_kappa8,
                    );
                }
            }};
        }
        macro_rules! fold_b_pair {
            ($bb:expr, $w0:expr) => {{
                let w0 = $w0;
                if B_PAIR2 {
                    if (2..30).contains(&w0) {
                        let wf = w0 + 4;
                        let pf_off = if wf >= 30 {
                            B_OCTA_BYTES + *B_WIN_OFF.get_unchecked(wf - 30)
                        } else {
                            *B_WIN_OFF.get_unchecked(wf - 2)
                        };
                        for l in 0..13usize {
                            _mm_prefetch($bb.wrapping_add(pf_off + 64 * l).cast::<i8>(), _MM_HINT_T0);
                        }
                        let [b0, b1, b2, b3] = if B_FLAT {
                            gfni_fold_octa_b_pair2_flat_c8_registers(
                                $bb.add(*B_WIN_OFF.get_unchecked(w0 - 2)),
                                $bb.add(*B_WIN_OFF.get_unchecked(w0 - 1)),
                                w0,
                                cfold8,
                                b_kappa8,
                            )
                        } else {
                            gfni_fold_octa_b_pair2_c8_registers(
                                $bb.add(*B_WIN_OFF.get_unchecked(w0 - 2)),
                                $bb.add(*B_WIN_OFF.get_unchecked(w0 - 1)),
                                w0,
                                cfold8,
                                b_kappa8,
                            )
                        };
                        (*rb)[w0] = [b0, b1];
                        (*rb)[w0 + 1] = [b2, b3];
                    }
                } else {
                    fold_b_win!($bb, w0);
                    fold_b_win!($bb, w0 + 1);
                }
            }};
        }
        macro_rules! fold_a_lo {
            ($ab:expr, $w0:expr) => {{
                let w0 = $w0;
                for l in 0..16usize {
                    _mm_prefetch($ab.wrapping_add((w0 + 4) * 512 + 64 * l).cast::<i8>(), _MM_HINT_T0);
                }
                let [a0, a1, a2, a3] = gfni_fold_octa_block_pair2_c8_registers($ab.add(w0 * 512), cfold8);
                (*ra)[w0] = [a0, a1];
                (*ra)[w0 + 1] = [a2, a3];
            }};
        }
        macro_rules! fold_a_hi {
            ($ab:expr, $w0:expr) => {{
                let w0 = $w0;
                if w0 + 3 < 31 {
                    for l in 0..16usize {
                        _mm_prefetch($ab.wrapping_add((w0 + 6) * 512 + 64 * l).cast::<i8>(), _MM_HINT_T0);
                    }
                    let [a4, a5, a6, a7] = gfni_fold_octa_block_pair2_c8_registers($ab.add((w0 + 2) * 512), cfold8);
                    (*ra)[w0 + 2] = [a4, a5];
                    (*ra)[w0 + 3] = [a6, a7];
                } else {
                    for l in 0..8usize {
                        _mm_prefetch($ab.wrapping_add((w0 + 6) * 512 + 64 * l).cast::<i8>(), _MM_HINT_T0);
                    }
                    (*ra)[w0 + 2] = gfni_fold_octa_block_g0_c8_registers($ab.add((w0 + 2) * 512), cfold8);
                }
            }};
        }
        macro_rules! fold_windows_lo {
            ($ab:expr, $bb:expr, $w0:expr) => {{
                let w0 = $w0;
                fold_a_lo!($ab, w0);
                fold_b_pair!($bb, w0);
            }};
        }
        macro_rules! fold_windows_hi {
            ($ab:expr, $bb:expr, $w0:expr) => {{
                let w0 = $w0;
                fold_a_hi!($ab, w0);
                fold_b_pair!($bb, w0 + 2);
            }};
        }
        // Per-lane tiles: [0..4] = A lines 0..15, [4..8] = A lines 16..31,
        // [8..12] = B lines 0..15, [12..16] = B lines 16..31; tile element k
        // holds lines (k, k+4, k+8, k+12) of its half in lanes 0..3.
        let mut tiles_uninit = core::mem::MaybeUninit::<[[__m512i; 16]; 8]>::uninit();
        let tiles = tiles_uninit.as_mut_ptr();
        macro_rules! build_tiles {
            () => {
                for half in 0..2usize {
                    for k in 0..4usize {
                        let w0 = 16 * half + k;
                        for ch in 0..2usize {
                            let t = transpose4_lanes((*ra)[w0][ch], (*ra)[w0 + 4][ch], (*ra)[w0 + 8][ch], (*ra)[w0 + 12][ch]);
                            let u = transpose4_lanes((*rb)[w0][ch], (*rb)[w0 + 4][ch], (*rb)[w0 + 8][ch], (*rb)[w0 + 12][ch]);
                            for c in 0..4usize {
                                (*tiles)[4 * ch + c][4 * half + k] = t[c];
                                (*tiles)[4 * ch + c][8 + 4 * half + k] = u[c];
                            }
                        }
                    }
                }
            };
        }

        let n_octas = lo_size / 16;
        if n_octas != 0 {
            for g in 0..8usize {
                fold_windows_lo!(a_blk, b_blk, 4 * g);
                fold_windows_hi!(a_blk, b_blk, 4 * g);
            }
            build_tiles!();
        }
        let mut x_lo = 0;
        let mut octa = 0usize;
        while x_lo + 16 <= lo_size {
            let more = octa + 1 < n_octas;
            let ab = a_blk.add((octa + 1) * A_OCTA_BYTES);
            let bb = b_blk.add((octa + 1) * B_OCTA_BYTES);
            let w_octa = if FAST_CLEAN {
                _mm512_shuffle_i64x2::<0x88>(
                    _mm512_loadu_si512(wt_ptr.add(x_lo) as *const __m512i),
                    _mm512_loadu_si512(wt_ptr.add(x_lo + 8) as *const __m512i),
                )
            } else {
                _mm512_setzero_si512()
            };
            for lane in 0..8usize {
                if more {
                    if INTERLEAVE4 {
                        fold_a_lo!(ab, 4 * lane);
                    } else {
                        fold_windows_lo!(ab, bb, 4 * lane);
                        if !INTERLEAVE {
                            fold_windows_hi!(ab, bb, 4 * lane);
                        }
                    }
                }
                let t = &(*tiles)[lane];
                let a_tile = [t[0], t[1], t[2], t[3]];
                let c_tile = [t[4], t[5], t[6], t[7]];
                let (a_out_ptr, b_out_ptr) = outs[lane];
                let (e, e64) = eqs[lane];
                let (w_lo, w64_lo, w_hi, w64_hi) = if FAST_CLEAN {
                    let w_all = ghash_mul_x4_split(w_octa, e, e64);
                    let w64_all = ghash_shift64_x4(w_all);
                    (
                        _mm512_shuffle_i64x2::<0x50>(w_all, w_all),
                        _mm512_shuffle_i64x2::<0x50>(w64_all, w64_all),
                        _mm512_shuffle_i64x2::<0xFA>(w_all, w_all),
                        _mm512_shuffle_i64x2::<0xFA>(w64_all, w64_all),
                    )
                } else {
                    let wl = ghash_mul_x4_split(
                        _mm512_loadu_si512(wt_ptr.add(x_lo) as *const __m512i),
                        e,
                        e64,
                    );
                    let wh = ghash_mul_x4_split(
                        _mm512_loadu_si512(wt_ptr.add(x_lo + 8) as *const __m512i),
                        e,
                        e64,
                    );
                    (wl, ghash_shift64_x4(wl), wh, ghash_shift64_x4(wh))
                };
                let a0w = ghash_mul_x4_split(a_tile[0], w_lo, w64_lo);
                let a1w = ghash_mul_x4_split(a_tile[1], w_lo, w64_lo);
                let a2w = ghash_mul_x4_split(a_tile[2], w_lo, w64_lo);
                let a3w = ghash_mul_x4_split(a_tile[3], w_lo, w64_lo);
                let c0w = ghash_mul_x4_split(c_tile[0], w_hi, w64_hi);
                let c1w = ghash_mul_x4_split(c_tile[1], w_hi, w64_hi);
                let c2w = ghash_mul_x4_split(c_tile[2], w_hi, w64_hi);
                let c3w = ghash_mul_x4_split(c_tile[3], w_hi, w64_hi);

                if INTERLEAVE4 && more {
                    // Prevent LLVM from sinking `a0w..c3w` (36 clmuls) past
                    // `pure, readonly` `fold_b_pair!`, preserving the 4-way
                    // sub-ROB split (36 / 50 / 32 / 32 clmuls between calls).
                    core::arch::asm!(
                        "/* {0} {1} {2} {3} {4} {5} {6} {7} */",
                        in(zmm_reg) a0w,
                        in(zmm_reg) a1w,
                        in(zmm_reg) a2w,
                        in(zmm_reg) a3w,
                        in(zmm_reg) c0w,
                        in(zmm_reg) c1w,
                        in(zmm_reg) c2w,
                        in(zmm_reg) c3w,
                        options(nostack, preserves_flags),
                    );
                    fold_b_pair!(bb, 4 * lane);
                }

                let t_b = &(*tiles)[lane];
                let [b0, b1, b2, b3] = [t_b[8], t_b[9], t_b[10], t_b[11]];
                let [d0, d1, d2, d3] = [t_b[12], t_b[13], t_b[14], t_b[15]];
                let j = (x_lo / 16) % 4;
                let group = a_out_ptr.add(124 * (x_lo / 64));
                let z7 = casc_block::<NT_OUT, B7, A31, FAST_CLEAN>(
                    if INTERLEAVE4 { [t_b[0], t_b[1], t_b[2], t_b[3]] } else { a_tile },
                    if INTERLEAVE4 { [t_b[4], t_b[5], t_b[6], t_b[7]] } else { c_tile },
                    [a0w, a1w, a2w, a3w],
                    [c0w, c1w, c2w, c3w],
                    [b0, b1, b2, b3], [d0, d1, d2, d3],
                    if A31 { group.add(28 * j) } else { a_out_ptr.add(2 * x_lo) },
                    if B7 { b_out_ptr.add(7 * x_lo / 4) } else { b_out_ptr.add(2 * x_lo) },
                    acc7,
                );
                if A31 {
                    (*a7s)[lane][j] = z7;
                    if j == 3 {
                        let p = if FAST_CLEAN {
                            a31_pack_fast((*a7s)[lane])
                        } else {
                            a31_pack((*a7s)[lane])
                        };
                        if NT_OUT {
                            if FAST_CLEAN {
                                _mm512_stream_si512(group.add(112).cast::<__m512i>(), p[0]);
                                _mm512_stream_si512(group.add(116).cast::<__m512i>(), p[1]);
                                _mm512_stream_si512(group.add(120).cast::<__m512i>(), p[2]);
                            } else {
                                stream_tile3_as_xmm12(group.add(112), p[0], p[1], p[2]);
                            }
                        } else {
                            for (k, v) in p.iter().enumerate() {
                                _mm512_storeu_si512(group.add(112 + 4 * k).cast::<__m512i>(), *v);
                            }
                        }
                    }
                }
                if INTERLEAVE && more {
                    if INTERLEAVE4 {
                        fold_a_hi!(ab, 4 * lane);
                    } else {
                        fold_windows_hi!(ab, bb, 4 * lane);
                    }
                }

                acc[0].mul_acc2(a1w, b1, c1w, d1);
                acc[1].mul_acc2(
                    _mm512_xor_si512(a0w, a1w),
                    _mm512_xor_si512(b0, b1),
                    _mm512_xor_si512(c0w, c1w),
                    _mm512_xor_si512(d0, d1),
                );
                acc[2].mul_acc2(a3w, b3, c3w, d3);
                acc[3].mul_acc2(
                    _mm512_xor_si512(a2w, a3w),
                    _mm512_xor_si512(b2, b3),
                    _mm512_xor_si512(c2w, c3w),
                    _mm512_xor_si512(d2, d3),
                );
                if INTERLEAVE4 && more {
                    fold_b_pair!(bb, 4 * lane + 2);
                }
                acc[4].mul_acc2(a2w, b2, c2w, d2);
                let e_aw = _mm512_xor_si512(a0w, a2w);
                let e_b = _mm512_xor_si512(b0, b2);
                let o_aw = _mm512_xor_si512(a1w, a3w);
                let o_b = _mm512_xor_si512(b1, b3);
                let e_cw = _mm512_xor_si512(c0w, c2w);
                let e_d = _mm512_xor_si512(d0, d2);
                let o_cw = _mm512_xor_si512(c1w, c3w);
                let o_d = _mm512_xor_si512(d1, d3);
                acc[5].mul_acc2(e_aw, e_b, e_cw, e_d);
                acc[6].mul_acc2(o_aw, o_b, o_cw, o_d);
                acc[7].mul_acc2(
                    _mm512_xor_si512(e_aw, o_aw),
                    _mm512_xor_si512(e_b, o_b),
                    _mm512_xor_si512(e_cw, o_cw),
                    _mm512_xor_si512(e_d, o_d),
                );
            }
            if more {
                build_tiles!();
            }
            x_lo += 16;
            octa += 1;
        }
        if NT_OUT {
            _mm_sfence();
        }
        casc_finish(acc, acc7, kappa6)
    }
}

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
#[target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni,vpclmulqdq")]
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn fold3_octa_blocks_casc_x86<const NT_OUT: bool, const B7: bool, const A31: bool>(
    a_blk: *const u8,
    b_blk: *const u8,
    outs: &[(*mut F128, *mut F128); 8],
    eq_hi: &[F128; 8],
    lo_size: usize,
    cfold8: &CFoldMats8,
    b_kappa8: &OctaBC8Kappa,
    wt: &[F128],
    b_canon: &[F128; 4],
    kappa6: F128,
) -> ([F128; 8], [F128; 18]) {
    static USE_B_PAIR2: crate::KFlag = crate::KFlag(true);
    static USE_INTERLEAVE: crate::KFlag = crate::KFlag(true);
    static USE_CLEAN_FAST: crate::KFlag = crate::KFlag(true);
    static USE_INTERLEAVE4: crate::KFlag = crate::KFlag(false);
    unsafe {
        if *USE_B_PAIR2 {
            if *USE_INTERLEAVE {
                let can_fast = *USE_CLEAN_FAST
                    && (!NT_OUT
                        || outs
                            .iter()
                            .all(|&(a, b)| ((a as usize) | (b as usize)) & 63 == 0))
                    && (0..lo_size)
                        .step_by(8)
                        .all(|g| wt[g] == wt[g + 1] && wt[g + 2] == wt[g + 3]);
                if can_fast {
                    let b_flat = r345_b_pair2_flat_enabled();
                    match (*USE_INTERLEAVE4, b_flat) {
                        (true, true) => fold3_octa_blocks_casc_x86_impl::<NT_OUT, B7, A31, true, true, true, true, true>(
                            a_blk, b_blk, outs, eq_hi, lo_size, cfold8, b_kappa8, wt, b_canon, kappa6,
                        ),
                        (true, false) => fold3_octa_blocks_casc_x86_impl::<NT_OUT, B7, A31, true, true, true, true, false>(
                            a_blk, b_blk, outs, eq_hi, lo_size, cfold8, b_kappa8, wt, b_canon, kappa6,
                        ),
                        (false, true) => fold3_octa_blocks_casc_x86_impl::<NT_OUT, B7, A31, true, true, true, false, true>(
                            a_blk, b_blk, outs, eq_hi, lo_size, cfold8, b_kappa8, wt, b_canon, kappa6,
                        ),
                        (false, false) => fold3_octa_blocks_casc_x86_impl::<NT_OUT, B7, A31, true, true, true, false, false>(
                            a_blk, b_blk, outs, eq_hi, lo_size, cfold8, b_kappa8, wt, b_canon, kappa6,
                        ),
                    }
                } else {
                    fold3_octa_blocks_casc_x86_impl::<NT_OUT, B7, A31, true, true, false, false, false>(
                        a_blk, b_blk, outs, eq_hi, lo_size, cfold8, b_kappa8, wt, b_canon, kappa6,
                    )
                }
            } else {
                fold3_octa_blocks_casc_x86_impl::<NT_OUT, B7, A31, true, false, false, false, false>(
                    a_blk, b_blk, outs, eq_hi, lo_size, cfold8, b_kappa8, wt, b_canon, kappa6,
                )
            }
        } else {
            fold3_octa_blocks_casc_x86_impl::<NT_OUT, B7, A31, false, false, false, false, false>(
                a_blk, b_blk, outs, eq_hi, lo_size, cfold8, b_kappa8, wt, b_canon, kappa6,
            )
        }
    }
}

#[cfg(all(
    test,
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni",
    target_feature = "vpclmulqdq"
))]
mod octa_casc_tests {
    use super::*;
    use crate::zerocheck::octa_layout::{A_OCTA_BYTES, B_KNOWN_ONES, B_OCTA_BYTES, B_WIN_BYTES, B_WIN_OFF, b_window_compact};
    fn next(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

    /// Eight independent canonical chunks through the incumbent cascade pass
    /// against the same rows as octa-major blocks through the octa pass: the
    /// sums, the round-seven lookahead and both output tables must agree.
    #[test]
    fn octa_casc_matches_incumbent_per_lane() {
        let mut s = 0x51c3_97e2_0bd4_6a8fu64;
        for (case, lo) in [64usize, 128, 256].into_iter().enumerate() {
            let comps = lo / 16;
            let mut field = || F128::new(next(&mut s), next(&mut s));
            let data: Vec<F128> = (0..2048).map(|_| field()).collect();
            let coeffs: [F128; 4] = std::array::from_fn(|_| field());
            let cfold = build_cfold_mats(&data, coeffs);
            let rho3 = field();
            let cfold8 = build_cfold_mats8(&data, coeffs, rho3);
            let kappa6 = field();
            let b_canon: [F128; 4] = std::array::from_fn(|_| field());
            // The pass derives the x^64 half of each weight; build the table as production does.
            let x64 = F128::new(0, 1);
            let mut wt = vec![F128::ZERO; lo];
            for g in 0..lo / 8 {
                for k in 0..4 {
                    let w = field();
                    wt[8 * g + k] = w;
                    wt[8 * g + 4 + k] = w * x64;
                }
            }
            let bytes = comps * 2048;
            let mut canon_a = vec![vec![0u8; bytes + 4096]; 8];
            let mut canon_b = vec![vec![0u8; bytes + 4096]; 8];
            for lane in 0..8 {
                for i in 0..bytes {
                    // Window 30 bytes 8..63 and window 31 of A are zero in production.
                    canon_a[lane][i] = if i % 2048 >= 30 * 64 + 8 { 0 } else { next(&mut s) as u8 };
                    // The circuit's constant-one B bytes are not stored in the stream.
                    let (w, q) = ((i % 2048) / 64, i % 64);
                    canon_b[lane][i] = if (B_KNOWN_ONES[w] >> q) & 1 == 1 { 0xff } else { next(&mut s) as u8 };
                }
            }
            let mut blk_a = vec![0u8; comps * A_OCTA_BYTES + 4096];
            let mut blk_b = vec![0u8; comps * B_OCTA_BYTES + 4096];
            let b_kappa = OctaBC4Kappa::new(&cfold);
            let b_kappa8 = OctaBC8Kappa::new(&cfold8);
            for t in 0..comps {
                for w in 0..31 {
                    let la: [[u8; 64]; 8] = std::array::from_fn(|lane| {
                        canon_a[lane][t * 2048 + 64 * w..t * 2048 + 64 * w + 64].try_into().unwrap()
                    });
                    let lb: [[u8; 64]; 8] = std::array::from_fn(|lane| {
                        canon_b[lane][t * 2048 + 64 * w..t * 2048 + 64 * w + 64].try_into().unwrap()
                    });
                    let ablock = octa_block_from_lines(&la);
                    if w < 30 {
                        blk_a[t * A_OCTA_BYTES + w * 512..t * A_OCTA_BYTES + (w + 1) * 512].copy_from_slice(&ablock);
                    } else {
                        blk_a[t * A_OCTA_BYTES + 30 * 512..t * A_OCTA_BYTES + 30 * 512 + 64].copy_from_slice(&ablock[..64]);
                    }
                    if (2..30).contains(&w) {
                        let block = octa_block_from_lines(&lb);
                        let o = t * B_OCTA_BYTES + B_WIN_OFF[w - 2];
                        blk_b[o..o + B_WIN_BYTES[w - 2]].copy_from_slice(&b_window_compact(w, &block));
                        // The stored-window kernel equals the full-block kernel.
                        #[repr(C, align(64))]
                        struct A512([u8; 512]);
                        let full = A512(block);
                        unsafe {
                            use crate::field::gf2_128::x86_64::f128x4_extract;
                            let want8 = gfni_fold_octa_block_single_c8_registers(full.0.as_ptr(), &cfold8);
                            let got8 = gfni_fold_octa_b25_c8_registers(blk_b.as_ptr().add(o), w, &cfold8, &b_kappa8);
                            for i in 0..2 {
                                assert_eq!(f128x4_extract(got8[i]), f128x4_extract(want8[i]), "b25 c8 kernel case={case} t={t} w={w} i={i}");
                            }
                        }
                    }
                }
                for w0 in (2..30).step_by(2) {
                    let o0 = t * B_OCTA_BYTES + B_WIN_OFF[w0 - 2];
                    let o1 = t * B_OCTA_BYTES + B_WIN_OFF[w0 - 1];
                    unsafe {
                        use crate::field::gf2_128::x86_64::f128x4_extract;
                        let w0_ref = gfni_fold_octa_b25_c8_registers(blk_b.as_ptr().add(o0), w0, &cfold8, &b_kappa8);
                        let w1_ref = gfni_fold_octa_b25_c8_registers(blk_b.as_ptr().add(o1), w0 + 1, &cfold8, &b_kappa8);
                        let pair = gfni_fold_octa_b_pair2_c8_registers(
                            blk_b.as_ptr().add(o0),
                            blk_b.as_ptr().add(o1),
                            w0,
                            &cfold8,
                            &b_kappa8,
                        );
                        assert_eq!(f128x4_extract(pair[0]), f128x4_extract(w0_ref[0]), "b_pair2 w0_lo case={case} t={t} w0={w0}");
                        assert_eq!(f128x4_extract(pair[1]), f128x4_extract(w0_ref[1]), "b_pair2 w0_hi case={case} t={t} w0={w0}");
                        assert_eq!(f128x4_extract(pair[2]), f128x4_extract(w1_ref[0]), "b_pair2 w1_lo case={case} t={t} w0={w0}");
                        assert_eq!(f128x4_extract(pair[3]), f128x4_extract(w1_ref[1]), "b_pair2 w1_hi case={case} t={t} w0={w0}");
                        let pair_flat = gfni_fold_octa_b_pair2_flat_c8_registers(
                            blk_b.as_ptr().add(o0),
                            blk_b.as_ptr().add(o1),
                            w0,
                            &cfold8,
                            &b_kappa8,
                        );
                        assert_eq!(f128x4_extract(pair_flat[0]), f128x4_extract(w0_ref[0]), "b_pair2_flat w0_lo case={case} t={t} w0={w0}");
                        assert_eq!(f128x4_extract(pair_flat[1]), f128x4_extract(w0_ref[1]), "b_pair2_flat w0_hi case={case} t={t} w0={w0}");
                        assert_eq!(f128x4_extract(pair_flat[2]), f128x4_extract(w1_ref[0]), "b_pair2_flat w1_lo case={case} t={t} w0={w0}");
                        assert_eq!(f128x4_extract(pair_flat[3]), f128x4_extract(w1_ref[1]), "b_pair2_flat w1_hi case={case} t={t} w0={w0}");
                    }
                }
            }
            let (alen, blen) = (31 * lo / 16, 7 * lo / 4);
            let mut want_a = vec![vec![F128::ZERO; alen]; 8];
            let mut want_b = vec![vec![F128::ZERO; blen]; 8];
            let mut want = Vec::new();
            for lane in 0..8 {
                let mut la7 = [F128::ZERO; 18];
                let sums = unsafe {
                    fold3_from_packed_lookahead_c4_lm_wtab_b_canon_casc_x86::<false, true, true, true, 0, 3, true>(
                        canon_a[lane].as_ptr(), canon_b[lane].as_ptr(), 0,
                        &mut want_a[lane], &mut want_b[lane], lo, &cfold, rho3, &wt, &b_canon, &mut la7, kappa6,
                    )
                };
                want.push((sums, la7));
            }
            let eq_hi: [F128; 8] = std::array::from_fn(|_| F128::new(next(&mut s), next(&mut s)));
            let mut sums = [F128::ZERO; 8];
            let mut la7 = [F128::ZERO; 18];
            for lane in 0..8 {
                for k in 0..8 { sums[k] += eq_hi[lane] * want[lane].0[k]; }
                for k in 0..18 { la7[k] += eq_hi[lane] * want[lane].1[k]; }
            }
            for mode in 0..3usize {
                let mut got_a = vec![vec![F128::ZERO; alen]; 8];
                let mut got_b = vec![vec![F128::ZERO; blen]; 8];
                let outs: [(*mut F128, *mut F128); 8] =
                    std::array::from_fn(|lane| (got_a[lane].as_mut_ptr(), got_b[lane].as_mut_ptr()));
                let got = unsafe {
                    match mode {
                        0 => fold3_octa_blocks_casc_x86_impl::<false, true, true, false, false, false, false, false>(
                            blk_a.as_ptr(), blk_b.as_ptr(), &outs, &eq_hi, lo, &cfold8, &b_kappa8, &wt, &b_canon, kappa6,
                        ),
                        1 => fold3_octa_blocks_casc_x86_impl::<false, true, true, true, false, false, false, false>(
                            blk_a.as_ptr(), blk_b.as_ptr(), &outs, &eq_hi, lo, &cfold8, &b_kappa8, &wt, &b_canon, kappa6,
                        ),
                        _ => fold3_octa_blocks_casc_x86_impl::<false, true, true, true, true, false, false, false>(
                            blk_a.as_ptr(), blk_b.as_ptr(), &outs, &eq_hi, lo, &cfold8, &b_kappa8, &wt, &b_canon, kappa6,
                        ),
                    }
                };
                for lane in 0..8 {
                    assert_eq!(got_a[lane], want_a[lane], "a_out mode={mode} case={case} lane={lane}");
                    assert_eq!(got_b[lane], want_b[lane], "b_out mode={mode} case={case} lane={lane}");
                }
                assert_eq!(got.0, sums, "sums mode={mode} case={case}");
                assert_eq!(got.1, la7, "la7 mode={mode} case={case}");
            }

            // Also verify FAST_CLEAN (b7_pack_fast + a31_pack_fast + w_octa single-mul +
            // 64B-aligned NT_OUT=true) on production pair-duplicated cascade weights.
            let mut wt_pair = vec![F128::ZERO; lo];
            for g in 0..lo / 8 {
                let w0 = F128::new(next(&mut s), next(&mut s));
                let w1 = F128::new(next(&mut s), next(&mut s));
                for k in 0..4 {
                    let w = if k < 2 { w0 } else { w1 };
                    wt_pair[8 * g + k] = w;
                    wt_pair[8 * g + 4 + k] = w * x64;
                }
            }
            let mut ref_a = vec![vec![F128::ZERO; alen + 4]; 8];
            let mut ref_b = vec![vec![F128::ZERO; blen + 4]; 8];
            let mut fast_a = vec![vec![F128::ZERO; alen + 4]; 8];
            let mut fast_b = vec![vec![F128::ZERO; blen + 4]; 8];
            let align_off = |v: &Vec<F128>| {
                let rem = (v.as_ptr() as usize) & 63;
                if rem == 0 { 0 } else { (64 - rem) / 16 }
            };
            let ra_off: [usize; 8] = std::array::from_fn(|l| align_off(&ref_a[l]));
            let rb_off: [usize; 8] = std::array::from_fn(|l| align_off(&ref_b[l]));
            let fa_off: [usize; 8] = std::array::from_fn(|l| align_off(&fast_a[l]));
            let fb_off: [usize; 8] = std::array::from_fn(|l| align_off(&fast_b[l]));
            let ref_outs: [(*mut F128, *mut F128); 8] = std::array::from_fn(|l| unsafe {
                (ref_a[l].as_mut_ptr().add(ra_off[l]), ref_b[l].as_mut_ptr().add(rb_off[l]))
            });
            let fast_outs: [(*mut F128, *mut F128); 8] = std::array::from_fn(|l| unsafe {
                (fast_a[l].as_mut_ptr().add(fa_off[l]), fast_b[l].as_mut_ptr().add(fb_off[l]))
            });
            let want_pair = unsafe {
                fold3_octa_blocks_casc_x86_impl::<true, true, true, true, true, false, false, false>(
                    blk_a.as_ptr(), blk_b.as_ptr(), &ref_outs, &eq_hi, lo, &cfold8, &b_kappa8, &wt_pair, &b_canon, kappa6,
                )
            };
            for (il4, b_flat) in [(false, false), (true, false), (true, true)] {
                for l in 0..8 {
                    fast_a[l].fill(F128::ZERO);
                    fast_b[l].fill(F128::ZERO);
                }
                let got_pair = unsafe {
                    match (il4, b_flat) {
                        (true, true) => fold3_octa_blocks_casc_x86_impl::<true, true, true, true, true, true, true, true>(
                            blk_a.as_ptr(), blk_b.as_ptr(), &fast_outs, &eq_hi, lo, &cfold8, &b_kappa8, &wt_pair, &b_canon, kappa6,
                        ),
                        (true, false) => fold3_octa_blocks_casc_x86_impl::<true, true, true, true, true, true, true, false>(
                            blk_a.as_ptr(), blk_b.as_ptr(), &fast_outs, &eq_hi, lo, &cfold8, &b_kappa8, &wt_pair, &b_canon, kappa6,
                        ),
                        _ => fold3_octa_blocks_casc_x86_impl::<true, true, true, true, true, true, false, false>(
                            blk_a.as_ptr(), blk_b.as_ptr(), &fast_outs, &eq_hi, lo, &cfold8, &b_kappa8, &wt_pair, &b_canon, kappa6,
                        ),
                    }
                };
                for l in 0..8 {
                    assert_eq!(
                        fast_a[l][fa_off[l]..fa_off[l] + alen],
                        ref_a[l][ra_off[l]..ra_off[l] + alen],
                        "fast_clean il4={il4} b_flat={b_flat} a_out case={case} lane={l}"
                    );
                    assert_eq!(
                        fast_b[l][fb_off[l]..fb_off[l] + blen],
                        ref_b[l][rb_off[l]..rb_off[l] + blen],
                        "fast_clean il4={il4} b_flat={b_flat} b_out case={case} lane={l}"
                    );
                }
                assert_eq!(got_pair.0, want_pair.0, "fast_clean il4={il4} b_flat={b_flat} sums case={case}");
                assert_eq!(got_pair.1, want_pair.1, "fast_clean il4={il4} b_flat={b_flat} la7 case={case}");
            }
        }
    }
}

#[cfg(all(test,target_arch="x86_64",target_feature="avx512f",
    target_feature="avx512vbmi",target_feature="gfni",target_feature="vpclmulqdq"))]
mod r4_stream_tests {
    use super::*;
    fn next(s:&mut u64)->u64 { *s^=*s<<13;*s^=*s>>7;*s^=*s<<17;*s }
    #[test]
    fn r4_stream_matches_staged_unreduced() {
        use crate::field::gf2_128::x86_64::f128x4_extract;
        let mut s=0x1fea_35c6_7812_ef93;
        for _ in 0..4096 {
            let a:[F128;64]=std::array::from_fn(|_|F128::new(next(&mut s),next(&mut s)));
            let b:[F128;64]=std::array::from_fn(|_|F128::new(next(&mut s),next(&mut s)));
            for skip in [0,3,255] {
                unsafe {
                    let mut want=[WideGhashX4::zero();10];
                    let mut got=want;
                    r4_round4_batch_staged(a.as_ptr(),b.as_ptr(),&mut want,skip);
                    match skip {
                        0=>r4_round4_batch_stream::<0>(a.as_ptr(),b.as_ptr(),&mut got),
                        3=>r4_round4_batch_stream::<3>(a.as_ptr(),b.as_ptr(),&mut got),
                        _=>r4_round4_batch_stream::<255>(a.as_ptr(),b.as_ptr(),&mut got),
                    }
                    for k in 0..10 {
                        for (x,y) in [(got[k].lo,want[k].lo),(got[k].hi,want[k].hi),(got[k].mid,want[k].mid)] {
                            assert_eq!(f128x4_extract(x),f128x4_extract(y),"skip={skip} corner={k}");
                        }
                    }
                }
            }
        }
    }
}

#[cfg(all(test,target_arch="x86_64",target_feature="avx512f",
    target_feature="avx512vbmi",target_feature="gfni",target_feature="vpclmulqdq"))]
mod r4_canonical_pair_tests {
    use super::*;
    fn next(s:&mut u64)->u64 { *s^=*s<<13;*s^=*s>>7;*s^=*s<<17;*s }
    #[test]
    fn r4_canonical_pair_matches_complete_chunk() {
        let mut s=0xa30b_e153_76fc_905d;
        for lo in [128usize,256,512,4096] { for row_base in [0usize,256] { for _ in 0..8 {
            let bytes=(row_base+2*lo)*8;
            let a:Vec<u8>=(0..bytes).map(|_|next(&mut s) as u8).collect();
            let b:Vec<u8>=(0..bytes).map(|_|next(&mut s) as u8).collect();
            let mut field=||F128::new(next(&mut s),next(&mut s));
            let lane=std::array::from_fn(|_|field());
            let even=field();let odd=field();
            let lw=R4LaneWeights { lv4:[even,odd,even,odd],lv4_odd:std::array::from_fn(|_|field()) };
            let am=std::array::from_fn(|_|R2FoldMats(std::array::from_fn(|_|next(&mut s))));
            let bm=(0..lo/32).map(|_|R2FoldMats(std::array::from_fn(|_|next(&mut s)))).collect();
            let bk=R2EqBake { a_mats:am,b_mats:bm,b_scale:vec![F128::ONE;lo/32],lane,canonical_elide:true, a_odd: Vec::new(), b_kappa: Vec::new() };
            unsafe {
                let want=round2_lookahead_chunk_baked_elide_r4_impl::<false, false, false, false, false>(a.as_ptr(),b.as_ptr(),row_base,lo,&bk,&lw);
                let got=round2_lookahead_chunk_baked_elide_r4_impl::<true, false, false, false, false>(a.as_ptr(),b.as_ptr(),row_base,lo,&bk,&lw);
                assert_eq!(r2_r4_finish(&got.0,&got.1,&bk,&lw),r2_r4_finish(&want.0,&want.1,&bk,&lw),"lo={lo} row_base={row_base}");
                let other=R4LaneWeights { lv4:[even,odd,even+F128::ONE,odd],lv4_odd:lw.lv4_odd };
                let want=round2_lookahead_chunk_baked_elide_r4_impl::<false, false, false, false, false>(a.as_ptr(),b.as_ptr(),row_base,lo,&bk,&other);
                let want=r2_r4_finish(&want.0,&want.1,&bk,&other);
                let got=round2_lookahead_chunk_baked_elide_r4_x86(a.as_ptr(),b.as_ptr(),row_base,lo,&bk,&other,false);
                assert_eq!(got,want,"non-periodic lane weights must retain the original route");
            }
        }}}
    }

    #[test]
    fn b7_octet_kernel_matches_full_layout() {
        let mut s=0xb7b7_0c7e_1a2b_3c4du64;
        for lo in [16usize, 32, 64] { for _ in 0..4 {
            let n_in = 16 * lo; // inputs per chunk (octet layout), 32 per block
            let mut field=||F128::new(next(&mut s),next(&mut s));
            let kc: [F128; 4] = std::array::from_fn(|_| field());
            let a: Vec<F128> = (0..n_in).map(|_| field()).collect();
            let mut b: Vec<F128> = (0..n_in).map(|_| field()).collect();
            for blk in 0..n_in / 32 {
                b[32 * blk] = kc[0];          // ZMM 0 lane 0
                b[32 * blk + 4] = kc[1];      // ZMM 1 lane 0
                b[32 * blk + 24 + 3] = kc[2]; // ZMM 6 lane 3
                b[32 * blk + 28 + 3] = kc[3]; // ZMM 7 lane 3
            }
            let mut b7 = Vec::with_capacity(7 * n_in / 8);
            for blk in 0..n_in / 32 {
                let z = |j: usize, g: usize| b[32 * blk + 4 * j + g];
                for j in 2..6 { for g in 0..4 { b7.push(z(j, g)); } }
                b7.extend([z(0,1), z(0,2), z(0,3), z(6,0)]);
                b7.extend([z(1,1), z(1,2), z(1,3), z(7,0)]);
                b7.extend([z(6,1), z(6,2), z(7,1), z(7,2)]);
            }
            let rho = [field(), field(), field()];
            let wt: Vec<F128> = (0..lo).map(|_| field()).collect();
            let b7_ref = &b7;
            let run = |b7: bool| {
                let mut ao = vec![F128::ZERO; 2 * lo];
                let mut bo = vec![F128::ZERO; 2 * lo];
                let sums = unsafe {
                    if b7 {
                        fold3_oct_and_message_lookahead_wtab_x86::<false, false, true, false>(
                            a.as_ptr(), b7_ref.as_ptr(), ao.as_mut_ptr(), bo.as_mut_ptr(), rho, lo, &wt, &kc)
                    } else {
                        fold3_oct_and_message_lookahead_wtab_x86::<false, false, false, false>(
                            a.as_ptr(), b.as_ptr(), ao.as_mut_ptr(), bo.as_mut_ptr(), rho, lo, &wt, &kc)
                    }
                };
                (sums, ao, bo)
            };
            assert_eq!(run(true), run(false), "lo={lo}");
        }}
    }

    #[test]
    fn r2_merged_products_match_unmerged() {
        use crate::field::gf2_128::x86_64::f128x4_extract;
        use core::arch::x86_64::__m512i;
        let flat = |r: ([__m512i; 8], [__m512i; 10])| -> Vec<F128> {
            unsafe { r.0.iter().chain(r.1.iter()).flat_map(|v| f128x4_extract(*v)).collect() }
        };
        let mut s=0x5eed_0f02_91be_77a1u64;
        for lo in [128usize,256,512,4096] { for row_base in [0usize,256] { for _ in 0..4 {
            let bytes=(row_base+2*lo)*8;
            let a:Vec<u8>=(0..bytes).map(|_|next(&mut s) as u8).collect();
            let b:Vec<u8>=(0..bytes).map(|_|next(&mut s) as u8).collect();
            let mut field=||F128::new(next(&mut s),next(&mut s));
            let lane=std::array::from_fn(|_|field());
            let even=field();let odd=field();
            let lw=R4LaneWeights { lv4:[even,odd,even,odd],lv4_odd:std::array::from_fn(|_|field()) };
            let am=std::array::from_fn(|_|R2FoldMats(std::array::from_fn(|_|next(&mut s))));
            let bm=(0..lo/32).map(|_|R2FoldMats(std::array::from_fn(|_|next(&mut s)))).collect();
            let bk=R2EqBake { a_mats:am,b_mats:bm,b_scale:vec![F128::ONE;lo/32],lane,canonical_elide:true, a_odd: Vec::new(), b_kappa: Vec::new() };
            unsafe {
                let (ap, bp) = (a.as_ptr(), b.as_ptr());
                let want = flat(round2_lookahead_chunk_baked_elide_r4_impl::<true, true, true, false, false>(ap,bp,row_base,lo,&bk,&lw));
                let got = flat(round2_lookahead_chunk_baked_elide_r4_impl::<true, true, true, true, false>(ap,bp,row_base,lo,&bk,&lw));
                assert_eq!(got, want, "merge ys lo={lo} row_base={row_base}");
                let got = flat(round2_lookahead_chunk_baked_elide_r4_impl::<true, true, true, true, true>(ap,bp,row_base,lo,&bk,&lw));
                assert_eq!(got, want, "c1 split lo={lo} row_base={row_base}");
                let want = flat(round2_lookahead_chunk_baked_elide_r4_impl::<true, false, false, false, false>(ap,bp,row_base,lo,&bk,&lw));
                let got = flat(round2_lookahead_chunk_baked_elide_r4_impl::<true, false, false, true, false>(ap,bp,row_base,lo,&bk,&lw));
                assert_eq!(got, want, "merge lo={lo} row_base={row_base}");
            }
        }}}
    }

    #[cfg(all(
        target_arch = "x86_64",
        target_feature = "avx512f",
        target_feature = "avx512bw",
        target_feature = "gfni",
        target_feature = "vpclmulqdq"
    ))]
    #[test]
    fn tail_lv1_split_gfni_matches_legacy() {
        use crate::field::gf2_128::x86_64::{f128x4_extract, f128x4_loadu, ghash_shift64_x4};
        let mut s = 0xfeed_face_1234_9876u64;
        let mut f = || F128::new(next(&mut s), next(&mut s));
        // 1. Direct check of 7-uop gf2_128_reduce_x4_gfni vs clmul reduction on 512 random ZMM pairs.
        unsafe {
            for _ in 0..512 {
                let a = [f(), f(), f(), f()];
                let b = [f(), f(), f(), f()];
                let va = f128x4_loadu(a.as_ptr());
                let vb = f128x4_loadu(b.as_ptr());
                let want = f128x4_extract(gf2_128_reduce_x4_sel::<false>(va, vb));
                let got = f128x4_extract(gf2_128_reduce_x4_sel::<true>(va, vb));
                assert_eq!(got, want, "gf2_128_reduce_x4_gfni mismatch");
            }
        }
        // 2. Full kernel comparison on (NT_OUT=false, OUT_LM=true, B7=true, A31=true) in-place & out-of-place.
        for lo in [16usize, 32, 64] {
            let chunk_in_a = 31 * lo / 2;
            let chunk_in_b = 14 * lo;
            let a_src: Vec<F128> = (0..chunk_in_a).map(|_| f()).collect();
            let b_src: Vec<F128> = (0..chunk_in_b).map(|_| f()).collect();
            let rho = [f(), f(), f()];
            let kc = [f(), f(), f(), f()];
            let mut wt = vec![F128::ZERO; lo];
            for g in 0..lo / 8 {
                let ws = [f(), f(), f(), f()];
                unsafe {
                    let v = f128x4_loadu(ws.as_ptr());
                    let v64 = ghash_shift64_x4(v);
                    core::arch::x86_64::_mm512_storeu_si512(wt.as_mut_ptr().add(8 * g).cast(), v);
                    core::arch::x86_64::_mm512_storeu_si512(wt.as_mut_ptr().add(8 * g + 4).cast(), v64);
                }
            }
            let run_mode = |mode: u8| -> ([F128; 8], Vec<F128>, Vec<F128>) {
                let mut a_buf = a_src.clone();
                let mut b_buf = b_src.clone();
                let sums = unsafe {
                    match mode {
                        0 => {
                            // Force legacy path directly via fold32_oct_regs_to_4 reference:
                            let mut ao = vec![F128::ZERO; 2 * lo];
                            let mut bo = vec![F128::ZERO; 2 * lo];
                            let s0 = fold3_oct_and_message_lookahead_wtab_x86_split::<false, true, true, true, false, false>(
                                a_buf.as_ptr(), b_buf.as_ptr(), ao.as_mut_ptr(), bo.as_mut_ptr(), rho, lo, &wt, &kc,
                            );
                            a_buf[..2 * lo].copy_from_slice(&ao);
                            b_buf[..2 * lo].copy_from_slice(&bo);
                            s0
                        }
                        1 => fold3_oct_and_message_lookahead_wtab_x86_split::<false, true, true, true, false, false>(
                            a_buf.as_ptr(), b_buf.as_ptr(), a_buf.as_mut_ptr(), b_buf.as_mut_ptr(), rho, lo, &wt, &kc,
                        ),
                        2 => fold3_oct_and_message_lookahead_wtab_x86_split::<false, true, true, true, true, false>(
                            a_buf.as_ptr(), b_buf.as_ptr(), a_buf.as_mut_ptr(), b_buf.as_mut_ptr(), rho, lo, &wt, &kc,
                        ),
                        _ => fold3_oct_and_message_lookahead_wtab_x86_split::<false, true, true, true, true, true>(
                            a_buf.as_ptr(), b_buf.as_ptr(), a_buf.as_mut_ptr(), b_buf.as_mut_ptr(), rho, lo, &wt, &kc,
                        ),
                    }
                };
                (sums, a_buf[..2 * lo].to_vec(), b_buf[..2 * lo].to_vec())
            };
            // Also verify fold32_oct_regs_to_4_split against legacy fold32_oct_regs_to_4 directly.
            unsafe {
                let bc = |t: F128| {
                    core::arch::x86_64::_mm512_broadcast_i32x4(
                        core::arch::x86_64::_mm_set_epi64x(t.hi as i64, t.lo as i64),
                    )
                };
                let r = [bc(rho[0]), bc(rho[1]), bc(rho[0]*rho[1]), bc(rho[2]), bc(rho[0]*rho[2]), bc(rho[1]*rho[2]), bc(rho[0]*rho[1]*rho[2])];
                let r64: [core::arch::x86_64::__m512i; 7] = core::array::from_fn(|i| ghash_shift64_x4(r[i]));
                let xs: [core::arch::x86_64::__m512i; 8] = core::array::from_fn(|_| {
                    let v = [f(), f(), f(), f()];
                    f128x4_loadu(v.as_ptr())
                });
                let ref_v = f128x4_extract(fold32_oct_regs_to_4(xs, &r));
                let s0 = f128x4_extract(fold32_oct_regs_to_4_split::<false>(xs, &r, &r64));
                let s1 = f128x4_extract(fold32_oct_regs_to_4_split::<true>(xs, &r, &r64));
                assert_eq!(s0, ref_v, "split<false> != legacy fold32");
                assert_eq!(s1, ref_v, "split<true> != legacy fold32");
            }
            let r0 = run_mode(0);
            let r1 = run_mode(1);
            let r2 = run_mode(2);
            let r3 = run_mode(3);
            assert_eq!(r1, r0, "in-place split<false> != out-of-place lo={lo}");
            assert_eq!(r2, r0, "in-place split<true> != split<false> lo={lo}");
            assert_eq!(r3, r0, "in-place fast_b7_nt != split<false> lo={lo}");

            // Also verify 64B-aligned NT_OUT=true path and b7_unpack_fast directly.
            #[repr(C, align(64))]
            #[derive(Clone, Copy)]
            struct F128x4([F128; 4]);
            let mut ao_ref = vec![F128x4([F128::ZERO; 4]); lo / 2];
            let mut bo_ref = vec![F128x4([F128::ZERO; 4]); lo / 2];
            let mut ao_fast = vec![F128x4([F128::ZERO; 4]); lo / 2];
            let mut bo_fast = vec![F128x4([F128::ZERO; 4]); lo / 2];
            let (s_ref, s_fast) = unsafe {
                let a = fold3_oct_and_message_lookahead_wtab_x86_split::<true, true, true, true, true, false>(
                    a_src.as_ptr(), b_src.as_ptr(), ao_ref.as_mut_ptr().cast(), bo_ref.as_mut_ptr().cast(), rho, lo, &wt, &kc,
                );
                let b = fold3_oct_and_message_lookahead_wtab_x86_split::<true, true, true, true, true, true>(
                    a_src.as_ptr(), b_src.as_ptr(), ao_fast.as_mut_ptr().cast(), bo_fast.as_mut_ptr().cast(), rho, lo, &wt, &kc,
                );
                (a, b)
            };
            assert_eq!(s_fast, s_ref, "NT fast_b7_nt sums mismatch lo={lo}");
            for i in 0..lo / 2 {
                assert_eq!(ao_fast[i].0, ao_ref[i].0, "NT fast_b7_nt a_out mismatch lo={lo} i={i}");
                assert_eq!(bo_fast[i].0, bo_ref[i].0, "NT fast_b7_nt b_out mismatch lo={lo} i={i}");
            }
            unsafe {
                let bc = |t: F128| {
                    core::arch::x86_64::_mm512_broadcast_i32x4(
                        core::arch::x86_64::_mm_set_epi64x(t.hi as i64, t.lo as i64),
                    )
                };
                let kv = f128x4_loadu(kc.as_ptr());
                let (kv0, kv1, kv6, kv7) = (bc(kc[0]), bc(kc[1]), bc(kc[2]), bc(kc[3]));
                for k in 0..16usize {
                    let want = b7_unpack(b_src.as_ptr().add(28 * k), kv, kv6, kv7);
                    let got = b7_unpack_fast(b_src.as_ptr().add(28 * k), kv0, kv1, kv6, kv7);
                    for z in 0..8 {
                        assert_eq!(f128x4_extract(got[z]), f128x4_extract(want[z]), "b7_unpack_fast lo={lo} k={k} z={z}");
                    }
                }
            }
        }
    }

    #[cfg(all(
        target_arch = "x86_64",
        target_feature = "avx512f",
        target_feature = "avx512vbmi",
        target_feature = "vpclmulqdq",
        target_feature = "gfni"
    ))]
    #[test]
    fn gfni_fold64_four_maps_bcast_packed_matches_staged() {
        use core::arch::x86_64::*;
        let mut s = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = || {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            s
        };
        let affine_byte = |x: u8, mat: u64| -> u8 {
            let mut out = 0u8;
            for i in 0..8 {
                let row = ((mat >> ((7 - i) * 8)) & 0xFF) as u8;
                out |= (((row & x).count_ones() & 1) as u8) << i;
            }
            out
        };
        #[rustfmt::skip]
        const BT: [i8; 64] = [
            0, 8, 16, 24, 32, 40, 48, 56, 1, 9, 17, 25, 33, 41, 49, 57,
            2, 10, 18, 26, 34, 42, 50, 58, 3, 11, 19, 27, 35, 43, 51, 59,
            4, 12, 20, 28, 36, 44, 52, 60, 5, 13, 21, 29, 37, 45, 53, 61,
            6, 14, 22, 30, 38, 46, 54, 62, 7, 15, 23, 31, 39, 47, 55, 63,
        ];
        for _ in 0..8 {
            let rows: [[u64; 64]; 4] = core::array::from_fn(|_| core::array::from_fn(|_| next()));
            let mats: [[u64; 128]; 4] = core::array::from_fn(|_| core::array::from_fn(|_| next()));
            let mut want = [F128::ZERO; 64];
            for slot in 0..64 {
                let mut ob = [0u8; 16];
                for m in 0..4 {
                    let r = rows[m][slot];
                    for j in 0..8 {
                        let xb = ((r >> (8 * j)) & 0xFF) as u8;
                        for k in 0..16 {
                            ob[k] ^= affine_byte(xb, mats[m][j * 16 + k]);
                        }
                    }
                }
                want[slot] = F128::new(
                    u64::from_le_bytes(ob[..8].try_into().unwrap()),
                    u64::from_le_bytes(ob[8..].try_into().unwrap()),
                );
            }
            let mut packed = [[0u64; 64]; 4];
            unsafe {
                let bt = _mm512_loadu_si512(BT.as_ptr().cast());
                for m in 0..4 {
                    for g in 0..8 {
                        let v = _mm512_loadu_si512(rows[m].as_ptr().add(8 * g).cast());
                        let p = _mm512_permutexvar_epi8(bt, v);
                        _mm512_storeu_si512(packed[m].as_mut_ptr().add(8 * g).cast(), p);
                    }
                }
                let mut planes = [_mm512_setzero_si512(); 16];
                let mut out_staged = [F128::ZERO; 64];
                gfni_fold64_four_maps_staged(
                    rows[0].as_ptr().cast(),
                    &mats[0],
                    rows[1].as_ptr().cast(),
                    &mats[1],
                    rows[2].as_ptr().cast(),
                    &mats[2],
                    rows[3].as_ptr().cast(),
                    &mats[3],
                    out_staged.as_mut_ptr(),
                    planes.as_mut_ptr(),
                );
                assert_eq!(out_staged, want, "gfni_fold64_four_maps_staged mismatch");

                let mut out_bcast = [F128::ZERO; 64];
                gfni_fold64_four_maps_bcast_packed(
                    packed[0].as_ptr().cast(),
                    &mats[0],
                    packed[1].as_ptr().cast(),
                    &mats[1],
                    packed[2].as_ptr().cast(),
                    &mats[2],
                    packed[3].as_ptr().cast(),
                    &mats[3],
                    out_bcast.as_mut_ptr(),
                    planes.as_mut_ptr(),
                );
                assert_eq!(out_bcast, want, "gfni_fold64_four_maps_bcast_packed mismatch");

                let f_in: [F128; 64] = core::array::from_fn(|_| F128::new(next(), next()));
                let mut want_u0 = F128::ZERO;
                let mut want_u2 = F128::ZERO;
                for i in (0..64).step_by(2) {
                    want_u0 += f_in[i] * want[i];
                    want_u2 += (f_in[i] + f_in[i + 1]) * (want[i] + want[i + 1]);
                }
                let mut out_sp0 = [F128::ZERO; 64];
                let z = gfni_fold_four_maps_bcast_singlepass::<false>(
                    packed[0].as_ptr(),
                    &mats[0],
                    packed[1].as_ptr(),
                    &mats[1],
                    packed[2].as_ptr(),
                    &mats[2],
                    packed[3].as_ptr(),
                    &mats[3],
                    out_sp0.as_mut_ptr(),
                    core::ptr::null(),
                    64,
                );
                assert_eq!(out_sp0, want, "gfni_fold_four_maps_bcast_singlepass<false> mismatch");
                assert_eq!(z, (F128::ZERO, F128::ZERO));

                let mut out_sp1 = [F128::ZERO; 64];
                let (got_u0, got_u2) = gfni_fold_four_maps_bcast_singlepass::<true>(
                    packed[0].as_ptr(),
                    &mats[0],
                    packed[1].as_ptr(),
                    &mats[1],
                    packed[2].as_ptr(),
                    &mats[2],
                    packed[3].as_ptr(),
                    &mats[3],
                    out_sp1.as_mut_ptr(),
                    f_in.as_ptr(),
                    64,
                );
                assert_eq!(out_sp1, want, "gfni_fold_four_maps_bcast_singlepass<true> out mismatch");
                assert_eq!((got_u0, got_u2), (want_u0, want_u2), "gfni_fold_four_maps_bcast_singlepass<true> msg mismatch");
            }
        }
    }

    #[cfg(all(
        target_arch = "x86_64",
        target_feature = "avx512f",
        target_feature = "avx512bw",
        target_feature = "avx512vbmi",
        target_feature = "vpclmulqdq",
        target_feature = "gfni"
    ))]
    #[test]
    fn tail_lv2_split_gfni_matches_legacy() {
        use crate::field::gf2_128::x86_64::ghash_shift64_x4;
        let mut s = 0x517c_c1b7_2722_0a95u64;
        let mut next = || {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            s
        };
        let mut f = || F128::new(next(), next());
        for lo in [16usize, 32] {
            let a_in: Vec<F128> = (0..8 * lo).map(|_| f()).collect();
            let b_in: Vec<F128> = (0..8 * lo).map(|_| f()).collect();
            let (ra, rb, kappa) = (f(), f(), f());
            let mut wt = vec![F128::ZERO; lo];
            for g in 0..lo / 8 {
                let ws = [f(), f(), f(), f()];
                unsafe {
                    let v = f128x4_loadu(ws.as_ptr());
                    let v64 = ghash_shift64_x4(v);
                    core::arch::x86_64::_mm512_storeu_si512(wt.as_mut_ptr().add(8 * g).cast(), v);
                    core::arch::x86_64::_mm512_storeu_si512(wt.as_mut_ptr().add(8 * g + 4).cast(), v64);
                }
            }
            for casc in [false, true] {
                let mut ao0 = vec![F128::ZERO; 2 * lo + 4];
                let mut bo0 = vec![F128::ZERO; 2 * lo + 4];
                let mut ao1 = vec![F128::ZERO; 2 * lo + 4];
                let mut bo1 = vec![F128::ZERO; 2 * lo + 4];
                let mut ao2 = vec![F128::ZERO; 2 * lo + 4];
                let mut bo2 = vec![F128::ZERO; 2 * lo + 4];
                let align_off = |v: &Vec<F128>| {
                    let rem = (v.as_ptr() as usize) & 63;
                    if rem == 0 { 0 } else { (64 - rem) / 16 }
                };
                let (o0a, o0b) = (align_off(&ao0), align_off(&bo0));
                let (o1a, o1b) = (align_off(&ao1), align_off(&bo1));
                let (o2a, o2b) = (align_off(&ao2), align_off(&bo2));
                let mut la0 = [F128::ZERO; 18];
                let mut la1 = [F128::ZERO; 18];
                let mut la2 = [F128::ZERO; 18];
                let (s0, s1, s2) = unsafe {
                    if casc {
                        (
                            fold2_and_message_lookahead_defer_wtab_casc_x86_impl::<
                                false, true, false, true, false, false,
                            >(
                                a_in.as_ptr(), b_in.as_ptr(), ao0.as_mut_ptr().add(o0a), bo0.as_mut_ptr().add(o0b),
                                ra, rb, lo, &wt, &mut la0, kappa,
                            ),
                            fold2_and_message_lookahead_defer_wtab_casc_x86_impl::<
                                false, true, false, true, true, false,
                            >(
                                a_in.as_ptr(), b_in.as_ptr(), ao1.as_mut_ptr().add(o1a), bo1.as_mut_ptr().add(o1b),
                                ra, rb, lo, &wt, &mut la1, kappa,
                            ),
                            fold2_and_message_lookahead_defer_wtab_casc_x86_impl::<
                                true, true, false, true, true, true,
                            >(
                                a_in.as_ptr(), b_in.as_ptr(), ao2.as_mut_ptr().add(o2a), bo2.as_mut_ptr().add(o2b),
                                ra, rb, lo, &wt, &mut la2, kappa,
                            ),
                        )
                    } else {
                        (
                            fold2_and_message_lookahead_defer_wtab_casc_x86_impl::<
                                false, true, true, false, false, false,
                            >(
                                a_in.as_ptr(), b_in.as_ptr(), ao0.as_mut_ptr().add(o0a), bo0.as_mut_ptr().add(o0b),
                                ra, rb, lo, &wt, &mut la0, kappa,
                            ),
                            fold2_and_message_lookahead_defer_wtab_casc_x86_impl::<
                                false, true, true, false, true, false,
                            >(
                                a_in.as_ptr(), b_in.as_ptr(), ao1.as_mut_ptr().add(o1a), bo1.as_mut_ptr().add(o1b),
                                ra, rb, lo, &wt, &mut la1, kappa,
                            ),
                            fold2_and_message_lookahead_defer_wtab_casc_x86_impl::<
                                true, true, true, false, true, true,
                            >(
                                a_in.as_ptr(), b_in.as_ptr(), ao2.as_mut_ptr().add(o2a), bo2.as_mut_ptr().add(o2b),
                                ra, rb, lo, &wt, &mut la2, kappa,
                            ),
                        )
                    }
                };
                assert_eq!(
                    (s1, la1, &ao1[o1a..o1a + 2 * lo], &bo1[o1b..o1b + 2 * lo]),
                    (s0, la0, &ao0[o0a..o0a + 2 * lo], &bo0[o0b..o0b + 2 * lo]),
                    "tail_lv2 split_gfni mismatch lo={lo} casc={casc}"
                );
                assert_eq!(
                    (s2, la2, &ao2[o2a..o2a + 2 * lo], &bo2[o2b..o2b + 2 * lo]),
                    (s0, la0, &ao0[o0a..o0a + 2 * lo], &bo0[o0b..o0b + 2 * lo]),
                    "tail_lv2 kstar_nt mismatch lo={lo} casc={casc}"
                );
            }
        }
    }
}

