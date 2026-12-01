// SPDX-License-Identifier: Apache-2.0 OR MIT
// Composed GFNI fold of one stored B window of the octa-major stream
// (crate::zerocheck::octa_layout): each half keeps its 25 live qword slots,
// the structurally all-ones qwords are not stored and enter as constants.
// Inputs: RDI = 400 window bytes (slot i of half h at [rdi + 200h + 8i]),
// RSI = CFoldMats.1, RDX = 50 u16 matrix byte offsets (64 * in-half qword
// index of each slot: half 0's 25, then half 1's 25; a zero-pad slot may
// name any matrix), RCX = 4 x 64 bytes of plane constants (h0 low, h0 high,
// h1 low, h1 high): the fold of the window's all-ones qwords.
// Returns ZMM8..11 exactly as flock_gfni_c4_octa_register_result does for
// the full 512-byte block.
// Clobbers: flags, RAX, R8, ZMM0..11. Preserves every other GPR, ZMM12..31.
// Called ONLY by the matching inline-asm wrapper, never through the C ABI.
// No vzeroupper: the upper lanes of ZMM12..15 belong to the caller.
.text
.p2align 6
.globl flock_gfni_c4_octa_b25_register_result
.hidden flock_gfni_c4_octa_b25_register_result
.type flock_gfni_c4_octa_b25_register_result,@function
flock_gfni_c4_octa_b25_register_result:
    vmovdqu64 zmm8, [rcx]
    vmovdqu64 zmm9, [rcx + 64]
    vmovdqu64 zmm10, [rcx + 128]
    vmovdqu64 zmm11, [rcx + 192]
.macro flock_c4_b25_pair i
    movzx eax, word ptr [rdx + 2*\i]
    movzx r8d, word ptr [rdx + 50 + 2*\i]
    vpbroadcastq zmm4, [rdi + 8*\i]
    vpbroadcastq zmm5, [rdi + 200 + 8*\i]
    vgf2p8affineqb zmm0, zmm4, [rsi + rax], 0
    vgf2p8affineqb zmm1, zmm4, [rsi + rax + 2048], 0
    vgf2p8affineqb zmm2, zmm5, [rsi + r8], 0
    vgf2p8affineqb zmm3, zmm5, [rsi + r8 + 2048], 0
    movzx eax, word ptr [rdx + 2*(\i+1)]
    movzx r8d, word ptr [rdx + 50 + 2*(\i+1)]
    vpbroadcastq zmm4, [rdi + 8*(\i+1)]
    vpbroadcastq zmm5, [rdi + 200 + 8*(\i+1)]
    vgf2p8affineqb zmm6, zmm4, [rsi + rax], 0
    vpternlogq zmm8, zmm0, zmm6, 0x96
    vgf2p8affineqb zmm6, zmm4, [rsi + rax + 2048], 0
    vpternlogq zmm9, zmm1, zmm6, 0x96
    vgf2p8affineqb zmm6, zmm5, [rsi + r8], 0
    vpternlogq zmm10, zmm2, zmm6, 0x96
    vgf2p8affineqb zmm6, zmm5, [rsi + r8 + 2048], 0
    vpternlogq zmm11, zmm3, zmm6, 0x96
.endm
    flock_c4_b25_pair 0
    flock_c4_b25_pair 2
    flock_c4_b25_pair 4
    flock_c4_b25_pair 6
    flock_c4_b25_pair 8
    flock_c4_b25_pair 10
    flock_c4_b25_pair 12
    flock_c4_b25_pair 14
    flock_c4_b25_pair 16
    flock_c4_b25_pair 18
    flock_c4_b25_pair 20
    flock_c4_b25_pair 22
    // Slot 24 of both halves.
    movzx eax, word ptr [rdx + 48]
    movzx r8d, word ptr [rdx + 98]
    vpbroadcastq zmm4, [rdi + 192]
    vpbroadcastq zmm5, [rdi + 392]
    vgf2p8affineqb zmm0, zmm4, [rsi + rax], 0
    vgf2p8affineqb zmm1, zmm4, [rsi + rax + 2048], 0
    vgf2p8affineqb zmm2, zmm5, [rsi + r8], 0
    vgf2p8affineqb zmm3, zmm5, [rsi + r8 + 2048], 0
    vpxorq zmm8, zmm8, zmm0
    vpxorq zmm9, zmm9, zmm1
    vpxorq zmm10, zmm10, zmm2
    vpxorq zmm11, zmm11, zmm3

    // Planes (lane k, byte c) -> one F128 per compression.
    vmovdqa64 zmm0, [rip + .Lflock_c4_octa_b25_out_lo]
    vmovdqa64 zmm1, [rip + .Lflock_c4_octa_b25_out_hi]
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
.size flock_gfni_c4_octa_b25_register_result, .-flock_gfni_c4_octa_b25_register_result
.purgem flock_c4_b25_pair
.section .rodata

.p2align 6
.Lflock_c4_octa_b25_out_lo:
    .byte 0, 8, 16, 24, 32, 40, 48, 56, 64, 72, 80, 88, 96, 104, 112, 120, 1, 9, 17, 25, 33, 41, 49, 57, 65, 73, 81, 89, 97, 105, 113, 121, 2, 10, 18, 26, 34, 42, 50, 58, 66, 74, 82, 90, 98, 106, 114, 122, 3, 11, 19, 27, 35, 43, 51, 59, 67, 75, 83, 91, 99, 107, 115, 123

.p2align 6
.Lflock_c4_octa_b25_out_hi:
    .byte 4, 12, 20, 28, 36, 44, 52, 60, 68, 76, 84, 92, 100, 108, 116, 124, 5, 13, 21, 29, 37, 45, 53, 61, 69, 77, 85, 93, 101, 109, 117, 125, 6, 14, 22, 30, 38, 46, 54, 62, 70, 78, 86, 94, 102, 110, 118, 126, 7, 15, 23, 31, 39, 47, 55, 63, 71, 79, 87, 95, 103, 111, 119, 127
.text
