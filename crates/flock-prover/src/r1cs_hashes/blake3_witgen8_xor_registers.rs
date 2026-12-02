//! Private Linux kernels: inputs RDI/RSI=data, RDX/RCX=coefficient banks.
//! Legacy uses zmm0..20 scratch; `_rs` uses zmm0..20, zmm22..23 (preserving zmm21).
//! ZMM24..31 carry the eight accumulators; all GPRs are preserved.
// zmm20 clobber for the rank-22 kernels: e-man07 Yukon submission c84cbde1-0a50-442a-88e7-bb36f8508363.
use super::*;
core::arch::global_asm!(include_str!("blake3_witgen8_xor_registers.S"), options(raw));

unsafe extern "C" {
    fn flock_family19_mixedp20_first();
    fn flock_family19_mixedp20_next();
    fn flock_family19_mixedp20_store();
    fn flock_family19_mixedp20_tern();
    fn flock_family19_mixedp20_first_rs();
    fn flock_family19_mixedp20_next_rs();
    fn flock_family19_mixedp20_store_rs();
    fn flock_family19_mixedp20_tern_rs();
    fn flock_partial_gpr_free2_first();
    fn flock_partial_gpr_free2_next();
    fn flock_partial_gpr_free2_first_rs();
    fn flock_partial_gpr_free2_next_rs();
    fn flock_partial_gpr_free3_first();
    fn flock_partial_gpr_free3_next();
    fn flock_partial_gpr_free3_first_rs();
    fn flock_partial_gpr_free3_next_rs();
    fn flock_partial_gpr_free4_first();
    fn flock_partial_gpr_free4_next();
    fn flock_partial_gpr_free4_first_rs();
    fn flock_partial_gpr_free4_next_rs();
    fn flock_partial_gpr_free5_first();
    fn flock_partial_gpr_free5_next();
    fn flock_partial_gpr_free5_first_rs();
    fn flock_partial_gpr_free5_next_rs();
    fn flock_partial_gpr_free6_first();
    fn flock_partial_gpr_free6_next();
    fn flock_partial_gpr_free6_first_rs();
    fn flock_partial_gpr_free6_next_rs();
    fn flock_partial_gpr_free7_first();
    fn flock_partial_gpr_free7_next();
    fn flock_partial_gpr_free7_first_rs();
    fn flock_partial_gpr_free7_next_rs();
}

macro_rules! call_acc_kernel {
    ($sym:path, $ap:expr, $bp:expr, $ma:expr, $mb:expr, $first:expr, $rs:expr, $acc:expr) => {{
        let [mut a0, mut a1, mut a2, mut a3, mut a4, mut a5, mut a6, mut a7] = $acc;
        match ($first, $rs) {
            (true, false) => core::arch::asm!(
                "call {k}", k = sym $sym,
                in("rdi") $ap, in("rsi") $bp, in("rdx") $ma, in("rcx") $mb,
                out("zmm24") a0, out("zmm25") a1, out("zmm26") a2, out("zmm27") a3,
                out("zmm28") a4, out("zmm29") a5, out("zmm30") a6, out("zmm31") a7,
                out("zmm0") _, out("zmm1") _, out("zmm2") _, out("zmm3") _,
                out("zmm4") _, out("zmm5") _, out("zmm6") _, out("zmm7") _,
                out("zmm8") _, out("zmm9") _, out("zmm10") _, out("zmm11") _,
                out("zmm12") _, out("zmm13") _, out("zmm14") _, out("zmm15") _,
                out("zmm16") _, out("zmm17") _, out("zmm18") _, out("zmm19") _,
                out("zmm20") _,
                options(pure, readonly)
            ),
            (false, false) => core::arch::asm!(
                "call {k}", k = sym $sym,
                in("rdi") $ap, in("rsi") $bp, in("rdx") $ma, in("rcx") $mb,
                inout("zmm24") a0, inout("zmm25") a1, inout("zmm26") a2, inout("zmm27") a3,
                inout("zmm28") a4, inout("zmm29") a5, inout("zmm30") a6, inout("zmm31") a7,
                out("zmm0") _, out("zmm1") _, out("zmm2") _, out("zmm3") _,
                out("zmm4") _, out("zmm5") _, out("zmm6") _, out("zmm7") _,
                out("zmm8") _, out("zmm9") _, out("zmm10") _, out("zmm11") _,
                out("zmm12") _, out("zmm13") _, out("zmm14") _, out("zmm15") _,
                out("zmm16") _, out("zmm17") _, out("zmm18") _, out("zmm19") _,
                out("zmm20") _,
                options(pure, readonly)
            ),
            (true, true) => core::arch::asm!(
                "call {k}", k = sym $sym,
                in("rdi") $ap, in("rsi") $bp, in("rdx") $ma, in("rcx") $mb,
                out("zmm24") a0, out("zmm25") a1, out("zmm26") a2, out("zmm27") a3,
                out("zmm28") a4, out("zmm29") a5, out("zmm30") a6, out("zmm31") a7,
                out("zmm0") _, out("zmm1") _, out("zmm2") _, out("zmm3") _,
                out("zmm4") _, out("zmm5") _, out("zmm6") _, out("zmm7") _,
                out("zmm8") _, out("zmm9") _, out("zmm10") _, out("zmm11") _,
                out("zmm12") _, out("zmm13") _, out("zmm14") _, out("zmm15") _,
                out("zmm16") _, out("zmm17") _, out("zmm18") _, out("zmm19") _,
                out("zmm20") _, out("zmm22") _, out("zmm23") _,
                options(pure, readonly, preserves_flags)
            ),
            (false, true) => core::arch::asm!(
                "call {k}", k = sym $sym,
                in("rdi") $ap, in("rsi") $bp, in("rdx") $ma, in("rcx") $mb,
                inout("zmm24") a0, inout("zmm25") a1, inout("zmm26") a2, inout("zmm27") a3,
                inout("zmm28") a4, inout("zmm29") a5, inout("zmm30") a6, inout("zmm31") a7,
                out("zmm0") _, out("zmm1") _, out("zmm2") _, out("zmm3") _,
                out("zmm4") _, out("zmm5") _, out("zmm6") _, out("zmm7") _,
                out("zmm8") _, out("zmm9") _, out("zmm10") _, out("zmm11") _,
                out("zmm12") _, out("zmm13") _, out("zmm14") _, out("zmm15") _,
                out("zmm16") _, out("zmm17") _, out("zmm18") _, out("zmm19") _,
                out("zmm20") _, out("zmm22") _, out("zmm23") _,
                options(pure, readonly, preserves_flags)
            ),
        }
        [a0, a1, a2, a3, a4, a5, a6, a7]
    }};
}

#[inline(always)]
pub(super) unsafe fn run<const FIRST: bool, const RS: bool>(
    ap: *const u64, bp: *const u64, ma: *const u64, mb: *const u64, acc: [__m512i; 8],
) -> [__m512i; 8] {
    unsafe {
        match (FIRST, RS) {
            (true, false) => call_acc_kernel!(flock_family19_mixedp20_first, ap, bp, ma, mb, true, false, acc),
            (false, false) => call_acc_kernel!(flock_family19_mixedp20_next, ap, bp, ma, mb, false, false, acc),
            (true, true) => call_acc_kernel!(flock_family19_mixedp20_first_rs, ap, bp, ma, mb, true, true, acc),
            (false, true) => call_acc_kernel!(flock_family19_mixedp20_next_rs, ap, bp, ma, mb, false, true, acc),
        }
    }
}

#[inline(always)]
pub(super) unsafe fn run_partial<const K: u8, const FIRST: bool, const RS: bool>(
    ap: *const u64, bp: *const u64, ma: *const u64, mb: *const u64, acc: [__m512i; 8],
) -> [__m512i; 8] {
    macro_rules! p_arm {
        ($f:path, $n:path, $fr:path, $nr:path) => {
            match (FIRST, RS) {
                (true, false) => call_acc_kernel!($f, ap, bp, ma, mb, true, false, acc),
                (false, false) => call_acc_kernel!($n, ap, bp, ma, mb, false, false, acc),
                (true, true) => call_acc_kernel!($fr, ap, bp, ma, mb, true, true, acc),
                (false, true) => call_acc_kernel!($nr, ap, bp, ma, mb, false, true, acc),
            }
        };
    }
    unsafe {
        match K {
            2 => p_arm!(flock_partial_gpr_free2_first, flock_partial_gpr_free2_next, flock_partial_gpr_free2_first_rs, flock_partial_gpr_free2_next_rs),
            3 => p_arm!(flock_partial_gpr_free3_first, flock_partial_gpr_free3_next, flock_partial_gpr_free3_first_rs, flock_partial_gpr_free3_next_rs),
            4 => p_arm!(flock_partial_gpr_free4_first, flock_partial_gpr_free4_next, flock_partial_gpr_free4_first_rs, flock_partial_gpr_free4_next_rs),
            5 => p_arm!(flock_partial_gpr_free5_first, flock_partial_gpr_free5_next, flock_partial_gpr_free5_first_rs, flock_partial_gpr_free5_next_rs),
            6 => p_arm!(flock_partial_gpr_free6_first, flock_partial_gpr_free6_next, flock_partial_gpr_free6_first_rs, flock_partial_gpr_free6_next_rs),
            7 => p_arm!(flock_partial_gpr_free7_first, flock_partial_gpr_free7_next, flock_partial_gpr_free7_first_rs, flock_partial_gpr_free7_next_rs),
            _ => unreachable!(),
        }
    }
}

#[inline(always)]
pub(super) unsafe fn run_store<const RS: bool>(
    ap: *const u64, bp: *const u64, ma: *const u64, mb: *const u64, pair_buf: *mut __m512i,
) {
    unsafe {
        if RS {
            core::arch::asm!(
                "call {k}", k = sym flock_family19_mixedp20_store_rs,
                in("rdi") ap, in("rsi") bp, in("rdx") ma, in("rcx") mb, in("r10") pair_buf,
                out("zmm0") _, out("zmm1") _, out("zmm2") _, out("zmm3") _,
                out("zmm4") _, out("zmm5") _, out("zmm6") _, out("zmm7") _,
                out("zmm8") _, out("zmm9") _, out("zmm10") _, out("zmm11") _,
                out("zmm12") _, out("zmm13") _, out("zmm14") _, out("zmm15") _,
                out("zmm16") _, out("zmm17") _, out("zmm18") _, out("zmm19") _,
                out("zmm20") _, out("zmm22") _, out("zmm23") _,
                options(preserves_flags)
            );
        } else {
            core::arch::asm!(
                "call {k}", k = sym flock_family19_mixedp20_store,
                in("rdi") ap, in("rsi") bp, in("rdx") ma, in("rcx") mb, in("r10") pair_buf,
                out("zmm0") _, out("zmm1") _, out("zmm2") _, out("zmm3") _,
                out("zmm4") _, out("zmm5") _, out("zmm6") _, out("zmm7") _,
                out("zmm8") _, out("zmm9") _, out("zmm10") _, out("zmm11") _,
                out("zmm12") _, out("zmm13") _, out("zmm14") _, out("zmm15") _,
                out("zmm16") _, out("zmm17") _, out("zmm18") _, out("zmm19") _,
                out("zmm20") _,
                options(preserves_flags)
            );
        }
    }
}

#[inline(always)]
pub(super) unsafe fn run_tern<const RS: bool>(
    ap: *const u64, bp: *const u64, ma: *const u64, mb: *const u64,
    pair_buf: *const __m512i, acc: [__m512i; 8],
) -> [__m512i; 8] {
    unsafe {
        let [mut a0, mut a1, mut a2, mut a3, mut a4, mut a5, mut a6, mut a7] = acc;
        if RS {
            core::arch::asm!(
                "call {k}", k = sym flock_family19_mixedp20_tern_rs,
                in("rdi") ap, in("rsi") bp, in("rdx") ma, in("rcx") mb, in("r10") pair_buf,
                inout("zmm24") a0, inout("zmm25") a1, inout("zmm26") a2, inout("zmm27") a3,
                inout("zmm28") a4, inout("zmm29") a5, inout("zmm30") a6, inout("zmm31") a7,
                out("zmm0") _, out("zmm1") _, out("zmm2") _, out("zmm3") _,
                out("zmm4") _, out("zmm5") _, out("zmm6") _, out("zmm7") _,
                out("zmm8") _, out("zmm9") _, out("zmm10") _, out("zmm11") _,
                out("zmm12") _, out("zmm13") _, out("zmm14") _, out("zmm15") _,
                out("zmm16") _, out("zmm17") _, out("zmm18") _, out("zmm19") _,
                out("zmm20") _, out("zmm22") _, out("zmm23") _,
                options(pure, readonly, preserves_flags)
            );
        } else {
            core::arch::asm!(
                "call {k}", k = sym flock_family19_mixedp20_tern,
                in("rdi") ap, in("rsi") bp, in("rdx") ma, in("rcx") mb, in("r10") pair_buf,
                inout("zmm24") a0, inout("zmm25") a1, inout("zmm26") a2, inout("zmm27") a3,
                inout("zmm28") a4, inout("zmm29") a5, inout("zmm30") a6, inout("zmm31") a7,
                out("zmm0") _, out("zmm1") _, out("zmm2") _, out("zmm3") _,
                out("zmm4") _, out("zmm5") _, out("zmm6") _, out("zmm7") _,
                out("zmm8") _, out("zmm9") _, out("zmm10") _, out("zmm11") _,
                out("zmm12") _, out("zmm13") _, out("zmm14") _, out("zmm15") _,
                out("zmm16") _, out("zmm17") _, out("zmm18") _, out("zmm19") _,
                out("zmm20") _,
                options(pure, readonly, preserves_flags)
            );
        }
        [a0, a1, a2, a3, a4, a5, a6, a7]
    }
}
