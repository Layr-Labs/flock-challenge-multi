// SPDX-License-Identifier: Apache-2.0 OR MIT
// Composed GFNI fold of one octa-major window block, private register ABI.
// The block holds 64 qwords: qword 8*(4h+m)+j = byte j of row-group 4h+m for the
// eight compressions of an octa (byte c of the qword = lane c). That is the
// scratch layout flock_gfni_c4_lm_register_result builds with its gather, with
// the eight units being compressions instead of (line, half) pairs, so the
// broadcasts read the block directly and no gather or scratch is needed.
// Inputs: RDI = 512 block bytes, RSI = CFoldMats.1.
// Returns ZMM8 = h0 lanes 0..3, ZMM9 = h0 lanes 4..7, ZMM10 = h1 lanes 0..3,
// ZMM11 = h1 lanes 4..7 (one F128 per compression).
// Clobbers: flags, ZMM0..11. Preserves every GPR and ZMM12..31.
// Called ONLY by the matching inline-asm wrapper, never through the C ABI.
// No vzeroupper: the upper lanes of ZMM12..15 belong to the caller.
.text
.p2align 6
.globl flock_gfni_c4_octa_register_result
.hidden flock_gfni_c4_octa_register_result
.type flock_gfni_c4_octa_register_result,@function
flock_gfni_c4_octa_register_result:
// Accumulators: ZMM8/9 = low/high planes of h = 0, ZMM10/11 = low/high of h = 1.
.macro flock_c4_octa_pair j
    vpbroadcastq zmm4, [rdi + 8*\j]
    vpbroadcastq zmm5, [rdi + 256 + 8*\j]
    vmovdqu64 zmm6, [rsi + 64*\j]
    vmovdqu64 zmm7, [rsi + 2048 + 64*\j]
    vgf2p8affineqb zmm0, zmm4, zmm6, 0
    vgf2p8affineqb zmm1, zmm4, zmm7, 0
    vgf2p8affineqb zmm2, zmm5, zmm6, 0
    vgf2p8affineqb zmm3, zmm5, zmm7, 0
    vpbroadcastq zmm4, [rdi + 8*(\j+1)]
    vpbroadcastq zmm5, [rdi + 256 + 8*(\j+1)]
    vmovdqu64 zmm6, [rsi + 64*(\j+1)]
    vgf2p8affineqb zmm7, zmm4, zmm6, 0
.if \j == 0
    vpxorq zmm8, zmm0, zmm7
.else
    vpternlogq zmm8, zmm0, zmm7, 0x96
.endif
    vmovdqu64 zmm0, [rsi + 2048 + 64*(\j+1)]
    vgf2p8affineqb zmm7, zmm4, zmm0, 0
.if \j == 0
    vpxorq zmm9, zmm1, zmm7
.else
    vpternlogq zmm9, zmm1, zmm7, 0x96
.endif
    vgf2p8affineqb zmm7, zmm5, zmm6, 0
.if \j == 0
    vpxorq zmm10, zmm2, zmm7
.else
    vpternlogq zmm10, zmm2, zmm7, 0x96
.endif
    vgf2p8affineqb zmm7, zmm5, zmm0, 0
.if \j == 0
    vpxorq zmm11, zmm3, zmm7
.else
    vpternlogq zmm11, zmm3, zmm7, 0x96
.endif
.endm
    flock_c4_octa_pair 0
    flock_c4_octa_pair 2
    flock_c4_octa_pair 4
    flock_c4_octa_pair 6
    flock_c4_octa_pair 8
    flock_c4_octa_pair 10
    flock_c4_octa_pair 12
    flock_c4_octa_pair 14
    flock_c4_octa_pair 16
    flock_c4_octa_pair 18
    flock_c4_octa_pair 20
    flock_c4_octa_pair 22
    flock_c4_octa_pair 24
    flock_c4_octa_pair 26
    flock_c4_octa_pair 28
    flock_c4_octa_pair 30

    // Planes (lane k, byte c) -> one F128 per compression.
    vmovdqa64 zmm0, [rip + .Lflock_c4_octa_out_lo]
    vmovdqa64 zmm1, [rip + .Lflock_c4_octa_out_hi]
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
.size flock_gfni_c4_octa_register_result, .-flock_gfni_c4_octa_register_result
.purgem flock_c4_octa_pair
.section .rodata

.p2align 6
.Lflock_c4_octa_out_lo:
    .byte 0, 8, 16, 24, 32, 40, 48, 56, 64, 72, 80, 88, 96, 104, 112, 120, 1, 9, 17, 25, 33, 41, 49, 57, 65, 73, 81, 89, 97, 105, 113, 121, 2, 10, 18, 26, 34, 42, 50, 58, 66, 74, 82, 90, 98, 106, 114, 122, 3, 11, 19, 27, 35, 43, 51, 59, 67, 75, 83, 91, 99, 107, 115, 123

.p2align 6
.Lflock_c4_octa_out_hi:
    .byte 4, 12, 20, 28, 36, 44, 52, 60, 68, 76, 84, 92, 100, 108, 116, 124, 5, 13, 21, 29, 37, 45, 53, 61, 69, 77, 85, 93, 101, 109, 117, 125, 6, 14, 22, 30, 38, 46, 54, 62, 70, 78, 86, 94, 102, 110, 118, 126, 7, 15, 23, 31, 39, 47, 55, 63, 71, 79, 87, 95, 103, 111, 119, 127
.text
