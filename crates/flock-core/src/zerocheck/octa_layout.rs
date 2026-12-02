// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Byte layout of the octa-major packed A/B streams (ranked 2^18-compression
//! shape), shared by the witness writer and the round-two / rounds-3+4+5
//! readers.
//!
//! An octa is eight compressions (`Round1AbInner::set_octa_packed`); a window
//! is 512 rows of each. In a full window block, qword `8g + j` holds byte `j`
//! of row-group `g` for the eight compressions (byte `lane` of the qword).
//!
//! * **A** stream: blocks 0..=29 (512 bytes each) plus row-group 0 of block 30
//!   (64 bytes; row-groups 1..=7 of window 30 and all of window 31 are zero in
//!   every compression), octas contiguous ([`A_OCTA_BYTES`] apart). Row-group
//!   1 of window 2 (rows 1088..1151: counter_hi bit 31, block_len, flags) is
//!   the same constant line in every compression and is not stored: window 2
//!   is 448 bytes and every later window starts [`A_W2G1_BYTES`] earlier
//!   ([`a_win_off`]). Window 0 row-groups 0..=3 and all of window 1 are PRG-derived
//!   and omitted too ([`A_W01_REGEN_BYTES`], [`OctaW01Regen`]).
//! * **B** stream: windows 2..=29 only, tightly packed with no zero padding
//!   ([`B_WIN_BYTES`] each, starting at [`B_WIN_OFF`]), octas contiguous
//!   ([`B_OCTA_BYTES`] apart, 64-byte aligned with a 16-byte tail pad). The
//!   BLAKE3 circuit fixes some B bytes to `0xff` for every input
//!   ([`B_KNOWN_ONES`]); such a qword is all ones in every octa and is not
//!   stored.

/// Bytes of one octa in the A stream (30 full blocks + 64-byte row-group 0 of
/// block 30, minus the constant window-2 row-group-1 line).
pub const A_OCTA_BYTES: usize = 30 * 512 + 64 - A_W2G1_BYTES - A_W01_REGEN_BYTES;
/// A window 0 row-groups 0..=3 (256 bytes: the input chaining value) and all of
/// window 1 (512 bytes: Z_CONST bit and the message words) are pure functions of
/// the compression's PRG draws and are not stored; the fold regenerates them
/// through an [`OctaW01Regen`]. Window 0 keeps row-groups 4..=7 (256 bytes) at
/// offset 0, and window 2 follows at offset 256.
pub const A_W01_REGEN_BYTES: usize = 256 + 512;
/// Regenerates, for the octa whose first compression is `base` (cross-quarter
/// lane order, `init` the PRG seed), the omitted A bytes in octa-block form:
/// `out0` receives window 0 row-groups 0..=3 (256 bytes) and `out1` window 1
/// (512 bytes). Both are bit-identical to what the dense writer would store.
pub type OctaW01RegenFn = unsafe fn(init: u64, base: usize, out0: *mut u8, out1: *mut u8);
/// The regeneration context carried with an octa-packed A stream.
#[derive(Clone, Copy)]
pub struct OctaW01Regen {
    pub init: u64,
    pub f: OctaW01RegenFn,
}
/// First compression of the octa at stream index `s` (`kpair * 1024 + group`).
#[inline(always)]
pub const fn octa_base(s: usize) -> usize {
    2048 * (s >> 10) + (s & 1023)
}
/// Size of the omitted A line (window 2, row-group 1).
pub const A_W2G1_BYTES: usize = 64;
/// Byte offset the omitted line would have had inside window 2's block.
pub const A_W2G1_IN_BLOCK: usize = 64;
/// The omitted line: A's rows 1088..1151 are z wires T_HI bit 31 (counter_hi
/// = 0), BLEN bits 0..31 (block_len = 64) and FLAGS bits 0..30 (flags = 11),
/// i.e. z qword 17 = `64 << 1 | 11 << 33` = 0x16_0000_0080, constant in every
/// compression. In the octa block qword `8g + j` is byte `j` of that row-group
/// word, replicated into all eight lane bytes.
pub const A_W2G1_LINE: [u64; 8] = {
    let q: u64 = (64u64 << 1) | (11u64 << 33);
    let mut t = [0u64; 8];
    let mut j = 0;
    while j < 8 {
        t[j] = ((q >> (8 * j)) & 0xff) * 0x0101_0101_0101_0101;
        j += 1;
    }
    t
};
/// Byte offset of A window `w` (0 or 2..=30) inside one octa. Window 0 holds only
/// its row-groups 4..=7 (at 0); window 1 is not stored (`w == 1` is invalid).
pub const fn a_win_off(w: usize) -> usize {
    assert!(w != 1);
    if w == 0 { 0 } else if w < 3 { w * 512 - A_W01_REGEN_BYTES } else { w * 512 - A_W01_REGEN_BYTES - A_W2G1_BYTES }
}
/// Number of live qword slots stored for each B window `w` (`[w - 2]`, `w` in 2..=29).
pub const B_WIN_SLOTS: [usize; 28] = {
    let mut t = [0usize; 28];
    let mut w = 2;
    while w < 30 {
        t[w - 2] = 64 - B_KNOWN_ONES[w].count_ones() as usize;
        w += 1;
    }
    t
};
/// Stored byte length of each B window `w` (`[w - 2]`, `w` in 2..=29).
pub const B_WIN_BYTES: [usize; 28] = {
    let mut t = [0usize; 28];
    let mut i = 0;
    while i < 28 {
        t[i] = 8 * B_WIN_SLOTS[i];
        i += 1;
    }
    t
};
/// Byte offset of each B window `w` inside one octa (`[w - 2]`, `[28]` = total live bytes 10,864).
pub const B_WIN_OFF: [usize; 29] = {
    let mut t = [0usize; 29];
    let mut i = 0;
    while i < 28 {
        t[i + 1] = t[i] + B_WIN_BYTES[i];
        i += 1;
    }
    t
};
/// Bytes of one octa in the B stream (windows 2..=29 tightly packed, padded to 64B = 10,880 B).
pub const B_OCTA_BYTES: usize = (B_WIN_OFF[28] + 63) & !63;
/// Exact non-overlapping 64B cache-line start byte and line count for each B
/// window (`sum(B_WIN_PF_LINES) == B_OCTA_BYTES / 64 == 170`).
pub const B_WIN_PF_START: [usize; 28] = {
    let mut t = [0usize; 28];
    let mut i = 0;
    while i < 28 {
        t[i] = (B_WIN_OFF[i] / 64) * 64;
        i += 1;
    }
    t
};
pub const B_WIN_PF_LINES: [usize; 28] = {
    let mut t = [0usize; 28];
    let mut i = 0;
    while i < 28 {
        let next_line = if i == 27 { B_OCTA_BYTES / 64 } else { B_WIN_OFF[i + 1] / 64 };
        t[i] = next_line - (B_WIN_OFF[i] / 64);
        i += 1;
    }
    t
};

/// Bit `8g + j` set: byte `j` of row-group `g` of B's window `w` is `0xff` in
/// every compression (a constant-one wire of the BLAKE3 circuit). Windows 0,
/// 1, 30 and 31 of B are never stored and carry no entry here.
pub const B_KNOWN_ONES: [u64; 32] = [
    0,
    0,
    0x0000_7f00_0000_ffff,
    0x0000_1fc0_0000_3f80,
    0x0000_0fe0_0000_1fc0,
    0x0000_03f8_0000_07f0,
    0x0000_01fc_0000_03f8,
    0x0000_007f_0000_00fe,
    0xc000_003f_8000_007f,
    0xe000_000f_e000_001f,
    0xf800_0007_f000_000f,
    0xfc00_0001_fc00_0003,
    0x7f00_0000_fe00_0001,
    0x3f80_0000_3f80_0000,
    0x0fe0_0000_1fc0_0000,
    0x07f0_0000_07f0_0000,
    0x01fc_0000_03f8_0000,
    0x00fe_0000_00fe_0000,
    0x003f_8000_007f_0000,
    0x001f_c000_001f_c000,
    0x0007_f000_000f_e000,
    0x0003_f800_0003_f800,
    0x0000_fe00_0001_fc00,
    0x0000_7f00_0000_7f00,
    0x0000_1fc0_0000_3f80,
    0x0000_0fe0_0000_0fe0,
    0x0000_03f8_0000_07f0,
    0x0000_01fc_0000_01fc,
    0x8000_007f_0000_00fe,
    0xffff_ffff_8000_003f,
    0,
    0,
];

/// Where row-group `g` of B's window `w` lives in the window's bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BGroup {
    /// First slot of the group, counted from the window start (0..50).
    pub slot: u8,
    /// Number of live (stored) bytes `j` of the group.
    pub n: u8,
    /// First live byte `j`; the live bytes are `j0..j0 + n`.
    pub j0: u8,
}

/// Layout of row-group `g` of B's window `w` (2..=29). The live bytes of a
/// group are one run (the known-one bytes are a prefix or a suffix).
pub const fn b_group(w: usize, g: usize) -> BGroup {
    assert!(w >= 2 && w <= 29 && g < 8);
    let known = ((B_KNOWN_ONES[w] >> (8 * g)) & 0xff) as u8;
    let live = !known;
    let (n, j0) = if live == 0 { (0u8, 0u8) } else { (live.count_ones() as u8, live.trailing_zeros() as u8) };
    // One contiguous run.
    assert!(n == 0 || (live as u32) == (((1u32 << n) - 1) << j0));
    let mut slot = 0u8;
    let mut k = 0;
    while k < g {
        slot += 8 - (((B_KNOWN_ONES[w] >> (8 * k)) & 0xff) as u8).count_ones() as u8;
        k += 1;
    }
    assert!(slot as usize + n as usize <= 50);
    BGroup { slot, n, j0 }
}

/// `B_GROUPS[w - 2][g]` = [`b_group`]`(w, g)`.
pub const B_GROUPS: [[BGroup; 8]; 28] = {
    let mut t = [[BGroup { slot: 0, n: 0, j0: 0 }; 8]; 28];
    let mut w = 2;
    while w < 30 {
        let mut g = 0;
        while g < 8 {
            t[w - 2][g] = b_group(w, g);
            g += 1;
        }
        w += 1;
    }
    t
};

/// `B_SLOT_Q[w - 2][s]`: the full-window qword index `8g + j` (0..64) stored in
/// packed slot `s` (`0..B_WIN_SLOTS[w - 2]`) of window `w`, or `0xff` past the end.
pub const B_SLOT_Q: [[u8; 50]; 28] = {
    let mut t = [[0xffu8; 50]; 28];
    let mut w = 2;
    while w < 30 {
        let mut g = 0;
        while g < 8 {
            let d = b_group(w, g);
            let mut i = 0;
            while i < d.n {
                t[w - 2][(d.slot + i) as usize] = (8 * g) as u8 + d.j0 + i;
                i += 1;
            }
            g += 1;
        }
        w += 1;
    }
    t
};

/// Expand one stored B window to its full 512-byte block (known-one qwords
/// restored). Reference / diagnostics only.
pub fn b_window_expand(w: usize, stored: &[u8]) -> [u8; 512] {
    assert_eq!(stored.len(), B_WIN_BYTES[w - 2]);
    let mut block = [0xffu8; 512];
    for g in 0..8 {
        let d = b_group(w, g);
        assert_eq!((B_KNOWN_ONES[w] >> (8 * g)) as u8, !((((1u32 << d.n) - 1) << d.j0) as u8));
        for i in 0..d.n as usize {
            let (q, s) = (8 * g + d.j0 as usize + i, d.slot as usize + i);
            block[8 * q..8 * q + 8].copy_from_slice(&stored[8 * s..8 * s + 8]);
        }
    }
    block
}

/// Store one full 512-byte B block of window `w` in its tightly packed stream
/// form. Panics if a known-one qword is not all ones. Reference / tests only.
pub fn b_window_compact(w: usize, block: &[u8]) -> Vec<u8> {
    assert_eq!(block.len(), 512);
    let mut stored = vec![0u8; B_WIN_BYTES[w - 2]];
    for q in 0..64 {
        if (B_KNOWN_ONES[w] >> q) & 1 == 1 {
            assert!(block[8 * q..8 * q + 8].iter().all(|b| *b == 0xff), "B window {w} qword {q} is not all ones");
        }
    }
    for g in 0..8 {
        let d = b_group(w, g);
        for i in 0..d.n as usize {
            let (q, s) = (8 * g + d.j0 as usize + i, d.slot as usize + i);
            stored[8 * s..8 * s + 8].copy_from_slice(&block[8 * q..8 * q + 8]);
        }
    }
    stored
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_is_a_bijection_on_live_qwords() {
        assert_eq!(B_WIN_OFF[28], 10_864);
        assert_eq!(B_OCTA_BYTES, 10_880);
        let mut live_total = 0;
        for w in 2..30 {
            let nslots = B_WIN_SLOTS[w - 2];
            let mut seen = vec![false; nslots];
            for g in 0..8 {
                let d = b_group(w, g);
                for i in 0..d.n as usize {
                    let s = d.slot as usize + i;
                    assert!(!seen[s], "slot reused w={w} g={g}");
                    seen[s] = true;
                    assert_eq!(B_SLOT_Q[w - 2][s] as usize, 8 * g + d.j0 as usize + i);
                    assert_eq!((B_KNOWN_ONES[w] >> (8 * g + d.j0 as usize + i)) & 1, 0);
                }
                live_total += d.n as usize;
            }
            assert!(seen.iter().all(|u| *u));
            for s in nslots..50 {
                assert_eq!(B_SLOT_Q[w - 2][s], 0xff);
            }
            assert_eq!(nslots, 64 - B_KNOWN_ONES[w].count_ones() as usize);
        }
        assert_eq!(live_total, 28 * 64 - 434);
        // Round trip.
        let mut s = 0x1234_5678_9abc_def1u64;
        for w in 2..30 {
            let mut block = [0u8; 512];
            for (q, c) in block.chunks_exact_mut(8).enumerate() {
                s ^= s << 13;
                s ^= s >> 7;
                s ^= s << 17;
                c.copy_from_slice(&if (B_KNOWN_ONES[w] >> q) & 1 == 1 { u64::MAX } else { s }.to_le_bytes());
            }
            assert_eq!(b_window_expand(w, &b_window_compact(w, &block)), block);
        }
    }

    /// The table is the static round-one B plan's known-one bytes.
    #[cfg(all(
        target_arch = "x86_64",
        target_feature = "avx512f",
        target_feature = "avx512bw",
        target_feature = "avx512vbmi",
        target_feature = "gfni"
    ))]
    #[test]
    fn known_ones_match_the_static_b_plan() {
        use crate::zerocheck::univariate_skip_optimized::round1_ranked_bcomplement_mode;
        for w in 2..30 {
            for g in 0..8 {
                let known = match round1_ranked_bcomplement_mode(w, g) {
                    0 => 0u8,
                    15 => 0xff,
                    n @ 1..=7 => ((1u16 << n) - 1) as u8,
                    n => (0xffu16 << (15 - n)) as u8,
                };
                assert_eq!((B_KNOWN_ONES[w] >> (8 * g)) as u8, known, "w={w} g={g}");
            }
        }
    }
}
