// SPDX-License-Identifier: Apache-2.0 OR MIT
// Original fine-grained GFNI(P0) <-> CLMUL(P5) interleaved Round-2 octa kernels:
//   1. flock_r2_fused_a_and_plane: folds one 512B A window (8 row-groups) interleaved
//      at per-row-group (~55-uop) granularity with one full 26-product Karatsuba plane
//      accumulation (lo or hi), keeping a_mats pinned in zmm0..zmm15 and zero spills.
//   2. flock_r2_fused_b2_and_mm: folds a 2-window B pair (w, w+1) loading bm ONCE into
//      zmm0..zmm15 with EVEX {{1to8}} kappa XOR, interleaved across 4 half-window chunks
//      with the mm = lo ^ hi Karatsuba plane accumulation (zero a1_mm reloads for acc4).
//
// Zero vzeroupper, zero callee-saved GPRs clobbered, zero stack frame.

.text

// ---- Shared dual-window CLMUL accumulate macro (clobbers zmm28..zmm31) ----
.macro r2f_clmul_dual acc_base, acc_off, ra, rb, rc, rd
    vpclmulqdq zmm28, \ra, \rb, 0x00
    vpclmulqdq zmm29, \rc, \rd, 0x00
    vpclmulqdq zmm30, \ra, \rb, 0x11
    vpclmulqdq zmm31, \rc, \rd, 0x11
    vpternlogq zmm28, zmm29, [\acc_base + \acc_off], 0x96
    vpternlogq zmm30, zmm31, [\acc_base + \acc_off + 64], 0x96
    vmovdqa64 [\acc_base + \acc_off], zmm28
    vmovdqa64 [\acc_base + \acc_off + 64], zmm30
.endm

// ---- Fold one 64B row-group `g` of A (lo+hi) using zmm0..15=mats, zmm16=bt ----
// Clobbers zmm17..zmm28. Preserves zmm0..zmm16 and all GPRs.
.macro r2f_a_group g
    vpbroadcastq zmm17, qword ptr [rdi + (\g)*64]
    vpbroadcastq zmm18, qword ptr [rdi + (\g)*64 + 8]
    vpbroadcastq zmm19, qword ptr [rdi + (\g)*64 + 16]
    vpbroadcastq zmm20, qword ptr [rdi + (\g)*64 + 24]
    vpbroadcastq zmm21, qword ptr [rdi + (\g)*64 + 32]
    vpbroadcastq zmm22, qword ptr [rdi + (\g)*64 + 40]
    vpbroadcastq zmm23, qword ptr [rdi + (\g)*64 + 48]
    vpbroadcastq zmm24, qword ptr [rdi + (\g)*64 + 56]
    vgf2p8affineqb zmm25, zmm17, zmm0, 0
    vgf2p8affineqb zmm26, zmm18, zmm1, 0
    vgf2p8affineqb zmm27, zmm19, zmm2, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vgf2p8affineqb zmm28, zmm20, zmm3, 0
    vgf2p8affineqb zmm26, zmm21, zmm4, 0
    vgf2p8affineqb zmm27, zmm22, zmm5, 0
    vpternlogq zmm28, zmm26, zmm27, 0x96
    vgf2p8affineqb zmm26, zmm23, zmm6, 0
    vgf2p8affineqb zmm27, zmm24, zmm7, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vpxorq zmm25, zmm25, zmm28
    vpermb zmm25, zmm16, zmm25
    vmovdqa64 [rdx + (\g)*64], zmm25
    vgf2p8affineqb zmm25, zmm17, zmm8, 0
    vgf2p8affineqb zmm26, zmm18, zmm9, 0
    vgf2p8affineqb zmm27, zmm19, zmm10, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vgf2p8affineqb zmm28, zmm20, zmm11, 0
    vgf2p8affineqb zmm26, zmm21, zmm12, 0
    vgf2p8affineqb zmm27, zmm22, zmm13, 0
    vpternlogq zmm28, zmm26, zmm27, 0x96
    vgf2p8affineqb zmm26, zmm23, zmm14, 0
    vgf2p8affineqb zmm27, zmm24, zmm15, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vpxorq zmm25, zmm25, zmm28
    vpermb zmm25, zmm16, zmm25
    vmovdqa64 [rcx + (\g)*64], zmm25
.endm

// ============================================================================
// Function 1: flock_r2_fused_a_and_plane
// Inputs:
//   RDI = ab_win (512B A block)
//   RSI = a_mats (1024B: 8x [lo, hi])
//   RDX = nxt_ra_lo (512B output)
//   RCX = nxt_ra_hi (512B output)
//   R8  = cur_ra (1024B: ra[0][0..8], ra[1][0..8])
//   R9  = cur_rb (1024B: rb[0][0..8], rb[1][0..8])
//   R10 = acc_plane (R2PlaneAcc: h0[0..8]@0, h1[0..8]@1024, a4[0..10]@2048)
//   ZMM16 = bt (OCTA_PLANE_OUT, preserved)
// Clobbers: flags, ZMM0..15, ZMM17..31. Preserves all GPRs and ZMM16.
// ============================================================================
.p2align 6
.globl flock_r2_fused_a_and_plane
.hidden flock_r2_fused_a_and_plane
.type flock_r2_fused_a_and_plane,@function
flock_r2_fused_a_and_plane:
    vmovdqu64 zmm0, [rsi]
    vmovdqu64 zmm8, [rsi + 64]
    vmovdqu64 zmm1, [rsi + 128]
    vmovdqu64 zmm9, [rsi + 192]
    vmovdqu64 zmm2, [rsi + 256]
    vmovdqu64 zmm10, [rsi + 320]
    vmovdqu64 zmm3, [rsi + 384]
    vmovdqu64 zmm11, [rsi + 448]
    vmovdqu64 zmm4, [rsi + 512]
    vmovdqu64 zmm12, [rsi + 576]
    vmovdqu64 zmm5, [rsi + 640]
    vmovdqu64 zmm13, [rsi + 704]
    vmovdqu64 zmm6, [rsi + 768]
    vmovdqu64 zmm14, [rsi + 832]
    vmovdqu64 zmm7, [rsi + 896]
    vmovdqu64 zmm15, [rsi + 960]

    // g=0 (16 GFNI) <-> h0[0], h0[1], h0[2] (12 CLMUL)
    r2f_a_group 0
    vmovdqa64 zmm17, [r8 + 64]
    vmovdqa64 zmm18, [r9 + 64]
    vmovdqa64 zmm19, [r8 + 576]
    vmovdqa64 zmm20, [r9 + 576]
    r2f_clmul_dual r10, 0, zmm17, zmm18, zmm19, zmm20
    vpxorq zmm17, zmm17, [r8]
    vpxorq zmm18, zmm18, [r9]
    vpxorq zmm19, zmm19, [r8 + 512]
    vpxorq zmm20, zmm20, [r9 + 512]
    r2f_clmul_dual r10, 128, zmm17, zmm18, zmm19, zmm20
    vmovdqa64 zmm17, [r8 + 192]
    vmovdqa64 zmm18, [r9 + 192]
    vmovdqa64 zmm19, [r8 + 704]
    vmovdqa64 zmm20, [r9 + 704]
    r2f_clmul_dual r10, 256, zmm17, zmm18, zmm19, zmm20

    // g=1 (16 GFNI) <-> h0[4], h0[3] (8 CLMUL)
    r2f_a_group 1
    vmovdqa64 zmm17, [r8 + 128]
    vmovdqa64 zmm18, [r9 + 128]
    vmovdqa64 zmm19, [r8 + 640]
    vmovdqa64 zmm20, [r9 + 640]
    r2f_clmul_dual r10, 512, zmm17, zmm18, zmm19, zmm20
    vpxorq zmm17, zmm17, [r8 + 192]
    vpxorq zmm18, zmm18, [r9 + 192]
    vpxorq zmm19, zmm19, [r8 + 704]
    vpxorq zmm20, zmm20, [r9 + 704]
    r2f_clmul_dual r10, 384, zmm17, zmm18, zmm19, zmm20

    // g=2 (16 GFNI) <-> h0[5], h0[6], h0[7] (12 CLMUL)
    r2f_a_group 2
    vmovdqa64 zmm17, [r8]
    vmovdqa64 zmm18, [r9]
    vmovdqa64 zmm19, [r8 + 512]
    vmovdqa64 zmm20, [r9 + 512]
    vpxorq zmm17, zmm17, [r8 + 128]
    vpxorq zmm18, zmm18, [r9 + 128]
    vpxorq zmm19, zmm19, [r8 + 640]
    vpxorq zmm20, zmm20, [r9 + 640]
    r2f_clmul_dual r10, 640, zmm17, zmm18, zmm19, zmm20
    vmovdqa64 zmm21, [r8 + 64]
    vmovdqa64 zmm22, [r9 + 64]
    vmovdqa64 zmm23, [r8 + 576]
    vmovdqa64 zmm24, [r9 + 576]
    vpxorq zmm21, zmm21, [r8 + 192]
    vpxorq zmm22, zmm22, [r9 + 192]
    vpxorq zmm23, zmm23, [r8 + 704]
    vpxorq zmm24, zmm24, [r9 + 704]
    r2f_clmul_dual r10, 768, zmm21, zmm22, zmm23, zmm24
    vpxorq zmm17, zmm17, zmm21
    vpxorq zmm18, zmm18, zmm22
    vpxorq zmm19, zmm19, zmm23
    vpxorq zmm20, zmm20, zmm24
    r2f_clmul_dual r10, 896, zmm17, zmm18, zmm19, zmm20

    // g=3 (16 GFNI) <-> h1[0], a4[0], h1[1] (12 CLMUL)
    r2f_a_group 3
    vmovdqa64 zmm17, [r8 + 320]
    vmovdqa64 zmm18, [r9 + 320]
    vmovdqa64 zmm19, [r8 + 832]
    vmovdqa64 zmm20, [r9 + 832]
    r2f_clmul_dual r10, 1024, zmm17, zmm18, zmm19, zmm20
    vmovdqa64 zmm21, [r8 + 256]
    vmovdqa64 zmm22, [r9 + 256]
    vmovdqa64 zmm23, [r8 + 768]
    vmovdqa64 zmm24, [r9 + 768]
    r2f_clmul_dual r10, 2048, zmm21, zmm22, zmm23, zmm24
    vpxorq zmm17, zmm17, zmm21
    vpxorq zmm18, zmm18, zmm22
    vpxorq zmm19, zmm19, zmm23
    vpxorq zmm20, zmm20, zmm24
    r2f_clmul_dual r10, 1152, zmm17, zmm18, zmm19, zmm20

    // g=4 (16 GFNI) <-> h1[2], h1[4], h1[3] (12 CLMUL)
    r2f_a_group 4
    vmovdqa64 zmm17, [r8 + 448]
    vmovdqa64 zmm18, [r9 + 448]
    vmovdqa64 zmm19, [r8 + 960]
    vmovdqa64 zmm20, [r9 + 960]
    r2f_clmul_dual r10, 1280, zmm17, zmm18, zmm19, zmm20
    vmovdqa64 zmm21, [r8 + 384]
    vmovdqa64 zmm22, [r9 + 384]
    vmovdqa64 zmm23, [r8 + 896]
    vmovdqa64 zmm24, [r9 + 896]
    r2f_clmul_dual r10, 1536, zmm21, zmm22, zmm23, zmm24
    vpxorq zmm17, zmm17, zmm21
    vpxorq zmm18, zmm18, zmm22
    vpxorq zmm19, zmm19, zmm23
    vpxorq zmm20, zmm20, zmm24
    r2f_clmul_dual r10, 1408, zmm17, zmm18, zmm19, zmm20

    // g=5 (16 GFNI) <-> h1[5], h1[6], h1[7] (12 CLMUL)
    r2f_a_group 5
    vmovdqa64 zmm17, [r8 + 256]
    vmovdqa64 zmm18, [r9 + 256]
    vmovdqa64 zmm19, [r8 + 768]
    vmovdqa64 zmm20, [r9 + 768]
    vpxorq zmm17, zmm17, [r8 + 384]
    vpxorq zmm18, zmm18, [r9 + 384]
    vpxorq zmm19, zmm19, [r8 + 896]
    vpxorq zmm20, zmm20, [r9 + 896]
    r2f_clmul_dual r10, 1664, zmm17, zmm18, zmm19, zmm20
    vmovdqa64 zmm21, [r8 + 320]
    vmovdqa64 zmm22, [r9 + 320]
    vmovdqa64 zmm23, [r8 + 832]
    vmovdqa64 zmm24, [r9 + 832]
    vpxorq zmm21, zmm21, [r8 + 448]
    vpxorq zmm22, zmm22, [r9 + 448]
    vpxorq zmm23, zmm23, [r8 + 960]
    vpxorq zmm24, zmm24, [r9 + 960]
    r2f_clmul_dual r10, 1792, zmm21, zmm22, zmm23, zmm24
    vpxorq zmm17, zmm17, zmm21
    vpxorq zmm18, zmm18, zmm22
    vpxorq zmm19, zmm19, zmm23
    vpxorq zmm20, zmm20, zmm24
    r2f_clmul_dual r10, 1920, zmm17, zmm18, zmm19, zmm20

    // g=6 + g=7 (32 GFNI) -> matrices zmm0..15 now DEAD -> a4[1..9] (36 CLMUL, 0 spills!)
    r2f_a_group 6
    r2f_a_group 7

    // q0 in zmm0..3 -> a4[1]
    vmovdqa64 zmm0, [r8]
    vmovdqa64 zmm1, [r9]
    vmovdqa64 zmm2, [r8 + 512]
    vmovdqa64 zmm3, [r9 + 512]
    vpxorq zmm0, zmm0, [r8 + 256]
    vpxorq zmm1, zmm1, [r9 + 256]
    vpxorq zmm2, zmm2, [r8 + 768]
    vpxorq zmm3, zmm3, [r9 + 768]
    r2f_clmul_dual r10, 2176, zmm0, zmm1, zmm2, zmm3

    // q1 in zmm4..7 -> a4[2]
    vmovdqa64 zmm4, [r8 + 64]
    vmovdqa64 zmm5, [r9 + 64]
    vmovdqa64 zmm6, [r8 + 576]
    vmovdqa64 zmm7, [r9 + 576]
    vpxorq zmm4, zmm4, [r8 + 320]
    vpxorq zmm5, zmm5, [r9 + 320]
    vpxorq zmm6, zmm6, [r8 + 832]
    vpxorq zmm7, zmm7, [r9 + 832]
    r2f_clmul_dual r10, 2304, zmm4, zmm5, zmm6, zmm7

    // q2 in zmm8..11 -> a4[4]
    vmovdqa64 zmm8, [r8 + 128]
    vmovdqa64 zmm9, [r9 + 128]
    vmovdqa64 zmm10, [r8 + 640]
    vmovdqa64 zmm11, [r9 + 640]
    vpxorq zmm8, zmm8, [r8 + 384]
    vpxorq zmm9, zmm9, [r9 + 384]
    vpxorq zmm10, zmm10, [r8 + 896]
    vpxorq zmm11, zmm11, [r9 + 896]
    r2f_clmul_dual r10, 2560, zmm8, zmm9, zmm10, zmm11

    // q3 in zmm12..15 -> a4[5]
    vmovdqa64 zmm12, [r8 + 192]
    vmovdqa64 zmm13, [r9 + 192]
    vmovdqa64 zmm14, [r8 + 704]
    vmovdqa64 zmm15, [r9 + 704]
    vpxorq zmm12, zmm12, [r8 + 448]
    vpxorq zmm13, zmm13, [r9 + 448]
    vpxorq zmm14, zmm14, [r8 + 960]
    vpxorq zmm15, zmm15, [r9 + 960]
    r2f_clmul_dual r10, 2688, zmm12, zmm13, zmm14, zmm15

    // ea..ed = q0 ^ q1 in zmm17..20 -> a4[3]
    vpxorq zmm17, zmm0, zmm4
    vpxorq zmm18, zmm1, zmm5
    vpxorq zmm19, zmm2, zmm6
    vpxorq zmm20, zmm3, zmm7
    r2f_clmul_dual r10, 2432, zmm17, zmm18, zmm19, zmm20

    // fa..fd = q2 ^ q3 in zmm21..24 -> a4[6]
    vpxorq zmm21, zmm8, zmm12
    vpxorq zmm22, zmm9, zmm13
    vpxorq zmm23, zmm10, zmm14
    vpxorq zmm24, zmm11, zmm15
    r2f_clmul_dual r10, 2816, zmm21, zmm22, zmm23, zmm24

    // q0 ^ q2 -> a4[7]
    vpxorq zmm0, zmm0, zmm8
    vpxorq zmm1, zmm1, zmm9
    vpxorq zmm2, zmm2, zmm10
    vpxorq zmm3, zmm3, zmm11
    r2f_clmul_dual r10, 2944, zmm0, zmm1, zmm2, zmm3

    // q1 ^ q3 -> a4[8]
    vpxorq zmm4, zmm4, zmm12
    vpxorq zmm5, zmm5, zmm13
    vpxorq zmm6, zmm6, zmm14
    vpxorq zmm7, zmm7, zmm15
    r2f_clmul_dual r10, 3072, zmm4, zmm5, zmm6, zmm7

    // ea ^ fa -> a4[9]
    vpxorq zmm17, zmm17, zmm21
    vpxorq zmm18, zmm18, zmm22
    vpxorq zmm19, zmm19, zmm23
    vpxorq zmm20, zmm20, zmm24
    r2f_clmul_dual r10, 3200, zmm17, zmm18, zmm19, zmm20
    ret
.size flock_r2_fused_a_and_plane, .-flock_r2_fused_a_and_plane

// ============================================================================
// Function 2: flock_r2_fused_b2_and_mm
// Folds BOTH B(w) and B(w+1) sharing bm in zmm0..15, interleaved across 4
// half-window chunks with mm = lo ^ hi accumulation on cur -> acc_mm.
// Inputs:
//   RDI = bb_win0 (B(w) bytes; B(w+1) immediately follows)
//   RSI = pair_idx ((w - 2) / 2 in 0..13)
//   RDX = bm (16 ZMMs = 1024B, loaded ONCE for both B(w) and B(w+1))
//   RCX = kp (&b_kappa[8*bm_idx + (w&7)]; kp+128 is B(w+1))
//   R8  = nxt_rb_lo (&mut nxt.rb_lo[0][0]; rb_lo[1] immediately at +512)
//   R9  = nxt_rb_hi (&mut nxt.rb_hi[0][0]; rb_hi[1] immediately at +512)
//   R10 = cur (&mut R2PairBuf: ra_lo@0, ra_hi@1024, rb_lo@2048, rb_hi@3072)
//   R11 = acc_mm (&mut R2PlaneAcc: h0@0, h1@1024, a4@2048)
//   ZMM16 = bt (OCTA_PLANE_OUT, preserved)
// Clobbers: flags, RAX, RDI, RSI, RCX, R8, R9, ZMM0..15, ZMM17..31.
// ============================================================================
.p2align 6
.globl flock_r2_fused_b2_and_mm
.hidden flock_r2_fused_b2_and_mm
.type flock_r2_fused_b2_and_mm,@function
flock_r2_fused_b2_and_mm:
    vmovdqu64 zmm0, [rdx]
    vmovdqu64 zmm8, [rdx + 64]
    vmovdqu64 zmm1, [rdx + 128]
    vmovdqu64 zmm9, [rdx + 192]
    vmovdqu64 zmm2, [rdx + 256]
    vmovdqu64 zmm10, [rdx + 320]
    vmovdqu64 zmm3, [rdx + 384]
    vmovdqu64 zmm11, [rdx + 448]
    vmovdqu64 zmm4, [rdx + 512]
    vmovdqu64 zmm12, [rdx + 576]
    vmovdqu64 zmm5, [rdx + 640]
    vmovdqu64 zmm13, [rdx + 704]
    vmovdqu64 zmm6, [rdx + 768]
    vmovdqu64 zmm14, [rdx + 832]
    vmovdqu64 zmm7, [rdx + 896]
    vmovdqu64 zmm15, [rdx + 960]
    lea rax, [rip + .Ljtab_r2_bpair]
    movsxd rsi, dword ptr [rax + 4*rsi]
    add rax, rsi
    jmp rax

// ---- B row-group helpers (with EVEX {{1to8}} kappa XOR, 0 vpbroadcastq for kappa) ----
.macro r2f_b_n0_step k_off, o_off
    vpbroadcastq zmm25, qword ptr [rcx + \k_off]
    vpbroadcastq zmm26, qword ptr [rcx + \k_off + 8]
    vmovdqa64 [r8 + \o_off], zmm25
    vmovdqa64 [r9 + \o_off], zmm26
.endm

.macro r2f_b_n8_body
    vpbroadcastq zmm17, qword ptr [rdi]
    vpbroadcastq zmm18, qword ptr [rdi + 8]
    vpbroadcastq zmm19, qword ptr [rdi + 16]
    vpbroadcastq zmm20, qword ptr [rdi + 24]
    vpbroadcastq zmm21, qword ptr [rdi + 32]
    vpbroadcastq zmm22, qword ptr [rdi + 40]
    vpbroadcastq zmm23, qword ptr [rdi + 48]
    vpbroadcastq zmm24, qword ptr [rdi + 56]
    vgf2p8affineqb zmm25, zmm17, zmm0, 0
    vgf2p8affineqb zmm26, zmm18, zmm1, 0
    vgf2p8affineqb zmm27, zmm19, zmm2, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vgf2p8affineqb zmm28, zmm20, zmm3, 0
    vgf2p8affineqb zmm26, zmm21, zmm4, 0
    vgf2p8affineqb zmm27, zmm22, zmm5, 0
    vpternlogq zmm28, zmm26, zmm27, 0x96
    vgf2p8affineqb zmm26, zmm23, zmm6, 0
    vgf2p8affineqb zmm27, zmm24, zmm7, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vpxorq zmm25, zmm25, zmm28
    vpermb zmm25, zmm16, zmm25
    vmovdqa64 [r8], zmm25
    vgf2p8affineqb zmm25, zmm17, zmm8, 0
    vgf2p8affineqb zmm26, zmm18, zmm9, 0
    vgf2p8affineqb zmm27, zmm19, zmm10, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vgf2p8affineqb zmm28, zmm20, zmm11, 0
    vgf2p8affineqb zmm26, zmm21, zmm12, 0
    vgf2p8affineqb zmm27, zmm22, zmm13, 0
    vpternlogq zmm28, zmm26, zmm27, 0x96
    vgf2p8affineqb zmm26, zmm23, zmm14, 0
    vgf2p8affineqb zmm27, zmm24, zmm15, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vpxorq zmm25, zmm25, zmm28
    vpermb zmm25, zmm16, zmm25
    vmovdqa64 [r9], zmm25
    add rdi, 64
    add rcx, 16
    add r8, 64
    add r9, 64
.endm

.macro r2f_b_n1_fn j0, m0l, m0h
.p2align 4
.Lr2f_b_n1_j\j0:
    vpbroadcastq zmm17, qword ptr [rdi]
    vgf2p8affineqb zmm25, zmm17, \m0l, 0
    vpermb zmm25, zmm16, zmm25
    vpxorq zmm25, zmm25, qword ptr [rcx]{{1to8}}
    vmovdqa64 [r8], zmm25
    vgf2p8affineqb zmm25, zmm17, \m0h, 0
    vpermb zmm25, zmm16, zmm25
    vpxorq zmm25, zmm25, qword ptr [rcx + 8]{{1to8}}
    vmovdqa64 [r9], zmm25
    add rdi, 8
    add rcx, 16
    add r8, 64
    add r9, 64
    ret
.endm

.macro r2f_b_n2_fn j0, m0l, m1l, m0h, m1h
.p2align 4
.Lr2f_b_n2_j\j0:
    vpbroadcastq zmm17, qword ptr [rdi]
    vpbroadcastq zmm18, qword ptr [rdi + 8]
    vgf2p8affineqb zmm25, zmm17, \m0l, 0
    vgf2p8affineqb zmm26, zmm18, \m1l, 0
    vpxorq zmm25, zmm25, zmm26
    vpermb zmm25, zmm16, zmm25
    vpxorq zmm25, zmm25, qword ptr [rcx]{{1to8}}
    vmovdqa64 [r8], zmm25
    vgf2p8affineqb zmm25, zmm17, \m0h, 0
    vgf2p8affineqb zmm26, zmm18, \m1h, 0
    vpxorq zmm25, zmm25, zmm26
    vpermb zmm25, zmm16, zmm25
    vpxorq zmm25, zmm25, qword ptr [rcx + 8]{{1to8}}
    vmovdqa64 [r9], zmm25
    add rdi, 16
    add rcx, 16
    add r8, 64
    add r9, 64
    ret
.endm

.macro r2f_b_n3_fn j0, m0l, m1l, m2l, m0h, m1h, m2h
.p2align 4
.Lr2f_b_n3_j\j0:
    vpbroadcastq zmm17, qword ptr [rdi]
    vpbroadcastq zmm18, qword ptr [rdi + 8]
    vpbroadcastq zmm19, qword ptr [rdi + 16]
    vgf2p8affineqb zmm25, zmm17, \m0l, 0
    vgf2p8affineqb zmm26, zmm18, \m1l, 0
    vgf2p8affineqb zmm27, zmm19, \m2l, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vpermb zmm25, zmm16, zmm25
    vpxorq zmm25, zmm25, qword ptr [rcx]{{1to8}}
    vmovdqa64 [r8], zmm25
    vgf2p8affineqb zmm25, zmm17, \m0h, 0
    vgf2p8affineqb zmm26, zmm18, \m1h, 0
    vgf2p8affineqb zmm27, zmm19, \m2h, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vpermb zmm25, zmm16, zmm25
    vpxorq zmm25, zmm25, qword ptr [rcx + 8]{{1to8}}
    vmovdqa64 [r9], zmm25
    add rdi, 24
    add rcx, 16
    add r8, 64
    add r9, 64
    ret
.endm

.macro r2f_b_n4_fn j0, m0l, m1l, m2l, m3l, m0h, m1h, m2h, m3h
.p2align 4
.Lr2f_b_n4_j\j0:
    vpbroadcastq zmm17, qword ptr [rdi]
    vpbroadcastq zmm18, qword ptr [rdi + 8]
    vpbroadcastq zmm19, qword ptr [rdi + 16]
    vpbroadcastq zmm20, qword ptr [rdi + 24]
    vgf2p8affineqb zmm25, zmm17, \m0l, 0
    vgf2p8affineqb zmm26, zmm18, \m1l, 0
    vgf2p8affineqb zmm27, zmm19, \m2l, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vgf2p8affineqb zmm26, zmm20, \m3l, 0
    vpxorq zmm25, zmm25, zmm26
    vpermb zmm25, zmm16, zmm25
    vpxorq zmm25, zmm25, qword ptr [rcx]{{1to8}}
    vmovdqa64 [r8], zmm25
    vgf2p8affineqb zmm25, zmm17, \m0h, 0
    vgf2p8affineqb zmm26, zmm18, \m1h, 0
    vgf2p8affineqb zmm27, zmm19, \m2h, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vgf2p8affineqb zmm26, zmm20, \m3h, 0
    vpxorq zmm25, zmm25, zmm26
    vpermb zmm25, zmm16, zmm25
    vpxorq zmm25, zmm25, qword ptr [rcx + 8]{{1to8}}
    vmovdqa64 [r9], zmm25
    add rdi, 32
    add rcx, 16
    add r8, 64
    add r9, 64
    ret
.endm

.macro r2f_b_n5_fn j0, m0l, m1l, m2l, m3l, m4l, m0h, m1h, m2h, m3h, m4h
.p2align 4
.Lr2f_b_n5_j\j0:
    vpbroadcastq zmm17, qword ptr [rdi]
    vpbroadcastq zmm18, qword ptr [rdi + 8]
    vpbroadcastq zmm19, qword ptr [rdi + 16]
    vpbroadcastq zmm20, qword ptr [rdi + 24]
    vpbroadcastq zmm21, qword ptr [rdi + 32]
    vgf2p8affineqb zmm25, zmm17, \m0l, 0
    vgf2p8affineqb zmm26, zmm18, \m1l, 0
    vgf2p8affineqb zmm27, zmm19, \m2l, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vgf2p8affineqb zmm26, zmm20, \m3l, 0
    vgf2p8affineqb zmm27, zmm21, \m4l, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vpermb zmm25, zmm16, zmm25
    vpxorq zmm25, zmm25, qword ptr [rcx]{{1to8}}
    vmovdqa64 [r8], zmm25
    vgf2p8affineqb zmm25, zmm17, \m0h, 0
    vgf2p8affineqb zmm26, zmm18, \m1h, 0
    vgf2p8affineqb zmm27, zmm19, \m2h, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vgf2p8affineqb zmm26, zmm20, \m3h, 0
    vgf2p8affineqb zmm27, zmm21, \m4h, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vpermb zmm25, zmm16, zmm25
    vpxorq zmm25, zmm25, qword ptr [rcx + 8]{{1to8}}
    vmovdqa64 [r9], zmm25
    add rdi, 40
    add rcx, 16
    add r8, 64
    add r9, 64
    ret
.endm

.macro r2f_b_n6_fn j0, m0l, m1l, m2l, m3l, m4l, m5l, m0h, m1h, m2h, m3h, m4h, m5h
.p2align 4
.Lr2f_b_n6_j\j0:
    vpbroadcastq zmm17, qword ptr [rdi]
    vpbroadcastq zmm18, qword ptr [rdi + 8]
    vpbroadcastq zmm19, qword ptr [rdi + 16]
    vpbroadcastq zmm20, qword ptr [rdi + 24]
    vpbroadcastq zmm21, qword ptr [rdi + 32]
    vpbroadcastq zmm22, qword ptr [rdi + 40]
    vgf2p8affineqb zmm25, zmm17, \m0l, 0
    vgf2p8affineqb zmm26, zmm18, \m1l, 0
    vgf2p8affineqb zmm27, zmm19, \m2l, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vgf2p8affineqb zmm28, zmm20, \m3l, 0
    vgf2p8affineqb zmm26, zmm21, \m4l, 0
    vgf2p8affineqb zmm27, zmm22, \m5l, 0
    vpternlogq zmm28, zmm26, zmm27, 0x96
    vpxorq zmm25, zmm25, zmm28
    vpermb zmm25, zmm16, zmm25
    vpxorq zmm25, zmm25, qword ptr [rcx]{{1to8}}
    vmovdqa64 [r8], zmm25
    vgf2p8affineqb zmm25, zmm17, \m0h, 0
    vgf2p8affineqb zmm26, zmm18, \m1h, 0
    vgf2p8affineqb zmm27, zmm19, \m2h, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vgf2p8affineqb zmm28, zmm20, \m3h, 0
    vgf2p8affineqb zmm26, zmm21, \m4h, 0
    vgf2p8affineqb zmm27, zmm22, \m5h, 0
    vpternlogq zmm28, zmm26, zmm27, 0x96
    vpxorq zmm25, zmm25, zmm28
    vpermb zmm25, zmm16, zmm25
    vpxorq zmm25, zmm25, qword ptr [rcx + 8]{{1to8}}
    vmovdqa64 [r9], zmm25
    add rdi, 48
    add rcx, 16
    add r8, 64
    add r9, 64
    ret
.endm

.macro r2f_b_n7_fn j0, m0l, m1l, m2l, m3l, m4l, m5l, m6l, m0h, m1h, m2h, m3h, m4h, m5h, m6h
.p2align 4
.Lr2f_b_n7_j\j0:
    vpbroadcastq zmm17, qword ptr [rdi]
    vpbroadcastq zmm18, qword ptr [rdi + 8]
    vpbroadcastq zmm19, qword ptr [rdi + 16]
    vpbroadcastq zmm20, qword ptr [rdi + 24]
    vpbroadcastq zmm21, qword ptr [rdi + 32]
    vpbroadcastq zmm22, qword ptr [rdi + 40]
    vpbroadcastq zmm23, qword ptr [rdi + 48]
    vgf2p8affineqb zmm25, zmm17, \m0l, 0
    vgf2p8affineqb zmm26, zmm18, \m1l, 0
    vgf2p8affineqb zmm27, zmm19, \m2l, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vgf2p8affineqb zmm28, zmm20, \m3l, 0
    vgf2p8affineqb zmm26, zmm21, \m4l, 0
    vgf2p8affineqb zmm27, zmm22, \m5l, 0
    vpternlogq zmm28, zmm26, zmm27, 0x96
    vgf2p8affineqb zmm26, zmm23, \m6l, 0
    vpternlogq zmm25, zmm28, zmm26, 0x96
    vpermb zmm25, zmm16, zmm25
    vpxorq zmm25, zmm25, qword ptr [rcx]{{1to8}}
    vmovdqa64 [r8], zmm25
    vgf2p8affineqb zmm25, zmm17, \m0h, 0
    vgf2p8affineqb zmm26, zmm18, \m1h, 0
    vgf2p8affineqb zmm27, zmm19, \m2h, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vgf2p8affineqb zmm28, zmm20, \m3h, 0
    vgf2p8affineqb zmm26, zmm21, \m4h, 0
    vgf2p8affineqb zmm27, zmm22, \m5h, 0
    vpternlogq zmm28, zmm26, zmm27, 0x96
    vgf2p8affineqb zmm26, zmm23, \m6h, 0
    vpternlogq zmm25, zmm28, zmm26, 0x96
    vpermb zmm25, zmm16, zmm25
    vpxorq zmm25, zmm25, qword ptr [rcx + 8]{{1to8}}
    vmovdqa64 [r9], zmm25
    add rdi, 56
    add rcx, 16
    add r8, 64
    add r9, 64
    ret
.endm

.p2align 4
.Lr2f_b_n0_x4:
    r2f_b_n0_step 0, 0
    r2f_b_n0_step 16, 64
    add rcx, 32
    add r8, 128
    add r9, 128
.Lr2f_b_n0_x2:
    r2f_b_n0_step 0, 0
    r2f_b_n0_step 16, 64
    add rcx, 32
    add r8, 128
    add r9, 128
    ret

.p2align 4
.Lr2f_b_n8_x3:
    r2f_b_n8_body
.Lr2f_b_n8_x2:
    r2f_b_n8_body
.Lr2f_b_n8:
    r2f_b_n8_body
    ret

    r2f_b_n1_fn 0, zmm0, zmm8
    r2f_b_n1_fn 7, zmm7, zmm15
    r2f_b_n2_fn 0, zmm0, zmm1, zmm8, zmm9
    r2f_b_n2_fn 6, zmm6, zmm7, zmm14, zmm15
    r2f_b_n3_fn 0, zmm0, zmm1, zmm2, zmm8, zmm9, zmm10
    r2f_b_n3_fn 5, zmm5, zmm6, zmm7, zmm13, zmm14, zmm15
    r2f_b_n4_fn 0, zmm0, zmm1, zmm2, zmm3, zmm8, zmm9, zmm10, zmm11
    r2f_b_n4_fn 4, zmm4, zmm5, zmm6, zmm7, zmm12, zmm13, zmm14, zmm15
    r2f_b_n5_fn 0, zmm0, zmm1, zmm2, zmm3, zmm4, zmm8, zmm9, zmm10, zmm11, zmm12
    r2f_b_n5_fn 3, zmm3, zmm4, zmm5, zmm6, zmm7, zmm11, zmm12, zmm13, zmm14, zmm15
    r2f_b_n6_fn 0, zmm0, zmm1, zmm2, zmm3, zmm4, zmm5, zmm8, zmm9, zmm10, zmm11, zmm12, zmm13
    r2f_b_n6_fn 2, zmm2, zmm3, zmm4, zmm5, zmm6, zmm7, zmm10, zmm11, zmm12, zmm13, zmm14, zmm15
    r2f_b_n7_fn 0, zmm0, zmm1, zmm2, zmm3, zmm4, zmm5, zmm6, zmm8, zmm9, zmm10, zmm11, zmm12, zmm13, zmm14
    r2f_b_n7_fn 1, zmm1, zmm2, zmm3, zmm4, zmm5, zmm6, zmm7, zmm9, zmm10, zmm11, zmm12, zmm13, zmm14, zmm15

// ---- Interleaved mm = lo ^ hi accumulation helpers ----
// .Lr2mm_h0_a, .Lr2mm_h0_b, .Lr2mm_h1_a preserve zmm0..zmm16 and rdi,rcx,r8,r9,r10,r11.
// cur (R10): ra_lo@0, ra_hi@1024, rb_lo@2048, rb_hi@3072.
.p2align 4
.Lr2mm_h0_a:
    // m=1 -> save into cur.lo, acc h0[0]
    vmovdqa64 zmm17, [r10 + 64]
    vmovdqa64 zmm18, [r10 + 2112]
    vmovdqa64 zmm19, [r10 + 576]
    vmovdqa64 zmm20, [r10 + 2624]
    vpxorq zmm17, zmm17, [r10 + 1088]
    vpxorq zmm18, zmm18, [r10 + 3136]
    vpxorq zmm19, zmm19, [r10 + 1600]
    vpxorq zmm20, zmm20, [r10 + 3648]
    vmovdqa64 [r10 + 64], zmm17
    vmovdqa64 [r10 + 2112], zmm18
    vmovdqa64 [r10 + 576], zmm19
    vmovdqa64 [r10 + 2624], zmm20
    r2f_clmul_dual r11, 0, zmm17, zmm18, zmm19, zmm20
    // m=0 -> save into cur.lo, xor with m=1 -> acc h0[1]
    vmovdqa64 zmm21, [r10]
    vmovdqa64 zmm22, [r10 + 2048]
    vmovdqa64 zmm23, [r10 + 512]
    vmovdqa64 zmm24, [r10 + 2560]
    vpxorq zmm21, zmm21, [r10 + 1024]
    vpxorq zmm22, zmm22, [r10 + 3072]
    vpxorq zmm23, zmm23, [r10 + 1536]
    vpxorq zmm24, zmm24, [r10 + 3584]
    vmovdqa64 [r10], zmm21
    vmovdqa64 [r10 + 2048], zmm22
    vmovdqa64 [r10 + 512], zmm23
    vmovdqa64 [r10 + 2560], zmm24
    vpxorq zmm17, zmm17, zmm21
    vpxorq zmm18, zmm18, zmm22
    vpxorq zmm19, zmm19, zmm23
    vpxorq zmm20, zmm20, zmm24
    r2f_clmul_dual r11, 128, zmm17, zmm18, zmm19, zmm20
    // m=3 -> save into cur.lo, acc h0[2]
    vmovdqa64 zmm17, [r10 + 192]
    vmovdqa64 zmm18, [r10 + 2240]
    vmovdqa64 zmm19, [r10 + 704]
    vmovdqa64 zmm20, [r10 + 2752]
    vpxorq zmm17, zmm17, [r10 + 1216]
    vpxorq zmm18, zmm18, [r10 + 3264]
    vpxorq zmm19, zmm19, [r10 + 1728]
    vpxorq zmm20, zmm20, [r10 + 3776]
    vmovdqa64 [r10 + 192], zmm17
    vmovdqa64 [r10 + 2240], zmm18
    vmovdqa64 [r10 + 704], zmm19
    vmovdqa64 [r10 + 2752], zmm20
    r2f_clmul_dual r11, 256, zmm17, zmm18, zmm19, zmm20
    // m=2 -> save into cur.lo, xor with m=3 -> acc h0[3]
    vmovdqa64 zmm21, [r10 + 128]
    vmovdqa64 zmm22, [r10 + 2176]
    vmovdqa64 zmm23, [r10 + 640]
    vmovdqa64 zmm24, [r10 + 2688]
    vpxorq zmm21, zmm21, [r10 + 1152]
    vpxorq zmm22, zmm22, [r10 + 3200]
    vpxorq zmm23, zmm23, [r10 + 1664]
    vpxorq zmm24, zmm24, [r10 + 3712]
    vmovdqa64 [r10 + 128], zmm21
    vmovdqa64 [r10 + 2176], zmm22
    vmovdqa64 [r10 + 640], zmm23
    vmovdqa64 [r10 + 2688], zmm24
    vpxorq zmm17, zmm17, zmm21
    vpxorq zmm18, zmm18, zmm22
    vpxorq zmm19, zmm19, zmm23
    vpxorq zmm20, zmm20, zmm24
    r2f_clmul_dual r11, 384, zmm17, zmm18, zmm19, zmm20
    ret

.p2align 4
.Lr2mm_h0_b:
    // Reads saved a0_mm[0..4] from cur.lo -> h0[4], h0[5], h0[6], h0[7]
    vmovdqa64 zmm17, [r10 + 128]
    vmovdqa64 zmm18, [r10 + 2176]
    vmovdqa64 zmm19, [r10 + 640]
    vmovdqa64 zmm20, [r10 + 2688]
    r2f_clmul_dual r11, 512, zmm17, zmm18, zmm19, zmm20
    vpxorq zmm17, zmm17, [r10]
    vpxorq zmm18, zmm18, [r10 + 2048]
    vpxorq zmm19, zmm19, [r10 + 512]
    vpxorq zmm20, zmm20, [r10 + 2560]
    r2f_clmul_dual r11, 640, zmm17, zmm18, zmm19, zmm20
    vmovdqa64 zmm21, [r10 + 64]
    vmovdqa64 zmm22, [r10 + 2112]
    vmovdqa64 zmm23, [r10 + 576]
    vmovdqa64 zmm24, [r10 + 2624]
    vpxorq zmm21, zmm21, [r10 + 192]
    vpxorq zmm22, zmm22, [r10 + 2240]
    vpxorq zmm23, zmm23, [r10 + 704]
    vpxorq zmm24, zmm24, [r10 + 2752]
    r2f_clmul_dual r11, 768, zmm21, zmm22, zmm23, zmm24
    vpxorq zmm17, zmm17, zmm21
    vpxorq zmm18, zmm18, zmm22
    vpxorq zmm19, zmm19, zmm23
    vpxorq zmm20, zmm20, zmm24
    r2f_clmul_dual r11, 896, zmm17, zmm18, zmm19, zmm20
    ret

.p2align 4
.Lr2mm_h1_a:
    // m=5 (h1 idx 1) -> save into cur.lo[5], acc h1[0]
    vmovdqa64 zmm17, [r10 + 320]
    vmovdqa64 zmm18, [r10 + 2368]
    vmovdqa64 zmm19, [r10 + 832]
    vmovdqa64 zmm20, [r10 + 2880]
    vpxorq zmm17, zmm17, [r10 + 1344]
    vpxorq zmm18, zmm18, [r10 + 3392]
    vpxorq zmm19, zmm19, [r10 + 1856]
    vpxorq zmm20, zmm20, [r10 + 3904]
    vmovdqa64 [r10 + 320], zmm17
    vmovdqa64 [r10 + 2368], zmm18
    vmovdqa64 [r10 + 832], zmm19
    vmovdqa64 [r10 + 2880], zmm20
    r2f_clmul_dual r11, 1024, zmm17, zmm18, zmm19, zmm20
    // m=4 (h1 idx 0) -> save into cur.lo[4], acc a4[0], xor with m=5 -> acc h1[1]
    vmovdqa64 zmm21, [r10 + 256]
    vmovdqa64 zmm22, [r10 + 2304]
    vmovdqa64 zmm23, [r10 + 768]
    vmovdqa64 zmm24, [r10 + 2816]
    vpxorq zmm21, zmm21, [r10 + 1280]
    vpxorq zmm22, zmm22, [r10 + 3328]
    vpxorq zmm23, zmm23, [r10 + 1792]
    vpxorq zmm24, zmm24, [r10 + 3840]
    vmovdqa64 [r10 + 256], zmm21
    vmovdqa64 [r10 + 2304], zmm22
    vmovdqa64 [r10 + 768], zmm23
    vmovdqa64 [r10 + 2816], zmm24
    r2f_clmul_dual r11, 2048, zmm21, zmm22, zmm23, zmm24
    vpxorq zmm17, zmm17, zmm21
    vpxorq zmm18, zmm18, zmm22
    vpxorq zmm19, zmm19, zmm23
    vpxorq zmm20, zmm20, zmm24
    r2f_clmul_dual r11, 1152, zmm17, zmm18, zmm19, zmm20
    // m=7 (h1 idx 3) -> save into cur.lo[7], acc h1[2]
    vmovdqa64 zmm17, [r10 + 448]
    vmovdqa64 zmm18, [r10 + 2496]
    vmovdqa64 zmm19, [r10 + 960]
    vmovdqa64 zmm20, [r10 + 3008]
    vpxorq zmm17, zmm17, [r10 + 1472]
    vpxorq zmm18, zmm18, [r10 + 3520]
    vpxorq zmm19, zmm19, [r10 + 1984]
    vpxorq zmm20, zmm20, [r10 + 4032]
    vmovdqa64 [r10 + 448], zmm17
    vmovdqa64 [r10 + 2496], zmm18
    vmovdqa64 [r10 + 960], zmm19
    vmovdqa64 [r10 + 3008], zmm20
    r2f_clmul_dual r11, 1280, zmm17, zmm18, zmm19, zmm20
    // m=6 (h1 idx 2) -> save into cur.lo[6], xor with m=7 -> acc h1[3]
    vmovdqa64 zmm21, [r10 + 384]
    vmovdqa64 zmm22, [r10 + 2432]
    vmovdqa64 zmm23, [r10 + 896]
    vmovdqa64 zmm24, [r10 + 2944]
    vpxorq zmm21, zmm21, [r10 + 1408]
    vpxorq zmm22, zmm22, [r10 + 3456]
    vpxorq zmm23, zmm23, [r10 + 1920]
    vpxorq zmm24, zmm24, [r10 + 3968]
    vmovdqa64 [r10 + 384], zmm21
    vmovdqa64 [r10 + 2432], zmm22
    vmovdqa64 [r10 + 896], zmm23
    vmovdqa64 [r10 + 2944], zmm24
    vpxorq zmm17, zmm17, zmm21
    vpxorq zmm18, zmm18, zmm22
    vpxorq zmm19, zmm19, zmm23
    vpxorq zmm20, zmm20, zmm24
    r2f_clmul_dual r11, 1408, zmm17, zmm18, zmm19, zmm20
    ret

.p2align 4
.Lr2mm_h1_b_acc4:
    // Tail-jumped after B(w+1) completes: zmm0..15 FREE!
    // Load a1_mm[2], a1_mm[0], a1_mm[1], a1_mm[3] ONCE and reuse directly for acc4!
    vmovdqa64 zmm0, [r10 + 384]
    vmovdqa64 zmm1, [r10 + 2432]
    vmovdqa64 zmm2, [r10 + 896]
    vmovdqa64 zmm3, [r10 + 2944]
    r2f_clmul_dual r11, 1536, zmm0, zmm1, zmm2, zmm3

    vmovdqa64 zmm4, [r10 + 256]
    vmovdqa64 zmm5, [r10 + 2304]
    vmovdqa64 zmm6, [r10 + 768]
    vmovdqa64 zmm7, [r10 + 2816]
    vpxorq zmm8, zmm4, zmm0
    vpxorq zmm9, zmm5, zmm1
    vpxorq zmm10, zmm6, zmm2
    vpxorq zmm11, zmm7, zmm3
    r2f_clmul_dual r11, 1664, zmm8, zmm9, zmm10, zmm11

    vmovdqa64 zmm12, [r10 + 320]
    vmovdqa64 zmm13, [r10 + 2368]
    vmovdqa64 zmm14, [r10 + 832]
    vmovdqa64 zmm15, [r10 + 2880]
    vmovdqa64 zmm17, [r10 + 448]
    vmovdqa64 zmm18, [r10 + 2496]
    vmovdqa64 zmm19, [r10 + 960]
    vmovdqa64 zmm20, [r10 + 3008]
    vpxorq zmm21, zmm12, zmm17
    vpxorq zmm22, zmm13, zmm18
    vpxorq zmm23, zmm14, zmm19
    vpxorq zmm24, zmm15, zmm20
    r2f_clmul_dual r11, 1792, zmm21, zmm22, zmm23, zmm24

    vpxorq zmm8, zmm8, zmm21
    vpxorq zmm9, zmm9, zmm22
    vpxorq zmm10, zmm10, zmm23
    vpxorq zmm11, zmm11, zmm24
    r2f_clmul_dual r11, 1920, zmm8, zmm9, zmm10, zmm11

    // Now reuse zmm4..7 (a1[0]), zmm12..15 (a1[1]), zmm0..3 (a1[2]), zmm17..20 (a1[3]) for acc4[1..9]!
    // q0 in zmm4..7 -> a4[1]
    vpxorq zmm4, zmm4, [r10]
    vpxorq zmm5, zmm5, [r10 + 2048]
    vpxorq zmm6, zmm6, [r10 + 512]
    vpxorq zmm7, zmm7, [r10 + 2560]
    r2f_clmul_dual r11, 2176, zmm4, zmm5, zmm6, zmm7

    // q1 in zmm12..15 -> a4[2]
    vpxorq zmm12, zmm12, [r10 + 64]
    vpxorq zmm13, zmm13, [r10 + 2112]
    vpxorq zmm14, zmm14, [r10 + 576]
    vpxorq zmm15, zmm15, [r10 + 2624]
    r2f_clmul_dual r11, 2304, zmm12, zmm13, zmm14, zmm15

    // q2 in zmm0..3 -> a4[4]
    vpxorq zmm0, zmm0, [r10 + 128]
    vpxorq zmm1, zmm1, [r10 + 2176]
    vpxorq zmm2, zmm2, [r10 + 640]
    vpxorq zmm3, zmm3, [r10 + 2688]
    r2f_clmul_dual r11, 2560, zmm0, zmm1, zmm2, zmm3

    // q3 in zmm17..20 -> a4[5]
    vpxorq zmm17, zmm17, [r10 + 192]
    vpxorq zmm18, zmm18, [r10 + 2240]
    vpxorq zmm19, zmm19, [r10 + 704]
    vpxorq zmm20, zmm20, [r10 + 2752]
    r2f_clmul_dual r11, 2688, zmm17, zmm18, zmm19, zmm20

    // ea..ed = q0 ^ q1 in zmm8..11 -> a4[3]
    vpxorq zmm8, zmm4, zmm12
    vpxorq zmm9, zmm5, zmm13
    vpxorq zmm10, zmm6, zmm14
    vpxorq zmm11, zmm7, zmm15
    r2f_clmul_dual r11, 2432, zmm8, zmm9, zmm10, zmm11

    // fa..fd = q2 ^ q3 in zmm21..24 -> a4[6]
    vpxorq zmm21, zmm0, zmm17
    vpxorq zmm22, zmm1, zmm18
    vpxorq zmm23, zmm2, zmm19
    vpxorq zmm24, zmm3, zmm20
    r2f_clmul_dual r11, 2816, zmm21, zmm22, zmm23, zmm24

    // q0 ^ q2 in zmm4..7 -> a4[7]
    vpxorq zmm4, zmm4, zmm0
    vpxorq zmm5, zmm5, zmm1
    vpxorq zmm6, zmm6, zmm2
    vpxorq zmm7, zmm7, zmm3
    r2f_clmul_dual r11, 2944, zmm4, zmm5, zmm6, zmm7

    // q1 ^ q3 in zmm12..15 -> a4[8]
    vpxorq zmm12, zmm12, zmm17
    vpxorq zmm13, zmm13, zmm18
    vpxorq zmm14, zmm14, zmm19
    vpxorq zmm15, zmm15, zmm20
    r2f_clmul_dual r11, 3072, zmm12, zmm13, zmm14, zmm15

    // ea ^ fa in zmm8..11 -> a4[9]
    vpxorq zmm8, zmm8, zmm21
    vpxorq zmm9, zmm9, zmm22
    vpxorq zmm10, zmm10, zmm23
    vpxorq zmm11, zmm11, zmm24
    r2f_clmul_dual r11, 3200, zmm8, zmm9, zmm10, zmm11
    ret

// ---- 14 interleaved 2-window B-pair dispatch bodies (w = 2..29) ----
.Lr2bp_p0: call .Lr2f_b_n0_x2; call .Lr2f_b_n8_x2; call .Lr2mm_h0_a; call .Lr2f_b_n8; call .Lr2f_b_n1_j7; call .Lr2f_b_n8_x2; call .Lr2mm_h0_b; call .Lr2f_b_n7_j0; call .Lr2f_b_n2_j6; call .Lr2f_b_n8_x2; call .Lr2mm_h1_a; call .Lr2f_b_n6_j0; call .Lr2f_b_n3_j5; call .Lr2f_b_n8_x2; jmp .Lr2mm_h1_b_acc4
.Lr2bp_p1: call .Lr2f_b_n6_j0; call .Lr2f_b_n3_j5; call .Lr2f_b_n8_x2; call .Lr2mm_h0_a; call .Lr2f_b_n5_j0; call .Lr2f_b_n4_j4; call .Lr2f_b_n8_x2; call .Lr2mm_h0_b; call .Lr2f_b_n4_j0; call .Lr2f_b_n5_j3; call .Lr2f_b_n8_x2; call .Lr2mm_h1_a; call .Lr2f_b_n3_j0; call .Lr2f_b_n6_j2; call .Lr2f_b_n8_x2; jmp .Lr2mm_h1_b_acc4
.Lr2bp_p2: call .Lr2f_b_n3_j0; call .Lr2f_b_n6_j2; call .Lr2f_b_n8_x2; call .Lr2mm_h0_a; call .Lr2f_b_n2_j0; call .Lr2f_b_n7_j1; call .Lr2f_b_n8_x2; call .Lr2mm_h0_b; call .Lr2f_b_n1_j0; call .Lr2f_b_n8_x3; call .Lr2mm_h1_a; call .Lr2f_b_n1_j7; call .Lr2f_b_n8_x3; jmp .Lr2mm_h1_b_acc4
.Lr2bp_p3: call .Lr2f_b_n1_j7; call .Lr2f_b_n8_x2; call .Lr2f_b_n7_j0; call .Lr2mm_h0_a; call .Lr2f_b_n2_j6; call .Lr2f_b_n8_x2; call .Lr2f_b_n6_j0; call .Lr2mm_h0_b; call .Lr2f_b_n3_j5; call .Lr2f_b_n8_x2; call .Lr2f_b_n5_j0; call .Lr2mm_h1_a; call .Lr2f_b_n4_j4; call .Lr2f_b_n8_x2; call .Lr2f_b_n5_j0; jmp .Lr2mm_h1_b_acc4
.Lr2bp_p4: call .Lr2f_b_n4_j4; call .Lr2f_b_n8_x2; call .Lr2f_b_n4_j0; call .Lr2mm_h0_a; call .Lr2f_b_n5_j3; call .Lr2f_b_n8_x2; call .Lr2f_b_n3_j0; call .Lr2mm_h0_b; call .Lr2f_b_n6_j2; call .Lr2f_b_n8_x2; call .Lr2f_b_n2_j0; call .Lr2mm_h1_a; call .Lr2f_b_n7_j1; call .Lr2f_b_n8_x2; call .Lr2f_b_n2_j0; jmp .Lr2mm_h1_b_acc4
.Lr2bp_p5: call .Lr2f_b_n7_j1; call .Lr2f_b_n8_x2; call .Lr2f_b_n1_j0; call .Lr2mm_h0_a; call .Lr2f_b_n8_x3; call .Lr2f_b_n1_j7; call .Lr2mm_h0_b; call .Lr2f_b_n8_x2; call .Lr2f_b_n7_j0; call .Lr2f_b_n2_j6; call .Lr2mm_h1_a; call .Lr2f_b_n8_x2; call .Lr2f_b_n7_j0; call .Lr2f_b_n2_j6; jmp .Lr2mm_h1_b_acc4
.Lr2bp_p6: call .Lr2f_b_n8_x2; call .Lr2f_b_n6_j0; call .Lr2f_b_n3_j5; call .Lr2mm_h0_a; call .Lr2f_b_n8_x2; call .Lr2f_b_n5_j0; call .Lr2f_b_n4_j4; call .Lr2mm_h0_b; call .Lr2f_b_n8_x2; call .Lr2f_b_n4_j0; call .Lr2f_b_n5_j3; call .Lr2mm_h1_a; call .Lr2f_b_n8_x2; call .Lr2f_b_n4_j0; call .Lr2f_b_n5_j3; jmp .Lr2mm_h1_b_acc4
.Lr2bp_p7: call .Lr2f_b_n8_x2; call .Lr2f_b_n3_j0; call .Lr2f_b_n6_j2; call .Lr2mm_h0_a; call .Lr2f_b_n8_x2; call .Lr2f_b_n2_j0; call .Lr2f_b_n7_j1; call .Lr2mm_h0_b; call .Lr2f_b_n8_x2; call .Lr2f_b_n1_j0; call .Lr2f_b_n8; call .Lr2mm_h1_a; call .Lr2f_b_n8_x2; call .Lr2f_b_n1_j0; call .Lr2f_b_n8; jmp .Lr2mm_h1_b_acc4
.Lr2bp_p8: call .Lr2f_b_n8_x2; call .Lr2f_b_n1_j7; call .Lr2f_b_n8; call .Lr2mm_h0_a; call .Lr2f_b_n8; call .Lr2f_b_n7_j0; call .Lr2f_b_n2_j6; call .Lr2f_b_n8; call .Lr2mm_h0_b; call .Lr2f_b_n8; call .Lr2f_b_n6_j0; call .Lr2f_b_n3_j5; call .Lr2f_b_n8; call .Lr2mm_h1_a; call .Lr2f_b_n8; call .Lr2f_b_n6_j0; call .Lr2f_b_n3_j5; call .Lr2f_b_n8; jmp .Lr2mm_h1_b_acc4
.Lr2bp_p9: call .Lr2f_b_n8; call .Lr2f_b_n5_j0; call .Lr2f_b_n4_j4; call .Lr2f_b_n8; call .Lr2mm_h0_a; call .Lr2f_b_n8; call .Lr2f_b_n4_j0; call .Lr2f_b_n5_j3; call .Lr2f_b_n8; call .Lr2mm_h0_b; call .Lr2f_b_n8; call .Lr2f_b_n3_j0; call .Lr2f_b_n6_j2; call .Lr2f_b_n8; call .Lr2mm_h1_a; call .Lr2f_b_n8; call .Lr2f_b_n3_j0; call .Lr2f_b_n6_j2; call .Lr2f_b_n8; jmp .Lr2mm_h1_b_acc4
.Lr2bp_p10: call .Lr2f_b_n8; call .Lr2f_b_n2_j0; call .Lr2f_b_n7_j1; call .Lr2f_b_n8; call .Lr2mm_h0_a; call .Lr2f_b_n8; call .Lr2f_b_n1_j0; call .Lr2f_b_n8_x2; call .Lr2mm_h0_b; call .Lr2f_b_n8; call .Lr2f_b_n1_j7; call .Lr2f_b_n8_x2; call .Lr2mm_h1_a; call .Lr2f_b_n8; call .Lr2f_b_n1_j7; call .Lr2f_b_n8_x2; jmp .Lr2mm_h1_b_acc4
.Lr2bp_p11: call .Lr2f_b_n7_j0; call .Lr2f_b_n2_j6; call .Lr2f_b_n8_x2; call .Lr2mm_h0_a; call .Lr2f_b_n6_j0; call .Lr2f_b_n3_j5; call .Lr2f_b_n8_x2; call .Lr2mm_h0_b; call .Lr2f_b_n5_j0; call .Lr2f_b_n4_j4; call .Lr2f_b_n8_x2; call .Lr2mm_h1_a; call .Lr2f_b_n5_j0; call .Lr2f_b_n4_j4; call .Lr2f_b_n8_x2; jmp .Lr2mm_h1_b_acc4
.Lr2bp_p12: call .Lr2f_b_n4_j0; call .Lr2f_b_n5_j3; call .Lr2f_b_n8_x2; call .Lr2mm_h0_a; call .Lr2f_b_n3_j0; call .Lr2f_b_n6_j2; call .Lr2f_b_n8_x2; call .Lr2mm_h0_b; call .Lr2f_b_n2_j0; call .Lr2f_b_n7_j1; call .Lr2f_b_n8_x2; call .Lr2mm_h1_a; call .Lr2f_b_n2_j0; call .Lr2f_b_n7_j1; call .Lr2f_b_n8_x2; jmp .Lr2mm_h1_b_acc4
.Lr2bp_p13: call .Lr2f_b_n1_j0; call .Lr2f_b_n8_x3; call .Lr2mm_h0_a; call .Lr2f_b_n1_j7; call .Lr2f_b_n8_x2; call .Lr2f_b_n7_j0; call .Lr2mm_h0_b; call .Lr2f_b_n2_j6; call .Lr2f_b_n8_x2; call .Lr2f_b_n7_j0; call .Lr2mm_h1_a; call .Lr2f_b_n0_x4; jmp .Lr2mm_h1_b_acc4

.size flock_r2_fused_b2_and_mm, .-flock_r2_fused_b2_and_mm
.purgem r2f_clmul_dual
.purgem r2f_a_group
.purgem r2f_b_n0_step
.purgem r2f_b_n8_body
.purgem r2f_b_n1_fn
.purgem r2f_b_n2_fn
.purgem r2f_b_n3_fn
.purgem r2f_b_n4_fn
.purgem r2f_b_n5_fn
.purgem r2f_b_n6_fn
.purgem r2f_b_n7_fn

.section .rodata
.p2align 2
.Ljtab_r2_bpair:
    .long .Lr2bp_p0 - .Ljtab_r2_bpair, .Lr2bp_p1 - .Ljtab_r2_bpair, .Lr2bp_p2 - .Ljtab_r2_bpair, .Lr2bp_p3 - .Ljtab_r2_bpair
    .long .Lr2bp_p4 - .Ljtab_r2_bpair, .Lr2bp_p5 - .Ljtab_r2_bpair, .Lr2bp_p6 - .Ljtab_r2_bpair, .Lr2bp_p7 - .Ljtab_r2_bpair
    .long .Lr2bp_p8 - .Ljtab_r2_bpair, .Lr2bp_p9 - .Ljtab_r2_bpair, .Lr2bp_p10 - .Ljtab_r2_bpair, .Lr2bp_p11 - .Ljtab_r2_bpair
    .long .Lr2bp_p12 - .Ljtab_r2_bpair, .Lr2bp_p13 - .Ljtab_r2_bpair
.text
