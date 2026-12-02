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

// Flat-plan variant of flock_gfni_c8_octa_b_pair2_register_result:
//   - Eliminates cmp-4/cmp-2/test-1 cascade inside runs (even pair runs use pure dec/jnz)
//   - Pairs non-adjacent odd `both` qwords into vpternlogq
//   - Eliminates all 57 variable-length solo run headers by flattening w0/w1 into pair streams
//     (and folding any single leftover `both` odd qword into w0+w1 pairs -> 99.6% vpternlogq!).
// Identical ABI & clobbers to flock_gfni_c8_octa_b_pair2_register_result.
.p2align 6
.globl flock_gfni_c8_octa_b_pair2_flat_register_result
.hidden flock_gfni_c8_octa_b_pair2_flat_register_result
.type flock_gfni_c8_octa_b_pair2_flat_register_result,@function
flock_gfni_c8_octa_b_pair2_flat_register_result:
    vmovdqu64 zmm8, [rcx]
    vmovdqu64 zmm9, [rcx + 64]
    vmovdqu64 zmm10, [rcx + 128]
    vmovdqu64 zmm11, [rcx + 192]
    mov r11, rdx

.p2align 4
.Lb_flat_both_run:
    movzx ecx, byte ptr [r11 + 3]
    add r11, 4
    test ecx, ecx
    jz .Lb_flat_both_odd
    movzx eax, byte ptr [r11 - 4]
    shl eax, 6
    lea rdx, [rsi + rax]
    movzx eax, byte ptr [r11 - 3]
    lea r10, [rdi + 8*rax]
    movzx eax, byte ptr [r11 - 2]
    lea r8, [r9 + 8*rax]
.p2align 4
.Lb_flat_both_loop2:
    flock_c8_b_both2 0, 0
    add r10, 16
    add r8, 16
    add rdx, 128
    dec ecx
    jnz .Lb_flat_both_loop2
    jmp .Lb_flat_both_run

.Lb_flat_both_odd:
    movzx ecx, byte ptr [r11 + 3]
    add r11, 4
    test ecx, ecx
    jz .Lb_flat_w0_loop
    movzx eax, byte ptr [r11 - 4]
    shl eax, 6
    lea rdx, [rsi + rax]
    movzx eax, byte ptr [r11 - 3]
    vpbroadcastq zmm4, [rdi + 8*rax]
    movzx eax, byte ptr [r11 - 2]
    vpbroadcastq zmm5, [r9 + 8*rax]
    vmovdqu64 zmm6, [rdx]
    vmovdqu64 zmm7, [rdx + 4096]
    vgf2p8affineqb zmm0, zmm4, zmm6, 0
    vgf2p8affineqb zmm1, zmm4, zmm7, 0
    vgf2p8affineqb zmm2, zmm5, zmm6, 0
    vgf2p8affineqb zmm3, zmm5, zmm7, 0
    movzx eax, byte ptr [r11]
    shl eax, 6
    lea rdx, [rsi + rax]
    movzx eax, byte ptr [r11 + 1]
    vpbroadcastq zmm4, [rdi + 8*rax]
    movzx eax, byte ptr [r11 + 2]
    vpbroadcastq zmm5, [r9 + 8*rax]
    add r11, 4
    vmovdqu64 zmm6, [rdx]
    vgf2p8affineqb zmm7, zmm4, zmm6, 0
    vpternlogq zmm8, zmm0, zmm7, 0x96
    vgf2p8affineqb zmm7, zmm5, zmm6, 0
    vpternlogq zmm10, zmm2, zmm7, 0x96
    vmovdqu64 zmm6, [rdx + 4096]
    vgf2p8affineqb zmm7, zmm4, zmm6, 0
    vpternlogq zmm9, zmm1, zmm7, 0x96
    vgf2p8affineqb zmm7, zmm5, zmm6, 0
    vpternlogq zmm11, zmm3, zmm7, 0x96

.p2align 4
.Lb_flat_w0_loop:
    movzx eax, byte ptr [r11]
    add r11, 4
    cmp eax, 64
    jae .Lb_flat_w1_loop
    movzx ecx, byte ptr [r11 - 3]
    movzx edx, byte ptr [r11 - 2]
    movzx r8d, byte ptr [r11 - 1]
    shl eax, 6
    lea r10, [rsi + rax]
    vpbroadcastq zmm4, [rdi + 8*rcx]
    cmp edx, 64
    jae .Lb_flat_w0_odd
    shl edx, 6
    lea rdx, [rsi + rdx]
    vpbroadcastq zmm5, [rdi + 8*r8]
    vgf2p8affineqb zmm0, zmm4, [r10], 0
    vgf2p8affineqb zmm1, zmm4, [r10 + 4096], 0
    vgf2p8affineqb zmm2, zmm5, [rdx], 0
    vgf2p8affineqb zmm3, zmm5, [rdx + 4096], 0
    vpternlogq zmm8, zmm0, zmm2, 0x96
    vpternlogq zmm9, zmm1, zmm3, 0x96
    jmp .Lb_flat_w0_loop
.Lb_flat_w0_odd:
    vgf2p8affineqb zmm0, zmm4, [r10], 0
    vgf2p8affineqb zmm1, zmm4, [r10 + 4096], 0
    vpxorq zmm8, zmm8, zmm0
    vpxorq zmm9, zmm9, zmm1

.p2align 4
.Lb_flat_w1_loop:
    movzx eax, byte ptr [r11]
    add r11, 4
    cmp eax, 64
    jae .Lb_pair_fin
    movzx ecx, byte ptr [r11 - 3]
    movzx edx, byte ptr [r11 - 2]
    movzx r8d, byte ptr [r11 - 1]
    shl eax, 6
    lea r10, [rsi + rax]
    vpbroadcastq zmm4, [r9 + 8*rcx]
    cmp edx, 64
    jae .Lb_flat_w1_odd
    shl edx, 6
    lea rdx, [rsi + rdx]
    vpbroadcastq zmm5, [r9 + 8*r8]
    vgf2p8affineqb zmm0, zmm4, [r10], 0
    vgf2p8affineqb zmm1, zmm4, [r10 + 4096], 0
    vgf2p8affineqb zmm2, zmm5, [rdx], 0
    vgf2p8affineqb zmm3, zmm5, [rdx + 4096], 0
    vpternlogq zmm10, zmm0, zmm2, 0x96
    vpternlogq zmm11, zmm1, zmm3, 0x96
    jmp .Lb_flat_w1_loop
.Lb_flat_w1_odd:
    vgf2p8affineqb zmm0, zmm4, [r10], 0
    vgf2p8affineqb zmm1, zmm4, [r10 + 4096], 0
    vpxorq zmm10, zmm10, zmm0
    vpxorq zmm11, zmm11, zmm1
    jmp .Lb_pair_fin
.size flock_gfni_c8_octa_b_pair2_flat_register_result, .-flock_gfni_c8_octa_b_pair2_flat_register_result
.purgem flock_c8_b_both2

.section .rodata
.p2align 6
.Lflock_c8_octa_b25_out_lo:
    .byte 0, 8, 16, 24, 32, 40, 48, 56, 64, 72, 80, 88, 96, 104, 112, 120, 1, 9, 17, 25, 33, 41, 49, 57, 65, 73, 81, 89, 97, 105, 113, 121, 2, 10, 18, 26, 34, 42, 50, 58, 66, 74, 82, 90, 98, 106, 114, 122, 3, 11, 19, 27, 35, 43, 51, 59, 67, 75, 83, 91, 99, 107, 115, 123

.p2align 6
.Lflock_c8_octa_b25_out_hi:
    .byte 4, 12, 20, 28, 36, 44, 52, 60, 68, 76, 84, 92, 100, 108, 116, 124, 5, 13, 21, 29, 37, 45, 53, 61, 69, 77, 85, 93, 101, 109, 117, 125, 6, 14, 22, 30, 38, 46, 54, 62, 70, 78, 86, 94, 102, 110, 118, 126, 7, 15, 23, 31, 39, 47, 55, 63, 71, 79, 87, 95, 103, 111, 119, 127
.text
