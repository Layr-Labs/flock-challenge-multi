// SPDX-License-Identifier: Apache-2.0 OR MIT
// Composed 8-row GFNI fold of octa-major window blocks with rho3 baked into
// CFoldMats8 (8 KiB), eliminating 100% of fold_r3! and halving vpermi2b.
//
// CFoldMats8 layout (8192 B, 64B-aligned):
//   [rsi + 64*q]        = lo planes (bytes 0..7)  for qword q in 0..64
//   [rsi + 4096 + 64*q] = hi planes (bytes 8..15) for qword q in 0..64
// where q = 0..31 uses c_a*(1 + rho3) (half 0) and q = 32..63 uses c_a*rho3 (half 1).
//
// flock_gfni_c8_octa_pair2_register_result:
//   Inputs:  RDI = 2 consecutive 512-byte octa blocks (1024 B), RSI = CFoldMats8.0.
//   Returns: ZMM8  = block 0 lanes 0..3 (rho3-folded)
//            ZMM9  = block 0 lanes 4..7 (rho3-folded)
//            ZMM10 = block 1 lanes 0..3 (rho3-folded)
//            ZMM11 = block 1 lanes 4..7 (rho3-folded)
//   Clobbers: flags, RAX, RCX, RDX, ZMM0..11. Preserves RDI, RSI, RBX, RBP, R8..15, ZMM12..31.
//
// flock_gfni_c8_octa_single_register_result:
//   Inputs:  RDI = 1 512-byte octa block, RSI = CFoldMats8.0.
//   Returns: ZMM8  = block lanes 0..3 (rho3-folded)
//            ZMM9  = block lanes 4..7 (rho3-folded)
//   Clobbers: flags, RAX, RCX, RDX, ZMM0..9. Preserves RDI, RSI, RBX, RBP, R8..15, ZMM10..31.
//
// Called ONLY by the matching inline-asm wrappers, never through the C ABI.
// No vzeroupper: upper lanes of ZMM12..31 belong to the caller.

.text
.p2align 6
.globl flock_gfni_c8_octa_pair2_register_result
.hidden flock_gfni_c8_octa_pair2_register_result
.type flock_gfni_c8_octa_pair2_register_result,@function
flock_gfni_c8_octa_pair2_register_result:
    mov rax, rdi
    mov rdx, rsi
    mov ecx, 16
    vpxord zmm8, zmm8, zmm8
    vpxord zmm9, zmm9, zmm9
    vpxord zmm10, zmm10, zmm10
    vpxord zmm11, zmm11, zmm11

.macro flock_c8_octa_pair2 off_d, off_m
    vpbroadcastq zmm4, [rax + \off_d]
    vpbroadcastq zmm5, [rax + 512 + \off_d]
    vmovdqu64 zmm6, [rdx + \off_m]
    vmovdqu64 zmm7, [rdx + 4096 + \off_m]
    vgf2p8affineqb zmm0, zmm4, zmm6, 0
    vgf2p8affineqb zmm1, zmm4, zmm7, 0
    vgf2p8affineqb zmm2, zmm5, zmm6, 0
    vgf2p8affineqb zmm3, zmm5, zmm7, 0
    vpbroadcastq zmm4, [rax + \off_d + 8]
    vpbroadcastq zmm5, [rax + 512 + \off_d + 8]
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

.p2align 5
.Lc8_octa_pair2_loop:
    flock_c8_octa_pair2 0, 0
    flock_c8_octa_pair2 16, 128
    add rax, 32
    add rdx, 256
    dec ecx
    jnz .Lc8_octa_pair2_loop

    vmovdqa64 zmm4, [rip + .Lflock_c8_octa_bt]
    vpermb zmm0, zmm4, zmm8
    vpermb zmm1, zmm4, zmm9
    vpermb zmm2, zmm4, zmm10
    vpermb zmm3, zmm4, zmm11
    vpunpcklqdq zmm8, zmm0, zmm1
    vpunpckhqdq zmm9, zmm0, zmm1
    vpunpcklqdq zmm10, zmm2, zmm3
    vpunpckhqdq zmm11, zmm2, zmm3
    ret
.size flock_gfni_c8_octa_pair2_register_result, .-flock_gfni_c8_octa_pair2_register_result
.purgem flock_c8_octa_pair2

.p2align 6
.globl flock_gfni_c8_octa_g0_register_result
.hidden flock_gfni_c8_octa_g0_register_result
.type flock_gfni_c8_octa_g0_register_result,@function
flock_gfni_c8_octa_g0_register_result:
    mov ecx, 2
    jmp .Lc8_octa_single_common
.size flock_gfni_c8_octa_g0_register_result, .-flock_gfni_c8_octa_g0_register_result

.p2align 6
.globl flock_gfni_c8_octa_single_register_result
.hidden flock_gfni_c8_octa_single_register_result
.type flock_gfni_c8_octa_single_register_result,@function
flock_gfni_c8_octa_single_register_result:
    mov ecx, 16
.Lc8_octa_single_common:
    mov rax, rdi
    mov rdx, rsi
    vpxord zmm8, zmm8, zmm8
    vpxord zmm9, zmm9, zmm9

.macro flock_c8_octa_single_pair off_d, off_m
    vpbroadcastq zmm4, [rax + \off_d]
    vpbroadcastq zmm5, [rax + \off_d + 8]
    vgf2p8affineqb zmm0, zmm4, [rdx + \off_m], 0
    vgf2p8affineqb zmm1, zmm4, [rdx + 4096 + \off_m], 0
    vgf2p8affineqb zmm2, zmm5, [rdx + \off_m + 64], 0
    vgf2p8affineqb zmm3, zmm5, [rdx + 4096 + \off_m + 64], 0
    vpternlogq zmm8, zmm0, zmm2, 0x96
    vpternlogq zmm9, zmm1, zmm3, 0x96
.endm

.p2align 5
.Lc8_octa_single_loop:
    flock_c8_octa_single_pair 0, 0
    flock_c8_octa_single_pair 16, 128
    add rax, 32
    add rdx, 256
    dec ecx
    jnz .Lc8_octa_single_loop

    vmovdqa64 zmm4, [rip + .Lflock_c8_octa_bt]
    vpermb zmm0, zmm4, zmm8
    vpermb zmm1, zmm4, zmm9
    vpunpcklqdq zmm8, zmm0, zmm1
    vpunpckhqdq zmm9, zmm0, zmm1
    ret
.size flock_gfni_c8_octa_single_register_result, .-flock_gfni_c8_octa_single_register_result
.purgem flock_c8_octa_single_pair

// flock_gfni_c8_octa_quad4_register_result:
//   Inputs:  RDI = 4 consecutive 512-byte octa blocks (2048 B), RSI = CFoldMats8.0.
//   Returns: ZMM8..ZMM15 = blocks 0..3 [lanes 0..3, lanes 4..7] (rho3-folded).
//   Clobbers: flags, RAX, RCX, RDX, ZMM0..23. Preserves RDI, RSI, RBX, RBP, R8..15, ZMM24..31.
.p2align 6
.globl flock_gfni_c8_octa_quad4_register_result
.hidden flock_gfni_c8_octa_quad4_register_result
.type flock_gfni_c8_octa_quad4_register_result,@function
flock_gfni_c8_octa_quad4_register_result:
    mov rax, rdi
    mov rdx, rsi
    mov ecx, 32
    vpxord zmm8, zmm8, zmm8
    vpxord zmm9, zmm9, zmm9
    vpxord zmm10, zmm10, zmm10
    vpxord zmm11, zmm11, zmm11
    vpxord zmm12, zmm12, zmm12
    vpxord zmm13, zmm13, zmm13
    vpxord zmm14, zmm14, zmm14
    vpxord zmm15, zmm15, zmm15

.p2align 5
.Lc8_octa_quad4_loop:
    vpbroadcastq zmm0, [rax]
    vpbroadcastq zmm1, [rax + 512]
    vpbroadcastq zmm2, [rax + 1024]
    vpbroadcastq zmm3, [rax + 1536]
    vmovdqu64 zmm6, [rdx]
    vmovdqu64 zmm7, [rdx + 4096]
    vgf2p8affineqb zmm16, zmm0, zmm6, 0
    vgf2p8affineqb zmm17, zmm0, zmm7, 0
    vgf2p8affineqb zmm18, zmm1, zmm6, 0
    vgf2p8affineqb zmm19, zmm1, zmm7, 0
    vgf2p8affineqb zmm20, zmm2, zmm6, 0
    vgf2p8affineqb zmm21, zmm2, zmm7, 0
    vgf2p8affineqb zmm22, zmm3, zmm6, 0
    vgf2p8affineqb zmm23, zmm3, zmm7, 0

    vpbroadcastq zmm0, [rax + 8]
    vpbroadcastq zmm1, [rax + 520]
    vpbroadcastq zmm2, [rax + 1032]
    vpbroadcastq zmm3, [rax + 1544]
    vmovdqu64 zmm6, [rdx + 64]
    vgf2p8affineqb zmm4, zmm0, zmm6, 0
    vpternlogq zmm8, zmm16, zmm4, 0x96
    vgf2p8affineqb zmm5, zmm1, zmm6, 0
    vpternlogq zmm10, zmm18, zmm5, 0x96
    vgf2p8affineqb zmm4, zmm2, zmm6, 0
    vpternlogq zmm12, zmm20, zmm4, 0x96
    vgf2p8affineqb zmm5, zmm3, zmm6, 0
    vpternlogq zmm14, zmm22, zmm5, 0x96

    vmovdqu64 zmm7, [rdx + 4160]
    vgf2p8affineqb zmm4, zmm0, zmm7, 0
    vpternlogq zmm9, zmm17, zmm4, 0x96
    vgf2p8affineqb zmm5, zmm1, zmm7, 0
    vpternlogq zmm11, zmm19, zmm5, 0x96
    vgf2p8affineqb zmm4, zmm2, zmm7, 0
    vpternlogq zmm13, zmm21, zmm4, 0x96
    vgf2p8affineqb zmm5, zmm3, zmm7, 0
    vpternlogq zmm15, zmm23, zmm5, 0x96

    add rax, 16
    add rdx, 128
    dec ecx
    jnz .Lc8_octa_quad4_loop

    vmovdqa64 zmm4, [rip + .Lflock_c8_octa_bt]
    vpermb zmm0, zmm4, zmm8
    vpermb zmm1, zmm4, zmm9
    vpermb zmm2, zmm4, zmm10
    vpermb zmm3, zmm4, zmm11
    vpunpcklqdq zmm8, zmm0, zmm1
    vpunpckhqdq zmm9, zmm0, zmm1
    vpunpcklqdq zmm10, zmm2, zmm3
    vpunpckhqdq zmm11, zmm2, zmm3
    vpermb zmm0, zmm4, zmm12
    vpermb zmm1, zmm4, zmm13
    vpermb zmm2, zmm4, zmm14
    vpermb zmm3, zmm4, zmm15
    vpunpcklqdq zmm12, zmm0, zmm1
    vpunpckhqdq zmm13, zmm0, zmm1
    vpunpcklqdq zmm14, zmm2, zmm3
    vpunpckhqdq zmm15, zmm2, zmm3
    ret
.size flock_gfni_c8_octa_quad4_register_result, .-flock_gfni_c8_octa_quad4_register_result

.section .rodata
.p2align 6
.Lflock_c8_octa_bt:
    .byte 0, 8, 16, 24, 32, 40, 48, 56, 4, 12, 20, 28, 36, 44, 52, 60, 1, 9, 17, 25, 33, 41, 49, 57, 5, 13, 21, 29, 37, 45, 53, 61, 2, 10, 18, 26, 34, 42, 50, 58, 6, 14, 22, 30, 38, 46, 54, 62, 3, 11, 19, 27, 35, 43, 51, 59, 7, 15, 23, 31, 39, 47, 55, 63
.text
