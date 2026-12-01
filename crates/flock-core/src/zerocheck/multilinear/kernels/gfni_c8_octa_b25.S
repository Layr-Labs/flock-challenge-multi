// SPDX-License-Identifier: Apache-2.0 OR MIT
// Composed 8-row GFNI fold of one stored B window of the octa-major stream
// with rho3 baked into CFoldMats8 (8 KiB) and OctaBC8Kappa (128 B/window).
//
// Inputs:
//   RDI = 400 window bytes (h0 slots 0..24 at [rdi + 8i], h1 slots 0..24 at [rdi + 200 + 8i])
//   RSI = CFoldMats8.0 (8192 B: lo at +0..4095, hi at +4096..8191)
//   RDX = 50 u16 matrix byte offsets (h0 slots in 0..1984, h1 slots in 2048..4032; pad = 0)
//   RCX = 2 x 64 bytes of plane constants (rho3-folded known-ones: [lo, hi])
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
    mov r9d, 5

.macro flock_c8_b25_slot i
    movzx eax, word ptr [r11 + 2*\i]
    movzx r8d, word ptr [r11 + 50 + 2*\i]
    vpbroadcastq zmm4, [r10 + 8*\i]
    vpbroadcastq zmm5, [r10 + 200 + 8*\i]
    vgf2p8affineqb zmm0, zmm4, [rsi + rax], 0
    vgf2p8affineqb zmm1, zmm4, [rsi + rax + 4096], 0
    vgf2p8affineqb zmm2, zmm5, [rsi + r8], 0
    vgf2p8affineqb zmm3, zmm5, [rsi + r8 + 4096], 0
    vpternlogq zmm8, zmm0, zmm2, 0x96
    vpternlogq zmm9, zmm1, zmm3, 0x96
.endm

.p2align 5
.Lc8_b25_loop:
    flock_c8_b25_slot 0
    flock_c8_b25_slot 1
    flock_c8_b25_slot 2
    flock_c8_b25_slot 3
    flock_c8_b25_slot 4
    add r10, 40
    add r11, 10
    dec r9d
    jnz .Lc8_b25_loop

    vmovdqa64 zmm0, [rip + .Lflock_c8_octa_b25_out_lo]
    vmovdqa64 zmm1, [rip + .Lflock_c8_octa_b25_out_hi]
    vpermi2b zmm0, zmm8, zmm9
    vpermi2b zmm1, zmm8, zmm9
    vmovdqa64 zmm8, zmm0
    vmovdqa64 zmm9, zmm1
    ret
.size flock_gfni_c8_octa_b25_register_result, .-flock_gfni_c8_octa_b25_register_result
.purgem flock_c8_b25_slot

.section .rodata
.p2align 6
.Lflock_c8_octa_b25_out_lo:
    .byte 0, 8, 16, 24, 32, 40, 48, 56, 64, 72, 80, 88, 96, 104, 112, 120, 1, 9, 17, 25, 33, 41, 49, 57, 65, 73, 81, 89, 97, 105, 113, 121, 2, 10, 18, 26, 34, 42, 50, 58, 66, 74, 82, 90, 98, 106, 114, 122, 3, 11, 19, 27, 35, 43, 51, 59, 67, 75, 83, 91, 99, 107, 115, 123

.p2align 6
.Lflock_c8_octa_b25_out_hi:
    .byte 4, 12, 20, 28, 36, 44, 52, 60, 68, 76, 84, 92, 100, 108, 116, 124, 5, 13, 21, 29, 37, 45, 53, 61, 69, 77, 85, 93, 101, 109, 117, 125, 6, 14, 22, 30, 38, 46, 54, 62, 70, 78, 86, 94, 102, 110, 118, 126, 7, 15, 23, 31, 39, 47, 55, 63, 71, 79, 87, 95, 103, 111, 119, 127
.text
