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

.purgem pub2_step4
