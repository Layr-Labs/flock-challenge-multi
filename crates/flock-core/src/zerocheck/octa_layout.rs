// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Byte layout of the octa-major packed A/B streams (ranked 2^18-compression
//! shape), shared by the witness writer and the round-two / rounds-3+4+5
//! readers.
//!
//! An octa is eight compressions (`Round1AbInner::set_octa_packed`); a window
//! is 512 rows of each. In a full window block, qword `8g + j` holds byte `j`
//! of row-group `g` for the eight compressions (byte `lane` of the qword).
//!
//! * **A** stream: blocks 0..=29 of every octa, 512 bytes each, then the
//!   first line (64 bytes, row-group 0) of window 30, octas contiguous
//!   ([`A_OCTA_BYTES`] apart). Row-groups 1..=7 of window 30 and all of
//!   window 31 are zero for every input and are not stored.
//! * **B** stream: windows 2..=29 only, [`B_WINDOW_BYTES`] each, octas
//!   contiguous ([`B_OCTA_BYTES`] apart). The BLAKE3 circuit fixes some B
//!   bytes to `0xff` for every input ([`B_KNOWN_ONES`]); such a qword is all
//!   ones in every octa and is not stored. Each half of a window (row-groups
//!   `4h..4h + 4`) keeps its live qwords in ascending order in
//!   [`B_HALF_SLOTS`] slots, zero-padded at the end.

/// Bytes of one octa in the A stream: 30 full blocks and the one live line
/// of window 30.
pub const A_OCTA_BYTES: usize = 30 * 512 + A_W30_BYTES;
/// Stored bytes of A's window 30 (row-group 0 only).
pub const A_W30_BYTES: usize = 64;
/// Live qword slots per half window of B.
pub const B_HALF_SLOTS: usize = 25;
/// Bytes of one full B window (two halves, windows 2..=28).
pub const B_WINDOW_BYTES: usize = 2 * B_HALF_SLOTS * 8;
/// Stored bytes of B's window 29: half 0 only (25 live qwords = 200 B) plus
/// 8 bytes of zero pad so each octa stays 64-byte aligned (11008 = 172 * 64).
/// Half 1 of window 29 is all ones (`0xffff_ffff`) for every input.
pub const B_W29_BYTES: usize = B_HALF_SLOTS * 8 + 8;
/// Bytes of one octa in the B stream (windows 2..=28 full, window 29 half 0).
pub const B_OCTA_BYTES: usize = 27 * B_WINDOW_BYTES + B_W29_BYTES;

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
    let mut k = 4 * (g / 4);
    while k < g {
        slot += 8 - (((B_KNOWN_ONES[w] >> (8 * k)) & 0xff) as u8).count_ones() as u8;
        k += 1;
    }
    assert!(slot as usize + n as usize <= B_HALF_SLOTS);
    BGroup { slot: (B_HALF_SLOTS * (g / 4)) as u8 + slot, n, j0 }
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

/// `B_SLOT_Q[w - 2][s]`: the in-half qword index `8m + j` (0..32) stored in
/// slot `s` of the window (`s / 25` is the half), or `0xff` for a zero pad.
pub const B_SLOT_Q: [[u8; 2 * B_HALF_SLOTS]; 28] = {
    let mut t = [[0xffu8; 2 * B_HALF_SLOTS]; 28];
    let mut w = 2;
    while w < 30 {
        let mut g = 0;
        while g < 8 {
            let d = b_group(w, g);
            let mut i = 0;
            while i < d.n {
                t[w - 2][(d.slot + i) as usize] = (8 * (g % 4)) as u8 + d.j0 + i;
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
    assert!(
        stored.len() == B_WINDOW_BYTES || (w == 29 && stored.len() == B_W29_BYTES),
        "unexpected stored B window len {} for w={w}",
        stored.len()
    );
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

/// Store one full 512-byte B block of window `w` in its stream form. Panics
/// if a known-one qword is not all ones. Reference / tests only.
pub fn b_window_compact(w: usize, block: &[u8]) -> [u8; B_WINDOW_BYTES] {
    assert_eq!(block.len(), 512);
    let mut stored = [0u8; B_WINDOW_BYTES];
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
        let mut live_total = 0;
        for w in 2..30 {
            let mut seen = [false; 2 * B_HALF_SLOTS];
            for g in 0..8 {
                let d = b_group(w, g);
                assert_eq!(d.slot as usize / B_HALF_SLOTS, g / 4, "group stays in its half");
                for i in 0..d.n as usize {
                    let s = d.slot as usize + i;
                    assert!(!seen[s], "slot reused w={w} g={g}");
                    seen[s] = true;
                    assert_eq!(B_SLOT_Q[w - 2][s] as usize, 8 * (g % 4) + d.j0 as usize + i);
                    assert_eq!((B_KNOWN_ONES[w] >> (8 * g + d.j0 as usize + i)) & 1, 0);
                }
                live_total += d.n as usize;
            }
            for (s, used) in seen.iter().enumerate() {
                assert_eq!(B_SLOT_Q[w - 2][s] == 0xff, !used);
            }
            assert_eq!(seen.iter().filter(|u| **u).count(), 64 - B_KNOWN_ONES[w].count_ones() as usize);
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
