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
    // Single-source byte permute per plane, then a qword interleave (see
    // the table): four one-uop shuffles instead of two three-uop permutes.
    vmovdqa64 zmm0, [rip + .Lflock_c8_octa_b25_out_bt]
    vpermb zmm1, zmm0, zmm8
    vpermb zmm2, zmm0, zmm9
    vpunpcklqdq zmm8, zmm1, zmm2
    vpunpckhqdq zmm9, zmm1, zmm2
    ret
.size flock_gfni_c8_octa_b25_register_result, .-flock_gfni_c8_octa_b25_register_result
.purgem flock_c8_b_pair

.section .rodata
.p2align 6
.Lflock_c8_octa_b25_out_lo:
    .byte 0, 8, 16, 24, 32, 40, 48, 56, 64, 72, 80, 88, 96, 104, 112, 120, 1, 9, 17, 25, 33, 41, 49, 57, 65, 73, 81, 89, 97, 105, 113, 121, 2, 10, 18, 26, 34, 42, 50, 58, 66, 74, 82, 90, 98, 106, 114, 122, 3, 11, 19, 27, 35, 43, 51, 59, 67, 75, 83, 91, 99, 107, 115, 123

.p2align 6
.Lflock_c8_octa_b25_out_hi:
    .byte 4, 12, 20, 28, 36, 44, 52, 60, 68, 76, 84, 92, 100, 108, 116, 124, 5, 13, 21, 29, 37, 45, 53, 61, 69, 77, 85, 93, 101, 109, 117, 125, 6, 14, 22, 30, 38, 46, 54, 62, 70, 78, 86, 94, 102, 110, 118, 126, 7, 15, 23, 31, 39, 47, 55, 63, 71, 79, 87, 95, 103, 111, 119, 127

.p2align 6
.Lflock_c8_octa_b25_out_bt:
    .byte 0, 8, 16, 24, 32, 40, 48, 56, 4, 12, 20, 28, 36, 44, 52, 60, 1, 9, 17, 25, 33, 41, 49, 57, 5, 13, 21, 29, 37, 45, 53, 61, 2, 10, 18, 26, 34, 42, 50, 58, 6, 14, 22, 30, 38, 46, 54, 62, 3, 11, 19, 27, 35, 43, 51, 59, 7, 15, 23, 31, 39, 47, 55, 63
.text
