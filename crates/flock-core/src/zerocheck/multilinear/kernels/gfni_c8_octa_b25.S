// SPDX-License-Identifier: Apache-2.0 OR MIT
// Composed 8-row GFNI fold of one stored B window of the octa-major stream
// with rho3 baked into CFoldMats8 (8 KiB) and OctaBC8Kappa (128 B/window).
//
// Inputs:
//   RDI = tightly packed live qwords of window w (n qwords at [rdi + 8*s])
//   RSI = CFoldMats8.0 (8192 B: lo at +0..4095, hi at +4096..8191)
//   RDX = n u16 matrix byte offsets (64 * q in 0..4032)
//   RCX = 2 x 64 bytes of plane constants (rho3-folded known-ones: [lo, hi])
//   R9D = n (number of live qwords, >= 10: 25, 41, 48, 49, or 50)
// Returns:
//   ZMM8 = lanes 0..3 (rho3-folded), ZMM9 = lanes 4..7 (rho3-folded)
// Clobbers: flags, RAX, R8, R9, R10, R11, ZMM0..9.
// Preserves RDI, RSI, RDX, RCX, RBX, RBP, R12..15, ZMM10..31.
// Called ONLY by the matching inline-asm wrapper, never through the C ABI.
// No vzeroupper: upper lanes of ZMM10..31 belong to the caller.

.text
.p2align 6
.globl flock_gfni_c8_octa_b25_register_result
.hidden flock_gfni_c8_octa_b25_register_result
.type flock_gfni_c8_octa_b25_register_result,@function
flock_gfni_c8_octa_b25_register_result:
    vmovdqu64 zmm8, [rcx]
    vmovdqu64 zmm9, [rcx + 64]
    mov r10, rdi
    mov r11, rdx

.macro flock_c8_b_pair off_s
    movzx eax, word ptr [r11 + 2*\off_s]
    movzx r8d, word ptr [r11 + 2*\off_s + 2]
    vpbroadcastq zmm4, [r10 + 8*\off_s]
    vpbroadcastq zmm5, [r10 + 8*\off_s + 8]
    vgf2p8affineqb zmm0, zmm4, [rsi + rax], 0
    vgf2p8affineqb zmm1, zmm4, [rsi + rax + 4096], 0
    vgf2p8affineqb zmm2, zmm5, [rsi + r8], 0
    vgf2p8affineqb zmm3, zmm5, [rsi + r8 + 4096], 0
    vpternlogq zmm8, zmm0, zmm2, 0x96
    vpternlogq zmm9, zmm1, zmm3, 0x96
.endm

.p2align 5
.Lc8_b_loop10:
    flock_c8_b_pair 0
    flock_c8_b_pair 2
    flock_c8_b_pair 4
    flock_c8_b_pair 6
    flock_c8_b_pair 8
    add r10, 80
    add r11, 20
    sub r9d, 10
    cmp r9d, 10
    jae .Lc8_b_loop10

    cmp r9d, 2
    jb .Lc8_b_odd
.p2align 4
.Lc8_b_loop2:
    flock_c8_b_pair 0
    add r10, 16
    add r11, 4
    sub r9d, 2
    cmp r9d, 2
    jae .Lc8_b_loop2

.Lc8_b_odd:
    test r9d, 1
    jz .Lc8_b_done
    movzx eax, word ptr [r11]
    vpbroadcastq zmm4, [r10]
    vgf2p8affineqb zmm0, zmm4, [rsi + rax], 0
    vgf2p8affineqb zmm1, zmm4, [rsi + rax + 4096], 0
    vpxorq zmm8, zmm8, zmm0
    vpxorq zmm9, zmm9, zmm1

.Lc8_b_done:
    vmovdqa64 zmm0, [rip + .Lflock_c8_octa_b25_out_lo]
    vmovdqa64 zmm1, [rip + .Lflock_c8_octa_b25_out_hi]
    vpermi2b zmm0, zmm8, zmm9
    vpermi2b zmm1, zmm8, zmm9
    vmovdqa64 zmm8, zmm0
    vmovdqa64 zmm9, zmm1
    ret
.size flock_gfni_c8_octa_b25_register_result, .-flock_gfni_c8_octa_b25_register_result
.purgem flock_c8_b_pair

// Composed 8-row GFNI fold of TWO consecutive stored B windows (w0, w0+1) of
// the octa-major stream, sharing CFoldMats8 (8 KiB) across all common live
// qwords (~91.2% of slots) with zero movzx per qword and zero indexed AVX-512 loads.
//
// Inputs:
//   RDI = win0 (packed live qwords of w0)
//   RSI = CFoldMats8.0 (8192 B: lo at +0..4095, hi at +4096..8191)
//   RDX = &OCTA_B_PAIR_PLAN[(w0 - 2) / 2] (3 phases of [q0:u8, d0:u8, d1:u8, n:u8], n==0 ends phase)
//   RCX = &OctaBC8Kappa.0[w0 - 2] (4 x 64 B: w0_lo, w0_hi, w1_lo, w1_hi)
//   R9  = win1 (packed live qwords of w0+1)
// Returns:
//   ZMM8  = w0 lanes 0..3, ZMM9  = w0 lanes 4..7,
//   ZMM10 = w1 lanes 0..3, ZMM11 = w1 lanes 4..7.
// Clobbers: flags, RAX, RCX, RDX, R8, R10, R11, ZMM0..11.
// Preserves: RDI, RSI, R9, RBX, RBP, R12..15, ZMM12..31. No vzeroupper.
.macro flock_c8_b_both2 off_d, off_m
    vpbroadcastq zmm4, [r10 + \off_d]
    vpbroadcastq zmm5, [r8 + \off_d]
    vmovdqu64 zmm6, [rdx + \off_m]
    vmovdqu64 zmm7, [rdx + 4096 + \off_m]
    vgf2p8affineqb zmm0, zmm4, zmm6, 0
    vgf2p8affineqb zmm1, zmm4, zmm7, 0
    vgf2p8affineqb zmm2, zmm5, zmm6, 0
    vgf2p8affineqb zmm3, zmm5, zmm7, 0
    vpbroadcastq zmm4, [r10 + \off_d + 8]
    vpbroadcastq zmm5, [r8 + \off_d + 8]
    vmovdqu64 zmm6, [rdx + \off_m + 64]
    vgf2p8affineqb zmm7, zmm4, zmm6, 0
    vpternlogq zmm8, zmm0, zmm7, 0x96
    vgf2p8affineqb zmm7, zmm5, zmm6, 0
    vpternlogq zmm10, zmm2, zmm7, 0x96
    vmovdqu64 zmm6, [rdx + 4096 + \off_m + 64]
    vgf2p8affineqb zmm7, zmm4, zmm6, 0
    vpternlogq zmm9, zmm1, zmm7, 0x96
    vgf2p8affineqb zmm7, zmm5, zmm6, 0
    vpternlogq zmm11, zmm3, zmm7, 0x96
.endm

.p2align 6
.globl flock_gfni_c8_octa_b_pair2_register_result
.hidden flock_gfni_c8_octa_b_pair2_register_result
.type flock_gfni_c8_octa_b_pair2_register_result,@function
flock_gfni_c8_octa_b_pair2_register_result:
    vmovdqu64 zmm8, [rcx]
    vmovdqu64 zmm9, [rcx + 64]
    vmovdqu64 zmm10, [rcx + 128]
    vmovdqu64 zmm11, [rcx + 192]
    mov r11, rdx

.p2align 4
.Lb_pair_both_run:
    movzx ecx, byte ptr [r11 + 3]
    add r11, 4
    test ecx, ecx
    jz .Lb_pair_w0_run
    movzx eax, byte ptr [r11 - 4]
    shl eax, 6
    lea rdx, [rsi + rax]
    movzx eax, byte ptr [r11 - 3]
    lea r10, [rdi + 8*rax]
    movzx eax, byte ptr [r11 - 2]
    lea r8, [r9 + 8*rax]
    cmp ecx, 4
    jb .Lb_pair_both_rem2
.p2align 4
.Lb_pair_both_loop4:
    flock_c8_b_both2 0, 0
    flock_c8_b_both2 16, 128
    add r10, 32
    add r8, 32
    add rdx, 256
    sub ecx, 4
    cmp ecx, 4
    jae .Lb_pair_both_loop4
.Lb_pair_both_rem2:
    cmp ecx, 2
    jb .Lb_pair_both_rem1
    flock_c8_b_both2 0, 0
    add r10, 16
    add r8, 16
    add rdx, 128
    sub ecx, 2
.Lb_pair_both_rem1:
    test ecx, 1
    jz .Lb_pair_both_run
    vpbroadcastq zmm4, [r10]
    vpbroadcastq zmm5, [r8]
    vmovdqu64 zmm6, [rdx]
    vmovdqu64 zmm7, [rdx + 4096]
    vgf2p8affineqb zmm0, zmm4, zmm6, 0
    vgf2p8affineqb zmm1, zmm4, zmm7, 0
    vgf2p8affineqb zmm2, zmm5, zmm6, 0
    vgf2p8affineqb zmm3, zmm5, zmm7, 0
    vpxorq zmm8, zmm8, zmm0
    vpxorq zmm9, zmm9, zmm1
    vpxorq zmm10, zmm10, zmm2
    vpxorq zmm11, zmm11, zmm3
    jmp .Lb_pair_both_run

.p2align 4
.Lb_pair_w0_run:
    movzx ecx, byte ptr [r11 + 3]
    add r11, 4
    test ecx, ecx
    jz .Lb_pair_w1_run
    movzx eax, byte ptr [r11 - 4]
    shl eax, 6
    lea rdx, [rsi + rax]
    movzx eax, byte ptr [r11 - 3]
    lea r10, [rdi + 8*rax]
    cmp ecx, 2
    jb .Lb_pair_w0_odd
.p2align 4
.Lb_pair_w0_loop2:
    vpbroadcastq zmm4, [r10]
    vpbroadcastq zmm5, [r10 + 8]
    vgf2p8affineqb zmm0, zmm4, [rdx], 0
    vgf2p8affineqb zmm1, zmm4, [rdx + 4096], 0
    vgf2p8affineqb zmm2, zmm5, [rdx + 64], 0
    vgf2p8affineqb zmm3, zmm5, [rdx + 4160], 0
    vpternlogq zmm8, zmm0, zmm2, 0x96
    vpternlogq zmm9, zmm1, zmm3, 0x96
    add r10, 16
    add rdx, 128
    sub ecx, 2
    cmp ecx, 2
    jae .Lb_pair_w0_loop2
.Lb_pair_w0_odd:
    test ecx, 1
    jz .Lb_pair_w0_run
    vpbroadcastq zmm4, [r10]
    vgf2p8affineqb zmm0, zmm4, [rdx], 0
    vgf2p8affineqb zmm1, zmm4, [rdx + 4096], 0
    vpxorq zmm8, zmm8, zmm0
    vpxorq zmm9, zmm9, zmm1
    jmp .Lb_pair_w0_run

.p2align 4
.Lb_pair_w1_run:
    movzx ecx, byte ptr [r11 + 3]
    add r11, 4
    test ecx, ecx
    jz .Lb_pair_fin
    movzx eax, byte ptr [r11 - 4]
    shl eax, 6
    lea rdx, [rsi + rax]
    movzx eax, byte ptr [r11 - 2]
    lea r8, [r9 + 8*rax]
    cmp ecx, 2
    jb .Lb_pair_w1_odd
.p2align 4
.Lb_pair_w1_loop2:
    vpbroadcastq zmm4, [r8]
    vpbroadcastq zmm5, [r8 + 8]
    vgf2p8affineqb zmm0, zmm4, [rdx], 0
    vgf2p8affineqb zmm1, zmm4, [rdx + 4096], 0
    vgf2p8affineqb zmm2, zmm5, [rdx + 64], 0
    vgf2p8affineqb zmm3, zmm5, [rdx + 4160], 0
    vpternlogq zmm10, zmm0, zmm2, 0x96
    vpternlogq zmm11, zmm1, zmm3, 0x96
    add r8, 16
    add rdx, 128
    sub ecx, 2
    cmp ecx, 2
    jae .Lb_pair_w1_loop2
.Lb_pair_w1_odd:
    test ecx, 1
    jz .Lb_pair_w1_run
    vpbroadcastq zmm4, [r8]
    vgf2p8affineqb zmm0, zmm4, [rdx], 0
    vgf2p8affineqb zmm1, zmm4, [rdx + 4096], 0
    vpxorq zmm10, zmm10, zmm0
    vpxorq zmm11, zmm11, zmm1
    jmp .Lb_pair_w1_run

.Lb_pair_fin:
    vmovdqa64 zmm0, [rip + .Lflock_c8_octa_b25_out_lo]
    vmovdqa64 zmm1, [rip + .Lflock_c8_octa_b25_out_hi]
    vmovdqa64 zmm2, zmm0
    vmovdqa64 zmm3, zmm1
    vpermi2b zmm0, zmm8, zmm9
    vpermi2b zmm1, zmm8, zmm9
    vpermi2b zmm2, zmm10, zmm11
    vpermi2b zmm3, zmm10, zmm11
    vmovdqa64 zmm8, zmm0
    vmovdqa64 zmm9, zmm1
    vmovdqa64 zmm10, zmm2
    vmovdqa64 zmm11, zmm3
    ret
.size flock_gfni_c8_octa_b_pair2_register_result, .-flock_gfni_c8_octa_b_pair2_register_result

// Direct jump-table variant of flock_gfni_c8_octa_b_pair2_register_result:
//   - Dispatches pair_idx = (w0 - 2)/2 in 0..13 directly via PC-relative jump table
//   - Zero OCTA_B_PAIR_PLAN table reads (-896 B L1D), zero movzx/shl plan decode
//   - Zero cmp-4/cmp-2/test-1 phase-cascade branches (~250 branches/octa eliminated)
//   - 99.7% vpternlogq pairing (pairs odd both with adjacent odd w0/w1 & q=63)
//
// Inputs:
//   RDI = win0 (packed live qwords of w0)
//   RSI = CFoldMats8.0 (8192 B: lo at +0..4095, hi at +4096..8191)
//   EDX = pair_idx ((w0 - 2) / 2 in 0..13)
//   RCX = &OctaBC8Kappa.0[w0 - 2] (4 x 64 B: w0_lo, w0_hi, w1_lo, w1_hi)
//   R9  = win1 (packed live qwords of w0+1)
// Returns:
//   ZMM8  = w0 lanes 0..3, ZMM9  = w0 lanes 4..7,
//   ZMM10 = w1 lanes 0..3, ZMM11 = w1 lanes 4..7.
// Clobbers: flags, RAX, RCX, RDX, R8, R10, R11, ZMM0..11.
// Preserves: RDI, RSI, R9, RBX, RBP, R12..15, ZMM12..31. No vzeroupper.
.p2align 6
.globl flock_gfni_c8_octa_b_pair2_jt_register_result
.hidden flock_gfni_c8_octa_b_pair2_jt_register_result
.type flock_gfni_c8_octa_b_pair2_jt_register_result,@function
flock_gfni_c8_octa_b_pair2_jt_register_result:
    xor eax, eax
    mov r11, rsi
    jmp flock_gfni_c8_octa_b_pair2_jt_hook
.size flock_gfni_c8_octa_b_pair2_jt_register_result, .-flock_gfni_c8_octa_b_pair2_jt_register_result

// ---- Shared branchless / pure-dec-jnz micro-helpers ----
.p2align 4
.Lbjt_both4:
    flock_c8_b_both2 0, 0
    flock_c8_b_both2 16, 128
    add r10, 32
    add r8, 32
    add rdx, 256
    dec ecx
    jnz .Lbjt_both4
    ret

.p2align 4
.Lbjt_both22:
    mov ecx, 5
.Lbjt_both4_rem2:
    call .Lbjt_both4
.Lbjt_both2:
    flock_c8_b_both2 0, 0
    add r10, 16
    add r8, 16
    add rdx, 128
    ret

// w0 pair at [rdx, rdx+64] / [r10, r10+8] AND w1 pair at [rdx+448, rdx+512] / [r8, r8+8];
// advances rdx += 576 (9 qwords), r10 += 16, r8 += 16.
.p2align 4
.Lbjt_w0_2_w1_2_gap7:
    vpbroadcastq zmm4, [r10]
    vpbroadcastq zmm5, [r10 + 8]
    vgf2p8affineqb zmm0, zmm4, [rdx], 0
    vgf2p8affineqb zmm1, zmm4, [rdx + 4096], 0
    vgf2p8affineqb zmm2, zmm5, [rdx + 64], 0
    vgf2p8affineqb zmm3, zmm5, [rdx + 4160], 0
    vpternlogq zmm8, zmm0, zmm2, 0x96
    vpternlogq zmm9, zmm1, zmm3, 0x96
    vpbroadcastq zmm4, [r8]
    vpbroadcastq zmm5, [r8 + 8]
    vgf2p8affineqb zmm0, zmm4, [rdx + 448], 0
    vgf2p8affineqb zmm1, zmm4, [rdx + 4544], 0
    vgf2p8affineqb zmm2, zmm5, [rdx + 512], 0
    vgf2p8affineqb zmm3, zmm5, [rdx + 4608], 0
    vpternlogq zmm10, zmm0, zmm2, 0x96
    vpternlogq zmm11, zmm1, zmm3, 0x96
    add rdx, 576
    add r10, 16
    add r8, 16
    ret

// Paired tail: both at (q, d0, d1), w0 at (q+1, d0+1), w1 at (q+8, d1+1).
// Advances rdx += 576 (q+9), r10 += 16 (d0+2), r8 += 16 (d1+2).
.p2align 4
.Lbjt_tail_b1_w01_w11:
    vpbroadcastq zmm4, [r10]
    vpbroadcastq zmm5, [r8]
    vmovdqu64 zmm6, [rdx]
    vmovdqu64 zmm7, [rdx + 4096]
    vgf2p8affineqb zmm0, zmm4, zmm6, 0
    vgf2p8affineqb zmm1, zmm4, zmm7, 0
    vgf2p8affineqb zmm2, zmm5, zmm6, 0
    vgf2p8affineqb zmm3, zmm5, zmm7, 0
    vpbroadcastq zmm4, [r10 + 8]
    vpbroadcastq zmm5, [r8 + 8]
    vgf2p8affineqb zmm6, zmm4, [rdx + 64], 0
    vpternlogq zmm8, zmm0, zmm6, 0x96
    vgf2p8affineqb zmm6, zmm4, [rdx + 4160], 0
    vpternlogq zmm9, zmm1, zmm6, 0x96
    vgf2p8affineqb zmm6, zmm5, [rdx + 512], 0
    vpternlogq zmm10, zmm2, zmm6, 0x96
    vgf2p8affineqb zmm6, zmm5, [rdx + 4608], 0
    vpternlogq zmm11, zmm3, zmm6, 0x96
    add rdx, 576
    add r10, 16
    add r8, 16
    ret

// Paired odd both at (rdx, r10, r8) + odd both at (q=63, d0=49, d1=49).
// Advances rdx += 64, r10 += 8, r8 += 8.
.p2align 4
.Lbjt_both1_plus_q63:
    vpbroadcastq zmm4, [r10]
    vpbroadcastq zmm5, [r8]
    vmovdqu64 zmm6, [rdx]
    vmovdqu64 zmm7, [rdx + 4096]
    vgf2p8affineqb zmm0, zmm4, zmm6, 0
    vgf2p8affineqb zmm1, zmm4, zmm7, 0
    vgf2p8affineqb zmm2, zmm5, zmm6, 0
    vgf2p8affineqb zmm3, zmm5, zmm7, 0
    vpbroadcastq zmm4, [rdi + 392]
    vpbroadcastq zmm5, [r9 + 392]
    vmovdqu64 zmm6, [rsi + 4032]
    vgf2p8affineqb zmm7, zmm4, zmm6, 0
    vpternlogq zmm8, zmm0, zmm7, 0x96
    vgf2p8affineqb zmm7, zmm5, zmm6, 0
    vpternlogq zmm10, zmm2, zmm7, 0x96
    vmovdqu64 zmm6, [rsi + 8128]
    vgf2p8affineqb zmm7, zmm4, zmm6, 0
    vpternlogq zmm9, zmm1, zmm7, 0x96
    vgf2p8affineqb zmm7, zmm5, zmm6, 0
    vpternlogq zmm11, zmm3, zmm7, 0x96
    add rdx, 64
    add r10, 8
    add r8, 8
    ret

// Paired odd both at (rdx, r10, r8) + odd w0 at (rdx+64, r10+8).
.p2align 4
.Lbjt_b1_w01:
    vpbroadcastq zmm4, [r10]
    vpbroadcastq zmm5, [r8]
    vmovdqu64 zmm6, [rdx]
    vmovdqu64 zmm7, [rdx + 4096]
    vgf2p8affineqb zmm0, zmm4, zmm6, 0
    vgf2p8affineqb zmm1, zmm4, zmm7, 0
    vgf2p8affineqb zmm2, zmm5, zmm6, 0
    vgf2p8affineqb zmm3, zmm5, zmm7, 0
    vpxorq zmm10, zmm10, zmm2
    vpxorq zmm11, zmm11, zmm3
    vpbroadcastq zmm4, [r10 + 8]
    vgf2p8affineqb zmm6, zmm4, [rdx + 64], 0
    vpternlogq zmm8, zmm0, zmm6, 0x96
    vgf2p8affineqb zmm6, zmm4, [rdx + 4160], 0
    vpternlogq zmm9, zmm1, zmm6, 0x96
    ret

// Loop of ecx pairs of w1 at (rdx, r8). Advances rdx += 128*ecx, r8 += 16*ecx.
.p2align 4
.Lbjt_w1_loop2:
    vpbroadcastq zmm4, [r8]
    vpbroadcastq zmm5, [r8 + 8]
    vgf2p8affineqb zmm0, zmm4, [rdx], 0
    vgf2p8affineqb zmm1, zmm4, [rdx + 4096], 0
    vgf2p8affineqb zmm2, zmm5, [rdx + 64], 0
    vgf2p8affineqb zmm3, zmm5, [rdx + 4160], 0
    vpternlogq zmm10, zmm0, zmm2, 0x96
    vpternlogq zmm11, zmm1, zmm3, 0x96
    add rdx, 128
    add r8, 16
    dec ecx
    jnz .Lbjt_w1_loop2
    ret

// Loop of ecx pairs of w0 at (rdx, r10). Advances rdx += 128*ecx, r10 += 16*ecx.
.p2align 4
.Lbjt_w0_loop2:
    vpbroadcastq zmm4, [r10]
    vpbroadcastq zmm5, [r10 + 8]
    vgf2p8affineqb zmm0, zmm4, [rdx], 0
    vgf2p8affineqb zmm1, zmm4, [rdx + 4096], 0
    vgf2p8affineqb zmm2, zmm5, [rdx + 64], 0
    vgf2p8affineqb zmm3, zmm5, [rdx + 4160], 0
    vpternlogq zmm8, zmm0, zmm2, 0x96
    vpternlogq zmm9, zmm1, zmm3, 0x96
    add rdx, 128
    add r10, 16
    dec ecx
    jnz .Lbjt_w0_loop2
    ret

// Smoothed-prefetch (4+4+5) + 1/3-hook variant of b_pair2_jt (`R345_B_INTERLEAVE` / `R345v4`):
//   Inputs:
//     RDI = win0, RSI = CFoldMats8.0, EDX = pair_idx (0..13), RCX = kappa, R9 = win1
//     R11 = pf_ptr (next B prefetch base; emits 4 lines at entry, 4 at mid, 5 at fin)
//     RAX = mid_hook (called once at the ~50% GFNI midpoint; may clobber RAX, RCX,
//           RDX, R10, R11, ZMM0..7 and caller-owned ZMM12..31; MUST preserve
//           RBX, RBP, RDI, RSI, R8, R9, R12..15, ZMM8..11)
//   Returns: ZMM8..11 (exact same outputs as flock_gfni_c8_octa_b_pair2_jt_register_result).
//   Preserves: RBX, RBP, R12..15, and any ZMM12..31 untouched by mid_hook.
.p2align 6
.globl flock_gfni_c8_octa_b_pair2_jt_hook
.hidden flock_gfni_c8_octa_b_pair2_jt_hook
.type flock_gfni_c8_octa_b_pair2_jt_hook,@function
flock_gfni_c8_octa_b_pair2_jt_hook:
    prefetcht0 [r11]
    prefetcht0 [r11 + 64]
    prefetcht0 [r11 + 128]
    prefetcht0 [r11 + 192]
    push rax
    vmovdqu64 zmm8, [rcx]
    vmovdqu64 zmm9, [rcx + 64]
    vmovdqu64 zmm10, [rcx + 128]
    vmovdqu64 zmm11, [rcx + 192]
    lea rax, [rip + .Ljtab_c8_b_pair2_h]
    movsxd rdx, dword ptr [rax + 4*rdx]
    add rax, rdx
    jmp rax

.p2align 4
.Lbjt_h0:
    mov rax, [rsp + 8]
    test al, 1
    jz .Lbjt_h0_done
    movsxd rcx, dword ptr [rax - 1]
    test ecx, ecx
    jz .Lbjt_h0_done
    lea rax, [rax + rcx - 1]
    push rdx
    push r10
    push r11
    call rax
    pop r11
    pop r10
    pop rdx
.Lbjt_h0_done:
    ret

.p2align 4
.Lbjt_mid:
    prefetcht0 [r11 + 256]
    prefetcht0 [r11 + 320]
    prefetcht0 [r11 + 384]
    prefetcht0 [r11 + 448]
    mov rax, [rsp + 8]
    test rax, rax
    jz .Lbjt_mid_done
    test al, 1
    jz .Lbjt_mid_call
    movsxd rcx, dword ptr [rax + 3]
    test ecx, ecx
    jz .Lbjt_mid_done
    lea rax, [rax + rcx - 1]
.Lbjt_mid_call:
    push rdx
    push r10
    push r11
    call rax
    pop r11
    pop r10
    pop rdx
.Lbjt_mid_done:
    ret

.p2align 4
.Lbjt_h2:
    mov rax, [rsp + 8]
    test al, 1
    jz .Lbjt_h2_done
    movsxd rcx, dword ptr [rax + 7]
    test ecx, ecx
    jz .Lbjt_h2_done
    lea rax, [rax + rcx - 1]
    push rdx
    push r10
    push r11
    call rax
    pop r11
    pop r10
    pop rdx
.Lbjt_h2_done:
    ret

.p2align 4
.Lbjth_fin:
    prefetcht0 [r11 + 512]
    prefetcht0 [r11 + 576]
    prefetcht0 [r11 + 640]
    prefetcht0 [r11 + 704]
    prefetcht0 [r11 + 768]
    add rsp, 8
    jmp .Lb_pair_fin

.p2align 4
.Lbjth_p0:
    mov rdx, rsi
    mov r8, r9
    mov ecx, 3
    call .Lbjt_w1_loop2
    vpbroadcastq zmm4, [rdi + 320]
    vpbroadcastq zmm5, [r9 + 392]
    vmovdqu64 zmm6, [rsi + 4032]
    vmovdqu64 zmm7, [rsi + 8128]
    vgf2p8affineqb zmm0, zmm4, zmm6, 0
    vgf2p8affineqb zmm1, zmm4, zmm7, 0
    vgf2p8affineqb zmm2, zmm5, zmm6, 0
    vgf2p8affineqb zmm3, zmm5, zmm7, 0
    vpxorq zmm8, zmm8, zmm0
    vpxorq zmm9, zmm9, zmm1
    vpbroadcastq zmm5, [r8]
    vgf2p8affineqb zmm6, zmm5, [rdx], 0
    vpternlogq zmm10, zmm2, zmm6, 0x96
    vgf2p8affineqb zmm6, zmm5, [rdx + 4096], 0
    vpternlogq zmm11, zmm3, zmm6, 0x96
    add rdx, 512
    add r8, 8
    mov ecx, 1
    call .Lbjt_w1_loop2
    mov r10, rdi
    mov ecx, 2
    call .Lbjt_both4
    call .Lbjt_h0
    mov ecx, 3
    call .Lbjt_both4_rem2
    call .Lbjt_mid
    call .Lbjt_w0_2_w1_2_gap7
    mov ecx, 2
    call .Lbjt_both4
    call .Lbjt_h2
    mov ecx, 2
    call .Lbjt_both4
    jmp .Lbjth_fin

.p2align 4
.Lbjth_p1:
    mov rdx, rsi
    mov r10, rdi
    mov r8, r9
    mov ecx, 1
    call .Lbjt_both4
    call .Lbjt_w0_2_w1_2_gap7
    mov ecx, 2
    call .Lbjt_both4
    call .Lbjt_h0
    mov ecx, 3
    call .Lbjt_both4_rem2
    call .Lbjt_mid
    call .Lbjt_w0_2_w1_2_gap7
    mov ecx, 2
    call .Lbjt_both4
    call .Lbjt_h2
    mov ecx, 3
    call .Lbjt_both4
    jmp .Lbjth_fin

.p2align 4
.Lbjth_p2:
    mov rdx, rsi
    mov r10, rdi
    mov r8, r9
    call .Lbjt_both1_plus_q63
    call .Lbjt_w0_2_w1_2_gap7
    mov ecx, 2
    call .Lbjt_both4
    call .Lbjt_h0
    mov ecx, 3
    call .Lbjt_both4_rem2
    call .Lbjt_mid
    call .Lbjt_w0_2_w1_2_gap7
    mov ecx, 2
    call .Lbjt_both4
    call .Lbjt_h2
    mov ecx, 3
    call .Lbjt_both4_rem2
    jmp .Lbjth_fin

.p2align 4
.Lbjth_p3:
    lea rdx, [rsi + 320]
    mov r8, r9
    mov ecx, 1
    call .Lbjt_w1_loop2
    mov r10, rdi
    mov ecx, 3
    call .Lbjt_both4
    call .Lbjt_h0
    mov ecx, 2
    call .Lbjt_both4_rem2
    call .Lbjt_mid
    call .Lbjt_w0_2_w1_2_gap7
    mov ecx, 3
    call .Lbjt_both4
    call .Lbjt_h2
    mov ecx, 2
    call .Lbjt_both4_rem2
    call .Lbjt_b1_w01
    jmp .Lbjth_fin

.p2align 4
.Lbjth_p4:
    lea rdx, [rsi + 128]
    mov r8, r9
    mov ecx, 1
    call .Lbjt_w1_loop2
    mov r10, rdi
    mov ecx, 3
    call .Lbjt_both4
    call .Lbjt_h0
    mov ecx, 2
    call .Lbjt_both4_rem2
    call .Lbjt_mid
    call .Lbjt_w0_2_w1_2_gap7
    mov ecx, 3
    call .Lbjt_both4
    call .Lbjt_h2
    mov ecx, 2
    call .Lbjt_both4_rem2
    call .Lbjt_b1_w01
    jmp .Lbjth_fin

.p2align 4
.Lbjth_p5:
    vpbroadcastq zmm4, [rdi + 384]
    vpbroadcastq zmm5, [r9 + 392]
    vmovdqu64 zmm6, [rsi + 4032]
    vmovdqu64 zmm7, [rsi + 8128]
    vgf2p8affineqb zmm0, zmm4, zmm6, 0
    vgf2p8affineqb zmm1, zmm4, zmm7, 0
    vgf2p8affineqb zmm2, zmm5, zmm6, 0
    vgf2p8affineqb zmm3, zmm5, zmm7, 0
    vpxorq zmm8, zmm8, zmm0
    vpxorq zmm9, zmm9, zmm1
    vpbroadcastq zmm5, [r9]
    vgf2p8affineqb zmm6, zmm5, [rsi], 0
    vpternlogq zmm10, zmm2, zmm6, 0x96
    vgf2p8affineqb zmm6, zmm5, [rsi + 4096], 0
    vpternlogq zmm11, zmm3, zmm6, 0x96
    lea rdx, [rsi + 64]
    mov r10, rdi
    lea r8, [r9 + 8]
    mov ecx, 3
    call .Lbjt_both4
    call .Lbjt_h0
    mov ecx, 2
    call .Lbjt_both4_rem2
    call .Lbjt_mid
    call .Lbjt_w0_2_w1_2_gap7
    mov ecx, 3
    call .Lbjt_both4
    call .Lbjt_h2
    mov ecx, 2
    call .Lbjt_both4_rem2
    call .Lbjt_tail_b1_w01_w11
    jmp .Lbjth_fin

.p2align 4
.Lbjth_p6:
    mov rdx, rsi
    mov r10, rdi
    mov r8, r9
    mov ecx, 3
    call .Lbjt_both4
    call .Lbjt_h0
    mov ecx, 2
    call .Lbjt_both4
    call .Lbjt_w0_2_w1_2_gap7
    call .Lbjt_mid
    mov ecx, 3
    call .Lbjt_both4
    call .Lbjt_h2
    mov ecx, 2
    call .Lbjt_both4_rem2
    call .Lbjt_tail_b1_w01_w11
    mov ecx, 1
    call .Lbjt_both4
    jmp .Lbjth_fin

.p2align 4
.Lbjth_p7:
    mov rdx, rsi
    mov r10, rdi
    mov r8, r9
    mov ecx, 3
    call .Lbjt_both4
    call .Lbjt_h0
    mov ecx, 1
    call .Lbjt_both4
    call .Lbjt_both1_plus_q63
    call .Lbjt_w0_2_w1_2_gap7
    call .Lbjt_mid
    mov ecx, 4
    call .Lbjt_both4
    call .Lbjt_h2
    mov ecx, 1
    call .Lbjt_both4_rem2
    call .Lbjt_tail_b1_w01_w11
    mov ecx, 1
    call .Lbjt_both4_rem2
    jmp .Lbjth_fin

.p2align 4
.Lbjth_p8:
    mov rdx, rsi
    mov r10, rdi
    mov r8, r9
    mov ecx, 3
    call .Lbjt_both4
    call .Lbjt_h0
    call .Lbjt_both2
    call .Lbjt_w0_2_w1_2_gap7
    mov ecx, 2
    call .Lbjt_both4_rem2
    call .Lbjt_mid
    mov ecx, 3
    call .Lbjt_both4
    call .Lbjt_h2
    call .Lbjt_tail_b1_w01_w11
    mov ecx, 2
    call .Lbjt_both4_rem2
    jmp .Lbjth_fin

.p2align 4
.Lbjth_p9:
    mov rdx, rsi
    mov r10, rdi
    mov r8, r9
    mov ecx, 2
    call .Lbjt_both4_rem2
    call .Lbjt_both1_plus_q63
    call .Lbjt_h0
    call .Lbjt_w0_2_w1_2_gap7
    mov ecx, 3
    call .Lbjt_both4
    call .Lbjt_mid
    mov ecx, 2
    call .Lbjt_both4_rem2
    call .Lbjt_tail_b1_w01_w11
    call .Lbjt_h2
    mov ecx, 3
    call .Lbjt_both4
    jmp .Lbjth_fin

.p2align 4
.Lbjth_p10:
    mov rdx, rsi
    mov r10, rdi
    mov r8, r9
    mov ecx, 2
    call .Lbjt_both4
    call .Lbjt_w0_2_w1_2_gap7
    call .Lbjt_h0
    mov ecx, 3
    call .Lbjt_both4_rem2
    call .Lbjt_mid
    mov ecx, 2
    call .Lbjt_both4
    call .Lbjt_tail_b1_w01_w11
    mov ecx, 1
    call .Lbjt_both4
    call .Lbjt_h2
    mov ecx, 3
    call .Lbjt_both4
    jmp .Lbjth_fin

.p2align 4
.Lbjth_p11:
    mov rdx, rsi
    mov r10, rdi
    mov r8, r9
    mov ecx, 1
    call .Lbjt_both4
    call .Lbjt_both1_plus_q63
    call .Lbjt_w0_2_w1_2_gap7
    mov ecx, 1
    call .Lbjt_both4
    call .Lbjt_h0
    mov ecx, 3
    call .Lbjt_both4
    call .Lbjt_mid
    mov ecx, 1
    call .Lbjt_both4_rem2
    call .Lbjt_tail_b1_w01_w11
    mov ecx, 1
    call .Lbjt_both4
    call .Lbjt_h2
    mov ecx, 3
    call .Lbjt_both4_rem2
    jmp .Lbjth_fin

.p2align 4
.Lbjth_p12:
    mov rdx, rsi
    mov r10, rdi
    mov r8, r9
    call .Lbjt_both2
    call .Lbjt_w0_2_w1_2_gap7
    mov ecx, 2
    call .Lbjt_both4
    call .Lbjt_h0
    mov ecx, 3
    call .Lbjt_both4_rem2
    call .Lbjt_mid
    call .Lbjt_tail_b1_w01_w11
    mov ecx, 2
    call .Lbjt_both4
    call .Lbjt_h2
    mov ecx, 3
    call .Lbjt_both4_rem2
    jmp .Lbjth_fin

.p2align 4
.Lbjth_p13:
    vpbroadcastq zmm4, [rdi]
    vgf2p8affineqb zmm0, zmm4, [rsi], 0
    vgf2p8affineqb zmm1, zmm4, [rsi + 4096], 0
    vpxorq zmm8, zmm8, zmm0
    vpxorq zmm9, zmm9, zmm1
    lea rdx, [rsi + 384]
    mov r8, r9
    mov ecx, 1
    call .Lbjt_w1_loop2
    lea r10, [rdi + 8]
    mov ecx, 2
    call .Lbjt_both4
    call .Lbjt_h0
    mov ecx, 3
    call .Lbjt_both4_rem2
    call .Lbjt_mid
    call .Lbjt_b1_w01
    lea rdx, [rsi + 2496]
    lea r10, [rdi + 200]
    mov ecx, 5
    call .Lbjt_w0_loop2
    call .Lbjt_h2
    mov ecx, 7
    call .Lbjt_w0_loop2
    jmp .Lbjth_fin

.size flock_gfni_c8_octa_b_pair2_jt_hook, .-flock_gfni_c8_octa_b_pair2_jt_hook
.purgem flock_c8_b_both2

.p2align 2
.Ljtab_c8_b_pair2_h:
    .long .Lbjth_p0  - .Ljtab_c8_b_pair2_h
    .long .Lbjth_p1  - .Ljtab_c8_b_pair2_h
    .long .Lbjth_p2  - .Ljtab_c8_b_pair2_h
    .long .Lbjth_p3  - .Ljtab_c8_b_pair2_h
    .long .Lbjth_p4  - .Ljtab_c8_b_pair2_h
    .long .Lbjth_p5  - .Ljtab_c8_b_pair2_h
    .long .Lbjth_p6  - .Ljtab_c8_b_pair2_h
    .long .Lbjth_p7  - .Ljtab_c8_b_pair2_h
    .long .Lbjth_p8  - .Ljtab_c8_b_pair2_h
    .long .Lbjth_p9  - .Ljtab_c8_b_pair2_h
    .long .Lbjth_p10 - .Ljtab_c8_b_pair2_h
    .long .Lbjth_p11 - .Ljtab_c8_b_pair2_h
    .long .Lbjth_p12 - .Ljtab_c8_b_pair2_h
    .long .Lbjth_p13 - .Ljtab_c8_b_pair2_h

.section .rodata
.p2align 6
.Lflock_c8_octa_b25_out_lo:
    .byte 0, 8, 16, 24, 32, 40, 48, 56, 64, 72, 80, 88, 96, 104, 112, 120, 1, 9, 17, 25, 33, 41, 49, 57, 65, 73, 81, 89, 97, 105, 113, 121, 2, 10, 18, 26, 34, 42, 50, 58, 66, 74, 82, 90, 98, 106, 114, 122, 3, 11, 19, 27, 35, 43, 51, 59, 67, 75, 83, 91, 99, 107, 115, 123

.p2align 6
.Lflock_c8_octa_b25_out_hi:
    .byte 4, 12, 20, 28, 36, 44, 52, 60, 68, 76, 84, 92, 100, 108, 116, 124, 5, 13, 21, 29, 37, 45, 53, 61, 69, 77, 85, 93, 101, 109, 117, 125, 6, 14, 22, 30, 38, 46, 54, 62, 70, 78, 86, 94, 102, 110, 118, 126, 7, 15, 23, 31, 39, 47, 55, 63, 71, 79, 87, 95, 103, 111, 119, 127
.text
