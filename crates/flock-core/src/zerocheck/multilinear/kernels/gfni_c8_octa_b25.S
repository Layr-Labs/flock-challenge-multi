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
    vmovdqa64 zmm4, [rip + .Lflock_c8_octa_b25_bt]
    vpermb zmm0, zmm4, zmm8
    vpermb zmm1, zmm4, zmm9
    vpunpcklqdq zmm8, zmm0, zmm1
    vpunpckhqdq zmm9, zmm0, zmm1
    ret
.size flock_gfni_c8_octa_b25_register_result, .-flock_gfni_c8_octa_b25_register_result
.purgem flock_c8_b_pair

// Composed 8-row GFNI fold of TWO consecutive stored B windows (w, w+1)
// where w = 2*p + 2 (p in 0..14), sharing CFoldMats8 loads across contiguous
// shared runs with zero u16 offset table lookups.
//
// Inputs:
//   RDI = packed window w (mutated)
//   RDX = packed window w+1 (mutated)
//   RSI = CFoldMats8.0 (8192 B: lo at +0..4095, hi at +4096..8191, preserved)
//   RCX = &OctaBC8Kappa.0[w - 2] (256 B: [w_lo, w_hi, w1_lo, w1_hi], preserved)
//   R9  = pair index p = (w - 2) / 2 in 0..14 (mutated)
// Returns:
//   ZMM8  = w   lanes 0..3, ZMM9  = w   lanes 4..7
//   ZMM10 = w+1 lanes 0..3, ZMM11 = w+1 lanes 4..7
// Clobbers: flags, RAX, RDI, RDX, R8, R9, R10, ZMM0..11.
// Preserves RSI, RCX, RBX, RBP, R11..15, ZMM12..31. No vzeroupper.
.p2align 6
.globl flock_gfni_c8_octa_b_pair2_register_result
.hidden flock_gfni_c8_octa_b_pair2_register_result
.type flock_gfni_c8_octa_b_pair2_register_result,@function
flock_gfni_c8_octa_b_pair2_register_result:
    vmovdqu64 zmm8, [rcx]
    vmovdqu64 zmm9, [rcx + 64]
    vmovdqu64 zmm10, [rcx + 128]
    vmovdqu64 zmm11, [rcx + 192]
    lea rax, [rip + .Ljtab_c8_b_pair]
    movsxd r9, dword ptr [rax + 4*r9]
    add rax, r9
    jmp rax

.p2align 4
.Lb2_both:
    lea r10, [rsi + r8]
    cmp eax, 2
    jb .Lb2_both_odd
.p2align 4
.Lb2_both_loop2:
    vpbroadcastq zmm4, [rdi]
    vpbroadcastq zmm5, [rdx]
    vmovdqu64 zmm6, [r10]
    vmovdqu64 zmm7, [r10 + 4096]
    vgf2p8affineqb zmm0, zmm4, zmm6, 0
    vgf2p8affineqb zmm1, zmm4, zmm7, 0
    vgf2p8affineqb zmm2, zmm5, zmm6, 0
    vgf2p8affineqb zmm3, zmm5, zmm7, 0
    vpbroadcastq zmm4, [rdi + 8]
    vpbroadcastq zmm5, [rdx + 8]
    vmovdqu64 zmm6, [r10 + 64]
    vgf2p8affineqb zmm7, zmm4, zmm6, 0
    vpternlogq zmm8, zmm0, zmm7, 0x96
    vgf2p8affineqb zmm7, zmm5, zmm6, 0
    vpternlogq zmm10, zmm2, zmm7, 0x96
    vmovdqu64 zmm6, [r10 + 4160]
    vgf2p8affineqb zmm7, zmm4, zmm6, 0
    vpternlogq zmm9, zmm1, zmm7, 0x96
    vgf2p8affineqb zmm7, zmm5, zmm6, 0
    vpternlogq zmm11, zmm3, zmm7, 0x96
    add rdi, 16
    add rdx, 16
    add r10, 128
    sub eax, 2
    cmp eax, 2
    jae .Lb2_both_loop2
.Lb2_both_odd:
    test eax, 1
    jz .Lb2_both_ret
    vpbroadcastq zmm4, [rdi]
    vpbroadcastq zmm5, [rdx]
    vmovdqu64 zmm6, [r10]
    vmovdqu64 zmm7, [r10 + 4096]
    vgf2p8affineqb zmm0, zmm4, zmm6, 0
    vgf2p8affineqb zmm1, zmm4, zmm7, 0
    vgf2p8affineqb zmm2, zmm5, zmm6, 0
    vgf2p8affineqb zmm3, zmm5, zmm7, 0
    vpxorq zmm8, zmm8, zmm0
    vpxorq zmm9, zmm9, zmm1
    vpxorq zmm10, zmm10, zmm2
    vpxorq zmm11, zmm11, zmm3
    add rdi, 8
    add rdx, 8
.Lb2_both_ret:
    ret

.p2align 4
.Lb2_o0_1:
    vpbroadcastq zmm4, [rdi]
    vgf2p8affineqb zmm0, zmm4, [rsi + r8], 0
    vgf2p8affineqb zmm1, zmm4, [rsi + r8 + 4096], 0
    vpxorq zmm8, zmm8, zmm0
    vpxorq zmm9, zmm9, zmm1
    add rdi, 8
    ret

.p2align 4
.Lb2_o0_2:
    lea r10, [rsi + r8]
    vpbroadcastq zmm4, [rdi]
    vpbroadcastq zmm5, [rdi + 8]
    vgf2p8affineqb zmm0, zmm4, [r10], 0
    vgf2p8affineqb zmm1, zmm4, [r10 + 4096], 0
    vgf2p8affineqb zmm2, zmm5, [r10 + 64], 0
    vgf2p8affineqb zmm3, zmm5, [r10 + 4160], 0
    vpternlogq zmm8, zmm0, zmm2, 0x96
    vpternlogq zmm9, zmm1, zmm3, 0x96
    add rdi, 16
    ret

.p2align 4
.Lb2_o0_loop:
    lea r10, [rsi + r8]
.Lb2_o0_l2:
    vpbroadcastq zmm4, [rdi]
    vpbroadcastq zmm5, [rdi + 8]
    vgf2p8affineqb zmm0, zmm4, [r10], 0
    vgf2p8affineqb zmm1, zmm4, [r10 + 4096], 0
    vgf2p8affineqb zmm2, zmm5, [r10 + 64], 0
    vgf2p8affineqb zmm3, zmm5, [r10 + 4160], 0
    vpternlogq zmm8, zmm0, zmm2, 0x96
    vpternlogq zmm9, zmm1, zmm3, 0x96
    add rdi, 16
    add r10, 128
    sub eax, 2
    cmp eax, 2
    jae .Lb2_o0_l2
    test eax, 1
    jz .Lb2_o0_lret
    vpbroadcastq zmm4, [rdi]
    vgf2p8affineqb zmm0, zmm4, [r10], 0
    vgf2p8affineqb zmm1, zmm4, [r10 + 4096], 0
    vpxorq zmm8, zmm8, zmm0
    vpxorq zmm9, zmm9, zmm1
    add rdi, 8
.Lb2_o0_lret:
    ret

.p2align 4
.Lb2_o1_1:
    vpbroadcastq zmm4, [rdx]
    vgf2p8affineqb zmm0, zmm4, [rsi + r8], 0
    vgf2p8affineqb zmm1, zmm4, [rsi + r8 + 4096], 0
    vpxorq zmm10, zmm10, zmm0
    vpxorq zmm11, zmm11, zmm1
    add rdx, 8
    ret

.p2align 4
.Lb2_o1_2:
    lea r10, [rsi + r8]
    vpbroadcastq zmm4, [rdx]
    vpbroadcastq zmm5, [rdx + 8]
    vgf2p8affineqb zmm0, zmm4, [r10], 0
    vgf2p8affineqb zmm1, zmm4, [r10 + 4096], 0
    vgf2p8affineqb zmm2, zmm5, [r10 + 64], 0
    vgf2p8affineqb zmm3, zmm5, [r10 + 4160], 0
    vpternlogq zmm10, zmm0, zmm2, 0x96
    vpternlogq zmm11, zmm1, zmm3, 0x96
    add rdx, 16
    ret

.p2align 4
.Lb2_o1_loop:
    lea r10, [rsi + r8]
.Lb2_o1_l2:
    vpbroadcastq zmm4, [rdx]
    vpbroadcastq zmm5, [rdx + 8]
    vgf2p8affineqb zmm0, zmm4, [r10], 0
    vgf2p8affineqb zmm1, zmm4, [r10 + 4096], 0
    vgf2p8affineqb zmm2, zmm5, [r10 + 64], 0
    vgf2p8affineqb zmm3, zmm5, [r10 + 4160], 0
    vpternlogq zmm10, zmm0, zmm2, 0x96
    vpternlogq zmm11, zmm1, zmm3, 0x96
    add rdx, 16
    add r10, 128
    sub eax, 2
    cmp eax, 2
    jae .Lb2_o1_l2
    test eax, 1
    jz .Lb2_o1_lret
    vpbroadcastq zmm4, [rdx]
    vgf2p8affineqb zmm0, zmm4, [r10], 0
    vgf2p8affineqb zmm1, zmm4, [r10 + 4096], 0
    vpxorq zmm10, zmm10, zmm0
    vpxorq zmm11, zmm11, zmm1
    add rdx, 8
.Lb2_o1_lret:
    ret

.Lc8bp_p0:
    mov r8d, 0; mov eax, 7; call .Lb2_o1_loop
    mov r8d, 896; call .Lb2_o1_2
    mov r8d, 1024; mov eax, 22; call .Lb2_both
    mov r8d, 2432; call .Lb2_o0_2
    mov r8d, 2880; call .Lb2_o1_2
    mov r8d, 3008; mov eax, 17; call .Lb2_both
    jmp .Lb2_exit
.Lc8bp_p1:
    mov r8d, 0; mov eax, 4; call .Lb2_both
    mov r8d, 256; call .Lb2_o0_2
    mov r8d, 704; call .Lb2_o1_2
    mov r8d, 832; mov eax, 22; call .Lb2_both
    mov r8d, 2240; call .Lb2_o0_2
    mov r8d, 2688; call .Lb2_o1_2
    mov r8d, 2816; mov eax, 20; call .Lb2_both
    jmp .Lb2_exit
.Lc8bp_p2:
    mov r8d, 0; mov eax, 1; call .Lb2_both
    mov r8d, 64; call .Lb2_o0_2
    mov r8d, 512; call .Lb2_o1_2
    mov r8d, 640; mov eax, 22; call .Lb2_both
    mov r8d, 2048; call .Lb2_o0_2
    mov r8d, 2496; call .Lb2_o1_2
    mov r8d, 2624; mov eax, 23; call .Lb2_both
    jmp .Lb2_exit
.Lc8bp_p3:
    mov r8d, 320; call .Lb2_o1_2
    mov r8d, 448; mov eax, 22; call .Lb2_both
    mov r8d, 1856; call .Lb2_o0_2
    mov r8d, 2304; call .Lb2_o1_2
    mov r8d, 2432; mov eax, 23; call .Lb2_both
    mov r8d, 3904; call .Lb2_o0_1
    jmp .Lb2_exit
.Lc8bp_p4:
    mov r8d, 128; call .Lb2_o1_2
    mov r8d, 256; mov eax, 22; call .Lb2_both
    mov r8d, 1664; call .Lb2_o0_2
    mov r8d, 2112; call .Lb2_o1_2
    mov r8d, 2240; mov eax, 23; call .Lb2_both
    mov r8d, 3712; call .Lb2_o0_1
    jmp .Lb2_exit
.Lc8bp_p5:
    mov r8d, 0; call .Lb2_o1_1
    mov r8d, 64; mov eax, 22; call .Lb2_both
    mov r8d, 1472; call .Lb2_o0_2
    mov r8d, 1920; call .Lb2_o1_2
    mov r8d, 2048; mov eax, 23; call .Lb2_both
    mov r8d, 3520; call .Lb2_o0_1
    mov r8d, 3968; call .Lb2_o1_1
    mov r8d, 4032; mov eax, 1; call .Lb2_both
    jmp .Lb2_exit
.Lc8bp_p6:
    mov r8d, 0; mov eax, 20; call .Lb2_both
    mov r8d, 1280; call .Lb2_o0_2
    mov r8d, 1728; call .Lb2_o1_2
    mov r8d, 1856; mov eax, 23; call .Lb2_both
    mov r8d, 3328; call .Lb2_o0_1
    mov r8d, 3776; call .Lb2_o1_1
    mov r8d, 3840; mov eax, 4; call .Lb2_both
    jmp .Lb2_exit
.Lc8bp_p7:
    mov r8d, 0; mov eax, 17; call .Lb2_both
    mov r8d, 1088; call .Lb2_o0_2
    mov r8d, 1536; call .Lb2_o1_2
    mov r8d, 1664; mov eax, 23; call .Lb2_both
    mov r8d, 3136; call .Lb2_o0_1
    mov r8d, 3584; call .Lb2_o1_1
    mov r8d, 3648; mov eax, 7; call .Lb2_both
    jmp .Lb2_exit
.Lc8bp_p8:
    mov r8d, 0; mov eax, 14; call .Lb2_both
    mov r8d, 896; call .Lb2_o0_2
    mov r8d, 1344; call .Lb2_o1_2
    mov r8d, 1472; mov eax, 23; call .Lb2_both
    mov r8d, 2944; call .Lb2_o0_1
    mov r8d, 3392; call .Lb2_o1_1
    mov r8d, 3456; mov eax, 10; call .Lb2_both
    jmp .Lb2_exit
.Lc8bp_p9:
    mov r8d, 0; mov eax, 11; call .Lb2_both
    mov r8d, 704; call .Lb2_o0_2
    mov r8d, 1152; call .Lb2_o1_2
    mov r8d, 1280; mov eax, 23; call .Lb2_both
    mov r8d, 2752; call .Lb2_o0_1
    mov r8d, 3200; call .Lb2_o1_1
    mov r8d, 3264; mov eax, 13; call .Lb2_both
    jmp .Lb2_exit
.Lc8bp_p10:
    mov r8d, 0; mov eax, 8; call .Lb2_both
    mov r8d, 512; call .Lb2_o0_2
    mov r8d, 960; call .Lb2_o1_2
    mov r8d, 1088; mov eax, 23; call .Lb2_both
    mov r8d, 2560; call .Lb2_o0_1
    mov r8d, 3008; call .Lb2_o1_1
    mov r8d, 3072; mov eax, 16; call .Lb2_both
    jmp .Lb2_exit
.Lc8bp_p11:
    mov r8d, 0; mov eax, 5; call .Lb2_both
    mov r8d, 320; call .Lb2_o0_2
    mov r8d, 768; call .Lb2_o1_2
    mov r8d, 896; mov eax, 23; call .Lb2_both
    mov r8d, 2368; call .Lb2_o0_1
    mov r8d, 2816; call .Lb2_o1_1
    mov r8d, 2880; mov eax, 19; call .Lb2_both
    jmp .Lb2_exit
.Lc8bp_p12:
    mov r8d, 0; mov eax, 2; call .Lb2_both
    mov r8d, 128; call .Lb2_o0_2
    mov r8d, 576; call .Lb2_o1_2
    mov r8d, 704; mov eax, 23; call .Lb2_both
    mov r8d, 2176; call .Lb2_o0_1
    mov r8d, 2624; call .Lb2_o1_1
    mov r8d, 2688; mov eax, 22; call .Lb2_both
    jmp .Lb2_exit
.Lc8bp_p13:
    mov r8d, 0; call .Lb2_o0_1
    mov r8d, 384; call .Lb2_o1_2
    mov r8d, 512; mov eax, 23; call .Lb2_both
    mov r8d, 1984; call .Lb2_o0_1
    mov r8d, 2496; mov eax, 24; call .Lb2_o0_loop

.p2align 4
.Lb2_exit:
    vmovdqa64 zmm4, [rip + .Lflock_c8_octa_b25_bt]
    vpermb zmm0, zmm4, zmm8
    vpermb zmm1, zmm4, zmm9
    vpermb zmm2, zmm4, zmm10
    vpermb zmm3, zmm4, zmm11
    vpunpcklqdq zmm8, zmm0, zmm1
    vpunpckhqdq zmm9, zmm0, zmm1
    vpunpcklqdq zmm10, zmm2, zmm3
    vpunpckhqdq zmm11, zmm2, zmm3
    ret
.size flock_gfni_c8_octa_b_pair2_register_result, .-flock_gfni_c8_octa_b_pair2_register_result

.section .rodata
.p2align 2
.Ljtab_c8_b_pair:
    .long .Lc8bp_p0 - .Ljtab_c8_b_pair, .Lc8bp_p1 - .Ljtab_c8_b_pair
    .long .Lc8bp_p2 - .Ljtab_c8_b_pair, .Lc8bp_p3 - .Ljtab_c8_b_pair
    .long .Lc8bp_p4 - .Ljtab_c8_b_pair, .Lc8bp_p5 - .Ljtab_c8_b_pair
    .long .Lc8bp_p6 - .Ljtab_c8_b_pair, .Lc8bp_p7 - .Ljtab_c8_b_pair
    .long .Lc8bp_p8 - .Ljtab_c8_b_pair, .Lc8bp_p9 - .Ljtab_c8_b_pair
    .long .Lc8bp_p10 - .Ljtab_c8_b_pair, .Lc8bp_p11 - .Ljtab_c8_b_pair
    .long .Lc8bp_p12 - .Ljtab_c8_b_pair, .Lc8bp_p13 - .Ljtab_c8_b_pair
.text

.section .rodata
.p2align 6
.Lflock_c8_octa_b25_bt:
    .byte 0, 8, 16, 24, 32, 40, 48, 56, 4, 12, 20, 28, 36, 44, 52, 60, 1, 9, 17, 25, 33, 41, 49, 57, 5, 13, 21, 29, 37, 45, 53, 61, 2, 10, 18, 26, 34, 42, 50, 58, 6, 14, 22, 30, 38, 46, 54, 62, 3, 11, 19, 27, 35, 43, 51, 59, 7, 15, 23, 31, 39, 47, 55, 63
.text
