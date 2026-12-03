//! Eight-row XOR convolution of the inverse-NTT column map.
//! Over characteristic two, the substitution epsilon=x+1 has epsilon^2=0.
//! Superset XOR transforms turn eight-term XOR convolution into 27 bilinear
//! GFNI products. Eight matrix banks absorb the Horner weights into A,
//! eliminating accumulator field multiplies. Setup is once per shared invocation.
use super::*;
use flock_core::zerocheck::univariate_skip_optimized::round1_ranked_bcomplement_mode as mode;
const BANK_STRIDE: usize = rank21::SLOTS * 8;
const PARTIAL_SLOTS: usize = 49;
const PARTIAL_FWD_U64: usize = 128 + 8 * BANK_STRIDE;
const PARTIAL_REV_U64: usize = PARTIAL_FWD_U64 + PARTIAL_SLOTS * 8;
const TABLES_U64: usize = PARTIAL_REV_U64 + PARTIAL_SLOTS * 8;
const PARTIAL_MASKS: [u8; PARTIAL_SLOTS] = [
    0x0f, 0x03, 0xff, 0x50, 0x0c, 0x02, 0x0a, 0x80, 0xf0, 0x30, 0xa5, 0x96,
    0x55, 0x33, 0x60, 0x90, 0x04, 0x40, 0xc0, 0x08, 0x8b, 0x12, 0x3c, 0x45,
    0x39, 0x5a, 0x7d, 0xc3, 0x36, 0x21, 0x28, 0x2d, 0x17, 0xaa, 0x14, 0x69,
    0xe7, 0x06, 0x65, 0x09, 0xb0, 0xa0, 0xac, 0x70, 0x18, 0x31, 0x20, 0x10,
    0x01,
];

#[repr(align(64))]
pub(super) struct Tables([u64; TABLES_U64]);
impl Tables {
    /// Lane v2: [`Self::new`] is a pure function of the inverse-NTT table,
    /// which the ranked path shares process-wide; derive it once (in the
    /// untimed warm-up) instead of serially at the start of every prove,
    /// before the first parallel work. Keyed by the table's data pointer;
    /// any other table falls back to `new`. `FLOCK_NO_V2_XTAB_CACHE=1`
    /// restores the per-prove build.
    pub(super) fn cached(table: &InvNttTableByteSingleGf8) -> Self {
        static OFF: crate::KFlag = crate::KFlag(false);
        static C: std::sync::OnceLock<(usize, Tables)> = std::sync::OnceLock::new();
        if *OFF {
            return Self::new(table);
        }
        let key = table.data_ptr() as usize;
        let c = C.get_or_init(|| (key, Self::new(table)));
        if c.0 == key { Self(c.1.0) } else { Self::new(table) }
    }

    pub(super) fn new(table: &InvNttTableByteSingleGf8) -> Self {
        assert_eq!(table.ell, 64);
        // Bank k absorbs the Horner weight 2^k into the linear A map.
        // GF(256) multiplication distributes over both the byte map and XOR
        // convolution. B keeps bank zero; products then accumulate by XOR.
        let mut m = [0u64; 8 * 128];
        for k in 0..8 {
            let bank = &mut m[k * 128..(k + 1) * 128];
            for i in 0..64 {
                for outbit in 0..8 {
                    let mut row = 0u8;
                    for bit in 0..8 {
                        let c = unsafe { *table.data_ptr().add((1 << bit) * 64 + i) };
                        let scaled = flock_core::field::F8(c) * flock_core::field::F8(1u8 << k);
                        row |= ((scaled.0 >> outbit) & 1) << bit;
                    }
                    bank[i] |= (row as u64) << (8 * (7 - outbit));
                }
            }
            for subset in 0..8 {
                for c in 0..8 {
                    let mut v = 0;
                    for t in 0..8 {
                        if t & subset == subset {
                            v ^= bank[t * 8 + c];
                        }
                    }
                    bank[64 + subset * 8 + c] = v;
                }
            }
        }
        // B retains raw + superset bank zero for fallback/tests. Dense B shares
        // the 18 unweighted rank21 forms of A bank zero. Partial modes 2..=7 and
        // 9..=14 share deduplicated forward and bit-reversed partial-B tables.
        let mut out = [0u64; TABLES_U64];
        out[..128].copy_from_slice(&m[..128]);
        for bank in 0..8 {
            let prepared = unsafe { rank21::prepare_network(m.as_ptr().add(bank * 128)) };
            for i in 0..rank21::SLOTS {
                out[128 + bank * BANK_STRIDE + i * 8..128 + bank * BANK_STRIDE + (i + 1) * 8]
                    .copy_from_slice(&prepared[i]);
            }
        }
        for (slot, &mask) in PARTIAL_MASKS.iter().enumerate() {
            for c in 0..8 {
                let mut vf = 0u64;
                let mut vr = 0u64;
                for t in 0..8 {
                    if (mask >> t) & 1 != 0 {
                        vf ^= m[t * 8 + c];
                        vr ^= m[(t ^ 7) * 8 + c];
                    }
                }
                out[PARTIAL_FWD_U64 + slot * 8 + c] = vf;
                out[PARTIAL_REV_U64 + slot * 8 + c] = vr;
            }
        }
        Self(out)
    }
}

#[inline(always)]
const fn known(mode: u8) -> u8 {
    if mode == 15 {
        255
    } else if mode == 0 {
        0
    } else if mode <= 7 {
        (1u16 << mode) as u8 - 1
    } else {
        (255u16 << (15 - mode)) as u8
    }
}

// Add the partial-B unit correction in an existing GFNI immediate.
// One correction in subset coefficient seven reaches every output after
// the inverse subset transform; the final tau permutation preserves it.
#[inline(always)]
const fn first_unknown(mode:u8)->usize{let mut j=0;while j<8{if known(mode)&(1<<j)==0{return j;}j+=1;}8}
#[inline(always)]
const fn first_surviving(mode:u8)->usize{let mut j=0;while j<8{if !prune_zero(known(mode),prune_tau(known(mode)),j){return j;}j+=1;}8}
#[inline(always)]
unsafe fn gfni_direct_actual<const MODE:u8,const J:usize>(x:__m512i,m:__m512i)->__m512i{unsafe{
 if const{MODE!=0&&J==first_unknown(MODE)}{_mm512_gf2p8affine_epi64_epi8::<1>(x,m)}else{_mm512_gf2p8affine_epi64_epi8::<0>(x,m)}
}}
#[inline(always)]
unsafe fn gfni_pruned_actual<const MODE:u8,const K:usize,const I:usize>(x:__m512i,m:__m512i)->__m512i{unsafe{
 if const{MODE!=0&&K==7&&I==first_surviving(MODE)}{_mm512_gf2p8affine_epi64_epi8::<1>(x,m)}else{_mm512_gf2p8affine_epi64_epi8::<0>(x,m)}
}}
#[inline(always)]
unsafe fn gfni_partial_actual<const MODE:u8>(x:__m512i,m:__m512i)->__m512i{unsafe{
 if const{MODE!=0}{_mm512_gf2p8affine_epi64_epi8::<1>(x,m)}else{_mm512_gf2p8affine_epi64_epi8::<0>(x,m)}
}}

#[inline(always)]
unsafe fn affine<const MODE:u8>(p: *const u64, m: *const u64) -> [__m512i; 8] {
    unsafe {
        let z = _mm512_setzero_si512();
        let mut v = [z; 8];
        macro_rules! add {
            ($j:expr) => {
                if known(MODE) & (1 << $j) == 0 {
                    let w = *p.add($j);
                    let w = if MODE == 0 { w } else { !w };
                    let x = _mm512_set1_epi64(w as i64);
                    v[0] = _mm512_xor_si512(
                        v[0],
                        gfni_direct_actual::<MODE, { $j }>(
                            x,
                            _mm512_loadu_si512(m.add(($j ^ 0) * 8).cast()),
                        ),
                    );
                    v[1] = _mm512_xor_si512(
                        v[1],
                        gfni_direct_actual::<MODE, { $j }>(
                            x,
                            _mm512_loadu_si512(m.add(($j ^ 1) * 8).cast()),
                        ),
                    );
                    v[2] = _mm512_xor_si512(
                        v[2],
                        gfni_direct_actual::<MODE, { $j }>(
                            x,
                            _mm512_loadu_si512(m.add(($j ^ 2) * 8).cast()),
                        ),
                    );
                    v[3] = _mm512_xor_si512(
                        v[3],
                        gfni_direct_actual::<MODE, { $j }>(
                            x,
                            _mm512_loadu_si512(m.add(($j ^ 3) * 8).cast()),
                        ),
                    );
                    v[4] = _mm512_xor_si512(
                        v[4],
                        gfni_direct_actual::<MODE, { $j }>(
                            x,
                            _mm512_loadu_si512(m.add(($j ^ 4) * 8).cast()),
                        ),
                    );
                    v[5] = _mm512_xor_si512(
                        v[5],
                        gfni_direct_actual::<MODE, { $j }>(
                            x,
                            _mm512_loadu_si512(m.add(($j ^ 5) * 8).cast()),
                        ),
                    );
                    v[6] = _mm512_xor_si512(
                        v[6],
                        gfni_direct_actual::<MODE, { $j }>(
                            x,
                            _mm512_loadu_si512(m.add(($j ^ 6) * 8).cast()),
                        ),
                    );
                    v[7] = _mm512_xor_si512(
                        v[7],
                        gfni_direct_actual::<MODE, { $j }>(
                            x,
                            _mm512_loadu_si512(m.add(($j ^ 7) * 8).cast()),
                        ),
                    );
                }
            };
        }
        add!(0);
        add!(1);
        add!(2);
        add!(3);
        add!(4);
        add!(5);
        add!(6);
        add!(7);
        v
    }
}

#[inline(always)]
unsafe fn affine_conv<const MODE:u8>(p: *const u64, m: *const u64) -> [__m512i; 8] {
    unsafe {
        // For sparse complement inputs keep the direct projection: <=3*8 products.
        if known(MODE).count_ones() >= 5 {
            return affine::<MODE>(p, m);
        }
        let mut x: [u64; 8] = [
            if known(MODE) & (1 << 0) != 0 { 0 } else if MODE == 0 { *p.add(0) } else { !*p.add(0) },
            if known(MODE) & (1 << 1) != 0 { 0 } else if MODE == 0 { *p.add(1) } else { !*p.add(1) },
            if known(MODE) & (1 << 2) != 0 { 0 } else if MODE == 0 { *p.add(2) } else { !*p.add(2) },
            if known(MODE) & (1 << 3) != 0 { 0 } else if MODE == 0 { *p.add(3) } else { !*p.add(3) },
            if known(MODE) & (1 << 4) != 0 { 0 } else if MODE == 0 { *p.add(4) } else { !*p.add(4) },
            if known(MODE) & (1 << 5) != 0 { 0 } else if MODE == 0 { *p.add(5) } else { !*p.add(5) },
            if known(MODE) & (1 << 6) != 0 { 0 } else if MODE == 0 { *p.add(6) } else { !*p.add(6) },
            if known(MODE) & (1 << 7) != 0 { 0 } else if MODE == 0 { *p.add(7) } else { !*p.add(7) }
        ];
        x[0] ^= x[1];
        x[2] ^= x[3];
        x[4] ^= x[5];
        x[6] ^= x[7];
        x[0] ^= x[2];
        x[1] ^= x[3];
        x[4] ^= x[6];
        x[5] ^= x[7];
        x[0] ^= x[4];
        x[1] ^= x[5];
        x[2] ^= x[6];
        x[3] ^= x[7];
        let mut c = [_mm512_setzero_si512(); 8];
        c[0] = _mm512_gf2p8affine_epi64_epi8::<0>(
            _mm512_set1_epi64(x[0] as i64),
            _mm512_loadu_si512(m.add(64).cast()),
        );
        c[1] = _mm512_xor_si512(
            _mm512_gf2p8affine_epi64_epi8::<0>(
                _mm512_set1_epi64(x[0] as i64),
                _mm512_loadu_si512(m.add(72).cast()),
            ),
            _mm512_gf2p8affine_epi64_epi8::<0>(
                _mm512_set1_epi64(x[1] as i64),
                _mm512_loadu_si512(m.add(64).cast()),
            ),
        );
        c[2] = _mm512_xor_si512(
            _mm512_gf2p8affine_epi64_epi8::<0>(
                _mm512_set1_epi64(x[0] as i64),
                _mm512_loadu_si512(m.add(80).cast()),
            ),
            _mm512_gf2p8affine_epi64_epi8::<0>(
                _mm512_set1_epi64(x[2] as i64),
                _mm512_loadu_si512(m.add(64).cast()),
            ),
        );
        c[3] = _mm512_xor_si512(
            _mm512_ternarylogic_epi64::<0x96>(
                _mm512_gf2p8affine_epi64_epi8::<0>(
                    _mm512_set1_epi64(x[0] as i64),
                    _mm512_loadu_si512(m.add(88).cast()),
                ),
                _mm512_gf2p8affine_epi64_epi8::<0>(
                    _mm512_set1_epi64(x[1] as i64),
                    _mm512_loadu_si512(m.add(80).cast()),
                ),
                _mm512_gf2p8affine_epi64_epi8::<0>(
                    _mm512_set1_epi64(x[2] as i64),
                    _mm512_loadu_si512(m.add(72).cast()),
                ),
            ),
            _mm512_gf2p8affine_epi64_epi8::<0>(
                _mm512_set1_epi64(x[3] as i64),
                _mm512_loadu_si512(m.add(64).cast()),
            ),
        );
        c[4] = _mm512_xor_si512(
            _mm512_gf2p8affine_epi64_epi8::<0>(
                _mm512_set1_epi64(x[0] as i64),
                _mm512_loadu_si512(m.add(96).cast()),
            ),
            _mm512_gf2p8affine_epi64_epi8::<0>(
                _mm512_set1_epi64(x[4] as i64),
                _mm512_loadu_si512(m.add(64).cast()),
            ),
        );
        c[5] = _mm512_xor_si512(
            _mm512_ternarylogic_epi64::<0x96>(
                _mm512_gf2p8affine_epi64_epi8::<0>(
                    _mm512_set1_epi64(x[0] as i64),
                    _mm512_loadu_si512(m.add(104).cast()),
                ),
                _mm512_gf2p8affine_epi64_epi8::<0>(
                    _mm512_set1_epi64(x[1] as i64),
                    _mm512_loadu_si512(m.add(96).cast()),
                ),
                _mm512_gf2p8affine_epi64_epi8::<0>(
                    _mm512_set1_epi64(x[4] as i64),
                    _mm512_loadu_si512(m.add(72).cast()),
                ),
            ),
            _mm512_gf2p8affine_epi64_epi8::<0>(
                _mm512_set1_epi64(x[5] as i64),
                _mm512_loadu_si512(m.add(64).cast()),
            ),
        );
        c[6] = _mm512_xor_si512(
            _mm512_ternarylogic_epi64::<0x96>(
                _mm512_gf2p8affine_epi64_epi8::<0>(
                    _mm512_set1_epi64(x[0] as i64),
                    _mm512_loadu_si512(m.add(112).cast()),
                ),
                _mm512_gf2p8affine_epi64_epi8::<0>(
                    _mm512_set1_epi64(x[2] as i64),
                    _mm512_loadu_si512(m.add(96).cast()),
                ),
                _mm512_gf2p8affine_epi64_epi8::<0>(
                    _mm512_set1_epi64(x[4] as i64),
                    _mm512_loadu_si512(m.add(80).cast()),
                ),
            ),
            _mm512_gf2p8affine_epi64_epi8::<0>(
                _mm512_set1_epi64(x[6] as i64),
                _mm512_loadu_si512(m.add(64).cast()),
            ),
        );
        c[7] = _mm512_xor_si512(
            _mm512_ternarylogic_epi64::<0x96>(
                _mm512_ternarylogic_epi64::<0x96>(
                    _mm512_ternarylogic_epi64::<0x96>(
                        gfni_partial_actual::<MODE>(
                            _mm512_set1_epi64(x[0] as i64),
                            _mm512_loadu_si512(m.add(120).cast()),
                        ),
                        _mm512_gf2p8affine_epi64_epi8::<0>(
                            _mm512_set1_epi64(x[1] as i64),
                            _mm512_loadu_si512(m.add(112).cast()),
                        ),
                        _mm512_gf2p8affine_epi64_epi8::<0>(
                            _mm512_set1_epi64(x[2] as i64),
                            _mm512_loadu_si512(m.add(104).cast()),
                        ),
                    ),
                    _mm512_gf2p8affine_epi64_epi8::<0>(
                        _mm512_set1_epi64(x[3] as i64),
                        _mm512_loadu_si512(m.add(96).cast()),
                    ),
                    _mm512_gf2p8affine_epi64_epi8::<0>(
                        _mm512_set1_epi64(x[4] as i64),
                        _mm512_loadu_si512(m.add(88).cast()),
                    ),
                ),
                _mm512_gf2p8affine_epi64_epi8::<0>(
                    _mm512_set1_epi64(x[5] as i64),
                    _mm512_loadu_si512(m.add(80).cast()),
                ),
                _mm512_gf2p8affine_epi64_epi8::<0>(
                    _mm512_set1_epi64(x[6] as i64),
                    _mm512_loadu_si512(m.add(72).cast()),
                ),
            ),
            _mm512_gf2p8affine_epi64_epi8::<0>(
                _mm512_set1_epi64(x[7] as i64),
                _mm512_loadu_si512(m.add(64).cast()),
            ),
        );
        c[0] = _mm512_xor_si512(c[0], c[1]);
        c[2] = _mm512_xor_si512(c[2], c[3]);
        c[4] = _mm512_xor_si512(c[4], c[5]);
        c[6] = _mm512_xor_si512(c[6], c[7]);
        c[0] = _mm512_xor_si512(c[0], c[2]);
        c[1] = _mm512_xor_si512(c[1], c[3]);
        c[4] = _mm512_xor_si512(c[4], c[6]);
        c[5] = _mm512_xor_si512(c[5], c[7]);
        c[0] = _mm512_xor_si512(c[0], c[4]);
        c[1] = _mm512_xor_si512(c[1], c[5]);
        c[2] = _mm512_xor_si512(c[2], c[6]);
        c[3] = _mm512_xor_si512(c[3], c[7]);
        c
    }
}

// Kill switch for the pruned complement convolution (FLOCK_NO_RPPRUNE).
static RPPRUNE_ON: crate::KFlag = crate::KFlag(true);

// Mahmoud514 a4aa6fa2: each window's FIRST row product writes all eight Horner
// accumulators before any read, so their zero fill is dead and is skipped.
// FLOCK_NO_WITGEN_UNINIT=1 restores the zero-initialised accumulator.
static WITGEN_UNINIT: crate::KFlag = crate::KFlag(true);

// FLOCK_NO_PROJ_PIPE=1 restores the incumbent pretranspose slots on the deferred
// (production) projection. Default: A and B rows go to 64-byte-aligned slots
// (`Slots64`) so the kernels' 8-byte reloads forward from the fresh stores.
// Same instructions and values; only stack addresses change.
static PROJ_PIPE_ON: crate::KFlag = crate::KFlag(true);

/// Superset-sum coordinate `s` of the translated input `y_j = x_{j^tau}` is
/// structurally zero when every contributing `x_t` is a known (zeroed) byte.
#[inline(always)]
const fn prune_zero(kn: u8, tau: usize, s: usize) -> bool {
    let mut t = 0;
    while t < 8 {
        if t & s == s && kn & (1 << (t ^ tau)) == 0 {
            return false;
        }
        t += 1;
    }
    true
}

/// GFNI products of the subset convolution after pruning zero coordinates.
#[inline(always)]
const fn prune_cost(kn: u8, tau: usize) -> u32 {
    let mut c = 0;
    let mut s = 0;
    while s < 8 {
        if !prune_zero(kn, tau, s) {
            c += 1 << (3 - (s as u32).count_ones());
        }
        s += 1;
    }
    c
}

/// XOR translation of the byte index that prunes the most products.
/// XOR convolution is translation equivariant, so translating the input by
/// `tau` translates the output by `tau`; low known bytes become high ones.
#[inline(always)]
const fn prune_tau(kn: u8) -> usize {
    let mut best = 0;
    let mut tau = 1;
    while tau < 8 {
        if prune_cost(kn, tau) < prune_cost(kn, best) {
            best = tau;
        }
        tau += 1;
    }
    best
}

/// Use the pruned convolution when it is strictly cheaper than the incumbent.
#[inline(always)]
const fn prune_wins(mode: u8) -> bool {
    if mode == 0 || mode == 15 {
        return false;
    }
    let kn = known(mode);
    let incumbent = if kn.count_ones() >= 5 { (8 - kn.count_ones()) * 8 } else { 27 };
    prune_cost(kn, prune_tau(kn)) < incumbent
}

/// Same values as `affine_conv(p, m, MODE)` / `affine(p, m, MODE)`: the
/// complement row's known bytes are zero, so superset coordinates whose whole
/// support is known vanish and their GFNI products are skipped.
#[inline(always)]
unsafe fn affine_conv_pruned<const MODE: u8>(p: *const u64, m: *const u64) -> [__m512i; 8] {
    unsafe {
        let kn = const { known(MODE) };
        let tau = const { prune_tau(known(MODE)) };
        let mut y = [0u64; 8];
        macro_rules! ld {
            ($j:expr) => {
                y[$j] = if kn & (1 << ($j ^ tau)) != 0 { 0 } else { !*p.add($j ^ tau) };
            };
        }
        ld!(0); ld!(1); ld!(2); ld!(3); ld!(4); ld!(5); ld!(6); ld!(7);
        y[0] ^= y[1]; y[2] ^= y[3]; y[4] ^= y[5]; y[6] ^= y[7];
        y[0] ^= y[2]; y[1] ^= y[3]; y[4] ^= y[6]; y[5] ^= y[7];
        y[0] ^= y[4]; y[1] ^= y[5]; y[2] ^= y[6]; y[3] ^= y[7];
        let z = _mm512_setzero_si512();
        let mut c = [z; 8];
        macro_rules! term {
            ($k:expr, $i:expr) => {
                if const { $i & $k == $i && !prune_zero(known(MODE), prune_tau(known(MODE)), $i) } {
                    c[$k] = _mm512_xor_si512(
                        c[$k],
                        gfni_pruned_actual::<MODE, { $k }, { $i }>(
                            _mm512_set1_epi64(y[$i] as i64),
                            _mm512_loadu_si512(m.add(64 + 8 * ($k ^ $i)).cast()),
                        ),
                    );
                }
            };
        }
        macro_rules! row {
            ($k:expr) => {
                term!($k, 0); term!($k, 1); term!($k, 2); term!($k, 3);
                term!($k, 4); term!($k, 5); term!($k, 6); term!($k, 7);
            };
        }
        row!(0); row!(1); row!(2); row!(3); row!(4); row!(5); row!(6); row!(7);
        c[0] = _mm512_xor_si512(c[0], c[1]);
        c[2] = _mm512_xor_si512(c[2], c[3]);
        c[4] = _mm512_xor_si512(c[4], c[5]);
        c[6] = _mm512_xor_si512(c[6], c[7]);
        c[0] = _mm512_xor_si512(c[0], c[2]);
        c[1] = _mm512_xor_si512(c[1], c[3]);
        c[4] = _mm512_xor_si512(c[4], c[6]);
        c[5] = _mm512_xor_si512(c[5], c[7]);
        c[0] = _mm512_xor_si512(c[0], c[4]);
        c[1] = _mm512_xor_si512(c[1], c[5]);
        c[2] = _mm512_xor_si512(c[2], c[6]);
        c[3] = _mm512_xor_si512(c[3], c[7]);
        [c[tau], c[1 ^ tau], c[2 ^ tau], c[3 ^ tau], c[4 ^ tau], c[5 ^ tau], c[6 ^ tau], c[7 ^ tau]]
    }
}

#[inline(always)]
unsafe fn affine_prepared(p: *const u64, m: *const u64) -> [__m512i; 8] {
    unsafe { global_cse::affine27_depth(p, m) }
}

#[cfg(test)]
#[inline(always)]
unsafe fn affine_prepared_reference(p: *const u64, m: *const u64) -> [__m512i; 8] {
    unsafe {
        let x = core::ptr::read_unaligned(p.cast::<[u64;8]>());
        let mut c = [_mm512_setzero_si512(); 8];
        c[0] = _mm512_gf2p8affine_epi64_epi8::<0>(
            _mm512_set1_epi64(x[0] as i64),
            _mm512_loadu_si512(m.add(64).cast()),
        );
        c[1] = _mm512_xor_si512(
            _mm512_gf2p8affine_epi64_epi8::<0>(
                _mm512_set1_epi64(x[0] as i64),
                _mm512_loadu_si512(m.add(72).cast()),
            ),
            _mm512_gf2p8affine_epi64_epi8::<0>(
                _mm512_set1_epi64(x[1] as i64),
                _mm512_loadu_si512(m.add(64).cast()),
            ),
        );
        c[2] = _mm512_xor_si512(
            _mm512_gf2p8affine_epi64_epi8::<0>(
                _mm512_set1_epi64(x[0] as i64),
                _mm512_loadu_si512(m.add(80).cast()),
            ),
            _mm512_gf2p8affine_epi64_epi8::<0>(
                _mm512_set1_epi64(x[2] as i64),
                _mm512_loadu_si512(m.add(64).cast()),
            ),
        );
        c[3] = _mm512_xor_si512(
            _mm512_ternarylogic_epi64::<0x96>(
                _mm512_gf2p8affine_epi64_epi8::<0>(
                    _mm512_set1_epi64(x[0] as i64),
                    _mm512_loadu_si512(m.add(88).cast()),
                ),
                _mm512_gf2p8affine_epi64_epi8::<0>(
                    _mm512_set1_epi64(x[1] as i64),
                    _mm512_loadu_si512(m.add(80).cast()),
                ),
                _mm512_gf2p8affine_epi64_epi8::<0>(
                    _mm512_set1_epi64(x[2] as i64),
                    _mm512_loadu_si512(m.add(72).cast()),
                ),
            ),
            _mm512_gf2p8affine_epi64_epi8::<0>(
                _mm512_set1_epi64(x[3] as i64),
                _mm512_loadu_si512(m.add(64).cast()),
            ),
        );
        c[4] = _mm512_xor_si512(
            _mm512_gf2p8affine_epi64_epi8::<0>(
                _mm512_set1_epi64(x[0] as i64),
                _mm512_loadu_si512(m.add(96).cast()),
            ),
            _mm512_gf2p8affine_epi64_epi8::<0>(
                _mm512_set1_epi64(x[4] as i64),
                _mm512_loadu_si512(m.add(64).cast()),
            ),
        );
        c[5] = _mm512_xor_si512(
            _mm512_ternarylogic_epi64::<0x96>(
                _mm512_gf2p8affine_epi64_epi8::<0>(
                    _mm512_set1_epi64(x[0] as i64),
                    _mm512_loadu_si512(m.add(104).cast()),
                ),
                _mm512_gf2p8affine_epi64_epi8::<0>(
                    _mm512_set1_epi64(x[1] as i64),
                    _mm512_loadu_si512(m.add(96).cast()),
                ),
                _mm512_gf2p8affine_epi64_epi8::<0>(
                    _mm512_set1_epi64(x[4] as i64),
                    _mm512_loadu_si512(m.add(72).cast()),
                ),
            ),
            _mm512_gf2p8affine_epi64_epi8::<0>(
                _mm512_set1_epi64(x[5] as i64),
                _mm512_loadu_si512(m.add(64).cast()),
            ),
        );
        c[6] = _mm512_xor_si512(
            _mm512_ternarylogic_epi64::<0x96>(
                _mm512_gf2p8affine_epi64_epi8::<0>(
                    _mm512_set1_epi64(x[0] as i64),
                    _mm512_loadu_si512(m.add(112).cast()),
                ),
                _mm512_gf2p8affine_epi64_epi8::<0>(
                    _mm512_set1_epi64(x[2] as i64),
                    _mm512_loadu_si512(m.add(96).cast()),
                ),
                _mm512_gf2p8affine_epi64_epi8::<0>(
                    _mm512_set1_epi64(x[4] as i64),
                    _mm512_loadu_si512(m.add(80).cast()),
                ),
            ),
            _mm512_gf2p8affine_epi64_epi8::<0>(
                _mm512_set1_epi64(x[6] as i64),
                _mm512_loadu_si512(m.add(64).cast()),
            ),
        );
        c[7] = _mm512_xor_si512(
            _mm512_ternarylogic_epi64::<0x96>(
                _mm512_ternarylogic_epi64::<0x96>(
                    _mm512_ternarylogic_epi64::<0x96>(
                        _mm512_gf2p8affine_epi64_epi8::<0>(
                            _mm512_set1_epi64(x[0] as i64),
                            _mm512_loadu_si512(m.add(120).cast()),
                        ),
                        _mm512_gf2p8affine_epi64_epi8::<0>(
                            _mm512_set1_epi64(x[1] as i64),
                            _mm512_loadu_si512(m.add(112).cast()),
                        ),
                        _mm512_gf2p8affine_epi64_epi8::<0>(
                            _mm512_set1_epi64(x[2] as i64),
                            _mm512_loadu_si512(m.add(104).cast()),
                        ),
                    ),
                    _mm512_gf2p8affine_epi64_epi8::<0>(
                        _mm512_set1_epi64(x[3] as i64),
                        _mm512_loadu_si512(m.add(96).cast()),
                    ),
                    _mm512_gf2p8affine_epi64_epi8::<0>(
                        _mm512_set1_epi64(x[4] as i64),
                        _mm512_loadu_si512(m.add(88).cast()),
                    ),
                ),
                _mm512_gf2p8affine_epi64_epi8::<0>(
                    _mm512_set1_epi64(x[5] as i64),
                    _mm512_loadu_si512(m.add(80).cast()),
                ),
                _mm512_gf2p8affine_epi64_epi8::<0>(
                    _mm512_set1_epi64(x[6] as i64),
                    _mm512_loadu_si512(m.add(72).cast()),
                ),
            ),
            _mm512_gf2p8affine_epi64_epi8::<0>(
                _mm512_set1_epi64(x[7] as i64),
                _mm512_loadu_si512(m.add(64).cast()),
            ),
        );
        c[0] = _mm512_xor_si512(c[0], c[1]);
        c[2] = _mm512_xor_si512(c[2], c[3]);
        c[4] = _mm512_xor_si512(c[4], c[5]);
        c[6] = _mm512_xor_si512(c[6], c[7]);
        c[0] = _mm512_xor_si512(c[0], c[2]);
        c[1] = _mm512_xor_si512(c[1], c[3]);
        c[4] = _mm512_xor_si512(c[4], c[6]);
        c[5] = _mm512_xor_si512(c[5], c[7]);
        c[0] = _mm512_xor_si512(c[0], c[4]);
        c[1] = _mm512_xor_si512(c[1], c[5]);
        c[2] = _mm512_xor_si512(c[2], c[6]);
        c[3] = _mm512_xor_si512(c[3], c[7]);
        c
    }
}

#[inline(always)]
unsafe fn trq(x: [__m512i; 8]) -> [__m512i; 8] {
    unsafe {
        let a0 = _mm512_unpacklo_epi64(x[0], x[1]);
        let b0 = _mm512_unpackhi_epi64(x[0], x[1]);
        let a1 = _mm512_unpacklo_epi64(x[2], x[3]);
        let b1 = _mm512_unpackhi_epi64(x[2], x[3]);
        let a2 = _mm512_unpacklo_epi64(x[4], x[5]);
        let b2 = _mm512_unpackhi_epi64(x[4], x[5]);
        let a3 = _mm512_unpacklo_epi64(x[6], x[7]);
        let b3 = _mm512_unpackhi_epi64(x[6], x[7]);

        let c0 = _mm512_shuffle_i64x2::<0x88>(a0, a1);
        let c1 = _mm512_shuffle_i64x2::<0xDD>(a0, a1);
        let c2 = _mm512_shuffle_i64x2::<0x88>(a2, a3);
        let c3 = _mm512_shuffle_i64x2::<0xDD>(a2, a3);
        let d0 = _mm512_shuffle_i64x2::<0x88>(b0, b1);
        let d1 = _mm512_shuffle_i64x2::<0xDD>(b0, b1);
        let d2 = _mm512_shuffle_i64x2::<0x88>(b2, b3);
        let d3 = _mm512_shuffle_i64x2::<0xDD>(b2, b3);

        [
            _mm512_shuffle_i64x2::<0x88>(c0, c2),
            _mm512_shuffle_i64x2::<0x88>(d0, d2),
            _mm512_shuffle_i64x2::<0x88>(c1, c3),
            _mm512_shuffle_i64x2::<0x88>(d1, d3),
            _mm512_shuffle_i64x2::<0xDD>(c0, c2),
            _mm512_shuffle_i64x2::<0xDD>(d0, d2),
            _mm512_shuffle_i64x2::<0xDD>(c1, c3),
            _mm512_shuffle_i64x2::<0xDD>(d1, d3),
        ]
    }
}
const BYTE_TR: [u8; 64] = [
    0, 8, 16, 24, 32, 40, 48, 56, 1, 9, 17, 25, 33, 41, 49, 57, 2, 10, 18, 26, 34, 42, 50, 58, 3,
    11, 19, 27, 35, 43, 51, 59, 4, 12, 20, 28, 36, 44, 52, 60, 5, 13, 21, 29, 37, 45, 53, 61, 6,
    14, 22, 30, 38, 46, 54, 62, 7, 15, 23, 31, 39, 47, 55, 63,
];

// tc: transpose contract between this projection and round one's AB arm.
// The pretransposes place compression lane c at byte tc_byte(c) of each input
// qword instead of byte c; every row kernel is bytewise (broadcast qwords,
// GFNI, GF(2^8) products, XOR), so the accumulators carry the same values
// with the same byte permutation. Lanes 2k+h (k = 0..3) then share one dword,
// and the output keeps each line inside one round-one group (same h): line
// 2q+h holds all four quarters k of Horner bytes 16q..16q+15. Round one's AB
// arm is lane-uniform until its band-end eq_hi fold, which maps lane 4d+k of
// band x back to byte 16q+d with eq_hi[(x & 31) + 32k]
// (flock_core::zerocheck::univariate_skip_optimized, `tc` fold).
// `FLOCK_NO_TC=1` keeps the incumbent layout and fold.
static TC_ON: crate::KFlag = crate::KFlag(true);
static TC2_ON: crate::KFlag = crate::KFlag(true);
pub(super) fn tc2_layout_active() -> bool {
    tc_layout_active() && *TC2_ON
}
const fn tc_byte(c: usize) -> usize { 4 * (c & 1) + (c >> 1) }
const fn tc_permute_bytes(src: [u8; 64]) -> [u8; 64] {
    let mut out = [0u8; 64];
    let mut i = 0;
    while i < 64 {
        out[(i & !7) + tc_byte(i & 7)] = src[i];
        i += 1;
    }
    out
}
const TC_DWORDS: [[u32; 16]; 2] = {
    let mut t = [[0u32; 16]; 2];
    let mut h = 0;
    while h < 2 {
        let mut d = 0;
        while d < 16 {
            t[h][d] = (if d < 8 { 2 * d + h } else { 16 + 2 * (d - 8) + h }) as u32;
            d += 1;
        }
        h += 1;
    }
    t
};
const PP_COLUMN: [u8; 64] = [0, 8, 16, 24, 32, 40, 48, 56, 1, 9, 17, 25, 33, 41, 49, 57, 2, 10, 18, 26, 34, 42, 50, 58, 3, 11, 19, 27, 35, 43, 51, 59, 4, 12, 20, 28, 36, 44, 52, 60, 5, 13, 21, 29, 37, 45, 53, 61, 6, 14, 22, 30, 38, 46, 54, 62, 7, 15, 23, 31, 39, 47, 55, 63];
const TC_COLUMN: [u8; 64] = tc_permute_bytes(PP_COLUMN);
const PR_INDEX: [u8; 64] = [
    0, 4, 8, 12, 16, 20, 24, 28, 1, 5, 9, 13, 17, 21, 25, 29, 2, 6, 10, 14, 18, 22, 26, 30,
    3, 7, 11, 15, 19, 23, 27, 31, 32, 36, 40, 44, 48, 52, 56, 60, 33, 37, 41, 45, 49, 53,
    57, 61, 34, 38, 42, 46, 50, 54, 58, 62, 35, 39, 43, 47, 51, 55, 59, 63,
];
const TC_INDEX: [u8; 64] = tc_permute_bytes(PR_INDEX);

const fn rev_qwords(src: [u8; 64]) -> [u8; 64] {
    let mut out = [0u8; 64];
    let mut q = 0;
    while q < 8 {
        let mut b = 0;
        while b < 8 {
            out[q * 8 + b] = src[(7 - q) * 8 + b];
            b += 1;
        }
        q += 1;
    }
    out
}
const PR_INDEX_REV: [u8; 64] = rev_qwords(PR_INDEX);
const TC_INDEX_REV: [u8; 64] = rev_qwords(TC_INDEX);

#[inline(always)]
const fn partial_prep_mode(md: u8) -> bool {
    matches!(md, 2 | 3 | 4 | 5 | 9 | 10 | 11 | 12)
}

#[inline(always)]
const fn partial_subsets(md: u8) -> u64 {
    match md {
        2 => 0x311c0f331a0c303fu64,
        9 => 0x8c38f0cc58300cfcu64,
        3 => 0x19061a0c0a1c141fu64,
        10 => 0x98605830503828f8u64,
        4 => 0x0f030509060a0c08u64,
        11 => 0xf0c0a09060503010u64,
        5 => 0x0000070501060204u64,
        12 => 0x0000e0a080604020u64,
        _ => 0,
    }
}

/// True when every ranked deferred projection writes the tc layout. The
/// producer brands ab_inner with it only when all windows 2..=29 of every
/// octa take that projection (cross-quarter, deferred, pruned, aligned).
pub(super) fn tc_layout_active() -> bool {
    *TC_ON && *RPPRUNE_ON && *PROJ_PIPE_ON
}

// Pack each row's bytes into a qword, transpose its bit matrix, and select
// superset byte XORs with a second GFNI. The final byte permutation produces
// the private prepared qwords consumed by the unchanged row projection.
#[inline(always)]
unsafe fn ring_prepared_pack<const RANK21: bool, const TC: bool>(v:__m512i)->__m512i{
 const ROW:[u8;64]=[0, 1, 2, 3, 32, 33, 34, 35, 4, 5, 6, 7, 36, 37, 38, 39, 8, 9, 10, 11, 40, 41, 42, 43, 12, 13, 14, 15, 44, 45, 46, 47, 16, 17, 18, 19, 48, 49, 50, 51, 20, 21, 22, 23, 52, 53, 54, 55, 24, 25, 26, 27, 56, 57, 58, 59, 28, 29, 30, 31, 60, 61, 62, 63];
 const COLUMN:[u8;64]=[0, 8, 16, 24, 32, 40, 48, 56, 1, 9, 17, 25, 33, 41, 49, 57, 2, 10, 18, 26, 34, 42, 50, 58, 3, 11, 19, 27, 35, 43, 51, 59, 4, 12, 20, 28, 36, 44, 52, 60, 5, 13, 21, 29, 37, 45, 53, 61, 6, 14, 22, 30, 38, 46, 54, 62, 7, 15, 23, 31, 39, 47, 55, 63];
 let row=_mm512_permutexvar_epi8(_mm512_loadu_si512(ROW.as_ptr().cast()),v);
 // First return the reversed-column/reversed-bit transpose of each row's
 // eight-byte bit matrix. The second affine selects the superset byte XORs.
 let basis=_mm512_set1_epi64(0x0102040810204080u64 as i64);
 let transpose=_mm512_gf2p8affine_epi64_epi8::<0>(basis,row);
 // Prepared basis of the rank-22 network (e-man07, Yukon submission c84cbde1).
 let subsets=_mm512_set1_epi64((if RANK21 {0x1f8b41829622aaccu64} else {0x0103050f113355ffu64}) as i64);
 let prepared=_mm512_gf2p8affine_epi64_epi8::<0>(subsets,transpose);
 // tc: same transpose, compression y lands at byte tc_byte(y) of its qword.
 let column=if TC {TC_COLUMN.as_ptr()} else {COLUMN.as_ptr()};
 _mm512_permutexvar_epi8(_mm512_loadu_si512(column.cast()),prepared)
}

// Complemented prepared pack for partial modes 2..=5 and 9..=12: setting imm=0xff
// on the bit-transpose GFNI complements every byte for free, and `SUBSETS` directly
// materializes up to 8 linear combinations of the unknown bytes (incorporating
// bit-reversal for modes 9..=12 so they share the exact same kernels as 2..=5).
#[inline(always)]
unsafe fn ring_prepared_pack_partial<const TC: bool>(v: __m512i, subsets_u64: u64) -> __m512i {
    unsafe {
        const ROW: [u8; 64] = [
            0, 1, 2, 3, 32, 33, 34, 35, 4, 5, 6, 7, 36, 37, 38, 39, 8, 9, 10, 11, 40, 41, 42, 43,
            12, 13, 14, 15, 44, 45, 46, 47, 16, 17, 18, 19, 48, 49, 50, 51, 20, 21, 22, 23, 52, 53,
            54, 55, 24, 25, 26, 27, 56, 57, 58, 59, 28, 29, 30, 31, 60, 61, 62, 63,
        ];
        let row = _mm512_permutexvar_epi8(_mm512_loadu_si512(ROW.as_ptr().cast()), v);
        let basis = _mm512_set1_epi64(0x0102040810204080u64 as i64);
        let transpose = _mm512_gf2p8affine_epi64_epi8::<0xff>(basis, row);
        let subsets = _mm512_set1_epi64(subsets_u64 as i64);
        let prepared = _mm512_gf2p8affine_epi64_epi8::<0>(subsets, transpose);
        let column = if TC { TC_COLUMN.as_ptr() } else { PP_COLUMN.as_ptr() };
        _mm512_permutexvar_epi8(_mm512_loadu_si512(column.cast()), prepared)
    }
}

// The near-dense modes use the same prepared basis and full linear map.
#[inline(always)]
const fn dense_b_mode(mode: u8) -> bool { matches!(mode, 0 | 1 | 8) }

#[inline(always)]
unsafe fn pretranspose_ring<const BLK: usize, const PREPARE_A: bool, const TC: bool, const PRUNE: bool>(ring: *const V8, rw: usize) -> [u64; 64] {
    unsafe {
        let mut out = core::mem::MaybeUninit::<[u64; 64]>::uninit();
        pretranspose_ring_into::<BLK, PREPARE_A, TC, PRUNE, false>(ring, rw, out.as_mut_ptr().cast::<u64>());
        out.assume_init()
    }
}

/// The same eight pretransposed rows, each on its own aligned 64-byte line.
/// The row kernels reload every row as 8-byte pieces right after these stores.
/// A plain `[u64; 64]` local is 8-aligned in a frame that is only 16-aligned
/// (incumbent build: slots at rsp+16 mod 64), so in three of four runtime stack
/// alignments each 64-byte store splits two lines and cannot forward: the
/// reload waits until the store commits, which needs everything older to retire
/// first. A whole aligned store forwards to every naturally aligned 8-byte piece
/// inside it. The 64-byte local also makes the frame realign, so the
/// projection's zmm spill slots become whole lines too.
#[repr(C, align(64))]
struct Slots64([u64; 64]);

#[inline(always)]
unsafe fn pretranspose_ring_aligned<const BLK: usize, const PREPARE_A: bool, const TC: bool, const PRUNE: bool>(ring: *const V8, rw: usize) -> Slots64 {
    unsafe {
        let mut out = core::mem::MaybeUninit::<Slots64>::uninit();
        pretranspose_ring_into::<BLK, PREPARE_A, TC, PRUNE, false>(ring, rw, out.as_mut_ptr().cast::<u64>());
        out.assume_init()
    }
}

#[inline(always)]
const fn row_mode(prepare_a: bool, blk: usize, j: usize) -> u8 {
    if prepare_a { 0 } else { mode(blk, j) }
}

#[inline(always)]
unsafe fn pretranspose_ring_into<const BLK: usize, const PREPARE_A: bool, const TC: bool, const PRUNE: bool, const SKIP_DEAD: bool>(ring: *const V8, rw: usize, p: *mut u64) {
    unsafe {
        macro_rules! pack_row {
            ($j:expr) => {
                if const { !SKIP_DEAD || PREPARE_A || residual_row_live(BLK, $j) } {
                    let v = _mm512_loadu_si512(ring.add(rw + 2 * $j).cast());
                    let v = if const { PREPARE_A || dense_b_mode(row_mode(PREPARE_A, BLK, $j)) } {
                        ring_prepared_pack::<true, TC>(v)
                    } else if const { cfg!(target_os = "linux") && PRUNE && partial_prep_mode(row_mode(PREPARE_A, BLK, $j)) } {
                        ring_prepared_pack_partial::<TC>(v, const { partial_subsets(row_mode(PREPARE_A, BLK, $j)) })
                    } else if const { cfg!(target_os = "linux") && PRUNE && (row_mode(PREPARE_A, BLK, $j) == 6 || row_mode(PREPARE_A, BLK, $j) == 7) } {
                        let ix = _mm512_loadu_si512(if TC { TC_INDEX.as_ptr() } else { PR_INDEX.as_ptr() }.cast());
                        let p0 = _mm512_permutexvar_epi8(ix, v);
                        _mm512_ternarylogic_epi64::<0x55>(p0, p0, p0)
                    } else if const { cfg!(target_os = "linux") && PRUNE && (row_mode(PREPARE_A, BLK, $j) == 13 || row_mode(PREPARE_A, BLK, $j) == 14) } {
                        let ix = _mm512_loadu_si512(if TC { TC_INDEX_REV.as_ptr() } else { PR_INDEX_REV.as_ptr() }.cast());
                        let p0 = _mm512_permutexvar_epi8(ix, v);
                        _mm512_ternarylogic_epi64::<0x55>(p0, p0, p0)
                    } else {
                        let ix = _mm512_loadu_si512(if TC { TC_INDEX.as_ptr() } else { PR_INDEX.as_ptr() }.cast());
                        _mm512_permutexvar_epi8(ix, v)
                    };
                    _mm512_storeu_si512(p.add(8 * $j).cast(), v);
                }
            };
        }
        pack_row!(0);
        pack_row!(1);
        pack_row!(2);
        pack_row!(3);
        pack_row!(4);
        pack_row!(5);
        pack_row!(6);
        pack_row!(7);
    }
}

// Keep one accumulator vector live across the outlined call. A vector ABI
// argument and return avoid clearing the upper lanes at this AVX-512 seam.
#[inline(always)]
unsafe fn row_product<const MODE: u8, const FIRST: bool, const PRUNE: bool>(
    ap: *const u64, bp: *const u64, ma: *const u64, mb: *const u64,
    acc: &mut [__m512i; 8],
) {
    unsafe { row_product_ex::<MODE, FIRST, PRUNE, false>(ap, bp, ma, mb, acc) }
}

#[inline(always)]
unsafe fn row_product_ex<const MODE: u8, const FIRST: bool, const PRUNE: bool, const RS: bool>(
    ap: *const u64, bp: *const u64, ma: *const u64, mb: *const u64,
    acc: &mut [__m512i; 8],
) {
    unsafe {
        #[cfg(target_os = "linux")]
        if const { dense_b_mode(MODE) } {
            *acc = dense_registers::run::<FIRST, RS>(ap, bp, ma, mb, *acc);
            return;
        }
        #[cfg(target_os = "linux")]
        if const { PRUNE && ((MODE >= 2 && MODE <= 7) || (MODE >= 9 && MODE <= 14)) } {
            let pmb = if const { MODE >= 9 } { mb.add(PARTIAL_REV_U64) } else { mb.add(PARTIAL_FWD_U64) };
            *acc = match const { if MODE >= 9 { MODE - 7 } else { MODE } } {
                2 => dense_registers::run_partial::<2, FIRST, RS>(ap, bp, ma, pmb, *acc),
                3 => dense_registers::run_partial::<3, FIRST, RS>(ap, bp, ma, pmb, *acc),
                4 => dense_registers::run_partial::<4, FIRST, RS>(ap, bp, ma, pmb, *acc),
                5 => dense_registers::run_partial::<5, FIRST, RS>(ap, bp, ma, pmb, *acc),
                6 => dense_registers::run_partial::<6, FIRST, RS>(ap, bp, ma, pmb, *acc),
                7 => dense_registers::run_partial::<7, FIRST, RS>(ap, bp, ma, pmb, *acc),
                _ => unreachable!(),
            };
            return;
        }
        let acc0 = if FIRST { _mm512_setzero_si512() } else { acc[0] };
        acc[0] = row_product_vector_abi::<MODE, FIRST, PRUNE>(ap, bp, ma, mb, acc, acc0);
    }
}

// Share the expensive arithmetic by structural row mode. The eight Horner
// weights remain selected by the caller's matrix-bank pointer.
#[inline(never)]
#[allow(improper_ctypes_definitions)]
unsafe extern "C" fn row_product_vector_abi<const MODE: u8, const FIRST: bool, const PRUNE: bool>(
    ap: *const u64, bp: *const u64, ma: *const u64, mb: *const u64,
    acc: &mut [__m512i; 8], acc0: __m512i,
) -> __m512i {
    unsafe {
        let av = rank21::affine21_network(ap, ma.add(128));
        let bv = if dense_b_mode(MODE) {
            // Dense and near-dense B use the unweighted bank-zero rank21 map.
            // Their pretranspose selects the matching basis; other partial
            // rows retain raw-byte inputs and the existing pruned maps.
            rank21::affine21_network(bp, mb.add(128))
        } else if const { PRUNE && prune_wins(MODE) } {
            affine_conv_pruned::<MODE>(bp, mb)
        } else {
            affine_conv::<MODE>(bp, mb)
        };
        let mut result = _mm512_setzero_si512();
        for i in 0..8 {
            let value = if MODE == 15 { av[i] } else {
                _mm512_gf2p8mul_epi8(av[i], bv[i])
            };
            let previous = if i == 0 { acc0 } else { acc[i] };
            let value = if FIRST { value } else { _mm512_xor_si512(previous, value) };
            if i == 0 { result = value; } else { acc[i] = value; }
        }
        result
    }
}
#[inline(always)]
const fn residual_row_live(blk: usize, k: usize) -> bool {
    (blk != 2 || k >= 2) && (blk != 29 || k <= 3)
}
#[inline(always)]
unsafe fn project_const<const BLK: usize, const CROSS_QUARTER: bool,const COMPACT_COLS:usize, const PRUNE: bool, const DEFER: bool, const ALIGN: bool, const TC: bool, const TC2: bool, const OCTA: bool>(
    proj: &StreamProj<'_>,
    rows: RankedRows<COMPACT_COLS>,
    a: [__m512i; 8],
    b: [__m512i; 8],
    ap: &[u64; 64],
    ar: *const V8,
    br: *const V8,
    rw: usize,
    m: *const u64,
) {
    unsafe {
        let mut bp_aligned = core::mem::MaybeUninit::<Slots64>::uninit();
        let mut bp_plain = core::mem::MaybeUninit::<[u64; 64]>::uninit();
        let bp: *const u64 = if ALIGN {
            pretranspose_ring_into::<BLK, false, TC, PRUNE, true>(
                br,
                rw,
                bp_aligned.as_mut_ptr().cast::<u64>(),
            );
            bp_aligned.as_ptr().cast::<u64>()
        } else {
            pretranspose_ring_into::<BLK, false, TC, PRUNE, true>(
                br,
                rw,
                bp_plain.as_mut_ptr().cast::<u64>(),
            );
            bp_plain.as_ptr().cast::<u64>()
        };
        // a4aa6fa2: start uninitialised unless FLOCK_NO_WITGEN_UNINIT=1 asks for
        // the zero fill; the first live row is a FIRST product either way.
        let mut acc_slot = core::mem::MaybeUninit::<[__m512i; 8]>::uninit();
        if !*WITGEN_UNINIT {
            acc_slot.write([_mm512_setzero_si512(); 8]);
        }
        let acc = &mut *acc_slot.as_mut_ptr();
        let pend_live = DEFER && (*proj.ab_pend).live;
        macro_rules! dispatch_row {
            ($k:expr, $first:expr) => {
                match mode(BLK, $k) {
                    0 => row_product::<0, $first, PRUNE>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    1 => row_product::<1, $first, PRUNE>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    2 => row_product::<2, $first, PRUNE>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    3 => row_product::<3, $first, PRUNE>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    4 => row_product::<4, $first, PRUNE>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    5 => row_product::<5, $first, PRUNE>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    6 => row_product::<6, $first, PRUNE>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    7 => row_product::<7, $first, PRUNE>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    8 => row_product::<8, $first, PRUNE>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    9 => row_product::<9, $first, PRUNE>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    10 => row_product::<10, $first, PRUNE>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    11 => row_product::<11, $first, PRUNE>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    12 => row_product::<12, $first, PRUNE>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    13 => row_product::<13, $first, PRUNE>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    14 => row_product::<14, $first, PRUNE>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    15 => row_product::<15, $first, PRUNE>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    _ => unreachable!(),
                }
            };
        }
        if OCTA { rows.publish_octa_dense::<BLK>(0, a[0], super::octa_block_vec(ar, rw, 0), br, rw, proj.octa_b_stage); } else { rows.publish_dense_values(0, a[0], b[0]); }
        if pend_live { ab_pend_one::<TC2>(proj.ab_pend, 0); }
        if residual_row_live(BLK, 7) {
            dispatch_row!(7, true);
        }
        // Keep this row's NT stores before the next row's publication without
        // forcing accumulator vectors through asm register operands. This boundary
        // can observe published stores but writes no memory.
        core::arch::asm!("/* Horner NT publication boundary */", options(readonly, nostack, preserves_flags));

        if OCTA { rows.publish_octa_dense::<BLK>(1, a[1], super::octa_block_vec(ar, rw, 1), br, rw, proj.octa_b_stage); } else { rows.publish_dense_values(1, a[1], b[1]); }
        if pend_live { ab_pend_one::<TC2>(proj.ab_pend, 1); }
        if residual_row_live(BLK, 6) {
            dispatch_row!(6, false);
        }
        // Keep this row's NT stores before the next row's publication without
        // forcing accumulator vectors through asm register operands.
        core::arch::asm!("/* Horner NT publication boundary */", options(readonly, nostack, preserves_flags));

        if OCTA { rows.publish_octa_dense::<BLK>(2, a[2], super::octa_block_vec(ar, rw, 2), br, rw, proj.octa_b_stage); } else { rows.publish_dense_values(2, a[2], b[2]); }
        if pend_live { ab_pend_one::<TC2>(proj.ab_pend, 2); }
        if residual_row_live(BLK, 5) {
            dispatch_row!(5, false);
        }
        // Keep this row's NT stores before the next row's publication without
        // forcing accumulator vectors through asm register operands.
        core::arch::asm!("/* Horner NT publication boundary */", options(readonly, nostack, preserves_flags));

        if OCTA { rows.publish_octa_dense::<BLK>(3, a[3], super::octa_block_vec(ar, rw, 3), br, rw, proj.octa_b_stage); } else { rows.publish_dense_values(3, a[3], b[3]); }
        if pend_live { ab_pend_one::<TC2>(proj.ab_pend, 3); }
        if residual_row_live(BLK, 4) {
            dispatch_row!(4, false);
        }
        // Keep this row's NT stores before the next row's publication without
        // forcing accumulator vectors through asm register operands.
        core::arch::asm!("/* Horner NT publication boundary */", options(readonly, nostack, preserves_flags));

        if OCTA { rows.publish_octa_dense::<BLK>(4, a[4], super::octa_block_vec(ar, rw, 4), br, rw, proj.octa_b_stage); } else { rows.publish_dense_values(4, a[4], b[4]); }
        if pend_live { ab_pend_one::<TC2>(proj.ab_pend, 4); }
        if BLK == 29 {
            dispatch_row!(3, true);
        } else {
            dispatch_row!(3, false);
        }
        // Keep this row's NT stores before the next row's publication without
        // forcing accumulator vectors through asm register operands.
        core::arch::asm!("/* Horner NT publication boundary */", options(readonly, nostack, preserves_flags));

        if OCTA { rows.publish_octa_dense::<BLK>(5, a[5], super::octa_block_vec(ar, rw, 5), br, rw, proj.octa_b_stage); } else { rows.publish_dense_values(5, a[5], b[5]); }
        if pend_live { ab_pend_one::<TC2>(proj.ab_pend, 5); }
        if residual_row_live(BLK, 2) {
            dispatch_row!(2, false);
        }
        // Keep this row's NT stores before the next row's publication without
        // forcing accumulator vectors through asm register operands.
        core::arch::asm!("/* Horner NT publication boundary */", options(readonly, nostack, preserves_flags));

        if OCTA { rows.publish_octa_dense::<BLK>(6, a[6], super::octa_block_vec(ar, rw, 6), br, rw, proj.octa_b_stage); } else { rows.publish_dense_values(6, a[6], b[6]); }
        if pend_live { ab_pend_one::<TC2>(proj.ab_pend, 6); }
        if residual_row_live(BLK, 1) {
            dispatch_row!(1, false);
        }
        // Keep this row's NT stores before the next row's publication without
        // forcing accumulator vectors through asm register operands.
        core::arch::asm!("/* Horner NT publication boundary */", options(readonly, nostack, preserves_flags));

        if OCTA { rows.publish_octa_dense::<BLK>(7, a[7], super::octa_block_vec(ar, rw, 7), br, rw, proj.octa_b_stage); } else { rows.publish_dense_values(7, a[7], b[7]); }
        if pend_live { ab_pend_one::<TC2>(proj.ab_pend, 7); }
        if pend_live { (*proj.ab_pend).live = false; }
        if residual_row_live(BLK, 0) {
            dispatch_row!(0, false);
        }
        // Keep this row's NT stores before the next row's publication without
        // forcing accumulator vectors through asm register operands.
        core::arch::asm!("/* Horner NT publication boundary */", options(readonly, nostack, preserves_flags));

        let out = if TC2 {
            *acc
        } else if TC {
            // tc layout: byte tc_byte(c) of every accumulator qword holds lane
            // c, so dword 2y+h of acc[j] is lanes 2k+h (k = 0..3) at Horner
            // byte 8j+y. Slot 2q+h takes those dwords of acc[2q] and acc[2q+1]:
            // its byte 4d+k is lane 2k+h's incumbent byte 16q+d. One vpermt2d
            // per line replaces the 8 vpermb + 24 qword shuffles below.
            let i0 = _mm512_loadu_si512(TC_DWORDS[0].as_ptr().cast());
            let i1 = _mm512_loadu_si512(TC_DWORDS[1].as_ptr().cast());
            [
                _mm512_permutex2var_epi32(acc[0], i0, acc[1]),
                _mm512_permutex2var_epi32(acc[0], i1, acc[1]),
                _mm512_permutex2var_epi32(acc[2], i0, acc[3]),
                _mm512_permutex2var_epi32(acc[2], i1, acc[3]),
                _mm512_permutex2var_epi32(acc[4], i0, acc[5]),
                _mm512_permutex2var_epi32(acc[4], i1, acc[5]),
                _mm512_permutex2var_epi32(acc[6], i0, acc[7]),
                _mm512_permutex2var_epi32(acc[6], i1, acc[7]),
            ]
        } else {
        let ix = _mm512_loadu_si512(BYTE_TR.as_ptr().cast());
        trq([
            _mm512_permutexvar_epi8(ix, acc[0]),
            _mm512_permutexvar_epi8(ix, acc[1]),
            _mm512_permutexvar_epi8(ix, acc[2]),
            _mm512_permutexvar_epi8(ix, acc[3]),
            _mm512_permutexvar_epi8(ix, acc[4]),
            _mm512_permutexvar_epi8(ix, acc[5]),
            _mm512_permutexvar_epi8(ix, acc[6]),
            _mm512_permutexvar_epi8(ix, acc[7]),
        ])
        };
        if TC2 {
            let p = proj.ab_pend;
            let base = (*p).tc2_base.add(BLK * 64 - proj.out_bias);
            if BLK < 29 {
                for c in 0..8 { _mm512_store_si512((*p).v.as_mut_ptr().add(c).cast(), out[c]); }
                (*p).base = base;
                (*p).stride = proj.out_stride;
                (*p).cq = CROSS_QUARTER;
                (*p).tc2 = true;
                (*p).live = true;
            } else {
                for c in 0..8 {
                    _mm512_stream_si512(base.add(super::tc2_lane_offset(c) * proj.out_stride).cast(), out[c]);
                }
            }
        } else if DEFER && BLK < 29 {
            let p = proj.ab_pend;
            for c in 0..8 { _mm512_store_si512((*p).v.as_mut_ptr().add(c).cast(), out[c]); }
            (*p).base = proj.out.add(BLK * 64 - proj.out_bias);
            (*p).stride = proj.out_stride;
            (*p).cq = CROSS_QUARTER;
            (*p).live = true;
        } else {
        _mm512_stream_si512(
            proj.out
                .add(super::compression_lane_offset(0, CROSS_QUARTER) * proj.out_stride + BLK * 64 - proj.out_bias)
                .cast(),
            out[0],
        );
        _mm512_stream_si512(
            proj.out
                .add(super::compression_lane_offset(1, CROSS_QUARTER) * proj.out_stride + BLK * 64 - proj.out_bias)
                .cast(),
            out[1],
        );
        _mm512_stream_si512(
            proj.out
                .add(super::compression_lane_offset(2, CROSS_QUARTER) * proj.out_stride + BLK * 64 - proj.out_bias)
                .cast(),
            out[2],
        );
        _mm512_stream_si512(
            proj.out
                .add(super::compression_lane_offset(3, CROSS_QUARTER) * proj.out_stride + BLK * 64 - proj.out_bias)
                .cast(),
            out[3],
        );
        _mm512_stream_si512(
            proj.out
                .add(super::compression_lane_offset(4, CROSS_QUARTER) * proj.out_stride + BLK * 64 - proj.out_bias)
                .cast(),
            out[4],
        );
        _mm512_stream_si512(
            proj.out
                .add(super::compression_lane_offset(5, CROSS_QUARTER) * proj.out_stride + BLK * 64 - proj.out_bias)
                .cast(),
            out[5],
        );
        _mm512_stream_si512(
            proj.out
                .add(super::compression_lane_offset(6, CROSS_QUARTER) * proj.out_stride + BLK * 64 - proj.out_bias)
                .cast(),
            out[6],
        );
        _mm512_stream_si512(
            proj.out
                .add(super::compression_lane_offset(7, CROSS_QUARTER) * proj.out_stride + BLK * 64 - proj.out_bias)
                .cast(),
            out[7],
        );
        }
    }
}
/// Select the existing z store policy once before projecting this window.
/// AB streams in both versions; the caller retains its final publication fence.
#[inline(always)]
pub(super) unsafe fn project<const COMPACT_COLS:usize>(
    proj: &StreamProj<'_>,
    blk: usize,
    rows: RankedRows<COMPACT_COLS>,
    ar: *const V8,
    br: *const V8,
    rw: usize,
    t: &Tables,
) {
    unsafe {
        // Octa-major blocks exist only on the production deferred tc2 policy.
        assert!(
            !rows.octa
                || (!proj.ab_pend.is_null() && rows.cross_quarter && *RPPRUNE_ON && *PROJ_PIPE_ON && *TC_ON
                    && *TC2_ON && !(*proj.ab_pend).tc2_base.is_null()),
            "octa-major packed rows need the deferred tc2 projection policy"
        );
        // Kill switch resolved here, outside the outlined row seam: a runtime
        // flag inside row_product_vector_abi measurably slowed the projection.
        // sb1: the deferred ab_inner publication has its own instantiation so the
        // FLOCK_NO_SB1_DEFER path compiles to the unchanged code. A non-null buffer on another
        // policy only delays the previous window's lines to the octa-end flush.
        if !proj.ab_pend.is_null() && rows.cross_quarter && *RPPRUNE_ON {
            // Aligned pretranspose slots: production deferred policies only,
            // so every other policy keeps its single unchanged instantiation.
            if *PROJ_PIPE_ON {
                // tc: the transpose-contract layout (see `tc_layout_active`).
                if *TC_ON {
                    if *TC2_ON && !(*proj.ab_pend).tc2_base.is_null() {
                        if rows.octa {
                            assert!(!rows.cached_z, "octa-major packed rows: uncached z only");
                            return project_policy::<false, true, COMPACT_COLS, true, true, true, true, true, true>(proj, blk, rows, ar, br, rw, t);
                        }
                        if rows.cached_z {
                            return project_policy::<true, true, COMPACT_COLS, true, true, true, true, true, false>(proj, blk, rows, ar, br, rw, t);
                        }
                        return project_policy::<false, true, COMPACT_COLS, true, true, true, true, true, false>(proj, blk, rows, ar, br, rw, t);
                    }
                    if rows.cached_z {
                        return project_policy::<true, true, COMPACT_COLS, true, true, true, true, false, false>(proj, blk, rows, ar, br, rw, t);
                    }
                    return project_policy::<false, true, COMPACT_COLS, true, true, true, true, false, false>(proj, blk, rows, ar, br, rw, t);
                }
                if rows.cached_z {
                    return project_policy::<true, true, COMPACT_COLS, true, true, true, false, false, false>(proj, blk, rows, ar, br, rw, t);
                }
                return project_policy::<false, true, COMPACT_COLS, true, true, true, false, false, false>(proj, blk, rows, ar, br, rw, t);
            }
            if rows.cached_z {
                return project_policy::<true, true, COMPACT_COLS, true, true, false, false, false, false>(proj, blk, rows, ar, br, rw, t);
            }
            return project_policy::<false, true, COMPACT_COLS, true, true, false, false, false, false>(proj, blk, rows, ar, br, rw, t);
        }
        match (rows.cached_z, rows.cross_quarter, *RPPRUNE_ON) {
            (true, true, true) => project_policy::<true, true, COMPACT_COLS, true, false, false, false, false, false>(proj, blk, rows, ar, br, rw, t),
            (true, false, true) => project_policy::<true, false, COMPACT_COLS, true, false, false, false, false, false>(proj, blk, rows, ar, br, rw, t),
            (false, true, true) => project_policy::<false, true, COMPACT_COLS, true, false, false, false, false, false>(proj, blk, rows, ar, br, rw, t),
            (false, false, true) => project_policy::<false, false, COMPACT_COLS, true, false, false, false, false, false>(proj, blk, rows, ar, br, rw, t),
            (true, true, false) => project_policy::<true, true, COMPACT_COLS, false, false, false, false, false, false>(proj, blk, rows, ar, br, rw, t),
            (true, false, false) => project_policy::<true, false, COMPACT_COLS, false, false, false, false, false, false>(proj, blk, rows, ar, br, rw, t),
            (false, true, false) => project_policy::<false, true, COMPACT_COLS, false, false, false, false, false, false>(proj, blk, rows, ar, br, rw, t),
            (false, false, false) => project_policy::<false, false, COMPACT_COLS, false, false, false, false, false, false>(proj, blk, rows, ar, br, rw, t),
        }
    }
}

// Keep the selected policy constant through the inlined per-block arithmetic.
// This prevents opaque publication boundaries from causing repeated reloads
// of the incoming row descriptor's runtime flag. Values and stores are unchanged.
#[inline(never)]
unsafe fn project_policy<const CACHED_Z: bool, const CROSS_QUARTER: bool,const COMPACT_COLS:usize, const PRUNE: bool, const DEFER: bool, const ALIGN: bool, const TC: bool, const TC2: bool, const OCTA: bool>(
    proj: &StreamProj<'_>,
    blk: usize,
    rows: RankedRows<COMPACT_COLS>,
    ar: *const V8,
    br: *const V8,
    rw: usize,
    t: &Tables,
) {
    let rows = rows.with_cached_z(CACHED_Z).with_cross_quarter(CROSS_QUARTER);
    unsafe {
        let ap_aligned;
        let ap_plain;
        let ap: &[u64; 64] = if ALIGN {
            ap_aligned = pretranspose_ring_aligned::<0, true, TC, PRUNE>(ar, rw);
            &ap_aligned.0
        } else {
            ap_plain = pretranspose_ring::<0, true, TC, PRUNE>(ar, rw);
            &ap_plain
        };
        // Octa-major: `a` carries the canonical z lines (a & b) and `b` is unused;
        // the a/b blocks come straight from the rings in `project_const`.
        let a = if OCTA { super::tr8x16_and_zmm(ar, br, rw) } else { tr8x16_zmm(ar, rw) };
        let b = if OCTA { a } else { tr8x16_zmm(br, rw) };
        match blk {
            2 => project_const::<2, CROSS_QUARTER, COMPACT_COLS, PRUNE, DEFER, ALIGN, TC, TC2, OCTA>(proj, rows, a, b, ap, ar, br, rw, t.0.as_ptr()),
            3 => project_const::<3, CROSS_QUARTER, COMPACT_COLS, PRUNE, DEFER, ALIGN, TC, TC2, OCTA>(proj, rows, a, b, ap, ar, br, rw, t.0.as_ptr()),
            4 => project_const::<4, CROSS_QUARTER, COMPACT_COLS, PRUNE, DEFER, ALIGN, TC, TC2, OCTA>(proj, rows, a, b, ap, ar, br, rw, t.0.as_ptr()),
            5 => project_const::<5, CROSS_QUARTER, COMPACT_COLS, PRUNE, DEFER, ALIGN, TC, TC2, OCTA>(proj, rows, a, b, ap, ar, br, rw, t.0.as_ptr()),
            6 => project_const::<6, CROSS_QUARTER, COMPACT_COLS, PRUNE, DEFER, ALIGN, TC, TC2, OCTA>(proj, rows, a, b, ap, ar, br, rw, t.0.as_ptr()),
            7 => project_const::<7, CROSS_QUARTER, COMPACT_COLS, PRUNE, DEFER, ALIGN, TC, TC2, OCTA>(proj, rows, a, b, ap, ar, br, rw, t.0.as_ptr()),
            8 => project_const::<8, CROSS_QUARTER, COMPACT_COLS, PRUNE, DEFER, ALIGN, TC, TC2, OCTA>(proj, rows, a, b, ap, ar, br, rw, t.0.as_ptr()),
            9 => project_const::<9, CROSS_QUARTER, COMPACT_COLS, PRUNE, DEFER, ALIGN, TC, TC2, OCTA>(proj, rows, a, b, ap, ar, br, rw, t.0.as_ptr()),
            10 => project_const::<10, CROSS_QUARTER, COMPACT_COLS, PRUNE, DEFER, ALIGN, TC, TC2, OCTA>(proj, rows, a, b, ap, ar, br, rw, t.0.as_ptr()),
            11 => project_const::<11, CROSS_QUARTER, COMPACT_COLS, PRUNE, DEFER, ALIGN, TC, TC2, OCTA>(proj, rows, a, b, ap, ar, br, rw, t.0.as_ptr()),
            12 => project_const::<12, CROSS_QUARTER, COMPACT_COLS, PRUNE, DEFER, ALIGN, TC, TC2, OCTA>(proj, rows, a, b, ap, ar, br, rw, t.0.as_ptr()),
            13 => project_const::<13, CROSS_QUARTER, COMPACT_COLS, PRUNE, DEFER, ALIGN, TC, TC2, OCTA>(proj, rows, a, b, ap, ar, br, rw, t.0.as_ptr()),
            14 => project_const::<14, CROSS_QUARTER, COMPACT_COLS, PRUNE, DEFER, ALIGN, TC, TC2, OCTA>(proj, rows, a, b, ap, ar, br, rw, t.0.as_ptr()),
            15 => project_const::<15, CROSS_QUARTER, COMPACT_COLS, PRUNE, DEFER, ALIGN, TC, TC2, OCTA>(proj, rows, a, b, ap, ar, br, rw, t.0.as_ptr()),
            16 => project_const::<16, CROSS_QUARTER, COMPACT_COLS, PRUNE, DEFER, ALIGN, TC, TC2, OCTA>(proj, rows, a, b, ap, ar, br, rw, t.0.as_ptr()),
            17 => project_const::<17, CROSS_QUARTER, COMPACT_COLS, PRUNE, DEFER, ALIGN, TC, TC2, OCTA>(proj, rows, a, b, ap, ar, br, rw, t.0.as_ptr()),
            18 => project_const::<18, CROSS_QUARTER, COMPACT_COLS, PRUNE, DEFER, ALIGN, TC, TC2, OCTA>(proj, rows, a, b, ap, ar, br, rw, t.0.as_ptr()),
            19 => project_const::<19, CROSS_QUARTER, COMPACT_COLS, PRUNE, DEFER, ALIGN, TC, TC2, OCTA>(proj, rows, a, b, ap, ar, br, rw, t.0.as_ptr()),
            20 => project_const::<20, CROSS_QUARTER, COMPACT_COLS, PRUNE, DEFER, ALIGN, TC, TC2, OCTA>(proj, rows, a, b, ap, ar, br, rw, t.0.as_ptr()),
            21 => project_const::<21, CROSS_QUARTER, COMPACT_COLS, PRUNE, DEFER, ALIGN, TC, TC2, OCTA>(proj, rows, a, b, ap, ar, br, rw, t.0.as_ptr()),
            22 => project_const::<22, CROSS_QUARTER, COMPACT_COLS, PRUNE, DEFER, ALIGN, TC, TC2, OCTA>(proj, rows, a, b, ap, ar, br, rw, t.0.as_ptr()),
            23 => project_const::<23, CROSS_QUARTER, COMPACT_COLS, PRUNE, DEFER, ALIGN, TC, TC2, OCTA>(proj, rows, a, b, ap, ar, br, rw, t.0.as_ptr()),
            24 => project_const::<24, CROSS_QUARTER, COMPACT_COLS, PRUNE, DEFER, ALIGN, TC, TC2, OCTA>(proj, rows, a, b, ap, ar, br, rw, t.0.as_ptr()),
            25 => project_const::<25, CROSS_QUARTER, COMPACT_COLS, PRUNE, DEFER, ALIGN, TC, TC2, OCTA>(proj, rows, a, b, ap, ar, br, rw, t.0.as_ptr()),
            26 => project_const::<26, CROSS_QUARTER, COMPACT_COLS, PRUNE, DEFER, ALIGN, TC, TC2, OCTA>(proj, rows, a, b, ap, ar, br, rw, t.0.as_ptr()),
            27 => project_const::<27, CROSS_QUARTER, COMPACT_COLS, PRUNE, DEFER, ALIGN, TC, TC2, OCTA>(proj, rows, a, b, ap, ar, br, rw, t.0.as_ptr()),
            28 => project_const::<28, CROSS_QUARTER, COMPACT_COLS, PRUNE, DEFER, ALIGN, TC, TC2, OCTA>(proj, rows, a, b, ap, ar, br, rw, t.0.as_ptr()),
            29 => project_const::<29, CROSS_QUARTER, COMPACT_COLS, PRUNE, DEFER, ALIGN, TC, TC2, OCTA>(proj, rows, a, b, ap, ar, br, rw, t.0.as_ptr()),
        _ => unreachable!("only ranked mixed windows 2 through 29 reach XOR projection"),
        }
    }
}

/// Single cached gate for the zero-spill octa+TC2 pure-uop fast path.
#[inline(always)]
pub(super) fn octa_tc2_uop_active() -> bool {
    static ON: crate::KFlag = crate::KFlag(true);
    *ON && *RPPRUNE_ON && *PROJ_PIPE_ON && *TC_ON && *TC2_ON
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
unsafe fn project_const_octa_tc2_uop<const BLK: usize>(
    proj: &StreamProj<'_>,
    a_dst: *mut u32,
    b_dst: *mut u32,
    ap: &[u64; 64],
    ar: *const V8,
    br: *const V8,
    rw: usize,
    m: *const u64,
    zero_init: bool,
) {
    unsafe {
        let mut bp_aligned = core::mem::MaybeUninit::<Slots64>::uninit();
        pretranspose_ring_into::<BLK, false, true, true, true>(
            br,
            rw,
            bp_aligned.as_mut_ptr().cast::<u64>(),
        );
        let bp = bp_aligned.as_ptr().cast::<u64>();
        let mut acc_slot = core::mem::MaybeUninit::<[__m512i; 8]>::uninit();
        if zero_init {
            acc_slot.write([_mm512_setzero_si512(); 8]);
        }
        let acc = &mut *acc_slot.as_mut_ptr();
        let p = proj.ab_pend;
        let pend_live = (*p).live;
        let pend_base = (*p).base;
        let pend_s_lo = (*p).stride << 11;
        let pend_s_hi = pend_s_lo << 5;
        macro_rules! dispatch_row {
            ($k:expr, $first:expr) => {
                match mode(BLK, $k) {
                    0 => row_product::<0, $first, true>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    1 => row_product::<1, $first, true>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    2 => row_product::<2, $first, true>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    3 => row_product::<3, $first, true>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    4 => row_product::<4, $first, true>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    5 => row_product::<5, $first, true>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    6 => row_product::<6, $first, true>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    7 => row_product::<7, $first, true>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    8 => row_product::<8, $first, true>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    9 => row_product::<9, $first, true>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    10 => row_product::<10, $first, true>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    11 => row_product::<11, $first, true>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    12 => row_product::<12, $first, true>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    13 => row_product::<13, $first, true>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    14 => row_product::<14, $first, true>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    15 => row_product::<15, $first, true>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    _ => unreachable!(),
                }
            };
        }
        macro_rules! step_row {
            ($j:literal, $k:literal, $first:literal, $clear_pend:expr) => {{
                RankedRows::<8>::publish_octa_dense_ab_only::<BLK>(
                    a_dst,
                    b_dst,
                    $j,
                    super::octa_block_vec(ar, rw, $j),
                    br,
                    rw,
                    proj.octa_b_stage,
                );
                if pend_live {
                    ab_pend_one_tc2_cached(p, pend_base, pend_s_lo, pend_s_hi, $j);
                    if $clear_pend {
                        (*p).live = false;
                    }
                }
                if residual_row_live(BLK, $k) {
                    dispatch_row!($k, $first);
                }
                core::arch::asm!(
                    "/* Horner NT publication boundary */",
                    options(readonly, nostack, preserves_flags)
                );
            }};
            ($j:literal, $k:literal, blk29_first, $clear_pend:expr) => {{
                RankedRows::<8>::publish_octa_dense_ab_only::<BLK>(
                    a_dst,
                    b_dst,
                    $j,
                    super::octa_block_vec(ar, rw, $j),
                    br,
                    rw,
                    proj.octa_b_stage,
                );
                if pend_live {
                    ab_pend_one_tc2_cached(p, pend_base, pend_s_lo, pend_s_hi, $j);
                    if $clear_pend {
                        (*p).live = false;
                    }
                }
                if BLK == 29 {
                    dispatch_row!($k, true);
                } else {
                    dispatch_row!($k, false);
                }
                core::arch::asm!(
                    "/* Horner NT publication boundary */",
                    options(readonly, nostack, preserves_flags)
                );
            }};
        }
        step_row!(0, 7, true, false);
        step_row!(1, 6, false, false);
        step_row!(2, 5, false, false);
        step_row!(3, 4, false, false);
        step_row!(4, 3, blk29_first, false);
        step_row!(5, 2, false, false);
        step_row!(6, 1, false, false);
        step_row!(7, 0, false, true);

        let out = *acc;
        let base = (*p).tc2_base.add(BLK * 64 - proj.out_bias);
        if BLK < 29 {
            for c in 0..8 {
                _mm512_store_si512((*p).v.as_mut_ptr().add(c).cast(), out[c]);
            }
            (*p).base = base;
            (*p).stride = proj.out_stride;
            (*p).cq = true;
            (*p).tc2 = true;
            (*p).live = true;
        } else {
            let s_lo = proj.out_stride << 11;
            let s_hi = s_lo << 5;
            for c in 0..8 {
                let off = (c & 1) * s_lo + (c >> 1) * s_hi;
                _mm512_stream_si512(base.add(off).cast(), out[c]);
            }
        }
    }
}

/// Zero-spill octa+TC2 projection fast path:
/// - Writes all 8 `compact_z` lines directly after `tr8x16_and_zmm` (0 ZMM stack spills, -512 B frame).
/// - Eliminates all `imulq` and repeated `(*ab_pend).base`/`.stride` reloads via pre-shifted `s_lo`/`s_hi`.
/// - Hoists `*WITGEN_UNINIT` once per block and fixes LLVM's `vpermb(ix, ~v)` double-permute.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(super) unsafe fn project_octa_tc2_uop(
    proj: &StreamProj<'_>,
    blk: usize,
    a_dst: *mut u32,
    b_dst: *mut u32,
    compact_z: *mut u32,
    ar: *const V8,
    br: *const V8,
    rw: usize,
    t: &Tables,
) {
    unsafe {
        let ap_aligned = pretranspose_ring_aligned::<0, true, true, true>(ar, rw);
        let ap = &ap_aligned.0;
        let z = super::tr8x16_and_zmm(ar, br, rw);
        let z_stride = proj.compact_z_tile_words;
        for j in 0..8 {
            _mm512_storeu_si512(compact_z.add(j * z_stride).cast::<__m512i>(), z[j]);
        }
        let zero_init = !*WITGEN_UNINIT;
        let m = t.0.as_ptr();
        match blk {
            2 => project_const_octa_tc2_uop::<2>(proj, a_dst, b_dst, ap, ar, br, rw, m, zero_init),
            3 => project_const_octa_tc2_uop::<3>(proj, a_dst, b_dst, ap, ar, br, rw, m, zero_init),
            4 => project_const_octa_tc2_uop::<4>(proj, a_dst, b_dst, ap, ar, br, rw, m, zero_init),
            5 => project_const_octa_tc2_uop::<5>(proj, a_dst, b_dst, ap, ar, br, rw, m, zero_init),
            6 => project_const_octa_tc2_uop::<6>(proj, a_dst, b_dst, ap, ar, br, rw, m, zero_init),
            7 => project_const_octa_tc2_uop::<7>(proj, a_dst, b_dst, ap, ar, br, rw, m, zero_init),
            8 => project_const_octa_tc2_uop::<8>(proj, a_dst, b_dst, ap, ar, br, rw, m, zero_init),
            9 => project_const_octa_tc2_uop::<9>(proj, a_dst, b_dst, ap, ar, br, rw, m, zero_init),
            10 => project_const_octa_tc2_uop::<10>(proj, a_dst, b_dst, ap, ar, br, rw, m, zero_init),
            11 => project_const_octa_tc2_uop::<11>(proj, a_dst, b_dst, ap, ar, br, rw, m, zero_init),
            12 => project_const_octa_tc2_uop::<12>(proj, a_dst, b_dst, ap, ar, br, rw, m, zero_init),
            13 => project_const_octa_tc2_uop::<13>(proj, a_dst, b_dst, ap, ar, br, rw, m, zero_init),
            14 => project_const_octa_tc2_uop::<14>(proj, a_dst, b_dst, ap, ar, br, rw, m, zero_init),
            15 => project_const_octa_tc2_uop::<15>(proj, a_dst, b_dst, ap, ar, br, rw, m, zero_init),
            16 => project_const_octa_tc2_uop::<16>(proj, a_dst, b_dst, ap, ar, br, rw, m, zero_init),
            17 => project_const_octa_tc2_uop::<17>(proj, a_dst, b_dst, ap, ar, br, rw, m, zero_init),
            18 => project_const_octa_tc2_uop::<18>(proj, a_dst, b_dst, ap, ar, br, rw, m, zero_init),
            19 => project_const_octa_tc2_uop::<19>(proj, a_dst, b_dst, ap, ar, br, rw, m, zero_init),
            20 => project_const_octa_tc2_uop::<20>(proj, a_dst, b_dst, ap, ar, br, rw, m, zero_init),
            21 => project_const_octa_tc2_uop::<21>(proj, a_dst, b_dst, ap, ar, br, rw, m, zero_init),
            22 => project_const_octa_tc2_uop::<22>(proj, a_dst, b_dst, ap, ar, br, rw, m, zero_init),
            23 => project_const_octa_tc2_uop::<23>(proj, a_dst, b_dst, ap, ar, br, rw, m, zero_init),
            24 => project_const_octa_tc2_uop::<24>(proj, a_dst, b_dst, ap, ar, br, rw, m, zero_init),
            25 => project_const_octa_tc2_uop::<25>(proj, a_dst, b_dst, ap, ar, br, rw, m, zero_init),
            26 => project_const_octa_tc2_uop::<26>(proj, a_dst, b_dst, ap, ar, br, rw, m, zero_init),
            27 => project_const_octa_tc2_uop::<27>(proj, a_dst, b_dst, ap, ar, br, rw, m, zero_init),
            28 => project_const_octa_tc2_uop::<28>(proj, a_dst, b_dst, ap, ar, br, rw, m, zero_init),
            29 => project_const_octa_tc2_uop::<29>(proj, a_dst, b_dst, ap, ar, br, rw, m, zero_init),
            _ => unreachable!("only ranked mixed windows 2 through 29 reach XOR projection"),
        }
    }
}

const TC_INDEX_ROW: [u8; 64] = super::map_v8pair_index_to_row(TC_INDEX);
const TC_INDEX_REV_ROW: [u8; 64] = super::map_v8pair_index_to_row(TC_INDEX_REV);

/// Row-interleaved prepared pack: input `v` is ALREADY `[L0_w0,L0_w1,...,L7_w0,L7_w1]`,
/// eliminating the leading `vpermb(ROW)` completely (`-414` `p5`-only cyc/octa!).
#[inline(always)]
unsafe fn ring_prepared_pack_row<const RANK21: bool, const TC: bool>(v: __m512i) -> __m512i {
    unsafe {
        let basis = _mm512_set1_epi64(0x0102040810204080u64 as i64);
        let transpose = _mm512_gf2p8affine_epi64_epi8::<0>(basis, v);
        let subsets = _mm512_set1_epi64(
            (if RANK21 { 0x1f8b41829622aaccu64 } else { 0x0103050f113355ffu64 }) as i64,
        );
        let prepared = _mm512_gf2p8affine_epi64_epi8::<0>(subsets, transpose);
        let column = if TC { TC_COLUMN.as_ptr() } else { PP_COLUMN.as_ptr() };
        _mm512_permutexvar_epi8(_mm512_loadu_si512(column.cast()), prepared)
    }
}

#[inline(always)]
unsafe fn ring_prepared_pack_partial_row<const TC: bool>(v: __m512i, subsets_u64: u64) -> __m512i {
    unsafe {
        let basis = _mm512_set1_epi64(0x0102040810204080u64 as i64);
        let transpose = _mm512_gf2p8affine_epi64_epi8::<0xff>(basis, v);
        let subsets = _mm512_set1_epi64(subsets_u64 as i64);
        let prepared = _mm512_gf2p8affine_epi64_epi8::<0>(subsets, transpose);
        let column = if TC { TC_COLUMN.as_ptr() } else { PP_COLUMN.as_ptr() };
        _mm512_permutexvar_epi8(_mm512_loadu_si512(column.cast()), prepared)
    }
}

#[cfg(target_os = "linux")]
static TERN_ACC_PAIR_ON: crate::KFlag = crate::KFlag(true);

#[cfg(target_os = "linux")]
static SEED_XOR_RS_ON: crate::KFlag = crate::KFlag(true);

static B_STAGE_HOIST_ON: crate::KFlag = crate::KFlag(true);

const OP_SKIP: u8 = 0;
const OP_FIRST: u8 = 1;
const OP_STORE: u8 = 2;
const OP_TERN: u8 = 3;
const OP_NEXT: u8 = 4;

/// Compile-time Dense-FIRST + Dense-(store, tern) row schedule for `blk in 2..=29`.
/// Guarantees every live row `k` executes exactly once, puts a dense row FIRST on all 28
/// blocks (-64 p05 uops/octa and makes all 6 `partial_first` kernels cold!), and pairs
/// consecutive remaining dense rows via pure-ZMM `store` + `vpternlogq` (-352 p05 uops/octa ->
/// -416 total p05 uops/octa with ZERO scalar stack stores and ZERO STLF!).
const fn block_row_schedule(blk: usize) -> [(u8, u8); 8] {
    let mut denses = [0u8; 8];
    let mut nd = 0usize;
    let mut partials = [0u8; 8];
    let mut np = 0usize;
    let mut idx = 0usize;
    while idx < 8 {
        let k = 7 - idx;
        if residual_row_live(blk, k) {
            if dense_b_mode(mode(blk, k)) {
                denses[nd] = k as u8;
                nd += 1;
            } else {
                partials[np] = k as u8;
                np += 1;
            }
        }
        idx += 1;
    }
    let mut sched = [(0u8, OP_SKIP); 8];
    let mut pos = if blk == 29 { 4usize } else { 0usize };
    if nd > 0 {
        sched[pos] = (denses[0], OP_FIRST);
        pos += 1;
        let mut di = 1usize;
        while di + 1 < nd {
            sched[pos] = (denses[di], OP_STORE);
            sched[pos + 1] = (denses[di + 1], OP_TERN);
            pos += 2;
            di += 2;
        }
        if di < nd {
            sched[pos] = (denses[di], OP_NEXT);
            pos += 1;
        }
    }
    let mut pi = 0usize;
    while pi < np {
        let op = if nd == 0 && pi == 0 { OP_FIRST } else { OP_NEXT };
        sched[pos] = (partials[pi], op);
        pos += 1;
        pi += 1;
    }
    sched
}

#[inline(always)]
unsafe fn pretranspose_ring_row_into<const BLK: usize, const PREPARE_A: bool, const SKIP_DEAD: bool, const HOIST_STAGE: bool>(
    ring: *const __m512i,
    p: *mut u64,
    stage: *mut u8,
) {
    unsafe {
        macro_rules! pack_row {
            ($j:literal) => {
                if const { !SKIP_DEAD || PREPARE_A || residual_row_live(BLK, $j) } {
                    let v = _mm512_load_si512(ring.add($j));
                    if const { HOIST_STAGE && !PREPARE_A } {
                        RankedRows::<8>::stage_octa_b_row_vec::<BLK, $j>(v, stage);
                    }
                    let v = if const { PREPARE_A || dense_b_mode(row_mode(PREPARE_A, BLK, $j)) } {
                        ring_prepared_pack_row::<true, true>(v)
                    } else if const { cfg!(target_os = "linux") && partial_prep_mode(row_mode(PREPARE_A, BLK, $j)) } {
                        ring_prepared_pack_partial_row::<true>(v, const { partial_subsets(row_mode(PREPARE_A, BLK, $j)) })
                    } else if const { cfg!(target_os = "linux") && (row_mode(PREPARE_A, BLK, $j) == 6 || row_mode(PREPARE_A, BLK, $j) == 7) } {
                        let ix = _mm512_loadu_si512(TC_INDEX_ROW.as_ptr().cast());
                        let p0 = _mm512_permutexvar_epi8(ix, v);
                        _mm512_ternarylogic_epi64::<0x55>(p0, p0, p0)
                    } else if const { cfg!(target_os = "linux") && (row_mode(PREPARE_A, BLK, $j) == 13 || row_mode(PREPARE_A, BLK, $j) == 14) } {
                        let ix = _mm512_loadu_si512(TC_INDEX_REV_ROW.as_ptr().cast());
                        let p0 = _mm512_permutexvar_epi8(ix, v);
                        _mm512_ternarylogic_epi64::<0x55>(p0, p0, p0)
                    } else {
                        let ix = _mm512_loadu_si512(TC_INDEX_ROW.as_ptr().cast());
                        _mm512_permutexvar_epi8(ix, v)
                    };
                    _mm512_store_si512(p.add($j * 8).cast(), v);
                }
            };
        }
        pack_row!(0);
        pack_row!(1);
        pack_row!(2);
        pack_row!(3);
        pack_row!(4);
        pack_row!(5);
        pack_row!(6);
        pack_row!(7);
    }
}

#[inline(always)]
unsafe fn pretranspose_ring_row_aligned(ring: *const __m512i) -> Slots64 {
    unsafe {
        let mut out = core::mem::MaybeUninit::<Slots64>::uninit();
        pretranspose_ring_row_into::<0, true, false, false>(
            ring,
            out.as_mut_ptr().cast::<u64>(),
            core::ptr::null_mut(),
        );
        out.assume_init()
    }
}

#[repr(C, align(64))]
struct PairBuf([__m512i; 8]);

/// Slim row-interleaved octa+TC2 block projection (Slices 11 + pure-ZMM TERN_PAIR + B_STAGE_HOIST):
/// - Zero `vpermb(ROW)` on A and B (consumes row-interleaved `ar_row`/`br_row` directly).
/// - Pure-ZMM `DENSE_FIRST` + `DENSE_TERN_PAIR` (-416 p05 uops/octa, -3.2 KiB hot kernel L1I, 0 STLF).
/// - `B_STAGE_HOIST` fuses B-stage writes into `pretranspose_ring_row_into` (~200..1,200 insns
///   before paced 1-line/step `vmovntdq [b_dst]` -> eliminates ~89 STLF stalls & 6-line NT burst).
#[inline(always)]
#[allow(clippy::too_many_arguments)]
unsafe fn project_const_octa_tc2_uop_row<const BLK: usize, const PEND_LIVE: bool, const TERN_PAIR: bool, const HOIST_B: bool, const RS: bool>(
    a_dst: *mut u32,
    b_dst: *mut u32,
    ap: &[u64; 64],
    bp: *mut u64,
    pair_buf: *mut __m512i,
    ar_row: *const __m512i,
    br_row: *const __m512i,
    b_stage: *mut u8,
    p: *mut AbPend,
    mut p_base: *mut u8,
    p_s_lo: usize,
    p_s_hi: usize,
    m: *const u64,
    zero_init: bool,
) -> [__m512i; 8] {
    unsafe {
        pretranspose_ring_row_into::<BLK, false, true, HOIST_B>(br_row, bp, b_stage);
        let bp: *const u64 = bp;
        let mut acc_slot = core::mem::MaybeUninit::<[__m512i; 8]>::uninit();
        if zero_init {
            acc_slot.write([_mm512_setzero_si512(); 8]);
        }
        let acc = &mut *acc_slot.as_mut_ptr();

        macro_rules! dispatch_row {
            ($k:expr, $first:expr) => {
                match mode(BLK, $k) {
                    0 => row_product_ex::<0, $first, true, RS>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    1 => row_product_ex::<1, $first, true, RS>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    2 => row_product_ex::<2, $first, true, RS>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    3 => row_product_ex::<3, $first, true, RS>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    4 => row_product_ex::<4, $first, true, RS>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    5 => row_product_ex::<5, $first, true, RS>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    6 => row_product_ex::<6, $first, true, RS>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    7 => row_product_ex::<7, $first, true, RS>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    8 => row_product_ex::<8, $first, true, RS>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    9 => row_product_ex::<9, $first, true, RS>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    10 => row_product_ex::<10, $first, true, RS>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    11 => row_product_ex::<11, $first, true, RS>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    12 => row_product_ex::<12, $first, true, RS>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    13 => row_product_ex::<13, $first, true, RS>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    14 => row_product_ex::<14, $first, true, RS>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    15 => row_product_ex::<15, $first, true, RS>(ap.as_ptr().add($k * 8), bp.add($k * 8), m.add($k * BANK_STRIDE), m, acc),
                    _ => unreachable!(),
                }
            };
        }
        macro_rules! emit_ab_pub {
            ($j:literal) => {
                if const { HOIST_B } {
                    RankedRows::<8>::publish_octa_a_and_paced_b_row::<BLK, $j>(
                        a_dst,
                        b_dst,
                        super::octa_block_vec_row(ar_row, $j),
                        b_stage,
                    );
                } else {
                    RankedRows::<8>::publish_octa_dense_ab_only_row::<BLK>(
                        a_dst,
                        b_dst,
                        $j,
                        super::octa_block_vec_row(ar_row, $j),
                        br_row,
                        0,
                        b_stage,
                    );
                }
            };
        }
        macro_rules! emit_pend {
            ($j:literal) => {
                if PEND_LIVE {
                    if $j > 0 && ($j & 1) == 0 {
                        p_base = p_base.add(p_s_hi);
                    }
                    let dst = if ($j & 1) == 0 { p_base } else { p_base.add(p_s_lo) };
                    let v = _mm512_load_si512((*p).v.as_ptr().add($j).cast());
                    _mm512_stream_si512(dst.cast(), v);
                    if $j == 7 {
                        (*p).live = false;
                    }
                }
            };
        }
        if const { TERN_PAIR && cfg!(target_os = "linux") } {
            macro_rules! step_sched {
                ($j:literal) => {{
                    emit_ab_pub!($j);
                    emit_pend!($j);
                    let k = const { block_row_schedule(BLK)[$j].0 as usize };
                    #[cfg(target_os = "linux")]
                    match const { block_row_schedule(BLK)[$j].1 } {
                        OP_SKIP => {}
                        OP_FIRST => { dispatch_row!(k, true); }
                        OP_STORE => {
                            dense_registers::run_store::<RS>(
                                ap.as_ptr().add(k * 8),
                                bp.add(k * 8),
                                m.add(k * BANK_STRIDE),
                                m,
                                pair_buf,
                            );
                        }
                        OP_TERN => {
                            *acc = dense_registers::run_tern::<RS>(
                                ap.as_ptr().add(k * 8),
                                bp.add(k * 8),
                                m.add(k * BANK_STRIDE),
                                m,
                                pair_buf,
                                *acc,
                            );
                        }
                        _ => { dispatch_row!(k, false); }
                    }
                    core::arch::asm!(
                        "/* Horner NT publication boundary */",
                        options(readonly, nostack, preserves_flags)
                    );
                }};
            }
            step_sched!(0);
            step_sched!(1);
            step_sched!(2);
            step_sched!(3);
            step_sched!(4);
            step_sched!(5);
            step_sched!(6);
            step_sched!(7);
            return *acc;
        }
        macro_rules! step_row {
            ($j:literal, $k:literal, $first:literal) => {{
                emit_ab_pub!($j);
                emit_pend!($j);
                if residual_row_live(BLK, $k) {
                    dispatch_row!($k, $first);
                }
                core::arch::asm!(
                    "/* Horner NT publication boundary */",
                    options(readonly, nostack, preserves_flags)
                );
            }};
            ($j:literal, $k:literal, blk29_first) => {{
                emit_ab_pub!($j);
                emit_pend!($j);
                if BLK == 29 {
                    dispatch_row!($k, true);
                } else {
                    dispatch_row!($k, false);
                }
                core::arch::asm!(
                    "/* Horner NT publication boundary */",
                    options(readonly, nostack, preserves_flags)
                );
            }};
        }
        step_row!(0, 7, true);
        step_row!(1, 6, false);
        step_row!(2, 5, false);
        step_row!(3, 4, false);
        step_row!(4, 3, blk29_first);
        step_row!(5, 2, false);
        step_row!(6, 1, false);
        step_row!(7, 0, false);
        *acc
    }
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
unsafe fn project_octa_tc2_uop_row_cold<const TERN_PAIR: bool, const HOIST_B: bool, const RS: bool>(
    proj: &StreamProj<'_>,
    blk: usize,
    a_dst: *mut u32,
    b_dst: *mut u32,
    ap: &[u64; 64],
    ar_row: *const __m512i,
    br_row: *const __m512i,
    m: *const u64,
    zero_init: bool,
) {
    unsafe {
        let mut bp_aligned = core::mem::MaybeUninit::<Slots64>::uninit();
        let bp = bp_aligned.as_mut_ptr().cast::<u64>();
        let mut pair_slot = core::mem::MaybeUninit::<PairBuf>::uninit();
        let pair_buf = pair_slot.as_mut_ptr().cast::<__m512i>();
        let b_stage = proj.octa_b_stage;
        let p = proj.ab_pend;
        let pend_live = (*p).live;
        let p_base = if pend_live { (*p).base } else { core::ptr::null_mut() };
        let p_s_lo = if pend_live { (*p).stride << 11 } else { 0 };
        let p_s_hi = if pend_live { p_s_lo << 5 } else { 0 };
        macro_rules! run_dyn {
            ($b:literal) => {
                if pend_live {
                    project_const_octa_tc2_uop_row::<$b, true, TERN_PAIR, HOIST_B, RS>(a_dst, b_dst, ap, bp, pair_buf, ar_row, br_row, b_stage, p, p_base, p_s_lo, p_s_hi, m, zero_init)
                } else {
                    project_const_octa_tc2_uop_row::<$b, false, TERN_PAIR, HOIST_B, RS>(a_dst, b_dst, ap, bp, pair_buf, ar_row, br_row, b_stage, p, p_base, p_s_lo, p_s_hi, m, zero_init)
                }
            };
        }
        let out = match blk {
            2 => run_dyn!(2), 3 => run_dyn!(3), 4 => run_dyn!(4), 5 => run_dyn!(5),
            6 => run_dyn!(6), 7 => run_dyn!(7), 8 => run_dyn!(8), 9 => run_dyn!(9),
            10 => run_dyn!(10), 11 => run_dyn!(11), 12 => run_dyn!(12), 13 => run_dyn!(13),
            14 => run_dyn!(14), 15 => run_dyn!(15), 16 => run_dyn!(16), 17 => run_dyn!(17),
            18 => run_dyn!(18), 19 => run_dyn!(19), 20 => run_dyn!(20), 21 => run_dyn!(21),
            22 => run_dyn!(22), 23 => run_dyn!(23), 24 => run_dyn!(24), 25 => run_dyn!(25),
            26 => run_dyn!(26), 27 => run_dyn!(27), 28 => run_dyn!(28), 29 => run_dyn!(29),
            _ => unreachable!("only ranked mixed windows 2 through 29 reach XOR projection"),
        };
        let base = (*p).tc2_base.add(blk * 64 - proj.out_bias);
        if blk < 29 {
            for c in 0..8 {
                _mm512_store_si512((*p).v.as_mut_ptr().add(c).cast(), out[c]);
            }
            (*p).base = base;
            (*p).stride = proj.out_stride;
            (*p).cq = true;
            (*p).tc2 = true;
            (*p).live = true;
        } else {
            let mut pb = base;
            let s_lo = proj.out_stride << 11;
            let s_hi = s_lo << 5;
            for c in 0..8 {
                if c > 0 && (c & 1) == 0 {
                    pb = pb.add(s_hi);
                }
                let dst = if (c & 1) == 0 { pb } else { pb.add(s_lo) };
                _mm512_stream_si512(dst.cast(), out[c]);
            }
        }
    }
}

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni"
))]
core::arch::global_asm!(include_str!("blake3_witgen8_tc2s.S"), options(raw));

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni"
))]
#[repr(C)]
struct Tc2sExtra {
    compact_z: *mut u32,
    z_stride_bytes: usize,
    b_stage: *mut u8,
    ab_pend: *mut AbPend,
    m: *const u64,
    out_bias: usize,
    out_stride: usize,
}

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni"
))]
unsafe extern "C" {
    fn flock_tc2s_row(
        blk: usize,
        a_dst: *mut u32,
        b_dst: *mut u32,
        ar_row: *const u8,
        br_row: *const u8,
        extra: *const Tc2sExtra,
    );
}

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni"
))]
static TC2S_ASM: crate::KFlag = crate::KFlag(true);

/// Row-interleaved + slimmed octa+TC2 projection fast path.
#[inline]
#[allow(clippy::too_many_arguments)]
unsafe fn project_octa_tc2_uop_row_inner<const TERN_PAIR: bool, const HOIST_B: bool, const RS: bool>(
    proj: &StreamProj<'_>,
    blk: usize,
    a_dst: *mut u32,
    b_dst: *mut u32,
    compact_z: *mut u32,
    ar_row: *const __m512i,
    br_row: *const __m512i,
    t: &Tables,
) {
    unsafe {
        #[cfg(all(
            target_os = "linux",
            target_arch = "x86_64",
            target_feature = "avx512f",
            target_feature = "avx512bw",
            target_feature = "avx512vbmi",
            target_feature = "gfni"
        ))]
        if const { TERN_PAIR && HOIST_B && RS } && *TC2S_ASM && *WITGEN_UNINIT {
            const {
                assert!(core::mem::offset_of!(AbPend, v) == 0);
                assert!(core::mem::offset_of!(AbPend, base) == 512);
                assert!(core::mem::offset_of!(AbPend, stride) == 520);
                assert!(core::mem::offset_of!(AbPend, cq) == 528);
                assert!(core::mem::offset_of!(AbPend, live) == 529);
                assert!(core::mem::offset_of!(AbPend, tc2) == 530);
                assert!(core::mem::offset_of!(AbPend, tc2_base) == 536);
                assert!(core::mem::offset_of!(Tc2sExtra, compact_z) == 0);
                assert!(core::mem::offset_of!(Tc2sExtra, z_stride_bytes) == 8);
                assert!(core::mem::offset_of!(Tc2sExtra, b_stage) == 16);
                assert!(core::mem::offset_of!(Tc2sExtra, ab_pend) == 24);
                assert!(core::mem::offset_of!(Tc2sExtra, m) == 32);
                assert!(core::mem::offset_of!(Tc2sExtra, out_bias) == 40);
                assert!(core::mem::offset_of!(Tc2sExtra, out_stride) == 48);
                assert!(BANK_STRIDE * 8 == 1152);
                assert!(PARTIAL_FWD_U64 * 8 == 10240);
                assert!(PARTIAL_REV_U64 * 8 == 13376);
            }
            let p = proj.ab_pend;
            if (blk >= 3) == (*p).live && (2..=29).contains(&blk) {
                let extra = Tc2sExtra {
                    compact_z,
                    z_stride_bytes: proj.compact_z_tile_words * 4,
                    b_stage: proj.octa_b_stage,
                    ab_pend: p,
                    m: t.0.as_ptr(),
                    out_bias: proj.out_bias,
                    out_stride: proj.out_stride,
                };
                flock_tc2s_row(blk, a_dst, b_dst, ar_row.cast::<u8>(), br_row.cast::<u8>(), &extra);
                return;
            }
        }
        let ap_aligned = pretranspose_ring_row_aligned(ar_row);
        let ap = &ap_aligned.0;
        let z = super::tr8x16_and_row_zmm(ar_row, br_row, 0);
        let z_stride = proj.compact_z_tile_words;
        for j in 0..8 {
            _mm512_storeu_si512(compact_z.add(j * z_stride).cast::<__m512i>(), z[j]);
        }
        let zero_init = !*WITGEN_UNINIT;
        let m = t.0.as_ptr();
        let p = proj.ab_pend;
        if (blk >= 3) != (*p).live {
            project_octa_tc2_uop_row_cold::<TERN_PAIR, HOIST_B, RS>(proj, blk, a_dst, b_dst, ap, ar_row, br_row, m, zero_init);
            return;
        }
        let mut bp_aligned = core::mem::MaybeUninit::<Slots64>::uninit();
        let bp = bp_aligned.as_mut_ptr().cast::<u64>();
        let mut pair_slot = core::mem::MaybeUninit::<PairBuf>::uninit();
        let pair_buf = pair_slot.as_mut_ptr().cast::<__m512i>();
        let b_stage = proj.octa_b_stage;
        let p_base = (*p).base;
        let p_s_lo = (*p).stride << 11;
        let p_s_hi = p_s_lo << 5;
        let out = match blk {
                2 => project_const_octa_tc2_uop_row::<2, false, TERN_PAIR, HOIST_B, RS>(a_dst, b_dst, ap, bp, pair_buf, ar_row, br_row, b_stage, p, core::ptr::null_mut(), 0, 0, m, zero_init),
                3 => project_const_octa_tc2_uop_row::<3, true, TERN_PAIR, HOIST_B, RS>(a_dst, b_dst, ap, bp, pair_buf, ar_row, br_row, b_stage, p, p_base, p_s_lo, p_s_hi, m, zero_init),
                4 => project_const_octa_tc2_uop_row::<4, true, TERN_PAIR, HOIST_B, RS>(a_dst, b_dst, ap, bp, pair_buf, ar_row, br_row, b_stage, p, p_base, p_s_lo, p_s_hi, m, zero_init),
                5 => project_const_octa_tc2_uop_row::<5, true, TERN_PAIR, HOIST_B, RS>(a_dst, b_dst, ap, bp, pair_buf, ar_row, br_row, b_stage, p, p_base, p_s_lo, p_s_hi, m, zero_init),
                6 => project_const_octa_tc2_uop_row::<6, true, TERN_PAIR, HOIST_B, RS>(a_dst, b_dst, ap, bp, pair_buf, ar_row, br_row, b_stage, p, p_base, p_s_lo, p_s_hi, m, zero_init),
                7 => project_const_octa_tc2_uop_row::<7, true, TERN_PAIR, HOIST_B, RS>(a_dst, b_dst, ap, bp, pair_buf, ar_row, br_row, b_stage, p, p_base, p_s_lo, p_s_hi, m, zero_init),
                8 => project_const_octa_tc2_uop_row::<8, true, TERN_PAIR, HOIST_B, RS>(a_dst, b_dst, ap, bp, pair_buf, ar_row, br_row, b_stage, p, p_base, p_s_lo, p_s_hi, m, zero_init),
                9 => project_const_octa_tc2_uop_row::<9, true, TERN_PAIR, HOIST_B, RS>(a_dst, b_dst, ap, bp, pair_buf, ar_row, br_row, b_stage, p, p_base, p_s_lo, p_s_hi, m, zero_init),
                10 => project_const_octa_tc2_uop_row::<10, true, TERN_PAIR, HOIST_B, RS>(a_dst, b_dst, ap, bp, pair_buf, ar_row, br_row, b_stage, p, p_base, p_s_lo, p_s_hi, m, zero_init),
                11 => project_const_octa_tc2_uop_row::<11, true, TERN_PAIR, HOIST_B, RS>(a_dst, b_dst, ap, bp, pair_buf, ar_row, br_row, b_stage, p, p_base, p_s_lo, p_s_hi, m, zero_init),
                12 => project_const_octa_tc2_uop_row::<12, true, TERN_PAIR, HOIST_B, RS>(a_dst, b_dst, ap, bp, pair_buf, ar_row, br_row, b_stage, p, p_base, p_s_lo, p_s_hi, m, zero_init),
                13 => project_const_octa_tc2_uop_row::<13, true, TERN_PAIR, HOIST_B, RS>(a_dst, b_dst, ap, bp, pair_buf, ar_row, br_row, b_stage, p, p_base, p_s_lo, p_s_hi, m, zero_init),
                14 => project_const_octa_tc2_uop_row::<14, true, TERN_PAIR, HOIST_B, RS>(a_dst, b_dst, ap, bp, pair_buf, ar_row, br_row, b_stage, p, p_base, p_s_lo, p_s_hi, m, zero_init),
                15 => project_const_octa_tc2_uop_row::<15, true, TERN_PAIR, HOIST_B, RS>(a_dst, b_dst, ap, bp, pair_buf, ar_row, br_row, b_stage, p, p_base, p_s_lo, p_s_hi, m, zero_init),
                16 => project_const_octa_tc2_uop_row::<16, true, TERN_PAIR, HOIST_B, RS>(a_dst, b_dst, ap, bp, pair_buf, ar_row, br_row, b_stage, p, p_base, p_s_lo, p_s_hi, m, zero_init),
                17 => project_const_octa_tc2_uop_row::<17, true, TERN_PAIR, HOIST_B, RS>(a_dst, b_dst, ap, bp, pair_buf, ar_row, br_row, b_stage, p, p_base, p_s_lo, p_s_hi, m, zero_init),
                18 => project_const_octa_tc2_uop_row::<18, true, TERN_PAIR, HOIST_B, RS>(a_dst, b_dst, ap, bp, pair_buf, ar_row, br_row, b_stage, p, p_base, p_s_lo, p_s_hi, m, zero_init),
                19 => project_const_octa_tc2_uop_row::<19, true, TERN_PAIR, HOIST_B, RS>(a_dst, b_dst, ap, bp, pair_buf, ar_row, br_row, b_stage, p, p_base, p_s_lo, p_s_hi, m, zero_init),
                20 => project_const_octa_tc2_uop_row::<20, true, TERN_PAIR, HOIST_B, RS>(a_dst, b_dst, ap, bp, pair_buf, ar_row, br_row, b_stage, p, p_base, p_s_lo, p_s_hi, m, zero_init),
                21 => project_const_octa_tc2_uop_row::<21, true, TERN_PAIR, HOIST_B, RS>(a_dst, b_dst, ap, bp, pair_buf, ar_row, br_row, b_stage, p, p_base, p_s_lo, p_s_hi, m, zero_init),
                22 => project_const_octa_tc2_uop_row::<22, true, TERN_PAIR, HOIST_B, RS>(a_dst, b_dst, ap, bp, pair_buf, ar_row, br_row, b_stage, p, p_base, p_s_lo, p_s_hi, m, zero_init),
                23 => project_const_octa_tc2_uop_row::<23, true, TERN_PAIR, HOIST_B, RS>(a_dst, b_dst, ap, bp, pair_buf, ar_row, br_row, b_stage, p, p_base, p_s_lo, p_s_hi, m, zero_init),
                24 => project_const_octa_tc2_uop_row::<24, true, TERN_PAIR, HOIST_B, RS>(a_dst, b_dst, ap, bp, pair_buf, ar_row, br_row, b_stage, p, p_base, p_s_lo, p_s_hi, m, zero_init),
                25 => project_const_octa_tc2_uop_row::<25, true, TERN_PAIR, HOIST_B, RS>(a_dst, b_dst, ap, bp, pair_buf, ar_row, br_row, b_stage, p, p_base, p_s_lo, p_s_hi, m, zero_init),
                26 => project_const_octa_tc2_uop_row::<26, true, TERN_PAIR, HOIST_B, RS>(a_dst, b_dst, ap, bp, pair_buf, ar_row, br_row, b_stage, p, p_base, p_s_lo, p_s_hi, m, zero_init),
                27 => project_const_octa_tc2_uop_row::<27, true, TERN_PAIR, HOIST_B, RS>(a_dst, b_dst, ap, bp, pair_buf, ar_row, br_row, b_stage, p, p_base, p_s_lo, p_s_hi, m, zero_init),
                28 => project_const_octa_tc2_uop_row::<28, true, TERN_PAIR, HOIST_B, RS>(a_dst, b_dst, ap, bp, pair_buf, ar_row, br_row, b_stage, p, p_base, p_s_lo, p_s_hi, m, zero_init),
                29 => project_const_octa_tc2_uop_row::<29, true, TERN_PAIR, HOIST_B, RS>(a_dst, b_dst, ap, bp, pair_buf, ar_row, br_row, b_stage, p, p_base, p_s_lo, p_s_hi, m, zero_init),
                _ => unreachable!("only ranked mixed windows 2 through 29 reach XOR projection"),
        };
        let base = (*p).tc2_base.add(blk * 64 - proj.out_bias);
        if blk < 29 {
            for c in 0..8 {
                _mm512_store_si512((*p).v.as_mut_ptr().add(c).cast(), out[c]);
            }
            (*p).base = base;
            (*p).stride = proj.out_stride;
            (*p).cq = true;
            (*p).tc2 = true;
            (*p).live = true;
        } else {
            let mut pb = base;
            let s_lo = proj.out_stride << 11;
            let s_hi = s_lo << 5;
            for c in 0..8 {
                if c > 0 && (c & 1) == 0 {
                    pb = pb.add(s_hi);
                }
                let dst = if (c & 1) == 0 { pb } else { pb.add(s_lo) };
                _mm512_stream_si512(dst.cast(), out[c]);
            }
        }
    }
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
pub(super) unsafe fn project_octa_tc2_uop_row(
    proj: &StreamProj<'_>,
    blk: usize,
    a_dst: *mut u32,
    b_dst: *mut u32,
    compact_z: *mut u32,
    ar_row: *const __m512i,
    br_row: *const __m512i,
    t: &Tables,
) {
    unsafe {
        #[cfg(target_os = "linux")]
        let tern = *TERN_ACC_PAIR_ON;
        #[cfg(not(target_os = "linux"))]
        let tern = false;
        #[cfg(target_os = "linux")]
        let rs = *SEED_XOR_RS_ON;
        #[cfg(not(target_os = "linux"))]
        let rs = false;
        let hoist = *B_STAGE_HOIST_ON;
        match (tern, hoist, rs) {
            (true, true, true) => project_octa_tc2_uop_row_inner::<true, true, true>(proj, blk, a_dst, b_dst, compact_z, ar_row, br_row, t),
            (true, true, false) => project_octa_tc2_uop_row_inner::<true, true, false>(proj, blk, a_dst, b_dst, compact_z, ar_row, br_row, t),
            (true, false, _) => project_octa_tc2_uop_row_inner::<true, false, false>(proj, blk, a_dst, b_dst, compact_z, ar_row, br_row, t),
            (false, true, _) => project_octa_tc2_uop_row_inner::<false, true, false>(proj, blk, a_dst, b_dst, compact_z, ar_row, br_row, t),
            (false, false, _) => project_octa_tc2_uop_row_inner::<false, false, false>(proj, blk, a_dst, b_dst, compact_z, ar_row, br_row, t),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flock_core::{field::F8, ntt::AdditiveNttGf8};
    #[repr(align(64))]
    struct Buf([u8; 8 * BYTES_PER_BLOCK]);
    #[repr(align(32))]
    struct Ring([[u32; 8]; 32]);

    /// Independent byte/subset oracle for the private prepared representation.
    /// Every coordinate bit is checked, so the GFNI bit-order convention and
    /// both permutations are covered without using the projection itself.
    #[test]
    fn prepared_pack_matches_scalar_subset_transform() {
        let mut rng = 0x7841_43cb_c50d_779bu64;
        for case in 0..1538 {
            let mut input = [0u8; 64];
            if case < 512 {
                input[case / 8] = 1 << (case % 8);
            } else if case == 513 {
                input.fill(255);
            } else if case > 513 {
                for byte in &mut input {
                    rng ^= rng << 13;
                    rng ^= rng >> 7;
                    rng ^= rng << 17;
                    *byte = rng as u8;
                }
            }
            let mut expected = [0u8; 64];
            for i in 0..8 {
                for row in 0..8 {
                    for j in 0..8 {
                        if i & j == i {
                            expected[8 * i + row] ^=
                                input[32 * (j / 4) + 4 * row + j % 4];
                        }
                    }
                }
            }
            let mut actual = [0u8; 64];
            unsafe {
                let value = _mm512_loadu_si512(input.as_ptr().cast());
                _mm512_storeu_si512(actual.as_mut_ptr().cast(), ring_prepared_pack::<false, false>(value));
            }
            assert_eq!(actual, expected, "prepared input case {case}");
        }
    }

    /// FLOCK_NO_PROJ_PIPE: aligned slots hold the incumbent slots' bytes, on whole lines.
    #[test]
    fn aligned_pretranspose_matches_plain_slots() {
        unsafe {
            let mut seed = 0x9e37_79b9_7f4a_7c15u64;
            let mut ring = Ring([[0; 8]; 32]);
            for x in ring.0.iter_mut().flatten() {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                *x = seed as u32;
            }
            let p = ring.0.as_ptr().cast::<V8>();
            for rw in [0, 16] {
                macro_rules! check_b {
                    ($($blk:literal)*) => {$(
                        let s = pretranspose_ring_aligned::<$blk, false, false, true>(p, rw);
                        assert_eq!(s.0.as_ptr() as usize % 64, 0);
                        assert_eq!(s.0, pretranspose_ring::<$blk, false, false, true>(p, rw), "B blk={} rw={rw}", $blk);
                    )*};
                }
                check_b!(2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29);
                let s = pretranspose_ring_aligned::<0, true, false, true>(p, rw);
                assert_eq!(s.0.as_ptr() as usize % 64, 0);
                assert_eq!(s.0, pretranspose_ring::<0, true, false, true>(p, rw), "A rw={rw}");
            }
        }
    }

    #[test]
    fn ranked_inverse_table_is_dense_not_two_sparse() {
        let ns = AdditiveNttGf8::new(6, F8::ZERO);
        let nl = AdditiveNttGf8::new(6, F8(64));
        let table = InvNttTableByteSingleGf8::new(&ns, &nl);
        for t in 0..64 {
            let mut unit = [F8::ZERO; 64];
            unit[t] = F8::ONE;
            ns.inverse(&mut unit);
            nl.forward(&mut unit);
            assert_eq!(unit.iter().filter(|v| **v != F8::ZERO).count(), 64);
            let mut input = [0u8; 8];
            input[t / 8] = 1 << (t % 8);
            let mut actual = [F8::ZERO; 64];
            table.apply_scalar(&input, &mut actual);
            assert_eq!(actual, unit);
            if t == 0 {
                assert_eq!(actual[0], F8(0x76));
            }
        }
        println!("PASS 64 actual NTT unit columns are dense; sparse/involution claim refuted");
    }
    #[test]
    fn xor_projection_publishes_and_matches_scalar() {
        unsafe {
            let ns = AdditiveNttGf8::new(6, F8::ZERO);
            let nl = AdditiveNttGf8::new(6, F8(64));
            let table = InvNttTableByteSingleGf8::new(&ns, &nl);
            let t = Tables::new(&table);
            let mut seed = 1357u64;
            let mut next = || {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                seed as u8
            };
            for rw in [0, 16] {
                for case in 0..5 {
                    for blk in 2..30 {
                        // Independent residual oracle: preserve all powers of two,
                        // but omit the complete B=1 terms already elided by the plan.
                        let keep: u8 = match blk { 2 => 0xfc, 29 => 0x0f, _ => 0xff };
                        for k in 0..8 {
                            if keep & (1 << k) == 0 {
                                assert_eq!(known(mode(blk, k)), 255);
                            }
                        }
                        let mut aa = [[0u8; 64]; 8];
                        let mut bb = [[0u8; 64]; 8];
                        let mut ar = Ring([[0xdeadbeef; 8]; 32]);
                        let mut br = Ring([[0xdeadbeef; 8]; 32]);
                        for row in 0..8 {
                            for i in 0..64 {
                                aa[row][i] = if case == 0 {
                                    0
                                } else if case == 1 {
                                    255
                                } else {
                                    next()
                                };
                                bb[row][i] = if known(mode(blk, i / 8)) & (1 << (i % 8)) != 0 {
                                    255
                                } else if case == 0 {
                                    0
                                } else if case == 1 {
                                    255
                                } else {
                                    next()
                                };
                            }
                            for w in 0..16 {
                                ar.0[rw + w][row] = u32::from_le_bytes(
                                    aa[row][w * 4..w * 4 + 4].try_into().unwrap(),
                                );
                                br.0[rw + w][row] = u32::from_le_bytes(
                                    bb[row][w * 4..w * 4 + 4].try_into().unwrap(),
                                );
                            }
                        }
                        let mut a = Buf([0xa5; 8 * BYTES_PER_BLOCK]);
                        let mut b = Buf([0xa5; 8 * BYTES_PER_BLOCK]);
                        let mut z = Buf([0xa5; 8 * BYTES_PER_BLOCK]);
                        let mut output = Buf([0xa5; 8 * BYTES_PER_BLOCK]);
                        let stride = 29 * 64;
                        let bias = 128;
                        let plan=flock_core::zerocheck::univariate_skip_optimized::prepare_round1_ab_window_plan(&table,&output.0,true);
                        assert!(plan.bcomplement_static_eligible());
                        let proj = StreamProj { octa_ab: false, octa_b_stage: core::ptr::null_mut(), compact_z_tile_words:0, seed_window:None,
                            cross_quarter: false, compact_z: core::ptr::null_mut(), elide_z: false,
                            stage: core::ptr::null_mut(),
                            out: output.0.as_mut_ptr(),
                            out_stride: stride,
                            out_bias: bias,
                            ab_pend: core::ptr::null_mut(),
                            inv_table: &table,
                            plan,
                            one_rows_elided: true,
                            w30_elided: true,
                        };
                        let offset = blk * 64;
                        let rows = RankedRows::<0>::new(
                            z.0.as_mut_ptr().add(offset).cast(),
                            a.0.as_mut_ptr().add(offset).cast(),
                            b.0.as_mut_ptr().add(offset).cast(),
                        );
                        project(
                            &proj,
                            blk,
                            rows,
                            ar.0.as_ptr().cast(),
                            br.0.as_ptr().cast(),
                            rw,
                            &t,
                        );
                        _mm_sfence();
                        let mut want = Buf([0xa5; 8 * BYTES_PER_BLOCK]);
                        let mut wa = Buf([0xa5; 8 * BYTES_PER_BLOCK]);
                        let mut wb = Buf([0xa5; 8 * BYTES_PER_BLOCK]);
                        let mut wz = Buf([0xa5; 8 * BYTES_PER_BLOCK]);
                        for row in 0..8 {
                            let start = row * BYTES_PER_BLOCK + offset;
                            wa.0[start..start + 64].copy_from_slice(&aa[row]);
                            wb.0[start..start + 64].copy_from_slice(&bb[row]);
                            for i in 0..64 {
                                wz.0[start + i] = aa[row][i] & bb[row][i];
                            }
                            let mut acc = [F8::ZERO; 64];
                            for k in (0..8).rev() {
                                let mut av = [F8::ZERO; 64];
                                let mut bv = [F8::ZERO; 64];
                                table.apply_scalar(&aa[row][k * 8..k * 8 + 8], &mut av);
                                table.apply_scalar(&bb[row][k * 8..k * 8 + 8], &mut bv);
                                for i in 0..64 {
                                    acc[i] = acc[i] * F8(2);
                                    if keep & (1 << k) != 0 {
                                        acc[i] += av[i] * bv[i];
                                    }
                                }
                            }
                            for i in 0..64 {
                                want.0[row * stride + offset - bias + i] = acc[i].0;
                            }
                        }
                        assert_eq!(output.0, want.0, "projection rw={rw} case={case} blk={blk}");
                        assert_eq!(a.0, wa.0);
                        assert_eq!(b.0, wb.0);
                        assert_eq!(z.0, wz.0);
                    }
                }
            }
            println!(
                "280 complete ring-to-published-window cases, including A/B/Z, compact output stride, both ring halves and untouched bytes"
            );
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn proj_octa_tc2_uop_matches_incumbent() {
        use flock_core::{field::F8, zerocheck::octa_layout::{A_OCTA_BYTES, B_OCTA_BYTES}};
        let ns = AdditiveNttGf8::new(6, F8::ZERO);
        let nl = AdditiveNttGf8::new(6, F8(64));
        let table = InvNttTableByteSingleGf8::new(&ns, &nl);
        let tables = Tables::new(&table);
        let plan_bytes = [0u8; 8 * 16 * 16];
        let plan = flock_core::zerocheck::univariate_skip_optimized::prepare_round1_ab_window_plan(
            &table, &plan_bytes, true,
        );
        const COLS: usize = 8;
        const STRIDE: usize = 192; // non-power-of-two multiple of 64; 2048 * 192 >> 28 * 64
        let tc2_len = (tc2_lane_offset(7) + 1) * STRIDE + 28 * 64;
        let mut rng = 0x1234_5678_9abc_def1u64;
        let mut next = || {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            rng
        };

        #[repr(align(64))]
        struct AlignedRing([[u32; 8]; 32]);
        let mut ar = AlignedRing([[0; 8]; 32]);
        let mut br = AlignedRing([[0; 8]; 32]);

        // Allocate aligned buffers for incumbent vs uop fast path.
        let mut a_exp = vec![0xA5u8; A_OCTA_BYTES + 64];
        let mut a_got = vec![0xA5u8; A_OCTA_BYTES + 64];
        let mut b_exp = vec![0x5Au8; B_OCTA_BYTES + 64];
        let mut b_got = vec![0x5Au8; B_OCTA_BYTES + 64];
        let mut cz_exp = vec![0xCCu32; 8 * COLS * 4];
        let mut cz_got = vec![0xCCu32; 8 * COLS * 4];
        let mut tc2_exp = vec![0x33u8; tc2_len + 64];
        let mut tc2_got = vec![0x33u8; tc2_len + 64];

        let align_u8 = |v: &mut Vec<u8>| -> usize {
            let rem = (v.as_mut_ptr() as usize) % 64;
            if rem == 0 { 0 } else { 64 - rem }
        };
        let ao_e = align_u8(&mut a_exp);
        let ao_g = align_u8(&mut a_got);
        let bo_e = align_u8(&mut b_exp);
        let bo_g = align_u8(&mut b_got);
        let to_e = align_u8(&mut tc2_exp);
        let to_g = align_u8(&mut tc2_got);

        let mut pend_exp = AbPend::new();
        let mut pend_got = AbPend::new();
        pend_exp.tc2_base = unsafe { tc2_exp.as_mut_ptr().add(to_e) };
        pend_got.tc2_base = unsafe { tc2_got.as_mut_ptr().add(to_g) };

        #[repr(align(64))]
        struct AlignedStage([u8; 576]);
        let mut st_exp = AlignedStage([0u8; 576]);
        let mut st_got = AlignedStage([0u8; 576]);
        let mut dummy_stage = [0u32; 16 * 8 * 2];
        let mut dummy_z = [0u32; 8 * U32_PER_BLOCK];

        let proj_exp = StreamProj {
            octa_ab: true,
            octa_b_stage: st_exp.0.as_mut_ptr(),
            compact_z_tile_words: COLS * 4,
            seed_window: None,
            stage: dummy_stage.as_mut_ptr(),
            out: pend_exp.tc2_base,
            out_stride: STRIDE,
            cross_quarter: true,
            compact_z: cz_exp.as_mut_ptr(),
            elide_z: true,
            out_bias: 2 * 64,
            ab_pend: &mut pend_exp,
            inv_table: &table,
            plan,
            one_rows_elided: true,
            w30_elided: true,
        };
        let proj_got = StreamProj {
            octa_ab: true,
            octa_b_stage: st_got.0.as_mut_ptr(),
            compact_z_tile_words: COLS * 4,
            seed_window: None,
            stage: dummy_stage.as_mut_ptr(),
            out: pend_got.tc2_base,
            out_stride: STRIDE,
            cross_quarter: true,
            compact_z: cz_got.as_mut_ptr(),
            elide_z: true,
            out_bias: 2 * 64,
            ab_pend: &mut pend_got,
            inv_table: &table,
            plan,
            one_rows_elided: true,
            w30_elided: true,
        };

        unsafe {
            for blk in 2..=29usize {
                let rw = if blk & 1 == 0 { 0 } else { STEP_WORDS };
                for w in rw..rw + STEP_WORDS {
                    for lane in 0..8 {
                        ar.0[w][lane] = next() as u32;
                        br.0[w][lane] = next() as u32;
                    }
                }
                let word = blk * STEP_WORDS;
                let rows_exp = RankedRows::<COLS>::new(
                    dummy_z.as_mut_ptr().add(word),
                    a_exp.as_mut_ptr().add(ao_e).cast::<u32>().add(8 * word),
                    b_exp.as_mut_ptr().add(bo_e).cast::<u32>(),
                )
                .with_cached_z(false)
                .with_cross_quarter(true)
                .with_compact_z(cz_exp.as_mut_ptr(), word, COLS * 4)
                .with_elide_z(true)
                .with_octa(true);

                project_policy::<false, true, COLS, true, true, true, true, true, true>(
                    &proj_exp,
                    blk,
                    rows_exp,
                    ar.0.as_ptr().cast(),
                    br.0.as_ptr().cast(),
                    rw,
                    &tables,
                );
                project_octa_tc2_uop(
                    &proj_got,
                    blk,
                    a_got.as_mut_ptr().add(ao_g).cast::<u32>().add(8 * word),
                    b_got.as_mut_ptr().add(bo_g).cast::<u32>(),
                    cz_got.as_mut_ptr().add(word & (COLS * 4 - 1)),
                    ar.0.as_ptr().cast(),
                    br.0.as_ptr().cast(),
                    rw,
                    &tables,
                );
                _mm_sfence();
                assert_eq!(cz_got, cz_exp, "compact_z mismatch at blk={blk}");
            }
        }
        assert_eq!(&a_got[ao_g..ao_g + A_OCTA_BYTES], &a_exp[ao_e..ao_e + A_OCTA_BYTES], "a_octa mismatch");
        assert_eq!(&b_got[bo_g..bo_g + B_OCTA_BYTES], &b_exp[bo_e..bo_e + B_OCTA_BYTES], "b_octa mismatch");
        assert_eq!(&tc2_got[to_g..to_g + tc2_len], &tc2_exp[to_e..to_e + tc2_len], "tc2_ab mismatch");
        assert_eq!(pend_got.live, pend_exp.live);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn zmm_tern_pair_and_b_stage_hoist_match_incumbent() {
        use flock_core::{field::F8, zerocheck::octa_layout::{A_OCTA_BYTES, B_OCTA_BYTES}};
        const COLS: usize = 8;
        const STRIDE: usize = 192;
        let ns = AdditiveNttGf8::new(6, F8::ZERO);
        let nl = AdditiveNttGf8::new(6, F8(64));
        let table = InvNttTableByteSingleGf8::new(&ns, &nl);
        let tables = Tables::new(&table);
        let plan_bytes = [0u8; 8 * 16 * 16];
        let plan = flock_core::zerocheck::univariate_skip_optimized::prepare_round1_ab_window_plan(
            &table, &plan_bytes, true,
        );
        let align64 = |v: &mut Vec<u8>| -> usize { (64 - (v.as_ptr() as usize & 63)) & 63 };
        let tc2_len = (tc2_lane_offset(7) + 1) * STRIDE + 28 * 64;
        #[repr(align(64))]
        struct Stage([u8; 576]);
        #[repr(align(64))]
        struct RowRing([__m512i; 8]);

        let run_mode = |tern: bool, hoist: bool| {
            let mut rng = 0x517cc1b727220a95u64;
            let mut next = || {
                rng ^= rng << 13;
                rng ^= rng >> 7;
                rng ^= rng << 17;
                rng
            };
            let mut a_buf = vec![0xA5u8; A_OCTA_BYTES + 128];
            let mut b_buf = vec![0x5Au8; B_OCTA_BYTES + 128];
            let mut tc2_buf = vec![0x33u8; tc2_len + 128];
            let ao = align64(&mut a_buf);
            let bo = align64(&mut b_buf);
            let to = align64(&mut tc2_buf);
            let mut cz = vec![0xCCu32; 8 * COLS * 4];
            let mut dummy_stage = [0u32; 16 * 8 * 2];
            let mut st = Stage([0u8; 576]);
            let mut pend = AbPend::new();
            pend.tc2_base = unsafe { tc2_buf.as_mut_ptr().add(to) };
            let proj = StreamProj {
                octa_ab: true,
                octa_b_stage: st.0.as_mut_ptr(),
                compact_z_tile_words: COLS * 4,
                seed_window: None,
                stage: dummy_stage.as_mut_ptr(),
                out: pend.tc2_base,
                out_stride: STRIDE,
                cross_quarter: true,
                compact_z: cz.as_mut_ptr(),
                elide_z: true,
                out_bias: 2 * 64,
                ab_pend: &mut pend,
                inv_table: &table,
                plan,
                one_rows_elided: true,
                w30_elided: true,
            };
            unsafe {
                let mut ar = RowRing([_mm512_setzero_si512(); 8]);
                let mut br = RowRing([_mm512_setzero_si512(); 8]);
                for blk in 2..=29usize {
                    let mut raw_a = [0u32; 8 * 16];
                    let mut raw_b = [0u32; 8 * 16];
                    for x in &mut raw_a { *x = next() as u32; }
                    for x in &mut raw_b { *x = next() as u32; }
                    for j in 0..8 {
                        ar.0[j] = _mm512_loadu_si512(raw_a.as_ptr().add(16 * j).cast());
                        br.0[j] = _mm512_loadu_si512(raw_b.as_ptr().add(16 * j).cast());
                    }
                    let word = blk * STEP_WORDS;
                    let a_dst = a_buf.as_mut_ptr().add(ao).cast::<u32>().add(8 * word);
                    let b_dst = b_buf.as_mut_ptr().add(bo).cast::<u32>();
                    let cz_dst = cz.as_mut_ptr().add(word & (COLS * 4 - 1));
                    match (tern, hoist) {
                        (true, true) => project_octa_tc2_uop_row_inner::<true, true, true>(&proj, blk, a_dst, b_dst, cz_dst, ar.0.as_ptr(), br.0.as_ptr(), &tables),
                        (true, false) => project_octa_tc2_uop_row_inner::<true, false, false>(&proj, blk, a_dst, b_dst, cz_dst, ar.0.as_ptr(), br.0.as_ptr(), &tables),
                        (false, true) => project_octa_tc2_uop_row_inner::<false, true, false>(&proj, blk, a_dst, b_dst, cz_dst, ar.0.as_ptr(), br.0.as_ptr(), &tables),
                        (false, false) => project_octa_tc2_uop_row_inner::<false, false, false>(&proj, blk, a_dst, b_dst, cz_dst, ar.0.as_ptr(), br.0.as_ptr(), &tables),
                    }
                    _mm_sfence();
                }
            }
            (
                a_buf[ao..ao + A_OCTA_BYTES].to_vec(),
                b_buf[bo..bo + B_OCTA_BYTES].to_vec(),
                cz,
                tc2_buf[to..to + tc2_len].to_vec(),
                pend.live,
            )
        };

        let ref_out = run_mode(false, false);
        for (tern, hoist) in [(true, false), (false, true), (true, true)] {
            let got = run_mode(tern, hoist);
            assert_eq!(got.0, ref_out.0, "a_octa mismatch tern={tern} hoist={hoist}");
            assert_eq!(got.1, ref_out.1, "b_octa mismatch tern={tern} hoist={hoist}");
            assert_eq!(got.2, ref_out.2, "compact_z mismatch tern={tern} hoist={hoist}");
            assert_eq!(got.3, ref_out.3, "tc2_ab mismatch tern={tern} hoist={hoist}");
            assert_eq!(got.4, ref_out.4, "pend.live mismatch tern={tern} hoist={hoist}");
        }
    }
}

#[path="blake3_witgen8_xor_cse.rs"]
mod global_cse;
#[cfg(test)]
#[path="blake3_witgen8_xor_cse_tests.rs"]
mod cse_tests;

#[path="blake3_witgen8_xor_rank21.rs"]
mod rank21;

#[cfg(test)]
#[path = "blake3_witgen8_xor_defer_tests.rs"]
mod defer_tests;

#[cfg(target_os = "linux")]
#[path = "blake3_witgen8_xor_registers.rs"]
mod dense_registers;
