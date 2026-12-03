// SPDX-License-Identifier: Apache-2.0 OR MIT
// Zero-spill, leaf, 16-quad block kernel for seed+top fused-2 NT publish
// on the exact aligned, page-blocked, stage-permuted ranked geometry.
//
// Signature (SysV x86-64):
//   rdi = region: *const F128 (64 rows x 64 F128, stage_perm=true, g2_stride=16 -> 0x4000 B)
//   rsi = tw2_block: *const [[[F128; 2]; 3]; 16] (16 quads x 96 B)
//   rdx = dst0: *mut F128 (base + ranked_blocked_row(block * 2^17 + r) * 64, 64B-aligned)
//   rcx = lanes2: usize (low byte 64 or 60; bit 16 = ZT_SKIP, bit 17 = ZT_POISON)
//
// Clobbers only caller-saved GPRs (rax, rdi, rsi, rdx, rcx, r8..r11) and ZMMs.
// Zero callee-saved pushes, zero stack frame, zero spills, one vzeroupper per block.

.text

.macro pub2_step4 disp, outA, outB, outC, outD
    vmovdqu64   zmm6,  [rdi + rax + \disp + 0x8000]
    vmovdqu64   zmm7,  [rdi + rax + \disp + 0xC000]

    // 1. Outer (a, c) with lazy x^64 fold (hi_ac kept in zmm8)
    vpclmulqdq  zmm9,  zmm6, zmm0, 0x00
    vpclmulqdq  zmm10, zmm6, zmm1, 0x01
    vpclmulqdq  zmm8,  zmm6, zmm0, 0x10
    vpclmulqdq  zmm11, zmm6, zmm1, 0x11
    vpternlogq  zmm9,  zmm10, [rdi + rax + \disp + 0x0000], 0x96
    vpxorq      zmm8,  zmm8,  zmm11
    vpxorq      zmm6,  zmm6,  zmm9

    // 2. Outer (b, d) with eager x^64 fold (canonical pb in zmm10, pd in zmm7)
    vpclmulqdq  zmm10, zmm7, zmm0, 0x00
    vpclmulqdq  zmm11, zmm7, zmm1, 0x01
    vpclmulqdq  zmm12, zmm7, zmm0, 0x10
    vpclmulqdq  zmm13, zmm7, zmm1, 0x11
    vpternlogq  zmm10, zmm11, [rdi + rax + \disp + 0x4000], 0x96
    vpxorq      zmm12, zmm12, zmm13
    vpslldq     zmm13, zmm12, 8
    vpclmulqdq  zmm12, zmm12, zmm30, 0x01
    vpternlogq  zmm10, zmm12, zmm13, 0x96
    vpxorq      zmm7,  zmm7,  zmm10

    // 3. Inner (pa=zmm9, pb=zmm10) merging hi_ac=zmm8 -> \outA, \outB
    vpclmulqdq  \outA, zmm10, zmm2, 0x00
    vpclmulqdq  zmm12, zmm10, zmm3, 0x01
    vpclmulqdq  zmm13, zmm10, zmm2, 0x10
    vpclmulqdq  zmm14, zmm10, zmm3, 0x11
    vpternlogq  \outA, zmm12, zmm9, 0x96
    vpternlogq  zmm13, zmm14, zmm8, 0x96
    vpslldq     zmm14, zmm13, 8
    vpclmulqdq  zmm13, zmm13, zmm30, 0x01
    vpternlogq  \outA, zmm13, zmm14, 0x96
    vpxorq      \outB, zmm10, \outA

    // 4. Inner (pc=zmm6, pd=zmm7) merging hi_ac=zmm8 -> \outC, \outD
    vpclmulqdq  \outC, zmm7,  zmm4, 0x00
    vpclmulqdq  zmm12, zmm7,  zmm5, 0x01
    vpclmulqdq  zmm13, zmm7,  zmm4, 0x10
    vpclmulqdq  zmm14, zmm7,  zmm5, 0x11
    vpternlogq  \outC, zmm12, zmm6, 0x96
    vpternlogq  zmm13, zmm14, zmm8, 0x96
    vpslldq     zmm14, zmm13, 8
    vpclmulqdq  zmm13, zmm13, zmm30, 0x01
    vpternlogq  \outC, zmm13, zmm14, 0x96
    vpxorq      \outD, zmm7,  \outC
.endm

.p2align 6
.globl flock_seed_top_publish2_block_aligned
.hidden flock_seed_top_publish2_block_aligned
.type flock_seed_top_publish2_block_aligned,@function
flock_seed_top_publish2_block_aligned:
    mov     eax, 0x87
    vmovq   xmm30, rax
    vshufi32x4 zmm30, zmm30, zmm30, 0
    movzx   r9d, cl
    and     r9d, -8
    shl     r9d, 4
    mov     r10, 0x80000
    mov     r11, 0x1E80000
    xor     r8d, r8d

.p2align 5
.Lpub2_quad_loop:
    vbroadcasti32x4 zmm0, [rsi + 0x00]
    vbroadcasti32x4 zmm1, [rsi + 0x10]
    vbroadcasti32x4 zmm2, [rsi + 0x20]
    vbroadcasti32x4 zmm3, [rsi + 0x30]
    vbroadcasti32x4 zmm4, [rsi + 0x40]
    vbroadcasti32x4 zmm5, [rsi + 0x50]

    prefetcht0 [rdi + 0x0000]
    prefetcht0 [rdi + 0x4000]
    prefetcht0 [rdi + 0x8000]
    prefetcht0 [rdi + 0xC000]
    prefetcht0 [rdi + 0x0040]
    prefetcht0 [rdi + 0x4040]
    prefetcht0 [rdi + 0x8040]
    prefetcht0 [rdi + 0xC040]
    xor     eax, eax

.p2align 5
.Lpub2_lane8_loop:
    cmp     rax, 768
    ja      .Lpub2_no_pf
    prefetcht0 [rdi + rax + 0x0080]
    prefetcht0 [rdi + rax + 0x4080]
    prefetcht0 [rdi + rax + 0x8080]
    prefetcht0 [rdi + rax + 0xC080]
    prefetcht0 [rdi + rax + 0x00C0]
    prefetcht0 [rdi + rax + 0x40C0]
    prefetcht0 [rdi + rax + 0x80C0]
    prefetcht0 [rdi + rax + 0xC0C0]
.Lpub2_no_pf:
    pub2_step4 0x00, zmm20, zmm21, zmm22, zmm23
    pub2_step4 0x40, zmm24, zmm25, zmm26, zmm27

    vmovntdq [rdx + rax + 0x00000], zmm20
    vmovntdq [rdx + rax + 0x00040], zmm24
    vmovntdq [rdx + rax + 0x20000], zmm21
    vmovntdq [rdx + rax + 0x20040], zmm25
    vmovntdq [rdx + rax + 0x40000], zmm22
    vmovntdq [rdx + rax + 0x40040], zmm26
    vmovntdq [rdx + rax + 0x60000], zmm23
    vmovntdq [rdx + rax + 0x60040], zmm27

    add     rax, 128
    cmp     rax, r9
    jb      .Lpub2_lane8_loop

    cmp     rax, 1024
    je      .Lpub2_next_quad

    // lanes == 60: 4-lane tail at offset 896 (0x380)
    pub2_step4 0x00, zmm20, zmm21, zmm22, zmm23
    vmovntdq [rdx + rax + 0x00000], zmm20
    vmovntdq [rdx + rax + 0x20000], zmm21
    vmovntdq [rdx + rax + 0x40000], zmm22
    vmovntdq [rdx + rax + 0x60000], zmm23

    test    ecx, 0x10000
    jnz     .Lpub2_check_poison
    vpxord  zmm20, zmm20, zmm20
    vmovntdq [rdx + 0x003C0], zmm20
    vmovntdq [rdx + 0x203C0], zmm20
    vmovntdq [rdx + 0x403C0], zmm20
    vmovntdq [rdx + 0x603C0], zmm20
    jmp     .Lpub2_next_quad

.Lpub2_check_poison:
    test    ecx, 0x20000
    jz      .Lpub2_next_quad
    vpternlogd zmm20, zmm20, zmm20, 0xFF
    vmovntdq [rdx + 0x003C0], zmm20
    vmovntdq [rdx + 0x203C0], zmm20
    vmovntdq [rdx + 0x403C0], zmm20
    vmovntdq [rdx + 0x603C0], zmm20

.Lpub2_next_quad:
    add     rdi, 0x400
    add     rsi, 96
    mov     eax, r8d
    and     eax, 3
    cmp     eax, 3
    mov     rax, r10
    cmove   rax, r11
    add     rdx, rax
    inc     r8d
    cmp     r8d, 16
    jb      .Lpub2_quad_loop

    vzeroupper
    ret
.size flock_seed_top_publish2_block_aligned, .-flock_seed_top_publish2_block_aligned

// Slice O31c (`FLOCK_NO_O31C_PUB2_BLOCK_P5SCHED=1`): 2x-interleaved Golden Cove
// zero-P5-leak schedule + 2x4 spread prefetches behind demand loads
// (`48.09 -> 44.09` compute cyc -8.32%, `4 -> 0` RS Port-5 leaks, 0 spills).
// Parameterized for both page-blocked (`natural=0`, row stride 0x20000) and
// production natural row order (`natural=1`, row stride 0x200000, continuous
// cross-quad prefetching across all 16 quads).
.macro pub2_p5sched_body pfx, natural, s1, s2, s3
    mov     eax, 0x87
    vmovq   xmm6, rax
    vshufi32x4 zmm6, zmm6, zmm6, 0
    movzx   r9d, cl
    and     r9d, -8
    shl     r9d, 4
.if \natural == 0
    mov     r10, 0x80000
    mov     r11, 0x1E80000
.endif
    xor     r8d, r8d

.if \natural == 1
    prefetcht0 [rdi + 0x0000]
    prefetcht0 [rdi + 0x4000]
    prefetcht0 [rdi + 0x8000]
    prefetcht0 [rdi + 0xC000]
    prefetcht0 [rdi + 0x0040]
    prefetcht0 [rdi + 0x4040]
    prefetcht0 [rdi + 0x8040]
    prefetcht0 [rdi + 0xC040]
.endif

.p2align 5
.L\pfx\()_quad_loop:
    vbroadcasti32x4 zmm0, [rsi + 0x00]
    vbroadcasti32x4 zmm1, [rsi + 0x10]
    vbroadcasti32x4 zmm2, [rsi + 0x20]
    vbroadcasti32x4 zmm3, [rsi + 0x30]
    vbroadcasti32x4 zmm4, [rsi + 0x40]
    vbroadcasti32x4 zmm5, [rsi + 0x50]

.if \natural == 0
    prefetcht0 [rdi + 0x0000]
    prefetcht0 [rdi + 0x4000]
    prefetcht0 [rdi + 0x8000]
    prefetcht0 [rdi + 0xC000]
    prefetcht0 [rdi + 0x0040]
    prefetcht0 [rdi + 0x4040]
    prefetcht0 [rdi + 0x8040]
    prefetcht0 [rdi + 0xC040]
.endif
    xor     eax, eax

.p2align 5
.L\pfx\()_lane8_loop:
    // Demand loads first (no 8-prefetch burst in front of c0/d0/c1/d1).
    vmovdqu64   zmm9,  [rdi + rax + 0x8000]
    vmovdqu64   zmm10, [rdi + rax + 0xC000]
    vmovdqu64   zmm17, [rdi + rax + 0x8040]
    vmovdqu64   zmm18, [rdi + rax + 0xC040]

    // Layer 0: 2x-interleaved outer CLMULs (disp 0x00 & 0x40) with 2:1 P5/P05 pacing.
    vpclmulqdq  zmm12, zmm9,  zmm0, 0x00
    vpclmulqdq  zmm14, zmm9,  zmm1, 0x01
    vpclmulqdq  zmm11, zmm9,  zmm0, 0x10
    vpclmulqdq  zmm15, zmm9,  zmm1, 0x11
    vpclmulqdq  zmm13, zmm10, zmm0, 0x00
    vpclmulqdq  zmm16, zmm10, zmm1, 0x01
    vpternlogq  zmm12, zmm14, [rdi + rax + 0x0000], 0x96
    vpclmulqdq  zmm7,  zmm10, zmm0, 0x10
    vpclmulqdq  zmm8,  zmm10, zmm1, 0x11
    vpxorq      zmm11, zmm11, zmm15
    cmp         rax, 768
.if \natural == 1
    ja          .L\pfx\()_pf1_hi
.else
    ja          .L\pfx\()_no_pf1
.endif
    prefetcht0  [rdi + rax + 0x0080]
    prefetcht0  [rdi + rax + 0x4080]
    prefetcht0  [rdi + rax + 0x8080]
    prefetcht0  [rdi + rax + 0xC080]
.L\pfx\()_no_pf1:
    vpclmulqdq  zmm28, zmm17, zmm0, 0x00
    vpclmulqdq  zmm14, zmm17, zmm1, 0x01
    vpternlogq  zmm13, zmm16, [rdi + rax + 0x4000], 0x96
    vpclmulqdq  zmm19, zmm17, zmm0, 0x10
    vpclmulqdq  zmm15, zmm17, zmm1, 0x11
    vpxorq      zmm7,  zmm7,  zmm8
    vpclmulqdq  zmm29, zmm18, zmm0, 0x00
    vpclmulqdq  zmm16, zmm18, zmm1, 0x01
    vpxorq      zmm9,  zmm9,  zmm12
    vpslldq     zmm8,  zmm7,  8
    vpclmulqdq  zmm7,  zmm7,  zmm6, 0x01
    vpternlogq  zmm28, zmm14, [rdi + rax + 0x0040], 0x96
    vpclmulqdq  zmm30, zmm18, zmm0, 0x10
    vpclmulqdq  zmm31, zmm18, zmm1, 0x11
    vpxorq      zmm19, zmm19, zmm15
    vpternlogq  zmm13, zmm7,  zmm8, 0x96
    vpternlogq  zmm29, zmm16, [rdi + rax + 0x4040], 0x96
    vpxorq      zmm30, zmm30, zmm31
    vpxorq      zmm10, zmm10, zmm13
    vpslldq     zmm31, zmm30, 8
    vpclmulqdq  zmm30, zmm30, zmm6, 0x01
    vpxorq      zmm17, zmm17, zmm28
    cmp         rax, 768
.if \natural == 1
    ja          .L\pfx\()_pf2_hi
.else
    ja          .L\pfx\()_no_pf2
.endif
    prefetcht0  [rdi + rax + 0x00C0]
    prefetcht0  [rdi + rax + 0x40C0]
    prefetcht0  [rdi + rax + 0x80C0]
    prefetcht0  [rdi + rax + 0xC0C0]
.L\pfx\()_no_pf2:
    // Layer 1: interleave step 0 (zmm20..23) and step 1 (zmm24..27) butterflies.
    vpclmulqdq  zmm20, zmm13, zmm2, 0x00
    vpclmulqdq  zmm14, zmm13, zmm3, 0x01
    vpternlogq  zmm29, zmm30, zmm31, 0x96
    vpclmulqdq  zmm15, zmm13, zmm2, 0x10
    vpclmulqdq  zmm16, zmm13, zmm3, 0x11
    vpxorq      zmm18, zmm18, zmm29
    vpclmulqdq  zmm22, zmm10, zmm4, 0x00
    vpclmulqdq  zmm7,  zmm10, zmm5, 0x01
    vpternlogq  zmm20, zmm14, zmm12, 0x96
    vpclmulqdq  zmm8,  zmm10, zmm4, 0x10
    vpclmulqdq  zmm30, zmm10, zmm5, 0x11
    vpternlogq  zmm15, zmm16, zmm11, 0x96
    vpclmulqdq  zmm24, zmm29, zmm2, 0x00
    vpclmulqdq  zmm14, zmm29, zmm3, 0x01
    vpternlogq  zmm22, zmm7,  zmm9, 0x96
    vpslldq     zmm16, zmm15, 8
    vpclmulqdq  zmm15, zmm15, zmm6, 0x01
    vpternlogq  zmm8,  zmm30, zmm11, 0x96
    vpclmulqdq  zmm30, zmm29, zmm2, 0x10
    vpclmulqdq  zmm31, zmm29, zmm3, 0x11
    vpternlogq  zmm20, zmm15, zmm16, 0x96
    vpslldq     zmm7,  zmm8,  8
    vpclmulqdq  zmm8,  zmm8,  zmm6, 0x01
    vpxorq      zmm21, zmm13, zmm20
    vpclmulqdq  zmm26, zmm18, zmm4, 0x00
    vpclmulqdq  zmm15, zmm18, zmm5, 0x01
    vpternlogq  zmm24, zmm14, zmm28, 0x96
    vpclmulqdq  zmm16, zmm18, zmm4, 0x10
    vpclmulqdq  zmm14, zmm18, zmm5, 0x11
    vpternlogq  zmm30, zmm31, zmm19, 0x96
    vpternlogq  zmm22, zmm8,  zmm7, 0x96
    vpslldq     zmm31, zmm30, 8
    vpclmulqdq  zmm30, zmm30, zmm6, 0x01
    vpxorq      zmm23, zmm10, zmm22
    vpternlogq  zmm26, zmm15, zmm17, 0x96
    vpternlogq  zmm16, zmm14, zmm19, 0x96
    vpslldq     zmm14, zmm16, 8
    vpclmulqdq  zmm16, zmm16, zmm6, 0x01
    vpternlogq  zmm24, zmm30, zmm31, 0x96
    vpxorq      zmm25, zmm29, zmm24
    vpternlogq  zmm26, zmm16, zmm14, 0x96
    vpxorq      zmm27, zmm18, zmm26

    vmovntdq [rdx + rax + 0x00000], zmm20
    vmovntdq [rdx + rax + 0x00040], zmm24
    vmovntdq [rdx + rax + \s1],     zmm21
    vmovntdq [rdx + rax + \s1 + 0x40], zmm25
    vmovntdq [rdx + rax + \s2],     zmm22
    vmovntdq [rdx + rax + \s2 + 0x40], zmm26
    vmovntdq [rdx + rax + \s3],     zmm23
    vmovntdq [rdx + rax + \s3 + 0x40], zmm27

    add     rax, 128
    cmp     rax, r9
    jb      .L\pfx\()_lane8_loop

    cmp     rax, 1024
    je      .L\pfx\()_next_quad

    // lanes == 60: 4-lane tail at offset 896 (0x380); preserve zmm6 (0x87 poly) via zmm30.
.if \natural == 1
    cmp     r8d, 15
    jae     .L\pfx\()_tail_nopf
    prefetcht0 [rdi + 0x0400]
    prefetcht0 [rdi + 0x4400]
    prefetcht0 [rdi + 0x8400]
    prefetcht0 [rdi + 0xC400]
    prefetcht0 [rdi + 0x0440]
    prefetcht0 [rdi + 0x4440]
    prefetcht0 [rdi + 0x8440]
    prefetcht0 [rdi + 0xC440]
.L\pfx\()_tail_nopf:
.endif
    vmovdqa64 zmm30, zmm6
    pub2_step4 0x00, zmm20, zmm21, zmm22, zmm23
    vmovdqa64 zmm6, zmm30
    vmovntdq [rdx + rax + 0x00000], zmm20
    vmovntdq [rdx + rax + \s1],     zmm21
    vmovntdq [rdx + rax + \s2],     zmm22
    vmovntdq [rdx + rax + \s3],     zmm23

    test    ecx, 0x10000
    jnz     .L\pfx\()_check_poison
    vpxord  zmm20, zmm20, zmm20
    vmovntdq [rdx + 0x003C0],      zmm20
    vmovntdq [rdx + \s1 + 0x3C0],  zmm20
    vmovntdq [rdx + \s2 + 0x3C0],  zmm20
    vmovntdq [rdx + \s3 + 0x3C0],  zmm20
    jmp     .L\pfx\()_next_quad

.L\pfx\()_check_poison:
    test    ecx, 0x20000
    jz      .L\pfx\()_next_quad
    vpternlogd zmm20, zmm20, zmm20, 0xFF
    vmovntdq [rdx + 0x003C0],      zmm20
    vmovntdq [rdx + \s1 + 0x3C0],  zmm20
    vmovntdq [rdx + \s2 + 0x3C0],  zmm20
    vmovntdq [rdx + \s3 + 0x3C0],  zmm20

.L\pfx\()_next_quad:
    add     rdi, 0x400
    add     rsi, 96
.if \natural == 0
    mov     eax, r8d
    and     eax, 3
    cmp     eax, 3
    mov     rax, r10
    cmove   rax, r11
    add     rdx, rax
.else
    add     rdx, 0x800000
.endif
    inc     r8d
    cmp     r8d, 16
    jb      .L\pfx\()_quad_loop

    vzeroupper
    ret

.if \natural == 1
.L\pfx\()_pf1_hi:
    cmp         r8d, 15
    jae         .L\pfx\()_no_pf1
    prefetcht0  [rdi + 0x0400]
    prefetcht0  [rdi + 0x4400]
    prefetcht0  [rdi + 0x8400]
    prefetcht0  [rdi + 0xC400]
    jmp         .L\pfx\()_no_pf1

.L\pfx\()_pf2_hi:
    cmp         r8d, 15
    jae         .L\pfx\()_no_pf2
    prefetcht0  [rdi + 0x0440]
    prefetcht0  [rdi + 0x4440]
    prefetcht0  [rdi + 0x8440]
    prefetcht0  [rdi + 0xC440]
    jmp         .L\pfx\()_no_pf2
.endif
.endm

.p2align 6
.globl flock_seed_top_publish2_block_aligned_p5sched
.hidden flock_seed_top_publish2_block_aligned_p5sched
.type flock_seed_top_publish2_block_aligned_p5sched,@function
flock_seed_top_publish2_block_aligned_p5sched:
    pub2_p5sched_body pub2p5, 0, 0x20000, 0x40000, 0x60000
.size flock_seed_top_publish2_block_aligned_p5sched, .-flock_seed_top_publish2_block_aligned_p5sched

.p2align 6
.globl flock_seed_top_publish2_block_natural_p5sched
.hidden flock_seed_top_publish2_block_natural_p5sched
.type flock_seed_top_publish2_block_natural_p5sched,@function
flock_seed_top_publish2_block_natural_p5sched:
    pub2_p5sched_body pub2nat, 1, 0x200000, 0x400000, 0x600000
.size flock_seed_top_publish2_block_natural_p5sched, .-flock_seed_top_publish2_block_natural_p5sched

.purgem pub2_p5sched_body
.purgem pub2_step4
