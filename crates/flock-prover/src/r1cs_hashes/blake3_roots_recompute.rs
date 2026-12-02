//! Experimental roots-only BLAKE3 recomputation, using the inherited exact
//! round schedule and packed wire encoding. Each callback owns a full tile.
use super::*;

struct RootDrain8<'a> {
    roots: root_emit::RootOctaWriter<'a>,
    stage: *mut V8,
}
impl RootDrain8<'_> {
    unsafe fn drain_range_gen<const R: bool>(&mut self, base: usize, ring: usize, words: usize) {
        unsafe {
            self.roots.emit_z_range(base, ring, words, self.stage);
        }
    }
}
struct RootW8<'t, const FLUSH: bool, const RANKED_CLOSED: bool = false> {
    pending: V8,
    stage: *mut V8,
    drain: *mut RootDrain8<'t>,
}

impl<'t, const FLUSH: bool, const RANKED_CLOSED: bool> RootW8<'t, FLUSH, RANKED_CLOSED> {
    #[inline(always)]
    fn at(stage: *mut V8, pending: V8, drain: *mut RootDrain8<'t>) -> Self {
        Self {
            pending,
            stage,
            drain,
        }
    }

    #[inline(always)]
    unsafe fn write_word<const WORD: usize>(&mut self, v: V8) {
        unsafe {
            store_v8(self.stage.add(WORD & (RING_WORDS - 1)) as *mut u32, v);
            if FLUSH && WORD % RING_WORDS == RING_WORDS - 1 {
                // Words 0..15 cannot be published until the final chaining
                // value is known.  The first rolling epoch therefore starts
                // at word 16; later epochs cover their complete 128 words.
                if WORD + 1 == RING_WORDS {
                    (*self.drain).drain_range_gen::<RANKED_CLOSED>(16, 16, RING_WORDS - 16);
                } else {
                    (*self.drain).drain_range_gen::<RANKED_CLOSED>(
                        WORD + 1 - RING_WORDS,
                        0,
                        RING_WORDS,
                    );
                }
            }
        }
    }

    #[inline(always)]
    unsafe fn push<const USED: i32, const WIDTH: i32, const BACK: i32, const WORD: usize>(
        &mut self,
        v: V8,
    ) {
        const {
            assert!(USED >= 0 && USED < 32);
            assert!(WIDTH == 31 || WIDTH == 32);
            assert!(BACK >= 1 && BACK < 32);
            assert!(WORD < U32_PER_BLOCK);
        }
        debug_assert!(USED + WIDTH <= 32 || BACK == 32 - USED);
        unsafe {
            #[cfg(all(target_feature = "avx512vbmi2", target_feature = "avx512vl"))]
            {
                // Every u>0 push crosses a word boundary because WIDTH is 31
                // or 32.  VPSHLD supplies the old high-aligned pending bits
                // from its second source while shifting the new field left.
                if USED == 0 {
                    if WIDTH == 32 {
                        self.write_word::<WORD>(v);
                        self.pending = dup_u32(0);
                    } else {
                        // 31 pending low bits, moved to bits 1..31.
                        self.pending = shl_v8::<1>(v);
                    }
                } else {
                    let out = _mm256_shldi_epi32::<USED>(v, self.pending);
                    self.write_word::<WORD>(out);
                    // A crossed 31-bit field leaves u-1 low bits; high-aligning
                    // them is exactly v<<1.  A 32-bit field leaves u bits, so
                    // v itself already is the high-aligned representation.
                    self.pending = if WIDTH == 31 { shl_v8::<1>(v) } else { v };
                }
            }
            #[cfg(not(all(target_feature = "avx512vbmi2", target_feature = "avx512vl")))]
            {
                if USED == 0 {
                    if WIDTH == 32 {
                        self.write_word::<WORD>(v);
                        self.pending = dup_u32(0);
                    } else {
                        self.pending = v;
                    }
                } else if USED + WIDTH < 32 {
                    self.pending = vsli_v8::<USED>(self.pending, v);
                } else {
                    let out = vsli_v8::<USED>(self.pending, v);
                    self.write_word::<WORD>(out);
                    if USED + WIDTH == 32 {
                        self.pending = dup_u32(0);
                    } else {
                        self.pending = shr_v8::<BACK>(v);
                    }
                }
            }
        }
    }

    #[inline(always)]
    unsafe fn finish(&mut self) {
        const {
            assert!(USEFUL_BITS % 32 == 17);
        }
        unsafe {
            // The ranked stream finishes with 17 pending bits.  The VBMI2
            // representation holds those bits in 15..31; the incumbent
            // fallback is already low-aligned.
            #[cfg(all(target_feature = "avx512vbmi2", target_feature = "avx512vl"))]
            let pending = packer_high_to_low::<15>(self.pending);
            #[cfg(not(all(target_feature = "avx512vbmi2", target_feature = "avx512vl")))]
            let pending = self.pending;
            self.write_word::<LAST_WORD>(pending);
        }
    }
}

#[inline(never)]
unsafe fn recompute_octa(prepared: &PreparedInputs, roots: root_emit::RootOctaWriter<'_>) {
    unsafe {
        let cv_v = &prepared.cv;
        let m = &prepared.message;
        let tlo = prepared.counter_lo;
        let thi = prepared.counter_hi;
        let blen = prepared.block_len;
        let flags = prepared.flags;

        let mut state: [V8; 16] = [
            cv_v[0],
            cv_v[1],
            cv_v[2],
            cv_v[3],
            cv_v[4],
            cv_v[5],
            cv_v[6],
            cv_v[7],
            dup_u32(BLAKE3_IV[0]),
            dup_u32(BLAKE3_IV[1]),
            dup_u32(BLAKE3_IV[2]),
            dup_u32(BLAKE3_IV[3]),
            tlo,
            thi,
            blen,
            flags,
        ];

        let mut ast = core::mem::MaybeUninit::<[V8; RING_WORDS]>::uninit();
        let ast = ast.as_mut_ptr().cast::<V8>();
        let mut drain = RootDrain8 { roots, stage: ast };
        let one = dup_u32(1);
        let chain: [V8; 20] = [
            m[0], m[1], m[2], m[3], m[4], m[5], m[6], m[7], m[8], m[9], m[10], m[11], m[12], m[13],
            m[14], m[15], tlo, thi, blen, flags,
        ];
        // Words 16..35 are available before the rounds. Retain them in the
        // rolling epochs; the writer publishes each epoch when it completes
        // that epoch's last word.
        for k in 0..20usize {
            let v = if k == 0 {
                or_v8(one, shl_v8::<1>(chain[0]))
            } else {
                or_v8(shr_v8::<31>(chain[k - 1]), shl_v8::<1>(chain[k]))
            };
            let w = 16 + k;
            store_v8(ast.add(w & (RING_WORDS - 1)) as *mut u32, v);
        }
        // The round stream starts at word `PROLOGUE_WORDS + 16`, so a first
        // epoch that ends inside the prologue never reaches the writers'
        // epoch boundary — publish it here instead. Constant-folded away for
        // every ring long enough to reach the round stream.
        if RING_WORDS <= PROLOGUE_WORDS + 16 {
            drain.drain_range_gen::<true>(16, 16, RING_WORDS - 16);
        }

        let pending_bit = packer_initial_bit(shr_v8::<31>(flags));
        let drain_ptr = &mut drain as *mut RootDrain8;
        let mut wa = RootW8::<true, true>::at(ast, pending_bit, drain_ptr);

        macro_rules! g {
            ($g:expr, $la:literal, $lb:literal, $lc:literal, $ld:literal,
             $mx:literal, $my:literal) => {{
                let (t0, p0) = add_root8(state[$la], state[$lb]);
                pushf8!(wa, GS_BASE + G_STRIDE * $g + REC_C0, 31, p0);
                let (a1, p1) = add_root8(t0, m[$mx]);
                pushf8!(wa, GS_BASE + G_STRIDE * $g + REC_C1, 31, p1);
                let d1 = xor_rotr8::<16, 16>(state[$ld], a1);
                let (c1s, p2) = add_root8(state[$lc], d1);
                pushf8!(wa, GS_BASE + G_STRIDE * $g + REC_C2, 31, p2);
                let b1 = xor_rotr8::<12, 20>(state[$lb], c1s);
                let (t1, p3) = add_root8(a1, b1);
                pushf8!(wa, GS_BASE + G_STRIDE * $g + REC_C3, 31, p3);
                let (a2, p4) = add_root8(t1, m[$my]);
                pushf8!(wa, GS_BASE + G_STRIDE * $g + REC_C4, 31, p4);
                let d2 = xor_rotr8::<8, 24>(d1, a2);
                let (c2s, p5) = add_root8(c1s, d2);
                pushf8!(wa, GS_BASE + G_STRIDE * $g + REC_C5, 31, p5);
                let bn = xor_rotr8::<7, 25>(b1, c2s);
                pushf8!(wa, GS_BASE + G_STRIDE * $g + REC_LIN0, 32, bn);
                pushf8!(wa, GS_BASE + G_STRIDE * $g + REC_LIN1, 32, d2);
                state[$la] = a2;
                state[$lb] = bn;
                state[$lc] = c2s;
                state[$ld] = d2;
            }};
        }
        macro_rules! round {
            ($gb:literal, $m0:literal, $m1:literal, $m2:literal, $m3:literal,
             $m4:literal, $m5:literal, $m6:literal, $m7:literal,
             $m8:literal, $m9:literal, $m10:literal, $m11:literal,
             $m12:literal, $m13:literal, $m14:literal, $m15:literal) => {{
                g!($gb, 0, 4, 8, 12, $m0, $m1);
                g!($gb + 1, 1, 5, 9, 13, $m2, $m3);
                g!($gb + 2, 2, 6, 10, 14, $m4, $m5);
                g!($gb + 3, 3, 7, 11, 15, $m6, $m7);
                g!($gb + 4, 0, 5, 10, 15, $m8, $m9);
                g!($gb + 5, 1, 6, 11, 12, $m10, $m11);
                g!($gb + 6, 2, 7, 8, 13, $m12, $m13);
                g!($gb + 7, 3, 4, 9, 14, $m14, $m15);
            }};
        }
        round!(0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15);
        round!(8, 2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8);
        round!(16, 3, 4, 10, 12, 13, 2, 7, 14, 6, 5, 9, 0, 11, 15, 8, 1);
        round!(24, 10, 7, 12, 9, 14, 3, 13, 15, 4, 0, 11, 2, 5, 8, 1, 6);
        round!(32, 12, 13, 9, 11, 15, 10, 14, 8, 7, 2, 5, 3, 0, 1, 6, 4);
        round!(40, 9, 14, 11, 5, 8, 12, 15, 1, 13, 3, 0, 10, 2, 6, 4, 7);
        round!(48, 11, 15, 5, 0, 1, 9, 8, 6, 14, 10, 2, 12, 3, 4, 7, 13);

        const {
            assert!(OUT_HI_BASE % 32 == 17);
        }
        macro_rules! oh {
            ($w:literal) => {{
                let hv = xor_v8(state[$w + 8], cv_v[$w]);
                pushf8!(wa, OUT_HI_BASE + 32 * $w, 32, hv);
            }};
        }
        oh!(0);
        oh!(1);
        oh!(2);
        oh!(3);
        oh!(4);
        oh!(5);
        oh!(6);
        oh!(7);
        wa.finish();

        const ZF: usize = USEFUL_BITS.div_ceil(32);
        const {
            assert!(U32_PER_BLOCK - ZF == 30);
        }
        drain.drain_range_gen::<true>(U32_PER_BLOCK - RING_WORDS, 0, RING_WORDS);

        // Band 0 is the one intentional deferral: words 0..7 are the input
        // CV, while words 8..15 depend on the final compression state. Build
        // the complete cache line now, then publish it through the exact same
        // elide/NT/window policy as every rolling band.
        for w in 0..8usize {
            let lo = xor_v8(state[w], state[w + 8]);
            store_v8(ast.add(w) as *mut u32, cv_v[w]);
            store_v8(ast.add(8 + w) as *mut u32, lo);
        }
        drain.drain_range_gen::<true>(0, 0, 16);
    }
}

#[cfg(test)]
#[repr(align(64))]
struct Tile([u8; 176 * 512]);
#[cfg(test)]
#[repr(align(64))]
struct Words([u32; 8 * U32_PER_BLOCK]);
#[cfg(test)]
#[repr(align(64))]
struct Ab([u8; 8 * 29 * 64]);
#[cfg(test)]
#[repr(align(64))]
struct Staging([u32; STREAM_STAGE_WORDS]);

#[test]
fn roots_only_matches_production_stripes() {
    let ntt_s =
        flock_core::ntt::AdditiveNttGf8::new(super::super::K_SKIP, flock_core::field::F8::ZERO);
    let ntt_l = flock_core::ntt::AdditiveNttGf8::new(
        super::super::K_SKIP,
        flock_core::field::F8(1u8 << super::super::K_SKIP),
    );
    let inv = flock_core::ntt::InvNttTableByteSingleGf8::new(&ntt_s, &ntt_l);
    let mut ab = Box::new(Ab([0; 8 * 29 * 64]));
    let plan = flock_core::zerocheck::univariate_skip_optimized::prepare_round1_ab_window_plan(
        &inv, &ab.0, true,
    );
    assert!(plan.offsets_eligible(2));
    let preps = prepare_ranked_closed_window_preps(&inv, plan);
    let fold = super::super::Blake3AdjointPlan::build().linear_fold_plan();
    let root_plan = root_emit::RootEmitPlan::new(&fold.roots).unwrap();
    let mut z = Box::new(Words([0; 8 * U32_PER_BLOCK]));
    let mut a = Box::new(Words([0; 8 * U32_PER_BLOCK]));
    let mut b = Box::new(Words([0; 8 * U32_PER_BLOCK]));
    let mut stage = Box::new(Staging([0; STREAM_STAGE_WORDS]));
    let mut original = Box::new(Tile([0xa5; 176 * 512]));
    let mut rebuilt = Box::new(Tile([0xa5; 176 * 512]));
    for init in [0u64, 1, 0xdead_beef_cafe_babe] {
        for base in [0usize, 7, 1024] {
            for cross in [false, true] {
                unsafe {
                    let prepared = prepare_closed_inputs_ordered(init, base, cross);
                    recompute_octa(
                        &prepared,
                        root_emit::RootOctaWriter::new(&root_plan, rebuilt.0.as_mut_ptr()),
                    );
                    for lane in 0..8 {
                        let reference_base = base + compression_lane_offset(lane, cross);
                        build_octa_witness_ab_stream_ranked_closed(
                            init,
                            reference_base,
                            z.0.as_mut_ptr(),
                            a.0.as_mut_ptr(),
                            b.0.as_mut_ptr(),
                            StreamProj { octa_ab: false, octa_b_stage: core::ptr::null_mut(), compact_z_tile_words:0, seed_window:None, ab_pend: core::ptr::null_mut(),
                                stage: stage.0.as_mut_ptr(),
                                out: ab.0.as_mut_ptr(),
                                out_stride: 29 * 64,
                                out_bias: 2 * 64,
                                inv_table: &inv,
                                plan,
                                one_rows_elided: true,
                                w30_elided: true,
                                cross_quarter: false,
                                compact_z: core::ptr::null_mut(),
                                elide_z: false,
                            },
                            &preps,
                            [true; 3],
                            Some(root_emit::RootOctaWriter::new(
                                &root_plan,
                                original.0.as_mut_ptr(),
                            )),
                            false,
                        );
                        _mm_sfence();
                        for group in 0..176 {
                            for half in 0..2 {
                                let expected = &original.0
                                    [group * 512 + half * 32..group * 512 + half * 32 + 4];
                                let at = group * 512 + half * 32 + lane * 4;
                                assert_eq!(
                                    &rebuilt.0[at..at + 4],
                                    expected,
                                    "init={init:x} base={base} cross={cross} group={group} lane={lane} half={half}"
                                );
                            }
                            assert!(
                                rebuilt.0[group * 512 + 64..(group + 1) * 512]
                                    .iter()
                                    .all(|&x| x == 0xa5)
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
#[ignore = "native ranked-scale throughput diagnostic"]
fn roots_only_timing() {
    use rayon::prelude::*;
    let fold = super::super::Blake3AdjointPlan::build().linear_fold_plan();
    let root_plan = root_emit::RootEmitPlan::new(&fold.roots).unwrap();
    let mut times = Vec::new();
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(16)
        .build()
        .unwrap();
    for pass in 0..12 {
        let t = std::time::Instant::now();
        let sink: u64 = pool.install(|| {
            (0..4096usize)
                .into_par_iter()
                .map_init(
                    || Box::new(Tile([0; 176 * 512])),
                    |tile, index| {
                        for octa in 0..8 {
                            let physical = index * 64 + octa * 8;
                            let base = (physical / 256) + ((physical % 256) / 8) * 2048;
                            unsafe {
                                let prepared =
                                    prepare_closed_inputs_ordered(0xdead_beef, base, true);
                                recompute_octa(
                                    &prepared,
                                    root_emit::RootOctaWriter::new(
                                        &root_plan,
                                        tile.0.as_mut_ptr().add(octa * 64),
                                    ),
                                );
                            }
                        }
                        u64::from(tile.0[index % tile.0.len()])
                    },
                )
                .sum()
        });
        let ms = t.elapsed().as_secs_f64() * 1e3;
        println!("ROOTS_ONLY pass={pass} ms={ms:.3} sink={sink}");
        if pass > 1 {
            times.push(ms);
        }
    }
    times.sort_by(f64::total_cmp);
    println!("ROOTS_ONLY median_ms={:.3}", (times[4] + times[5]) * 0.5);
}

pub(crate) fn enabled() -> bool {
    static ON: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("FLOCK_NO_ROOT_RECOMPUTE").is_none());
    *ON
}

/// # Safety
/// `out` exclusively owns one complete, 64-byte-aligned 176*512-byte tile.
/// The seed is the exact closed-source initial state for the ranked proof.
pub(crate) unsafe fn generate_tile(init: u64, tile: usize, out: *mut u8) {
    assert!(tile < 4096);
    debug_assert_eq!(out as usize % 64, 0);
    static PLAN: std::sync::LazyLock<root_emit::RootEmitPlan> = std::sync::LazyLock::new(|| {
        let fold = super::super::BLAKE3_ADJOINT_PLAN
            .linear_fold
            .get_or_init(|| super::super::BLAKE3_ADJOINT_PLAN.linear_fold_plan());
        root_emit::RootEmitPlan::new(&fold.roots).expect("ranked root plan")
    });
    unsafe {
        for octa in 0..8 {
            let physical = tile * 64 + octa * 8;
            let base = physical / 256 + ((physical % 256) / 8) * 2048;
            let prepared = prepare_closed_inputs_ordered(init, base, true);
            recompute_octa(
                &prepared,
                root_emit::RootOctaWriter::new(&PLAN, out.add(octa * 64)),
            );
        }
    }
}

type V16 = __m512i;
struct Prepared16 {
    cv: [V16; 8],
    message: [V16; 16],
    counter_lo: V16,
    counter_hi: V16,
    block_len: V16,
    flags: V16,
}
#[inline(always)]
fn dup16(x: u32) -> V16 {
    unsafe { _mm512_set1_epi32(x as i32) }
}
#[inline(always)]
fn xor16(x: V16, y: V16) -> V16 {
    unsafe { _mm512_xor_si512(x, y) }
}
#[inline(always)]
fn and16(x: V16, y: V16) -> V16 {
    unsafe { _mm512_and_si512(x, y) }
}
#[inline(always)]
fn or16(x: V16, y: V16) -> V16 {
    unsafe { _mm512_or_si512(x, y) }
}
#[inline(always)]
fn shl16<const N: u32>(x: V16) -> V16 {
    unsafe { _mm512_slli_epi32::<N>(x) }
}
#[inline(always)]
fn shr16<const N: u32>(x: V16) -> V16 {
    unsafe { _mm512_srli_epi32::<N>(x) }
}
#[inline(always)]
fn initial16(x: V16) -> V16 {
    shl16::<31>(x)
}
#[inline(always)]
fn xor_rotr16<const N: i32, const M: i32>(x: V16, y: V16) -> V16 {
    unsafe { _mm512_ror_epi32::<N>(xor16(x, y)) }
}
#[cfg(any(test,not(target_feature="avx512dq")))]
#[inline(always)]
unsafe fn prepare16_legacy(init: u64, base: usize) -> Prepared16 {
    unsafe {
        let a = prepare_closed_inputs_ordered(init, base, true);
        let b = prepare_closed_inputs_ordered(init, base + 2048, true);
        let join = |x: V8, y: V8| _mm512_inserti64x4::<1>(_mm512_castsi256_si512(x), y);
        Prepared16 {
            cv: core::array::from_fn(|i| join(a.cv[i], b.cv[i])),
            message: core::array::from_fn(|i| join(a.message[i], b.message[i])),
            counter_lo: join(a.counter_lo, b.counter_lo),
            counter_hi: join(a.counter_hi, b.counter_hi),
            block_len: join(a.block_len, b.block_len),
            flags: join(a.flags, b.flags),
        }
    }
}

#[cfg(target_feature="avx512dq")]
#[path="blake3_roots_prepare16.rs"]
mod prepare16_fused;

#[inline(always)]
unsafe fn prepare16_raw(init:u64,base:usize)->Prepared16 {
    #[cfg(target_feature="avx512dq")]
    {unsafe {prepare16_fused::prepare(init,base)}}
    #[cfg(not(target_feature="avx512dq"))]
    {unsafe {prepare16_legacy(init,base)}}
}

/// Paired tile inputs, memoised across the regeneration sites of one prove.
///
/// The root tiles are regenerated from the seed at three places (the round-one
/// C arm, the lincheck fold and the opening fold), and every regeneration of a
/// 16-compression pair starts with the same 25 SplitMix draws (50 64-bit
/// finalisers, all multiplies on port 0, next to a GFNI fold that already
/// saturates that port). The draws are a pure function of `(init, base)`, so
/// the first site stores them and the later sites load them: 1.6 KiB per pair,
/// 26 MiB for the ranked shape, against 380 MiB for the tiles themselves.
///
/// Every slot carries its own key and a sequence counter; a reader that does
/// not see a stable slot with its own key computes the draws as before, so a
/// stale, foreign or concurrently rewritten slot can only cost time.
/// `FLOCK_NO_PREP16_CACHE=1` restores the uncached path in the same binary;
/// `FLOCK_PREP16_CHECK=1` recomputes every hit and asserts equality.
mod prep16_cache {
    use super::*;
    use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

    /// 4096 tiles of 4 pairs.
    pub(super) const SLOTS: usize = 16384;
    /// 8 chaining-value draws, 16 message draws, 1 counter draw.
    const VECS: usize = 25;

    /// The table lives in `.bss`, not on the heap: a 26 MiB heap block
    /// allocated mid-run would shift where the prover's own large buffers
    /// land, and those are sensitive to their relative placement. One spare
    /// slot keeps the next-slot prefetch inside the object.
    #[repr(C, align(4096))]
    struct Table(core::cell::UnsafeCell<[u8; (SLOTS + 1) * VECS * 64]>);
    // SAFETY: only accessed under the per-slot sequence protocol below.
    unsafe impl Sync for Table {}
    static TABLE: Table = Table(core::cell::UnsafeCell::new([0u8; (SLOTS + 1) * VECS * 64]));
    static SEQ: [AtomicU32; SLOTS] = [const { AtomicU32::new(0) }; SLOTS];
    static KEY: [AtomicU64; SLOTS] = [const { AtomicU64::new(0) }; SLOTS];

    pub(super) struct Cache {
        data: *mut V16,
        seq: &'static [AtomicU32; SLOTS],
        key: &'static [AtomicU64; SLOTS],
        check: bool,
    }
    // SAFETY: `data` points at `TABLE`, see above.
    unsafe impl Sync for Cache {}
    unsafe impl Send for Cache {}

    static HITS: AtomicU64 = AtomicU64::new(0);
    static MISSES: AtomicU64 = AtomicU64::new(0);

    pub(super) fn get() -> Option<&'static Cache> {
        static C: std::sync::LazyLock<Option<Cache>> = std::sync::LazyLock::new(|| {
            // Opt-in: on the ranked 8488C the memo's first-site stores land
            // in round one's C arm, which is round one's critical arm.
            // `FLOCK_PREP16_CACHE=1` turns it on (yukonautominer 81a91062).
            if std::env::var_os("FLOCK_PREP16_CACHE").is_none() {
                return None;
            }
            Some(Cache {
                data: TABLE.0.get().cast::<V16>(),
                seq: &SEQ,
                key: &KEY,
                check: std::env::var_os("FLOCK_PREP16_CHECK").is_some(),
            })
        });
        C.as_ref()
    }

    /// Slot of a pair base, if `base` has the tile generators' form
    /// `physical / 256 + ((physical % 256) / 8) * 2048` with `physical` a
    /// multiple of 16 below 2^18. The map is injective on that set.
    #[inline(always)]
    pub(super) fn slot_of(base: usize) -> Option<usize> {
        let (q, r) = (base % 2048, base / 2048);
        if q < 1024 && r < 32 && r % 2 == 0 {
            Some(q * 16 + r / 2)
        } else {
            None
        }
    }

    #[inline(always)]
    fn build(v: &[V16; VECS]) -> Prepared16 {
        unsafe {
            Prepared16 {
                cv: [v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7]],
                message: [
                    v[8], v[9], v[10], v[11], v[12], v[13], v[14], v[15], v[16], v[17], v[18],
                    v[19], v[20], v[21], v[22], v[23],
                ],
                counter_lo: v[24],
                counter_hi: _mm512_setzero_si512(),
                block_len: _mm512_set1_epi32(64),
                flags: _mm512_set1_epi32(11),
            }
        }
    }

    #[cold]
    #[inline(never)]
    fn check_hit(got: &[V16; VECS], init: u64, base: usize) {
        unsafe {
            let want = prepare16_raw(init, base);
            let w: [V16; VECS] = core::array::from_fn(|i| {
                if i < 8 {
                    want.cv[i]
                } else if i < 24 {
                    want.message[i - 8]
                } else {
                    want.counter_lo
                }
            });
            for i in 0..VECS {
                assert_eq!(
                    _mm512_cmpneq_epi32_mask(got[i], w[i]),
                    0,
                    "prep16 cache hit differs: init={init:x} base={base} vec={i}"
                );
            }
            let tail_ok = _mm512_test_epi32_mask(want.counter_hi, want.counter_hi) == 0
                && _mm512_cmpneq_epi32_mask(want.block_len, _mm512_set1_epi32(64)) == 0
                && _mm512_cmpneq_epi32_mask(want.flags, _mm512_set1_epi32(11)) == 0;
            assert!(tail_ok, "prep16 constants changed");
            let h = HITS.fetch_add(1, Ordering::Relaxed) + 1;
            if h % (SLOTS as u64) == 0 {
                eprintln!("[prep16] checked hits={h} misses={}", MISSES.load(Ordering::Relaxed));
            }
        }
    }

    impl Cache {
        #[cold]
        #[inline(never)]
        unsafe fn fetch_miss(&self, init: u64, slot: usize, base: usize) -> Prepared16 {
            unsafe {
                let seq = self.seq.get_unchecked(slot);
                let key = self.key.get_unchecked(slot);
                let p = self.data.add(slot * VECS);
                let fresh = prepare16_raw(init, base);
                if self.check {
                    MISSES.fetch_add(1, Ordering::Relaxed);
                }
                let s = seq.load(Ordering::Relaxed);
                if s & 1 == 0
                    && seq
                        .compare_exchange(s, s.wrapping_add(1), Ordering::Acquire, Ordering::Relaxed)
                        .is_ok()
                {
                    key.store(init, Ordering::Release);
                    // Streaming stores: the slot is next read by a later
                    // phase, after gigabytes of other traffic, so keeping it
                    // in cache would only cost a read-for-ownership now and a
                    // dirty eviction later. The fence orders them before the
                    // sequence store that publishes the slot.
                    for i in 0..8 {
                        _mm512_stream_si512(p.add(i).cast(), fresh.cv[i]);
                    }
                    for i in 0..16 {
                        _mm512_stream_si512(p.add(8 + i).cast(), fresh.message[i]);
                    }
                    _mm512_stream_si512(p.add(24).cast(), fresh.counter_lo);
                    _mm_sfence();
                    // 2, 4, 6, ...: never 0 (the never-written state) again.
                    let done = if s.wrapping_add(2) == 0 { 2 } else { s.wrapping_add(2) };
                    seq.store(done, Ordering::Release);
                }
                fresh
            }
        }

        /// # Safety
        /// `slot < SLOTS` and `slot == slot_of(base)`.
        #[inline(always)]
        pub(super) unsafe fn fetch(&self, init: u64, slot: usize, base: usize) -> Prepared16 {
            unsafe {
                let seq = self.seq.get_unchecked(slot);
                let key = self.key.get_unchecked(slot);
                let p = self.data.add(slot * VECS);
                let s1 = seq.load(Ordering::Acquire);
                if s1 != 0 && s1 & 1 == 0 && key.load(Ordering::Acquire) == init {
                    // Every site walks the pairs of a tile, and mostly the
                    // tiles, in slot order; a pair's own work (BLAKE3, publish
                    // and fold) is long enough to cover the next slot's
                    // 25 lines.
                    let nx = p.add(VECS).cast::<i8>();
                    let mut l = 0;
                    while l < VECS {
                        _mm_prefetch(nx.add(64 * l), _MM_HINT_T0);
                        l += 1;
                    }
                    let v: [V16; VECS] =
                        core::array::from_fn(|i| core::ptr::read_volatile(p.add(i)));
                    core::sync::atomic::fence(Ordering::Acquire);
                    if seq.load(Ordering::Acquire) == s1 {
                        if self.check {
                            check_hit(&v, init, base);
                        }
                        return build(&v);
                    }
                }
                self.fetch_miss(init, slot, base)
            }
        }
    }
}

#[inline(always)]
unsafe fn prepare16(init: u64, base: usize) -> Prepared16 {
    unsafe { prepare16_raw(init, base) }
}

/// [`prepare16`] through the memo table. Used by the shift-free tile
/// generator only when `FLOCK_PREP16_CACHE=1` is opted in.
#[inline(always)]
unsafe fn prepare16_cached(c: &prep16_cache::Cache, init: u64, base: usize) -> Prepared16 {
    unsafe {
        if let Some(slot) = prep16_cache::slot_of(base) {
            return c.fetch(init, slot, base);
        }
        prepare16_raw(init, base)
    }
}

// The slot map covers exactly the bases the tile generators produce.
const _: () = {
    let mut physical = 0usize;
    while physical < 262144 {
        let base = physical / 256 + ((physical % 256) / 8) * 2048;
        let (q, r) = (base % 2048, base / 2048);
        assert!(q < 1024 && r < 32 && r % 2 == 0);
        assert!(q * 16 + r / 2 == physical / 16);
        physical += 16;
    }
};

#[derive(Clone, Copy)]
enum DirectAction {
    Skip,
    Full(usize),
    Start,
    End(usize, u64),
    Tail(usize, u64),
}
const DIRECT_BITS: usize = 11249;
const fn direct_roots() -> [usize; DIRECT_BITS] {
    let mut out = [0; DIRECT_BITS];
    let mut i = 0;
    while i < 256 {
        out[i] = i;
        i += 1;
    }
    let mut j = 0;
    while j < 577 {
        out[i] = 512 + j;
        i += 1;
        j += 1;
    }
    let mut g = 0;
    while g < 56 {
        let mut bit = 0;
        while bit < 186 {
            out[i] = GS_BASE + g * G_STRIDE + bit;
            i += 1;
            bit += 1;
        }
        g += 1;
    }
    assert!(i == DIRECT_BITS);
    out
}
const DIRECT_ROOTS: [usize; DIRECT_BITS] = direct_roots();
const fn direct_actions() -> [DirectAction; 256] {
    let mut actions = [DirectAction::Skip; 256];
    let mut group = 0;
    while group < 176 {
        let start = group * 64;
        let first = DIRECT_ROOTS[start];
        assert!(first % 64 == 0);
        let source = first / 64;
        let count = if DIRECT_BITS - start < 64 {
            DIRECT_BITS - start
        } else {
            64
        };
        if count < 64 {
            actions[source] = DirectAction::Tail(group, (1u64 << count) - 1);
        } else if DIRECT_ROOTS[start + 63] / 64 == source {
            actions[source] = DirectAction::Full(group);
        } else {
            let mut split = 0;
            while split < 64 && DIRECT_ROOTS[start + split] < first + 64 {
                split += 1;
            }
            assert!(split > 0 && split < 64);
            actions[source] = DirectAction::Start;
            actions[source + 1] = DirectAction::End(group, (1u64 << split) - 1);
        }
        group += 1;
    }
    actions
}
const DIRECT_ACTIONS: [DirectAction; 256] = direct_actions();
fn direct_plan_valid() -> bool {
    static VALID: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
        let fold = super::super::BLAKE3_ADJOINT_PLAN
            .linear_fold
            .get_or_init(|| super::super::BLAKE3_ADJOINT_PLAN.linear_fold_plan());
        fold.roots
            .iter()
            .copied()
            .filter(|wire| !(1089..1153).contains(wire))
            .eq(DIRECT_ROOTS)
    });
    *VALID
}
struct RootW16 {
    pending: V16,
    previous: V16,
    carry_lo: V16,
    carry_hi: V16,
    out: *mut u8,
}
impl RootW16 {
    #[inline(always)]
    fn new(out: *mut u8, pending: V16) -> Self {
        let zero = dup16(0);
        Self {
            pending,
            previous: zero,
            carry_lo: zero,
            carry_hi: zero,
            out,
        }
    }
    #[inline(always)]
    unsafe fn select(mask: u32, a: V16, b: V16) -> V16 {
        unsafe {
            if mask == 0 {
                b
            } else if mask == u32::MAX {
                a
            } else {
                _mm512_ternarylogic_epi32::<0xca>(dup16(mask), a, b)
            }
        }
    }
    #[inline(always)]
    unsafe fn publish(&self, group: usize, lo: V16, hi: V16) {
        unsafe {
            _mm512_store_si512(
                self.out.add(group * 512).cast(),
                _mm512_shuffle_i64x2::<0x44>(lo, hi),
            );
            _mm512_store_si512(
                self.out.add(group * 512 + 64).cast(),
                _mm512_shuffle_i64x2::<0xee>(lo, hi),
            );
        }
    }
    #[inline(always)]
    unsafe fn write_word<const WORD: usize>(&mut self, v: V16) {
        unsafe {
            let action = const { DIRECT_ACTIONS[WORD / 2] };
            if matches!(action, DirectAction::Skip) {
                return;
            }
            if WORD % 2 == 0 {
                self.previous = v;
                return;
            }
            match action {
                DirectAction::Skip => {}
                DirectAction::Full(group) => self.publish(group, self.previous, v),
                DirectAction::Start => {
                    self.carry_lo = self.previous;
                    self.carry_hi = v;
                }
                DirectAction::End(group, mask) => {
                    self.publish(
                        group,
                        Self::select(mask as u32, self.carry_lo, self.previous),
                        Self::select((mask >> 32) as u32, self.carry_hi, v),
                    );
                }
                DirectAction::Tail(group, mask) => {
                    self.publish(
                        group,
                        and16(self.previous, dup16(mask as u32)),
                        and16(v, dup16((mask >> 32) as u32)),
                    );
                }
            }
        }
    }
    #[inline(always)]
    unsafe fn push<const USED: i32, const WIDTH: i32, const BACK: i32, const WORD: usize>(
        &mut self,
        v: V16,
    ) {
        unsafe {
            if USED == 0 {
                if WIDTH == 32 {
                    self.write_word::<WORD>(v);
                    self.pending = dup16(0);
                } else {
                    self.pending = shl16::<1>(v);
                }
            } else {
                let word = _mm512_shldi_epi32::<USED>(v, self.pending);
                self.write_word::<WORD>(word);
                self.pending = if WIDTH == 31 { shl16::<1>(v) } else { v };
            }
        }
    }
}

#[inline(never)]
unsafe fn recompute_pair<const SAVE: bool>(
    prepared: &Prepared16,
    out: *mut u8,
    deps: *mut V16,
    out_lo: *mut V16,
    out_hi: *mut V16,
) {
    unsafe {
        let il_a = _mm512_setr_epi32(0, 16, 1, 17, 2, 18, 3, 19, 4, 20, 5, 21, 6, 22, 7, 23);
        let il_b = _mm512_setr_epi32(8, 24, 9, 25, 10, 26, 11, 27, 12, 28, 13, 29, 14, 30, 15, 31);
        let cv_v = &prepared.cv;
        let m = &prepared.message;
        let tlo = prepared.counter_lo;
        let thi = prepared.counter_hi;
        let blen = prepared.block_len;
        let flags = prepared.flags;

        let mut state: [V16; 16] = [
            cv_v[0],
            cv_v[1],
            cv_v[2],
            cv_v[3],
            cv_v[4],
            cv_v[5],
            cv_v[6],
            cv_v[7],
            dup16(BLAKE3_IV[0]),
            dup16(BLAKE3_IV[1]),
            dup16(BLAKE3_IV[2]),
            dup16(BLAKE3_IV[3]),
            tlo,
            thi,
            blen,
            flags,
        ];

        let mut wa = RootW16::new(out, initial16(shr16::<31>(flags)));
        wa.write_word::<0>(cv_v[0]);
        wa.write_word::<1>(cv_v[1]);
        wa.write_word::<2>(cv_v[2]);
        wa.write_word::<3>(cv_v[3]);
        wa.write_word::<4>(cv_v[4]);
        wa.write_word::<5>(cv_v[5]);
        wa.write_word::<6>(cv_v[6]);
        wa.write_word::<7>(cv_v[7]);
        let one = dup16(1);
        let chain: [V16; 20] = [
            m[0], m[1], m[2], m[3], m[4], m[5], m[6], m[7], m[8], m[9], m[10], m[11], m[12], m[13],
            m[14], m[15], tlo, thi, blen, flags,
        ];
        wa.write_word::<16>(or16(one, shl16::<1>(chain[0])));
        wa.write_word::<17>(or16(shr16::<31>(chain[0]), shl16::<1>(chain[1])));
        wa.write_word::<18>(or16(shr16::<31>(chain[1]), shl16::<1>(chain[2])));
        wa.write_word::<19>(or16(shr16::<31>(chain[2]), shl16::<1>(chain[3])));
        wa.write_word::<20>(or16(shr16::<31>(chain[3]), shl16::<1>(chain[4])));
        wa.write_word::<21>(or16(shr16::<31>(chain[4]), shl16::<1>(chain[5])));
        wa.write_word::<22>(or16(shr16::<31>(chain[5]), shl16::<1>(chain[6])));
        wa.write_word::<23>(or16(shr16::<31>(chain[6]), shl16::<1>(chain[7])));
        wa.write_word::<24>(or16(shr16::<31>(chain[7]), shl16::<1>(chain[8])));
        wa.write_word::<25>(or16(shr16::<31>(chain[8]), shl16::<1>(chain[9])));
        wa.write_word::<26>(or16(shr16::<31>(chain[9]), shl16::<1>(chain[10])));
        wa.write_word::<27>(or16(shr16::<31>(chain[10]), shl16::<1>(chain[11])));
        wa.write_word::<28>(or16(shr16::<31>(chain[11]), shl16::<1>(chain[12])));
        wa.write_word::<29>(or16(shr16::<31>(chain[12]), shl16::<1>(chain[13])));
        wa.write_word::<30>(or16(shr16::<31>(chain[13]), shl16::<1>(chain[14])));
        wa.write_word::<31>(or16(shr16::<31>(chain[14]), shl16::<1>(chain[15])));
        wa.write_word::<32>(or16(shr16::<31>(chain[15]), shl16::<1>(chain[16])));
        wa.write_word::<33>(or16(shr16::<31>(chain[16]), shl16::<1>(chain[17])));
        wa.write_word::<34>(or16(shr16::<31>(chain[17]), shl16::<1>(chain[18])));
        wa.write_word::<35>(or16(shr16::<31>(chain[18]), shl16::<1>(chain[19])));

        macro_rules! g {
            ($g:expr, $la:literal, $lb:literal, $lc:literal, $ld:literal,
             $mx:literal, $my:literal) => {{
                let (t0, p0) = add_root16(state[$la], state[$lb]);
                pushf8!(wa, GS_BASE + G_STRIDE * $g + REC_C0, 31, p0);
                let (a1, p1) = add_root16(t0, m[$mx]);
                pushf8!(wa, GS_BASE + G_STRIDE * $g + REC_C1, 31, p1);
                let d1 = xor_rotr16::<16, 16>(state[$ld], a1);
                let (c1s, p2) = add_root16(state[$lc], d1);
                pushf8!(wa, GS_BASE + G_STRIDE * $g + REC_C2, 31, p2);
                let b1 = xor_rotr16::<12, 20>(state[$lb], c1s);
                let (t1, p3) = add_root16(a1, b1);
                pushf8!(wa, GS_BASE + G_STRIDE * $g + REC_C3, 31, p3);
                let (a2, p4) = add_root16(t1, m[$my]);
                pushf8!(wa, GS_BASE + G_STRIDE * $g + REC_C4, 31, p4);
                let d2 = xor_rotr16::<8, 24>(d1, a2);
                let (c2s, p5) = add_root16(c1s, d2);
                pushf8!(wa, GS_BASE + G_STRIDE * $g + REC_C5, 31, p5);
                let bn = xor_rotr16::<7, 25>(b1, c2s);
                if SAVE {
                    *deps.add($g) = _mm512_permutex2var_epi32(bn, il_a, d2);
                    *deps.add(56 + $g) = _mm512_permutex2var_epi32(bn, il_b, d2);
                }
                pushf8!(wa, GS_BASE + G_STRIDE * $g + REC_LIN0, 32, bn);
                pushf8!(wa, GS_BASE + G_STRIDE * $g + REC_LIN1, 32, d2);
                state[$la] = a2;
                state[$lb] = bn;
                state[$lc] = c2s;
                state[$ld] = d2;
            }};
        }
        macro_rules! round {
            ($gb:literal, $m0:literal, $m1:literal, $m2:literal, $m3:literal,
             $m4:literal, $m5:literal, $m6:literal, $m7:literal,
             $m8:literal, $m9:literal, $m10:literal, $m11:literal,
             $m12:literal, $m13:literal, $m14:literal, $m15:literal) => {{
                g!($gb, 0, 4, 8, 12, $m0, $m1);
                g!($gb + 1, 1, 5, 9, 13, $m2, $m3);
                g!($gb + 2, 2, 6, 10, 14, $m4, $m5);
                g!($gb + 3, 3, 7, 11, 15, $m6, $m7);
                g!($gb + 4, 0, 5, 10, 15, $m8, $m9);
                g!($gb + 5, 1, 6, 11, 12, $m10, $m11);
                g!($gb + 6, 2, 7, 8, 13, $m12, $m13);
                g!($gb + 7, 3, 4, 9, 14, $m14, $m15);
            }};
        }
        round!(0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15);
        round!(8, 2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8);
        round!(16, 3, 4, 10, 12, 13, 2, 7, 14, 6, 5, 9, 0, 11, 15, 8, 1);
        round!(24, 10, 7, 12, 9, 14, 3, 13, 15, 4, 0, 11, 2, 5, 8, 1, 6);
        round!(32, 12, 13, 9, 11, 15, 10, 14, 8, 7, 2, 5, 3, 0, 1, 6, 4);
        round!(40, 9, 14, 11, 5, 8, 12, 15, 1, 13, 3, 0, 10, 2, 6, 4, 7);
        round!(48, 11, 15, 5, 0, 1, 9, 8, 6, 14, 10, 2, 12, 3, 4, 7, 13);

        if SAVE {
            for k in 0..4 {
                let lo0 = xor16(state[2 * k], state[2 * k + 8]);
                let lo1 = xor16(state[2 * k + 1], state[2 * k + 9]);
                let hi0 = xor16(state[2 * k + 8], cv_v[2 * k]);
                let hi1 = xor16(state[2 * k + 9], cv_v[2 * k + 1]);
                *out_lo.add(k) = _mm512_permutex2var_epi32(lo0, il_a, lo1);
                *out_lo.add(4 + k) = _mm512_permutex2var_epi32(lo0, il_b, lo1);
                *out_hi.add(k) = _mm512_permutex2var_epi32(hi0, il_a, hi1);
                *out_hi.add(4 + k) = _mm512_permutex2var_epi32(hi0, il_b, hi1);
            }
        }
    }
}

/// # Safety
/// Same full, aligned tile contract as `generate_tile`.
pub(crate) unsafe fn generate_tile16(init: u64, tile: usize, out: *mut u8) {
    assert!(tile < 4096);
    unsafe {
        for pair in 0..4 {
            let physical = tile * 64 + pair * 16;
            let base = physical / 256 + ((physical % 256) / 8) * 2048;
            let input = prepare16(init, base);
            recompute_pair::<false>(
                &input,
                out.add(pair * 128),
                core::ptr::null_mut(),
                core::ptr::null_mut(),
                core::ptr::null_mut(),
            );
        }
    }
}

#[test]
fn paired_roots_match_eight_lane_generator() {
    assert!(
        direct_plan_valid(),
        "fixed root order must match the actual circuit"
    );
    let mut a = Box::new(Tile([0xa5; 176 * 512]));
    let mut b = Box::new(Tile([0xa5; 176 * 512]));
    for seed in [0u64, 0x1234_5678_9abc_def0, u64::MAX] {
        for tile in [0usize, 1, 3, 4, 31, 127, 1024, 4095] {
            unsafe {
                generate_tile(seed, tile, a.0.as_mut_ptr());
                generate_tile16(seed, tile, b.0.as_mut_ptr());
            }
            assert_eq!(a.0, b.0, "seed={seed:x} tile={tile}");
        }
    }
}

#[test]
#[ignore = "native ranked-scale paired-kernel timing"]
fn paired_roots_timing() {
    use rayon::prelude::*;
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(16)
        .build()
        .unwrap();
    let mut samples = [Vec::new(), Vec::new()];
    for pass in 0..14 {
        for mode in if pass % 2 == 0 { [0usize, 1] } else { [1, 0] } {
            let kernel: unsafe fn(u64, usize, *mut u8) = if mode == 0 {
                generate_tile
            } else {
                generate_tile16
            };
            let t = std::time::Instant::now();
            let sink: u64 = pool.install(|| {
                (0..4096usize)
                    .into_par_iter()
                    .map_init(
                        || Box::new(Tile([0; 176 * 512])),
                        |tile, index| {
                            unsafe {
                                kernel(0xdead_beef, index, tile.0.as_mut_ptr());
                            }
                            std::hint::black_box(tile.0.as_ptr());
                            u64::from(tile.0[index % tile.0.len()])
                        },
                    )
                    .sum()
            });
            let ms = t.elapsed().as_secs_f64() * 1e3;
            println!("ROOTS_PAIR pass={pass} mode={mode} ms={ms:.3} sink={sink}");
            if pass > 1 {
                samples[mode].push(ms);
            }
        }
    }
    for (mode, v) in samples.iter_mut().enumerate() {
        v.sort_by(f64::total_cmp);
        println!(
            "ROOTS_PAIR mode={mode} median_ms={:.3}",
            (v[5] + v[6]) * 0.5
        );
    }
}

/// # Safety
/// The root span is one aligned tile. Dependency spans are aligned writable
/// arrays of [2][56], [2][4], [2][4] ZMMs, respectively. All are disjoint.
pub(crate) unsafe fn generate_pair_with_deps(
    init: u64,
    tile: usize,
    pair: usize,
    out: *mut u8,
    deps: *mut u8,
    lo: *mut u8,
    hi: *mut u8,
) {
    assert!(tile < 4096 && pair < 4);
    unsafe {
        let physical = tile * 64 + pair * 16;
        let base = physical / 256 + ((physical % 256) / 8) * 2048;
        let input = prepare16(init, base);
        recompute_pair::<true>(
            &input,
            out.add(pair * 128),
            deps.cast(),
            lo.cast(),
            hi.cast(),
        );
    }
}


// Input-preparation fusion follows the inline-body technique in public
// Yukon submission6f19d17f-b575-44ff-9a1b-50f5036b95b3.
// The existing full root writer is retained; no compact emission is imported.
// Ported from yukonautominer 00bf4a6a (roots hunks only; its PoW changes are not
// taken). FLOCK_NO_ROOT_INLINE_PREP=1 selects the outlined generate_tile16.
#[inline(always)]
unsafe fn recompute_pair_tile_inline<const SAVE: bool>(
    prepared: &Prepared16,
    out: *mut u8,
    deps: *mut V16,
    out_lo: *mut V16,
    out_hi: *mut V16,
) {
    unsafe {
        let il_a = _mm512_setr_epi32(0, 16, 1, 17, 2, 18, 3, 19, 4, 20, 5, 21, 6, 22, 7, 23);
        let il_b = _mm512_setr_epi32(8, 24, 9, 25, 10, 26, 11, 27, 12, 28, 13, 29, 14, 30, 15, 31);
        let cv_v = &prepared.cv;
        let m = &prepared.message;
        let tlo = prepared.counter_lo;
        let thi = prepared.counter_hi;
        let blen = prepared.block_len;
        let flags = prepared.flags;

        let mut state: [V16; 16] = [
            cv_v[0],
            cv_v[1],
            cv_v[2],
            cv_v[3],
            cv_v[4],
            cv_v[5],
            cv_v[6],
            cv_v[7],
            dup16(BLAKE3_IV[0]),
            dup16(BLAKE3_IV[1]),
            dup16(BLAKE3_IV[2]),
            dup16(BLAKE3_IV[3]),
            tlo,
            thi,
            blen,
            flags,
        ];

        let mut wa = RootW16::new(out, initial16(shr16::<31>(flags)));
        wa.write_word::<0>(cv_v[0]);
        wa.write_word::<1>(cv_v[1]);
        wa.write_word::<2>(cv_v[2]);
        wa.write_word::<3>(cv_v[3]);
        wa.write_word::<4>(cv_v[4]);
        wa.write_word::<5>(cv_v[5]);
        wa.write_word::<6>(cv_v[6]);
        wa.write_word::<7>(cv_v[7]);
        let one = dup16(1);
        let chain: [V16; 20] = [
            m[0], m[1], m[2], m[3], m[4], m[5], m[6], m[7], m[8], m[9], m[10], m[11], m[12], m[13],
            m[14], m[15], tlo, thi, blen, flags,
        ];
        wa.write_word::<16>(or16(one, shl16::<1>(chain[0])));
        wa.write_word::<17>(or16(shr16::<31>(chain[0]), shl16::<1>(chain[1])));
        wa.write_word::<18>(or16(shr16::<31>(chain[1]), shl16::<1>(chain[2])));
        wa.write_word::<19>(or16(shr16::<31>(chain[2]), shl16::<1>(chain[3])));
        wa.write_word::<20>(or16(shr16::<31>(chain[3]), shl16::<1>(chain[4])));
        wa.write_word::<21>(or16(shr16::<31>(chain[4]), shl16::<1>(chain[5])));
        wa.write_word::<22>(or16(shr16::<31>(chain[5]), shl16::<1>(chain[6])));
        wa.write_word::<23>(or16(shr16::<31>(chain[6]), shl16::<1>(chain[7])));
        wa.write_word::<24>(or16(shr16::<31>(chain[7]), shl16::<1>(chain[8])));
        wa.write_word::<25>(or16(shr16::<31>(chain[8]), shl16::<1>(chain[9])));
        wa.write_word::<26>(or16(shr16::<31>(chain[9]), shl16::<1>(chain[10])));
        wa.write_word::<27>(or16(shr16::<31>(chain[10]), shl16::<1>(chain[11])));
        wa.write_word::<28>(or16(shr16::<31>(chain[11]), shl16::<1>(chain[12])));
        wa.write_word::<29>(or16(shr16::<31>(chain[12]), shl16::<1>(chain[13])));
        wa.write_word::<30>(or16(shr16::<31>(chain[13]), shl16::<1>(chain[14])));
        wa.write_word::<31>(or16(shr16::<31>(chain[14]), shl16::<1>(chain[15])));
        wa.write_word::<32>(or16(shr16::<31>(chain[15]), shl16::<1>(chain[16])));
        wa.write_word::<33>(or16(shr16::<31>(chain[16]), shl16::<1>(chain[17])));
        wa.write_word::<34>(or16(shr16::<31>(chain[17]), shl16::<1>(chain[18])));
        wa.write_word::<35>(or16(shr16::<31>(chain[18]), shl16::<1>(chain[19])));

        macro_rules! g {
            ($g:expr, $la:literal, $lb:literal, $lc:literal, $ld:literal,
             $mx:literal, $my:literal) => {{
                let (t0, p0) = add_root16(state[$la], state[$lb]);
                pushf8!(wa, GS_BASE + G_STRIDE * $g + REC_C0, 31, p0);
                let (a1, p1) = add_root16(t0, m[$mx]);
                pushf8!(wa, GS_BASE + G_STRIDE * $g + REC_C1, 31, p1);
                let d1 = xor_rotr16::<16, 16>(state[$ld], a1);
                let (c1s, p2) = add_root16(state[$lc], d1);
                pushf8!(wa, GS_BASE + G_STRIDE * $g + REC_C2, 31, p2);
                let b1 = xor_rotr16::<12, 20>(state[$lb], c1s);
                let (t1, p3) = add_root16(a1, b1);
                pushf8!(wa, GS_BASE + G_STRIDE * $g + REC_C3, 31, p3);
                let (a2, p4) = add_root16(t1, m[$my]);
                pushf8!(wa, GS_BASE + G_STRIDE * $g + REC_C4, 31, p4);
                let d2 = xor_rotr16::<8, 24>(d1, a2);
                let (c2s, p5) = add_root16(c1s, d2);
                pushf8!(wa, GS_BASE + G_STRIDE * $g + REC_C5, 31, p5);
                let bn = xor_rotr16::<7, 25>(b1, c2s);
                if SAVE {
                    *deps.add($g) = _mm512_permutex2var_epi32(bn, il_a, d2);
                    *deps.add(56 + $g) = _mm512_permutex2var_epi32(bn, il_b, d2);
                }
                pushf8!(wa, GS_BASE + G_STRIDE * $g + REC_LIN0, 32, bn);
                pushf8!(wa, GS_BASE + G_STRIDE * $g + REC_LIN1, 32, d2);
                state[$la] = a2;
                state[$lb] = bn;
                state[$lc] = c2s;
                state[$ld] = d2;
            }};
        }
        macro_rules! round {
            ($gb:literal, $m0:literal, $m1:literal, $m2:literal, $m3:literal,
             $m4:literal, $m5:literal, $m6:literal, $m7:literal,
             $m8:literal, $m9:literal, $m10:literal, $m11:literal,
             $m12:literal, $m13:literal, $m14:literal, $m15:literal) => {{
                g!($gb, 0, 4, 8, 12, $m0, $m1);
                g!($gb + 1, 1, 5, 9, 13, $m2, $m3);
                g!($gb + 2, 2, 6, 10, 14, $m4, $m5);
                g!($gb + 3, 3, 7, 11, 15, $m6, $m7);
                g!($gb + 4, 0, 5, 10, 15, $m8, $m9);
                g!($gb + 5, 1, 6, 11, 12, $m10, $m11);
                g!($gb + 6, 2, 7, 8, 13, $m12, $m13);
                g!($gb + 7, 3, 4, 9, 14, $m14, $m15);
            }};
        }
        round!(0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15);
        round!(8, 2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8);
        round!(16, 3, 4, 10, 12, 13, 2, 7, 14, 6, 5, 9, 0, 11, 15, 8, 1);
        round!(24, 10, 7, 12, 9, 14, 3, 13, 15, 4, 0, 11, 2, 5, 8, 1, 6);
        round!(32, 12, 13, 9, 11, 15, 10, 14, 8, 7, 2, 5, 3, 0, 1, 6, 4);
        round!(40, 9, 14, 11, 5, 8, 12, 15, 1, 13, 3, 0, 10, 2, 6, 4, 7);
        round!(48, 11, 15, 5, 0, 1, 9, 8, 6, 14, 10, 2, 12, 3, 4, 7, 13);

        if SAVE {
            for k in 0..4 {
                let lo0 = xor16(state[2 * k], state[2 * k + 8]);
                let lo1 = xor16(state[2 * k + 1], state[2 * k + 9]);
                let hi0 = xor16(state[2 * k + 8], cv_v[2 * k]);
                let hi1 = xor16(state[2 * k + 9], cv_v[2 * k + 1]);
                *out_lo.add(k) = _mm512_permutex2var_epi32(lo0, il_a, lo1);
                *out_lo.add(4 + k) = _mm512_permutex2var_epi32(lo0, il_b, lo1);
                *out_hi.add(k) = _mm512_permutex2var_epi32(hi0, il_a, hi1);
                *out_hi.add(4 + k) = _mm512_permutex2var_epi32(hi0, il_b, hi1);
            }
        }
    }
}
pub(crate) unsafe fn generate_tile16_inline(init: u64, tile: usize, out: *mut u8) {
    #[repr(C,align(64))] struct StackAnchor([u8;64]);
    let mut aligned=core::mem::MaybeUninit::<StackAnchor>::uninit();
    core::hint::black_box(aligned.as_mut_ptr());
    assert!(tile < 4096);
    unsafe {
        for pair in 0..4 {
            let physical = tile * 64 + pair * 16;
            let base = physical / 256 + ((physical % 256) / 8) * 2048;
            let input = prepare16(init, base);
            recompute_pair_tile_inline::<false>(
                &input,
                out.add(pair * 128),
                core::ptr::null_mut(),
                core::ptr::null_mut(),
                core::ptr::null_mut(),
            );
        }
    }
}

const SF_BLOCKS: usize = flock_core::lincheck::SHIFT_FREE_BLOCKS;

pub(crate) fn shift_free_enabled() -> bool {
    static ON: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("FLOCK_NO_ROOT_SHIFT_FREE").is_none());
    *ON
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni"
))]
#[repr(C, align(64))]
struct SfConsts {
    idx0: [u8; 64],
    idx1: [u8; 64],
    tr8: [u64; 8],
    /// `idx0` / `idx1` re-based onto `[lo half | hi half]` (one 256-bit half
    /// of each source side by side); the two coincide, see the const check.
    idx_half: [u8; 64],
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni"
))]
static SF_CONSTS: SfConsts = SfConsts {
    idx0: {
        let mut a = [0u8; 64];
        let mut i = 0;
        while i < 64 {
            let byte = i / 8;
            let lane = 7 - (i % 8);
            a[i] = (if byte < 4 { lane * 4 + byte } else { 64 + lane * 4 + (byte - 4) }) as u8;
            i += 1;
        }
        a
    },
    idx1: {
        let mut a = [0u8; 64];
        let mut i = 0;
        while i < 64 {
            let byte = i / 8;
            let lane = 7 - (i % 8);
            a[i] = (if byte < 4 { 32 + lane * 4 + byte } else { 96 + lane * 4 + (byte - 4) }) as u8;
            i += 1;
        }
        a
    },
    tr8: [0x8040_2010_0804_0201u64; 8],
    idx_half: {
        let mut a = [0u8; 64];
        let mut i = 0;
        while i < 64 {
            let byte = i / 8;
            let lane = 7 - (i % 8);
            a[i] = (if byte < 4 { lane * 4 + byte } else { 32 + lane * 4 + (byte - 4) }) as u8;
            i += 1;
        }
        a
    },
};

// The half-lane publish is the two-source permute exactly when `idx0` reads
// only bytes 0..32 and `idx1` only bytes 32..64 of each source, at the same
// in-half offsets. Checked at compile time against the original tables.
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni"
))]
const _: () = {
    let mut i = 0;
    while i < 64 {
        let (a, b, h) = (SF_CONSTS.idx0[i], SF_CONSTS.idx1[i], SF_CONSTS.idx_half[i]);
        // bit 6 selects the second source in the two-source permute
        assert!(a & 63 < 32 && b & 63 >= 32);
        assert!(a >> 6 == b >> 6 && (a & 63) + 32 == (b & 63));
        assert!(h == (a & 31) + 32 * (a >> 6));
        i += 1;
    }
};

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni"
))]
#[repr(C, align(64))]
struct SfRotMasks {
    rotr16: [u8; 64],
    rotr8: [u8; 64],
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni"
))]
static SF_ROT_MASKS: SfRotMasks = SfRotMasks {
    rotr16: [
        2, 3, 0, 1, 6, 7, 4, 5, 10, 11, 8, 9, 14, 15, 12, 13,
        2, 3, 0, 1, 6, 7, 4, 5, 10, 11, 8, 9, 14, 15, 12, 13,
        2, 3, 0, 1, 6, 7, 4, 5, 10, 11, 8, 9, 14, 15, 12, 13,
        2, 3, 0, 1, 6, 7, 4, 5, 10, 11, 8, 9, 14, 15, 12, 13,
    ],
    rotr8: [
        1, 2, 3, 0, 5, 6, 7, 4, 9, 10, 11, 8, 13, 14, 15, 12,
        1, 2, 3, 0, 5, 6, 7, 4, 9, 10, 11, 8, 13, 14, 15, 12,
        1, 2, 3, 0, 5, 6, 7, 4, 9, 10, 11, 8, 13, 14, 15, 12,
        1, 2, 3, 0, 5, 6, 7, 4, 9, 10, 11, 8, 13, 14, 15, 12,
    ],
};

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni"
))]
#[inline(always)]
unsafe fn xor_rotr_p5<const OFF: usize>(x: V16, y: V16, masks: *const u8) -> V16 {
    let out: V16;
    unsafe {
        core::arch::asm!(
            "vpxord {out:z}, {x:z}, {y:z}",
            "vpshufb {out:z}, {out:z}, [{m} + {off}]",
            x = in(zmm_reg) x,
            y = in(zmm_reg) y,
            m = in(reg) masks,
            off = const OFF,
            out = lateout(zmm_reg) out,
            options(pure, readonly, nostack, preserves_flags),
        );
    }
    out
}

/// Slice O24a (`FLOCK_NO_LC_GEN16_OPT=1`): when `P5_ROT` is true, offload
/// `rotr16`/`rotr8` (112 `vprold`) from Port 0 to memory-operand `vpshufb` on
/// Port 5 (zero extra ZMMs) and fold `pw(1..=17)` with `vpshldd` (Port 5).
#[inline(always)]
unsafe fn recompute_pair_tile_sf<const CLEAN_ADDR: bool, const P5_ROT: bool>(
    prepared: &Prepared16,
    out: *mut u8,
) {
    unsafe {
        let cv_v = &prepared.cv;
        let m = &prepared.message;
        let tlo = prepared.counter_lo;
        let thi = prepared.counter_hi;
        let blen = prepared.block_len;
        let flags = prepared.flags;

        let mut state: [V16; 16] = [
            cv_v[0],
            cv_v[1],
            cv_v[2],
            cv_v[3],
            cv_v[4],
            cv_v[5],
            cv_v[6],
            cv_v[7],
            dup16(BLAKE3_IV[0]),
            dup16(BLAKE3_IV[1]),
            dup16(BLAKE3_IV[2]),
            dup16(BLAKE3_IV[3]),
            tlo,
            thi,
            blen,
            flags,
        ];

        #[cfg(all(
            target_arch = "x86_64",
            target_feature = "avx512f",
            target_feature = "avx512bw",
            target_feature = "avx512vbmi",
            target_feature = "gfni"
        ))]
        let (sf_ix, sf_tr): (V16, V16) = (
            _mm512_load_si512(core::ptr::addr_of!(SF_CONSTS.idx_half).cast()),
            _mm512_load_si512(core::ptr::addr_of!(SF_CONSTS.tr8).cast()),
        );

        #[cfg(all(
            target_arch = "x86_64",
            target_feature = "avx512f",
            target_feature = "avx512bw",
            target_feature = "avx512vbmi",
            target_feature = "gfni"
        ))]
        let (out_b0, out_b1, out_b2, rot_masks) = (
            out,
            out.add(64 * 128),
            out.add(128 * 128),
            core::ptr::addr_of!(SF_ROT_MASKS).cast::<u8>(),
        );

        #[cfg(all(
            target_arch = "x86_64",
            target_feature = "avx512f",
            target_feature = "avx512bw",
            target_feature = "avx512vbmi",
            target_feature = "gfni"
        ))]
        macro_rules! pub_sf {
            ($group:expr, $lo:expr, $hi:expr) => {{
                let lo: V16 = $lo;
                let hi: V16 = $hi;
                let (_t0, _t1): (V16, V16);
                if CLEAN_ADDR {
                    let dst = match const { ($group) / 64 } {
                        0 => out_b0,
                        1 => out_b1,
                        _ => out_b2,
                    };
                    core::arch::asm!(
                        "vshufi64x2 {t0:z}, {lo:z}, {hi:z}, 0x44",
                        "vshufi64x2 {t1:z}, {lo:z}, {hi:z}, 0xEE",
                        "vpermb {t0:z}, {ix:z}, {t0:z}",
                        "vpermb {t1:z}, {ix:z}, {t1:z}",
                        "vgf2p8affineqb {t0:z}, {tr:z}, {t0:z}, 0",
                        "vgf2p8affineqb {t1:z}, {tr:z}, {t1:z}, 0",
                        "vmovdqa64 [{dst} + {off}], {t0:z}",
                        "vmovdqa64 [{dst} + {off64}], {t1:z}",
                        dst = in(reg) dst,
                        off = const ((($group) % 64) * 128),
                        off64 = const ((($group) % 64) * 128 + 64),
                        lo = in(zmm_reg) lo,
                        hi = in(zmm_reg) hi,
                        ix = in(zmm_reg) sf_ix,
                        tr = in(zmm_reg) sf_tr,
                        t0 = out(zmm_reg) _t0,
                        t1 = out(zmm_reg) _t1,
                        options(nostack, preserves_flags),
                    );
                } else {
                    let dst = out.add(($group) * 128);
                    core::arch::asm!(
                        "vshufi64x2 {t0:z}, {lo:z}, {hi:z}, 0x44",
                        "vshufi64x2 {t1:z}, {lo:z}, {hi:z}, 0xEE",
                        "vpermb {t0:z}, {ix:z}, {t0:z}",
                        "vpermb {t1:z}, {ix:z}, {t1:z}",
                        "vgf2p8affineqb {t0:z}, {tr:z}, {t0:z}, 0",
                        "vgf2p8affineqb {t1:z}, {tr:z}, {t1:z}, 0",
                        "vmovdqa64 [{dst} + 0], {t0:z}",
                        "vmovdqa64 [{dst} + 64], {t1:z}",
                        dst = in(reg) dst,
                        lo = in(zmm_reg) lo,
                        hi = in(zmm_reg) hi,
                        ix = in(zmm_reg) sf_ix,
                        tr = in(zmm_reg) sf_tr,
                        t0 = out(zmm_reg) _t0,
                        t1 = out(zmm_reg) _t1,
                        options(nostack, preserves_flags),
                    );
                }
            }};
        }
        #[cfg(not(all(
            target_arch = "x86_64",
            target_feature = "avx512f",
            target_feature = "avx512bw",
            target_feature = "avx512vbmi",
            target_feature = "gfni"
        )))]
        let wa = RootW16::new(out, dup16(0));
        #[cfg(not(all(
            target_arch = "x86_64",
            target_feature = "avx512f",
            target_feature = "avx512bw",
            target_feature = "avx512vbmi",
            target_feature = "gfni"
        )))]
        macro_rules! pub_sf {
            ($group:expr, $lo:expr, $hi:expr) => {{
                wa.publish($group, $lo, $hi);
            }};
        }

        pub_sf!(0, cv_v[0], cv_v[1]);
        pub_sf!(1, cv_v[2], cv_v[3]);
        pub_sf!(2, cv_v[4], cv_v[5]);
        pub_sf!(3, cv_v[6], cv_v[7]);
        let one = dup16(1);
        let chain: [V16; 18] = [
            m[0], m[1], m[2], m[3], m[4], m[5], m[6], m[7], m[8], m[9], m[10], m[11], m[12], m[13],
            m[14], m[15], tlo, thi,
        ];
        let pw = |k: usize| -> V16 {
            if k == 0 {
                or16(one, shl16::<1>(chain[0]))
            } else {
                #[cfg(all(
                    target_arch = "x86_64",
                    target_feature = "avx512f",
                    target_feature = "avx512vbmi2"
                ))]
                if P5_ROT {
                    return _mm512_shldi_epi32::<1>(chain[k], chain[k - 1]);
                }
                or16(shr16::<31>(chain[k - 1]), shl16::<1>(chain[k]))
            }
        };
        pub_sf!(4, pw(0), pw(1));
        pub_sf!(5, pw(2), pw(3));
        pub_sf!(6, pw(4), pw(5));
        pub_sf!(7, pw(6), pw(7));
        pub_sf!(8, pw(8), pw(9));
        pub_sf!(9, pw(10), pw(11));
        pub_sf!(10, pw(12), pw(13));
        pub_sf!(11, pw(14), pw(15));
        pub_sf!(12, pw(16), pw(17));
        core::arch::asm!("", options(nostack, preserves_flags));

        #[cfg(all(
            target_arch = "x86_64",
            target_feature = "avx512f",
            target_feature = "avx512bw",
            target_feature = "avx512vbmi",
            target_feature = "gfni"
        ))]
        let _ = rot_masks;

        macro_rules! g {
            ($g:expr, $la:literal, $lb:literal, $lc:literal, $ld:literal,
             $mx:literal, $my:literal) => {{
                const GRP: usize = 13 + 3 * ($g);
                let (t0, p0) = add_root16(state[$la], state[$lb]);
                let (a1, p1) = add_root16(t0, m[$mx]);
                let p0 = if ($g) == 0 { RootW16::select(0x8000_0000, thi, p0) } else { p0 };
                pub_sf!(GRP, p0, p1);
                let d1 = {
                    #[cfg(all(
                        target_arch = "x86_64",
                        target_feature = "avx512f",
                        target_feature = "avx512bw",
                        target_feature = "avx512vbmi",
                        target_feature = "gfni"
                    ))]
                    {
                        if P5_ROT {
                            xor_rotr_p5::<0>(state[$ld], a1, rot_masks)
                        } else {
                            xor_rotr16::<16, 16>(state[$ld], a1)
                        }
                    }
                    #[cfg(not(all(
                        target_arch = "x86_64",
                        target_feature = "avx512f",
                        target_feature = "avx512bw",
                        target_feature = "avx512vbmi",
                        target_feature = "gfni"
                    )))]
                    {
                        xor_rotr16::<16, 16>(state[$ld], a1)
                    }
                };
                let (c1s, p2) = add_root16(state[$lc], d1);
                let b1 = xor_rotr16::<12, 20>(state[$lb], c1s);
                let (t1, p3) = add_root16(a1, b1);
                pub_sf!(GRP + 1, p2, p3);
                let (a2, p4) = add_root16(t1, m[$my]);
                let d2 = {
                    #[cfg(all(
                        target_arch = "x86_64",
                        target_feature = "avx512f",
                        target_feature = "avx512bw",
                        target_feature = "avx512vbmi",
                        target_feature = "gfni"
                    ))]
                    {
                        if P5_ROT {
                            xor_rotr_p5::<64>(d1, a2, rot_masks)
                        } else {
                            xor_rotr16::<8, 24>(d1, a2)
                        }
                    }
                    #[cfg(not(all(
                        target_arch = "x86_64",
                        target_feature = "avx512f",
                        target_feature = "avx512bw",
                        target_feature = "avx512vbmi",
                        target_feature = "gfni"
                    )))]
                    {
                        xor_rotr16::<8, 24>(d1, a2)
                    }
                };
                let (c2s, p5) = add_root16(c1s, d2);
                pub_sf!(GRP + 2, p4, p5);
                core::arch::asm!("", options(nostack, preserves_flags));
                let bn = xor_rotr16::<7, 25>(b1, c2s);
                state[$la] = a2;
                state[$lb] = bn;
                state[$lc] = c2s;
                state[$ld] = d2;
            }};
        }
        macro_rules! round {
            ($gb:literal, $m0:literal, $m1:literal, $m2:literal, $m3:literal,
             $m4:literal, $m5:literal, $m6:literal, $m7:literal,
             $m8:literal, $m9:literal, $m10:literal, $m11:literal,
             $m12:literal, $m13:literal, $m14:literal, $m15:literal) => {{
                g!($gb, 0, 4, 8, 12, $m0, $m1);
                g!($gb + 1, 1, 5, 9, 13, $m2, $m3);
                g!($gb + 2, 2, 6, 10, 14, $m4, $m5);
                g!($gb + 3, 3, 7, 11, 15, $m6, $m7);
                g!($gb + 4, 0, 5, 10, 15, $m8, $m9);
                g!($gb + 5, 1, 6, 11, 12, $m10, $m11);
                g!($gb + 6, 2, 7, 8, 13, $m12, $m13);
                g!($gb + 7, 3, 4, 9, 14, $m14, $m15);
            }};
        }
        round!(0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15);
        round!(8, 2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8);
        round!(16, 3, 4, 10, 12, 13, 2, 7, 14, 6, 5, 9, 0, 11, 15, 8, 1);
        round!(24, 10, 7, 12, 9, 14, 3, 13, 15, 4, 0, 11, 2, 5, 8, 1, 6);
        round!(32, 12, 13, 9, 11, 15, 10, 14, 8, 7, 2, 5, 3, 0, 1, 6, 4);
        round!(40, 9, 14, 11, 5, 8, 12, 15, 1, 13, 3, 0, 10, 2, 6, 4, 7);
        round!(48, 11, 15, 5, 0, 1, 9, 8, 6, 14, 10, 2, 12, 3, 4, 7, 13);
        let _ = (blen, flags, state);
    }
}

#[cold]
#[inline(never)]
unsafe fn generate_tile16_sf_cached_cold(
    c: &prep16_cache::Cache,
    init: u64,
    tile: usize,
    out: *mut u8,
) {
    unsafe {
        for pair in 0..4 {
            let physical = tile * 64 + pair * 16;
            let base = physical / 256 + ((physical % 256) / 8) * 2048;
            let input = prepare16_cached(c, init, base);
            #[cfg(all(
                target_arch = "x86_64",
                target_feature = "avx512f",
                target_feature = "avx512bw",
                target_feature = "avx512vbmi",
                target_feature = "gfni"
            ))]
            recompute_pair_tile_sf::<true, false>(&input, out.add(pair * SF_BLOCKS * 128));
            #[cfg(not(all(
                target_arch = "x86_64",
                target_feature = "avx512f",
                target_feature = "avx512bw",
                target_feature = "avx512vbmi",
                target_feature = "gfni"
            )))]
            recompute_pair_tile_sf::<true, false>(&input, out.add(pair * 128));
        }
    }
}

#[cold]
#[inline(never)]
unsafe fn generate_tile16_sf_legacy_cold(init: u64, tile: usize, out: *mut u8) {
    unsafe {
        for pair in 0..4 {
            let physical = tile * 64 + pair * 16;
            let base = physical / 256 + ((physical % 256) / 8) * 2048;
            let input = if let Some(c) = prep16_cache::get() {
                prepare16_cached(c, init, base)
            } else {
                prepare16_raw(init, base)
            };
            #[cfg(all(
                target_arch = "x86_64",
                target_feature = "avx512f",
                target_feature = "avx512bw",
                target_feature = "avx512vbmi",
                target_feature = "gfni"
            ))]
            recompute_pair_tile_sf::<false, false>(&input, out.add(pair * SF_BLOCKS * 128));
            #[cfg(not(all(
                target_arch = "x86_64",
                target_feature = "avx512f",
                target_feature = "avx512bw",
                target_feature = "avx512vbmi",
                target_feature = "gfni"
            )))]
            recompute_pair_tile_sf::<false, false>(&input, out.add(pair * 128));
        }
    }
}

#[cold]
#[inline(never)]
unsafe fn generate_tile16_sf_clean_base_cold(init: u64, tile: usize, out: *mut u8) {
    unsafe {
        for pair in 0..4 {
            let physical = tile * 64 + pair * 16;
            let base = physical / 256 + ((physical % 256) / 8) * 2048;
            let input = prepare16_raw(init, base);
            #[cfg(all(
                target_arch = "x86_64",
                target_feature = "avx512f",
                target_feature = "avx512bw",
                target_feature = "avx512vbmi",
                target_feature = "gfni"
            ))]
            recompute_pair_tile_sf::<true, false>(&input, out.add(pair * SF_BLOCKS * 128));
            #[cfg(not(all(
                target_arch = "x86_64",
                target_feature = "avx512f",
                target_feature = "avx512bw",
                target_feature = "avx512vbmi",
                target_feature = "gfni"
            )))]
            recompute_pair_tile_sf::<true, false>(&input, out.add(pair * 128));
        }
    }
}

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512dq",
    target_feature = "avx512vbmi",
    target_feature = "avx512vbmi2",
    target_feature = "gfni"
))]
core::arch::global_asm!(include_str!("blake3_roots_recompute_sf.S"), options(raw));

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512dq",
    target_feature = "avx512vbmi",
    target_feature = "avx512vbmi2",
    target_feature = "gfni"
))]
unsafe extern "C" {
    fn flock_generate_pair_tile_sf_asm(init: u64, base: usize, out: *mut u8);
}

#[cold]
#[inline(never)]
unsafe fn generate_tile16_sf_rust_cold(init: u64, tile: usize, out: *mut u8) {
    #[repr(C, align(64))]
    struct StackAnchor([u8; 64]);
    let mut aligned = core::mem::MaybeUninit::<StackAnchor>::uninit();
    core::hint::black_box(aligned.as_mut_ptr());
    unsafe {
        for pair in 0..4 {
            let physical = tile * 64 + pair * 16;
            let base = physical / 256 + ((physical % 256) / 8) * 2048;
            let input = prepare16_raw(init, base);
            #[cfg(all(
                target_arch = "x86_64",
                target_feature = "avx512f",
                target_feature = "avx512bw",
                target_feature = "avx512vbmi",
                target_feature = "gfni"
            ))]
            recompute_pair_tile_sf::<true, true>(&input, out.add(pair * SF_BLOCKS * 128));
            #[cfg(not(all(
                target_arch = "x86_64",
                target_feature = "avx512f",
                target_feature = "avx512bw",
                target_feature = "avx512vbmi",
                target_feature = "gfni"
            )))]
            recompute_pair_tile_sf::<true, true>(&input, out.add(pair * 128));
        }
    }
}

/// # Safety
pub(crate) unsafe fn generate_tile16_sf(init: u64, tile: usize, out: *mut u8) {
    static MODE: std::sync::LazyLock<u8> = std::sync::LazyLock::new(|| {
        if std::env::var_os("FLOCK_NO_GEN_TILE_SF_CLEAN").is_some() {
            return 4;
        }
        if prep16_cache::get().is_some() {
            return 3;
        }
        if std::env::var_os("FLOCK_NO_LC_GEN16_OPT").is_some() {
            return 2;
        }
        if std::env::var_os("FLOCK_NO_GEN16_ASM").is_some() {
            return 1;
        }
        0
    });
    assert!(tile < 4096);
    unsafe {
        let mode = *MODE;
        #[cfg(all(
            target_os = "linux",
            target_arch = "x86_64",
            target_feature = "avx512f",
            target_feature = "avx512bw",
            target_feature = "avx512dq",
            target_feature = "avx512vbmi",
            target_feature = "avx512vbmi2",
            target_feature = "gfni"
        ))]
        if mode == 0 {
            for pair in 0..4 {
                let physical = tile * 64 + pair * 16;
                let base = physical / 256 + ((physical % 256) / 8) * 2048;
                flock_generate_pair_tile_sf_asm(init, base, out.add(pair * SF_BLOCKS * 128));
            }
            return;
        }
        match mode {
            4 => generate_tile16_sf_legacy_cold(init, tile, out),
            3 => generate_tile16_sf_cached_cold(prep16_cache::get().unwrap(), init, tile, out),
            2 => generate_tile16_sf_clean_base_cold(init, tile, out),
            _ => generate_tile16_sf_rust_cold(init, tile, out),
        }
    }
}

#[cfg(test)]
mod shift_free_validation {
    use super::*;
    #[repr(C, align(64))]
    struct SfTile([u8; SF_BLOCKS * 512]);
    fn bits(tile: &[u8], group: usize, c: usize) -> u64 {
        let pair = c / 16;
        let l = c % 16;
        let off = group * 512 + pair * 128 + (l / 8) * 64 + (l % 8) * 4;
        let lo = u32::from_le_bytes(tile[off..off + 4].try_into().unwrap());
        let hi = u32::from_le_bytes(tile[off + 32..off + 36].try_into().unwrap());
        u64::from(lo) | (u64::from(hi) << 32)
    }
    #[cfg(all(
        target_arch = "x86_64",
        target_feature = "avx512f",
        target_feature = "avx512bw",
        target_feature = "avx512vbmi",
        target_feature = "gfni"
    ))]
    fn sf_bit(tile: &[u8], group: usize, c: usize, b: usize) -> u64 {
        let pair = c / 16;
        let l = c % 16;
        let half = l / 8;
        let lane = l % 8;
        let off = pair * SF_BLOCKS * 128 + group * 128 + half * 64 + (b / 8) * 8 + (b % 8);
        u64::from((tile[off] >> lane) & 1)
    }
    #[cfg(not(all(
        target_arch = "x86_64",
        target_feature = "avx512f",
        target_feature = "avx512bw",
        target_feature = "avx512vbmi",
        target_feature = "gfni"
    )))]
    fn sf_bit(tile: &[u8], group: usize, c: usize, b: usize) -> u64 {
        (bits(tile, group, c) >> b) & 1
    }
    fn sf_pos(r: usize) -> (usize, usize) {
        if r < 832 {
            (r / 64, r % 64)
        } else if r == 832 {
            (13, 31)
        } else {
            let q = r - 833;
            let (g, k, i) = (q / 186, (q % 186) / 31, q % 31);
            (13 + 3 * g + k / 2, 32 * (k % 2) + i)
        }
    }
    #[test]
    fn shift_free_tile_matches_dense_roots() {
        assert_eq!(SF_BLOCKS, 181);
        let mut dense = Box::new(Tile([0xa5; 176 * 512]));
        let mut sf = Box::new(SfTile([0x5a; SF_BLOCKS * 512]));
        let mut sf_base = Box::new(SfTile([0x3c; SF_BLOCKS * 512]));
        for seed in [0u64, 0x1234_5678_9abc_def0, u64::MAX] {
            for tile in [0usize, 1, 3, 4, 31, 127, 1024, 2047, 4095] {
                unsafe {
                    generate_tile16_inline(seed, tile, dense.0.as_mut_ptr());
                    generate_tile16_sf(seed, tile, sf.0.as_mut_ptr());
                    generate_tile16_sf_clean_base_cold(seed, tile, sf_base.0.as_mut_ptr());
                }
                assert_eq!(sf.0, sf_base.0, "opt vs base seed {seed:x} tile {tile}");
                for c in 0..64 {
                    for r in 0..DIRECT_BITS {
                        let d = (bits(&dense.0, r / 64, c) >> (r % 64)) & 1;
                        let (g, b) = sf_pos(r);
                        let x = sf_bit(&sf.0, g, c, b);
                        assert_eq!(d, x, "seed {seed:x} tile {tile} c {c} root {r}");
                    }
                }
            }
        }
    }
}

pub(crate) fn selected_generator() -> Option<(
    unsafe fn(u64, usize, *mut u8),
    Option<flock_core::lincheck::RootPairGenerator>,
)> {
    if !enabled() || !direct_plan_valid() {
        return None;
    }
    static EIGHT: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("FLOCK_ROOT_RECOMPUTE8").is_some());
    static REUSE: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("FLOCK_NO_ROOT_PAIR_REUSE").is_none());
    static INLINE:std::sync::LazyLock<bool>=std::sync::LazyLock::new(||
        std::env::var_os("FLOCK_NO_ROOT_INLINE_PREP").is_none());
    if *EIGHT {
        Some((generate_tile, None))
    } else {
        Some((
            if *INLINE {generate_tile16_inline} else {generate_tile16},
            if *REUSE {
                Some(generate_pair_with_deps)
            } else {
                None
            },
        ))
    }
}

#[test]
fn paired_dependencies_match_independent_blake3_pass() {
    for seed in [0u64, 0x1234_5678_9abc_def0, u64::MAX] {
        for tile in [0usize, 3, 4, 127, 4095] {
            super::super::blake3_zregen::imp::check_generated_pair(
                seed,
                tile,
                generate_tile16,
                generate_pair_with_deps,
            );
        }
    }
}

// Packed products are (sum XOR x) AND (sum XOR y). Form the full
// three-input Boolean function directly, retaining the already-computed sum.
#[inline(always)]
fn add_root8(x: V8, y: V8) -> (V8, V8) {
    unsafe {
        let s = _mm256_add_epi32(x, y);
        (s, _mm256_ternarylogic_epi32::<0x42>(x, y, s))
    }
}
#[inline(always)]
fn add_root16(x: V16, y: V16) -> (V16, V16) {
    unsafe {
        let s = _mm512_add_epi32(x, y);
        (s, _mm512_ternarylogic_epi32::<0x42>(x, y, s))
    }
}

#[path = "blake3_stage_recompute.rs"]
pub(crate) mod stage_recompute;

#[path="blake3_fused_fold.rs"]
pub(crate) mod fused_fold;

#[cfg(test)]
mod root_inline_validation {
 use super::*;
 #[repr(C,align(64))]struct Guarded{before:[u8;64],tile:[u8;176*512],after:[u8;64]}
 #[test]
 fn inline_all_tiles_match_original_with_guards(){
  assert!(direct_plan_valid());
  let mut old=Box::new(Guarded{before:[0x69;64],tile:[0xa5;176*512],after:[0x96;64]});
  let mut new=Box::new(Guarded{before:[0x69;64],tile:[0x5a;176*512],after:[0x96;64]});
  for seed in[0,0x1234_5678_9abc_def0,u64::MAX]{for tile in 0..4096{
   old.tile.fill(0xa5);new.tile.fill(0x5a);
   unsafe{generate_tile16(seed,tile,old.tile.as_mut_ptr());generate_tile16_inline(seed,tile,new.tile.as_mut_ptr());}
   assert_eq!(old.tile,new.tile,"seed{seed:x}tile{tile}");
   assert_eq!(old.before,[0x69;64]);assert_eq!(new.before,[0x69;64]);
   assert_eq!(old.after,[0x96;64]);assert_eq!(new.after,[0x96;64]);
  }}
 }
 #[test]
 fn inline_matches_octawriter_and_dependency_reader(){
  let mut old=Box::new(Tile([0xa5;176*512]));let mut new=Box::new(Tile([0x5a;176*512]));
  for seed in[0,0x1234_5678_9abc_def0,u64::MAX]{for tile in[0,1,3,4,31,127,1024,4095]{
   unsafe{generate_tile(seed,tile,old.0.as_mut_ptr());generate_tile16_inline(seed,tile,new.0.as_mut_ptr());}
   assert_eq!(old.0,new.0,"octa seed{seed:x}tile{tile}");
   super::super::super::blake3_zregen::imp::check_generated_pair(
      seed,tile,generate_tile16_inline,generate_pair_with_deps);
  }}
 }
}
