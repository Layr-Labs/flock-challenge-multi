// SPDX-License-Identifier: Apache-2.0 OR MIT
// Compact, zero-vzeroupper, matrix-register-cached Round-2 SoA GFNI fold
// of one stored B window (w in 2..=29) of the octa-major stream (packed B_GROUPS).
// Inputs: RDI=win, RSI=w-2, RDX=bm(16 ZMM), RCX=kappa(8 F128),
//         R8=out_lo(8 ZMM), R9=out_hi(8 ZMM), ZMM16=OCTA_PLANE_OUT (preserved).
// Clobbers: flags, RAX, RDI, RSI, RCX, R8, R9, ZMM0..15, ZMM17..31. No vzeroupper.
.text
.p2align 6
.globl flock_r2_octa_b_window_soa
.hidden flock_r2_octa_b_window_soa
.type flock_r2_octa_b_window_soa,@function
flock_r2_octa_b_window_soa:
    vmovdqu64 zmm0, [rdx]
    vmovdqu64 zmm8, [rdx + 64]
    vmovdqu64 zmm1, [rdx + 128]
    vmovdqu64 zmm9, [rdx + 192]
    vmovdqu64 zmm2, [rdx + 256]
    vmovdqu64 zmm10, [rdx + 320]
    vmovdqu64 zmm3, [rdx + 384]
    vmovdqu64 zmm11, [rdx + 448]
    vmovdqu64 zmm4, [rdx + 512]
    vmovdqu64 zmm12, [rdx + 576]
    vmovdqu64 zmm5, [rdx + 640]
    vmovdqu64 zmm13, [rdx + 704]
    vmovdqu64 zmm6, [rdx + 768]
    vmovdqu64 zmm14, [rdx + 832]
    vmovdqu64 zmm7, [rdx + 896]
    vmovdqu64 zmm15, [rdx + 960]
    lea rax, [rip + .Ljtab_r2_b_win]
    movsxd rsi, dword ptr [rax + 4*rsi]
    add rax, rsi
    jmp rax

.macro r2b_n0_step k_off, o_off
    vpbroadcastq zmm25, qword ptr [rcx + \k_off]
    vpbroadcastq zmm26, qword ptr [rcx + \k_off + 8]
    vmovdqa64 [r8 + \o_off], zmm25
    vmovdqa64 [r9 + \o_off], zmm26
.endm

.macro r2b_n8_body
    vpbroadcastq zmm17, qword ptr [rdi]
    vpbroadcastq zmm18, qword ptr [rdi + 8]
    vpbroadcastq zmm19, qword ptr [rdi + 16]
    vpbroadcastq zmm20, qword ptr [rdi + 24]
    vpbroadcastq zmm21, qword ptr [rdi + 32]
    vpbroadcastq zmm22, qword ptr [rdi + 40]
    vpbroadcastq zmm23, qword ptr [rdi + 48]
    vpbroadcastq zmm24, qword ptr [rdi + 56]
    vgf2p8affineqb zmm25, zmm17, zmm0, 0
    vgf2p8affineqb zmm26, zmm18, zmm1, 0
    vgf2p8affineqb zmm27, zmm19, zmm2, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vgf2p8affineqb zmm28, zmm20, zmm3, 0
    vgf2p8affineqb zmm26, zmm21, zmm4, 0
    vgf2p8affineqb zmm27, zmm22, zmm5, 0
    vpternlogq zmm28, zmm26, zmm27, 0x96
    vgf2p8affineqb zmm26, zmm23, zmm6, 0
    vgf2p8affineqb zmm27, zmm24, zmm7, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vpxorq zmm25, zmm25, zmm28
    vpermb zmm25, zmm16, zmm25
    vmovdqa64 [r8], zmm25
    vgf2p8affineqb zmm25, zmm17, zmm8, 0
    vgf2p8affineqb zmm26, zmm18, zmm9, 0
    vgf2p8affineqb zmm27, zmm19, zmm10, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vgf2p8affineqb zmm28, zmm20, zmm11, 0
    vgf2p8affineqb zmm26, zmm21, zmm12, 0
    vgf2p8affineqb zmm27, zmm22, zmm13, 0
    vpternlogq zmm28, zmm26, zmm27, 0x96
    vgf2p8affineqb zmm26, zmm23, zmm14, 0
    vgf2p8affineqb zmm27, zmm24, zmm15, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vpxorq zmm25, zmm25, zmm28
    vpermb zmm25, zmm16, zmm25
    vmovdqa64 [r9], zmm25
    add rdi, 64
    add rcx, 16
    add r8, 64
    add r9, 64
.endm

.macro r2b_n1_fn j0, m0l, m0h
.p2align 4
.Lr2b_n1_j\j0:
    vpbroadcastq zmm17, qword ptr [rdi]
    vgf2p8affineqb zmm25, zmm17, \m0l, 0
    vpermb zmm25, zmm16, zmm25
    vpbroadcastq zmm29, qword ptr [rcx]
    vpxorq zmm25, zmm25, zmm29
    vmovdqa64 [r8], zmm25
    vgf2p8affineqb zmm25, zmm17, \m0h, 0
    vpermb zmm25, zmm16, zmm25
    vpbroadcastq zmm29, qword ptr [rcx + 8]
    vpxorq zmm25, zmm25, zmm29
    vmovdqa64 [r9], zmm25
    add rdi, 8
    add rcx, 16
    add r8, 64
    add r9, 64
    ret
.endm

.macro r2b_n2_fn j0, m0l, m1l, m0h, m1h
.p2align 4
.Lr2b_n2_j\j0:
    vpbroadcastq zmm17, qword ptr [rdi]
    vpbroadcastq zmm18, qword ptr [rdi + 8]
    vgf2p8affineqb zmm25, zmm17, \m0l, 0
    vgf2p8affineqb zmm26, zmm18, \m1l, 0
    vpxorq zmm25, zmm25, zmm26
    vpermb zmm25, zmm16, zmm25
    vpbroadcastq zmm29, qword ptr [rcx]
    vpxorq zmm25, zmm25, zmm29
    vmovdqa64 [r8], zmm25
    vgf2p8affineqb zmm25, zmm17, \m0h, 0
    vgf2p8affineqb zmm26, zmm18, \m1h, 0
    vpxorq zmm25, zmm25, zmm26
    vpermb zmm25, zmm16, zmm25
    vpbroadcastq zmm29, qword ptr [rcx + 8]
    vpxorq zmm25, zmm25, zmm29
    vmovdqa64 [r9], zmm25
    add rdi, 16
    add rcx, 16
    add r8, 64
    add r9, 64
    ret
.endm

.macro r2b_n3_fn j0, m0l, m1l, m2l, m0h, m1h, m2h
.p2align 4
.Lr2b_n3_j\j0:
    vpbroadcastq zmm17, qword ptr [rdi]
    vpbroadcastq zmm18, qword ptr [rdi + 8]
    vpbroadcastq zmm19, qword ptr [rdi + 16]
    vgf2p8affineqb zmm25, zmm17, \m0l, 0
    vgf2p8affineqb zmm26, zmm18, \m1l, 0
    vgf2p8affineqb zmm27, zmm19, \m2l, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vpermb zmm25, zmm16, zmm25
    vpbroadcastq zmm29, qword ptr [rcx]
    vpxorq zmm25, zmm25, zmm29
    vmovdqa64 [r8], zmm25
    vgf2p8affineqb zmm25, zmm17, \m0h, 0
    vgf2p8affineqb zmm26, zmm18, \m1h, 0
    vgf2p8affineqb zmm27, zmm19, \m2h, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vpermb zmm25, zmm16, zmm25
    vpbroadcastq zmm29, qword ptr [rcx + 8]
    vpxorq zmm25, zmm25, zmm29
    vmovdqa64 [r9], zmm25
    add rdi, 24
    add rcx, 16
    add r8, 64
    add r9, 64
    ret
.endm

.macro r2b_n4_fn j0, m0l, m1l, m2l, m3l, m0h, m1h, m2h, m3h
.p2align 4
.Lr2b_n4_j\j0:
    vpbroadcastq zmm17, qword ptr [rdi]
    vpbroadcastq zmm18, qword ptr [rdi + 8]
    vpbroadcastq zmm19, qword ptr [rdi + 16]
    vpbroadcastq zmm20, qword ptr [rdi + 24]
    vgf2p8affineqb zmm25, zmm17, \m0l, 0
    vgf2p8affineqb zmm26, zmm18, \m1l, 0
    vgf2p8affineqb zmm27, zmm19, \m2l, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vgf2p8affineqb zmm26, zmm20, \m3l, 0
    vpxorq zmm25, zmm25, zmm26
    vpermb zmm25, zmm16, zmm25
    vpbroadcastq zmm29, qword ptr [rcx]
    vpxorq zmm25, zmm25, zmm29
    vmovdqa64 [r8], zmm25
    vgf2p8affineqb zmm25, zmm17, \m0h, 0
    vgf2p8affineqb zmm26, zmm18, \m1h, 0
    vgf2p8affineqb zmm27, zmm19, \m2h, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vgf2p8affineqb zmm26, zmm20, \m3h, 0
    vpxorq zmm25, zmm25, zmm26
    vpermb zmm25, zmm16, zmm25
    vpbroadcastq zmm29, qword ptr [rcx + 8]
    vpxorq zmm25, zmm25, zmm29
    vmovdqa64 [r9], zmm25
    add rdi, 32
    add rcx, 16
    add r8, 64
    add r9, 64
    ret
.endm

.macro r2b_n5_fn j0, m0l, m1l, m2l, m3l, m4l, m0h, m1h, m2h, m3h, m4h
.p2align 4
.Lr2b_n5_j\j0:
    vpbroadcastq zmm17, qword ptr [rdi]
    vpbroadcastq zmm18, qword ptr [rdi + 8]
    vpbroadcastq zmm19, qword ptr [rdi + 16]
    vpbroadcastq zmm20, qword ptr [rdi + 24]
    vpbroadcastq zmm21, qword ptr [rdi + 32]
    vgf2p8affineqb zmm25, zmm17, \m0l, 0
    vgf2p8affineqb zmm26, zmm18, \m1l, 0
    vgf2p8affineqb zmm27, zmm19, \m2l, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vgf2p8affineqb zmm26, zmm20, \m3l, 0
    vgf2p8affineqb zmm27, zmm21, \m4l, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vpermb zmm25, zmm16, zmm25
    vpbroadcastq zmm29, qword ptr [rcx]
    vpxorq zmm25, zmm25, zmm29
    vmovdqa64 [r8], zmm25
    vgf2p8affineqb zmm25, zmm17, \m0h, 0
    vgf2p8affineqb zmm26, zmm18, \m1h, 0
    vgf2p8affineqb zmm27, zmm19, \m2h, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vgf2p8affineqb zmm26, zmm20, \m3h, 0
    vgf2p8affineqb zmm27, zmm21, \m4h, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vpermb zmm25, zmm16, zmm25
    vpbroadcastq zmm29, qword ptr [rcx + 8]
    vpxorq zmm25, zmm25, zmm29
    vmovdqa64 [r9], zmm25
    add rdi, 40
    add rcx, 16
    add r8, 64
    add r9, 64
    ret
.endm

.macro r2b_n6_fn j0, m0l, m1l, m2l, m3l, m4l, m5l, m0h, m1h, m2h, m3h, m4h, m5h
.p2align 4
.Lr2b_n6_j\j0:
    vpbroadcastq zmm17, qword ptr [rdi]
    vpbroadcastq zmm18, qword ptr [rdi + 8]
    vpbroadcastq zmm19, qword ptr [rdi + 16]
    vpbroadcastq zmm20, qword ptr [rdi + 24]
    vpbroadcastq zmm21, qword ptr [rdi + 32]
    vpbroadcastq zmm22, qword ptr [rdi + 40]
    vgf2p8affineqb zmm25, zmm17, \m0l, 0
    vgf2p8affineqb zmm26, zmm18, \m1l, 0
    vgf2p8affineqb zmm27, zmm19, \m2l, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vgf2p8affineqb zmm28, zmm20, \m3l, 0
    vgf2p8affineqb zmm26, zmm21, \m4l, 0
    vgf2p8affineqb zmm27, zmm22, \m5l, 0
    vpternlogq zmm28, zmm26, zmm27, 0x96
    vpxorq zmm25, zmm25, zmm28
    vpermb zmm25, zmm16, zmm25
    vpbroadcastq zmm29, qword ptr [rcx]
    vpxorq zmm25, zmm25, zmm29
    vmovdqa64 [r8], zmm25
    vgf2p8affineqb zmm25, zmm17, \m0h, 0
    vgf2p8affineqb zmm26, zmm18, \m1h, 0
    vgf2p8affineqb zmm27, zmm19, \m2h, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vgf2p8affineqb zmm28, zmm20, \m3h, 0
    vgf2p8affineqb zmm26, zmm21, \m4h, 0
    vgf2p8affineqb zmm27, zmm22, \m5h, 0
    vpternlogq zmm28, zmm26, zmm27, 0x96
    vpxorq zmm25, zmm25, zmm28
    vpermb zmm25, zmm16, zmm25
    vpbroadcastq zmm29, qword ptr [rcx + 8]
    vpxorq zmm25, zmm25, zmm29
    vmovdqa64 [r9], zmm25
    add rdi, 48
    add rcx, 16
    add r8, 64
    add r9, 64
    ret
.endm

.macro r2b_n7_fn j0, m0l, m1l, m2l, m3l, m4l, m5l, m6l, m0h, m1h, m2h, m3h, m4h, m5h, m6h
.p2align 4
.Lr2b_n7_j\j0:
    vpbroadcastq zmm17, qword ptr [rdi]
    vpbroadcastq zmm18, qword ptr [rdi + 8]
    vpbroadcastq zmm19, qword ptr [rdi + 16]
    vpbroadcastq zmm20, qword ptr [rdi + 24]
    vpbroadcastq zmm21, qword ptr [rdi + 32]
    vpbroadcastq zmm22, qword ptr [rdi + 40]
    vpbroadcastq zmm23, qword ptr [rdi + 48]
    vgf2p8affineqb zmm25, zmm17, \m0l, 0
    vgf2p8affineqb zmm26, zmm18, \m1l, 0
    vgf2p8affineqb zmm27, zmm19, \m2l, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vgf2p8affineqb zmm28, zmm20, \m3l, 0
    vgf2p8affineqb zmm26, zmm21, \m4l, 0
    vgf2p8affineqb zmm27, zmm22, \m5l, 0
    vpternlogq zmm28, zmm26, zmm27, 0x96
    vgf2p8affineqb zmm26, zmm23, \m6l, 0
    vpternlogq zmm25, zmm28, zmm26, 0x96
    vpermb zmm25, zmm16, zmm25
    vpbroadcastq zmm29, qword ptr [rcx]
    vpxorq zmm25, zmm25, zmm29
    vmovdqa64 [r8], zmm25
    vgf2p8affineqb zmm25, zmm17, \m0h, 0
    vgf2p8affineqb zmm26, zmm18, \m1h, 0
    vgf2p8affineqb zmm27, zmm19, \m2h, 0
    vpternlogq zmm25, zmm26, zmm27, 0x96
    vgf2p8affineqb zmm28, zmm20, \m3h, 0
    vgf2p8affineqb zmm26, zmm21, \m4h, 0
    vgf2p8affineqb zmm27, zmm22, \m5h, 0
    vpternlogq zmm28, zmm26, zmm27, 0x96
    vgf2p8affineqb zmm26, zmm23, \m6h, 0
    vpternlogq zmm25, zmm28, zmm26, 0x96
    vpermb zmm25, zmm16, zmm25
    vpbroadcastq zmm29, qword ptr [rcx + 8]
    vpxorq zmm25, zmm25, zmm29
    vmovdqa64 [r9], zmm25
    add rdi, 56
    add rcx, 16
    add r8, 64
    add r9, 64
    ret
.endm

.p2align 4
.Lr2b_n0_x4:
    r2b_n0_step 0, 0
    r2b_n0_step 16, 64
    add rcx, 32
    add r8, 128
    add r9, 128
.Lr2b_n0_x2:
    r2b_n0_step 0, 0
    r2b_n0_step 16, 64
    add rcx, 32
    add r8, 128
    add r9, 128
    ret

.p2align 4
.Lr2b_n8_x3:
    r2b_n8_body
.Lr2b_n8_x2:
    r2b_n8_body
.Lr2b_n8:
    r2b_n8_body
    ret

    r2b_n1_fn 0, zmm0, zmm8
    r2b_n1_fn 7, zmm7, zmm15
    r2b_n2_fn 0, zmm0, zmm1, zmm8, zmm9
    r2b_n2_fn 6, zmm6, zmm7, zmm14, zmm15
    r2b_n3_fn 0, zmm0, zmm1, zmm2, zmm8, zmm9, zmm10
    r2b_n3_fn 5, zmm5, zmm6, zmm7, zmm13, zmm14, zmm15
    r2b_n4_fn 0, zmm0, zmm1, zmm2, zmm3, zmm8, zmm9, zmm10, zmm11
    r2b_n4_fn 4, zmm4, zmm5, zmm6, zmm7, zmm12, zmm13, zmm14, zmm15
    r2b_n5_fn 0, zmm0, zmm1, zmm2, zmm3, zmm4, zmm8, zmm9, zmm10, zmm11, zmm12
    r2b_n5_fn 3, zmm3, zmm4, zmm5, zmm6, zmm7, zmm11, zmm12, zmm13, zmm14, zmm15
    r2b_n6_fn 0, zmm0, zmm1, zmm2, zmm3, zmm4, zmm5, zmm8, zmm9, zmm10, zmm11, zmm12, zmm13
    r2b_n6_fn 2, zmm2, zmm3, zmm4, zmm5, zmm6, zmm7, zmm10, zmm11, zmm12, zmm13, zmm14, zmm15
    r2b_n7_fn 0, zmm0, zmm1, zmm2, zmm3, zmm4, zmm5, zmm6, zmm8, zmm9, zmm10, zmm11, zmm12, zmm13, zmm14
    r2b_n7_fn 1, zmm1, zmm2, zmm3, zmm4, zmm5, zmm6, zmm7, zmm9, zmm10, zmm11, zmm12, zmm13, zmm14, zmm15

.Lr2b_w2:  call .Lr2b_n0_x2; call .Lr2b_n8_x3; call .Lr2b_n1_j7; jmp .Lr2b_n8_x2
.Lr2b_w3:  call .Lr2b_n7_j0; call .Lr2b_n2_j6; call .Lr2b_n8_x2; call .Lr2b_n6_j0; call .Lr2b_n3_j5; jmp .Lr2b_n8_x2
.Lr2b_w4:  call .Lr2b_n6_j0; call .Lr2b_n3_j5; call .Lr2b_n8_x2; call .Lr2b_n5_j0; call .Lr2b_n4_j4; jmp .Lr2b_n8_x2
.Lr2b_w5:  call .Lr2b_n4_j0; call .Lr2b_n5_j3; call .Lr2b_n8_x2; call .Lr2b_n3_j0; call .Lr2b_n6_j2; jmp .Lr2b_n8_x2
.Lr2b_w6:  call .Lr2b_n3_j0; call .Lr2b_n6_j2; call .Lr2b_n8_x2; call .Lr2b_n2_j0; call .Lr2b_n7_j1; jmp .Lr2b_n8_x2
.Lr2b_w7:  call .Lr2b_n1_j0; call .Lr2b_n8_x3; call .Lr2b_n1_j7; jmp .Lr2b_n8_x3
.Lr2b_w8:  call .Lr2b_n1_j7; call .Lr2b_n8_x2; call .Lr2b_n7_j0; call .Lr2b_n2_j6; call .Lr2b_n8_x2; jmp .Lr2b_n6_j0
.Lr2b_w9:  call .Lr2b_n3_j5; call .Lr2b_n8_x2; call .Lr2b_n5_j0; call .Lr2b_n4_j4; call .Lr2b_n8_x2; jmp .Lr2b_n5_j0
.Lr2b_w10: call .Lr2b_n4_j4; call .Lr2b_n8_x2; call .Lr2b_n4_j0; call .Lr2b_n5_j3; call .Lr2b_n8_x2; jmp .Lr2b_n3_j0
.Lr2b_w11: call .Lr2b_n6_j2; call .Lr2b_n8_x2; call .Lr2b_n2_j0; call .Lr2b_n7_j1; call .Lr2b_n8_x2; jmp .Lr2b_n2_j0
.Lr2b_w12: call .Lr2b_n7_j1; call .Lr2b_n8_x2; call .Lr2b_n1_j0; call .Lr2b_n8_x3; jmp .Lr2b_n1_j7
.Lr2b_w13: call .Lr2b_n8_x2; call .Lr2b_n7_j0; call .Lr2b_n2_j6; call .Lr2b_n8_x2; call .Lr2b_n7_j0; jmp .Lr2b_n2_j6
.Lr2b_w14: call .Lr2b_n8_x2; call .Lr2b_n6_j0; call .Lr2b_n3_j5; call .Lr2b_n8_x2; call .Lr2b_n5_j0; jmp .Lr2b_n4_j4
.Lr2b_w15: call .Lr2b_n8_x2; call .Lr2b_n4_j0; call .Lr2b_n5_j3; call .Lr2b_n8_x2; call .Lr2b_n4_j0; jmp .Lr2b_n5_j3
.Lr2b_w16: call .Lr2b_n8_x2; call .Lr2b_n3_j0; call .Lr2b_n6_j2; call .Lr2b_n8_x2; call .Lr2b_n2_j0; jmp .Lr2b_n7_j1
.Lr2b_w17: call .Lr2b_n8_x2; call .Lr2b_n1_j0; call .Lr2b_n8_x3; call .Lr2b_n1_j0; jmp .Lr2b_n8
.Lr2b_w18: call .Lr2b_n8_x2; call .Lr2b_n1_j7; call .Lr2b_n8_x2; call .Lr2b_n7_j0; call .Lr2b_n2_j6; jmp .Lr2b_n8
.Lr2b_w19: call .Lr2b_n8; call .Lr2b_n6_j0; call .Lr2b_n3_j5; call .Lr2b_n8_x2; call .Lr2b_n6_j0; call .Lr2b_n3_j5; jmp .Lr2b_n8
.Lr2b_w20: call .Lr2b_n8; call .Lr2b_n5_j0; call .Lr2b_n4_j4; call .Lr2b_n8_x2; call .Lr2b_n4_j0; call .Lr2b_n5_j3; jmp .Lr2b_n8
.Lr2b_w21: call .Lr2b_n8; call .Lr2b_n3_j0; call .Lr2b_n6_j2; call .Lr2b_n8_x2; call .Lr2b_n3_j0; call .Lr2b_n6_j2; jmp .Lr2b_n8
.Lr2b_w22: call .Lr2b_n8; call .Lr2b_n2_j0; call .Lr2b_n7_j1; call .Lr2b_n8_x2; call .Lr2b_n1_j0; jmp .Lr2b_n8_x2
.Lr2b_w23: call .Lr2b_n8; call .Lr2b_n1_j7; call .Lr2b_n8_x3; call .Lr2b_n1_j7; jmp .Lr2b_n8_x2
.Lr2b_w24: call .Lr2b_n7_j0; call .Lr2b_n2_j6; call .Lr2b_n8_x2; call .Lr2b_n6_j0; call .Lr2b_n3_j5; jmp .Lr2b_n8_x2
.Lr2b_w25: call .Lr2b_n5_j0; call .Lr2b_n4_j4; call .Lr2b_n8_x2; call .Lr2b_n5_j0; call .Lr2b_n4_j4; jmp .Lr2b_n8_x2
.Lr2b_w26: call .Lr2b_n4_j0; call .Lr2b_n5_j3; call .Lr2b_n8_x2; call .Lr2b_n3_j0; call .Lr2b_n6_j2; jmp .Lr2b_n8_x2
.Lr2b_w27: call .Lr2b_n2_j0; call .Lr2b_n7_j1; call .Lr2b_n8_x2; call .Lr2b_n2_j0; call .Lr2b_n7_j1; jmp .Lr2b_n8_x2
.Lr2b_w28: call .Lr2b_n1_j0; call .Lr2b_n8_x3; call .Lr2b_n1_j7; call .Lr2b_n8_x2; jmp .Lr2b_n7_j0
.Lr2b_w29: call .Lr2b_n2_j6; call .Lr2b_n8_x2; call .Lr2b_n7_j0; jmp .Lr2b_n0_x4

.size flock_r2_octa_b_window_soa, .-flock_r2_octa_b_window_soa

// Slice O16 (`R2_B_PAIR_SOA`): pair-fused Round-2 SoA GFNI fold of two
// consecutive stored B windows (w, w+1) for even w in 2..=28.
// Because (w >> 3) == ((w+1) >> 3), bm (16 ZMMs) is identical for both windows
// and is loaded ONCE instead of twice (-224 ZMM loads/octa). At the end of w,
// RDI/RCX/R8/R9 already point to the exact start of w+1 with zero adjustment.
// Inputs: RDI=win(w), RSI=(w-2)>>1 (0..=13), RDX=bm(16 ZMM), RCX=kappa(w),
//         R8=out_lo(w, 16 ZMM), R9=out_hi(w, 16 ZMM), ZMM16=OCTA_PLANE_OUT (preserved).
// Clobbers: flags, RAX, RDI, RSI, RCX, R8, R9, ZMM0..15, ZMM17..31. No vzeroupper.
.p2align 6
.globl flock_r2_octa_b_pair2_soa
.hidden flock_r2_octa_b_pair2_soa
.type flock_r2_octa_b_pair2_soa,@function
flock_r2_octa_b_pair2_soa:
    vmovdqu64 zmm0, [rdx]
    vmovdqu64 zmm8, [rdx + 64]
    vmovdqu64 zmm1, [rdx + 128]
    vmovdqu64 zmm9, [rdx + 192]
    vmovdqu64 zmm2, [rdx + 256]
    vmovdqu64 zmm10, [rdx + 320]
    vmovdqu64 zmm3, [rdx + 384]
    vmovdqu64 zmm11, [rdx + 448]
    vmovdqu64 zmm4, [rdx + 512]
    vmovdqu64 zmm12, [rdx + 576]
    vmovdqu64 zmm5, [rdx + 640]
    vmovdqu64 zmm13, [rdx + 704]
    vmovdqu64 zmm6, [rdx + 768]
    vmovdqu64 zmm14, [rdx + 832]
    vmovdqu64 zmm7, [rdx + 896]
    vmovdqu64 zmm15, [rdx + 960]
    lea rax, [rip + .Ljtab_r2_b_pair]
    movsxd rsi, dword ptr [rax + 4*rsi]
    add rax, rsi
    jmp rax

.Lr2b_p2:  call .Lr2b_n0_x2; call .Lr2b_n8_x3; call .Lr2b_n1_j7; call .Lr2b_n8_x2; call .Lr2b_n7_j0; call .Lr2b_n2_j6; call .Lr2b_n8_x2; call .Lr2b_n6_j0; call .Lr2b_n3_j5; jmp .Lr2b_n8_x2
.Lr2b_p4:  call .Lr2b_n6_j0; call .Lr2b_n3_j5; call .Lr2b_n8_x2; call .Lr2b_n5_j0; call .Lr2b_n4_j4; call .Lr2b_n8_x2; call .Lr2b_n4_j0; call .Lr2b_n5_j3; call .Lr2b_n8_x2; call .Lr2b_n3_j0; call .Lr2b_n6_j2; jmp .Lr2b_n8_x2
.Lr2b_p6:  call .Lr2b_n3_j0; call .Lr2b_n6_j2; call .Lr2b_n8_x2; call .Lr2b_n2_j0; call .Lr2b_n7_j1; call .Lr2b_n8_x2; call .Lr2b_n1_j0; call .Lr2b_n8_x3; call .Lr2b_n1_j7; jmp .Lr2b_n8_x3
.Lr2b_p8:  call .Lr2b_n1_j7; call .Lr2b_n8_x2; call .Lr2b_n7_j0; call .Lr2b_n2_j6; call .Lr2b_n8_x2; call .Lr2b_n6_j0; call .Lr2b_n3_j5; call .Lr2b_n8_x2; call .Lr2b_n5_j0; call .Lr2b_n4_j4; call .Lr2b_n8_x2; jmp .Lr2b_n5_j0
.Lr2b_p10: call .Lr2b_n4_j4; call .Lr2b_n8_x2; call .Lr2b_n4_j0; call .Lr2b_n5_j3; call .Lr2b_n8_x2; call .Lr2b_n3_j0; call .Lr2b_n6_j2; call .Lr2b_n8_x2; call .Lr2b_n2_j0; call .Lr2b_n7_j1; call .Lr2b_n8_x2; jmp .Lr2b_n2_j0
.Lr2b_p12: call .Lr2b_n7_j1; call .Lr2b_n8_x2; call .Lr2b_n1_j0; call .Lr2b_n8_x3; call .Lr2b_n1_j7; call .Lr2b_n8_x2; call .Lr2b_n7_j0; call .Lr2b_n2_j6; call .Lr2b_n8_x2; call .Lr2b_n7_j0; jmp .Lr2b_n2_j6
.Lr2b_p14: call .Lr2b_n8_x2; call .Lr2b_n6_j0; call .Lr2b_n3_j5; call .Lr2b_n8_x2; call .Lr2b_n5_j0; call .Lr2b_n4_j4; call .Lr2b_n8_x2; call .Lr2b_n4_j0; call .Lr2b_n5_j3; call .Lr2b_n8_x2; call .Lr2b_n4_j0; jmp .Lr2b_n5_j3
.Lr2b_p16: call .Lr2b_n8_x2; call .Lr2b_n3_j0; call .Lr2b_n6_j2; call .Lr2b_n8_x2; call .Lr2b_n2_j0; call .Lr2b_n7_j1; call .Lr2b_n8_x2; call .Lr2b_n1_j0; call .Lr2b_n8_x3; call .Lr2b_n1_j0; jmp .Lr2b_n8
.Lr2b_p18: call .Lr2b_n8_x2; call .Lr2b_n1_j7; call .Lr2b_n8_x2; call .Lr2b_n7_j0; call .Lr2b_n2_j6; call .Lr2b_n8_x2; call .Lr2b_n6_j0; call .Lr2b_n3_j5; call .Lr2b_n8_x2; call .Lr2b_n6_j0; call .Lr2b_n3_j5; jmp .Lr2b_n8
.Lr2b_p20: call .Lr2b_n8; call .Lr2b_n5_j0; call .Lr2b_n4_j4; call .Lr2b_n8_x2; call .Lr2b_n4_j0; call .Lr2b_n5_j3; call .Lr2b_n8_x2; call .Lr2b_n3_j0; call .Lr2b_n6_j2; call .Lr2b_n8_x2; call .Lr2b_n3_j0; call .Lr2b_n6_j2; jmp .Lr2b_n8
.Lr2b_p22: call .Lr2b_n8; call .Lr2b_n2_j0; call .Lr2b_n7_j1; call .Lr2b_n8_x2; call .Lr2b_n1_j0; call .Lr2b_n8_x3; call .Lr2b_n1_j7; call .Lr2b_n8_x3; call .Lr2b_n1_j7; jmp .Lr2b_n8_x2
.Lr2b_p24: call .Lr2b_n7_j0; call .Lr2b_n2_j6; call .Lr2b_n8_x2; call .Lr2b_n6_j0; call .Lr2b_n3_j5; call .Lr2b_n8_x2; call .Lr2b_n5_j0; call .Lr2b_n4_j4; call .Lr2b_n8_x2; call .Lr2b_n5_j0; call .Lr2b_n4_j4; jmp .Lr2b_n8_x2
.Lr2b_p26: call .Lr2b_n4_j0; call .Lr2b_n5_j3; call .Lr2b_n8_x2; call .Lr2b_n3_j0; call .Lr2b_n6_j2; call .Lr2b_n8_x2; call .Lr2b_n2_j0; call .Lr2b_n7_j1; call .Lr2b_n8_x2; call .Lr2b_n2_j0; call .Lr2b_n7_j1; jmp .Lr2b_n8_x2
.Lr2b_p28: call .Lr2b_n1_j0; call .Lr2b_n8_x3; call .Lr2b_n1_j7; call .Lr2b_n8_x2; call .Lr2b_n7_j0; call .Lr2b_n2_j6; call .Lr2b_n8_x2; call .Lr2b_n7_j0; jmp .Lr2b_n0_x4

.size flock_r2_octa_b_pair2_soa, .-flock_r2_octa_b_pair2_soa
.purgem r2b_n0_step
.purgem r2b_n8_body
.purgem r2b_n1_fn
.purgem r2b_n2_fn
.purgem r2b_n3_fn
.purgem r2b_n4_fn
.purgem r2b_n5_fn
.purgem r2b_n6_fn
.purgem r2b_n7_fn

.section .rodata
.p2align 2
.Ljtab_r2_b_win:
    .long .Lr2b_w2 - .Ljtab_r2_b_win, .Lr2b_w3 - .Ljtab_r2_b_win, .Lr2b_w4 - .Ljtab_r2_b_win, .Lr2b_w5 - .Ljtab_r2_b_win
    .long .Lr2b_w6 - .Ljtab_r2_b_win, .Lr2b_w7 - .Ljtab_r2_b_win, .Lr2b_w8 - .Ljtab_r2_b_win, .Lr2b_w9 - .Ljtab_r2_b_win
    .long .Lr2b_w10 - .Ljtab_r2_b_win, .Lr2b_w11 - .Ljtab_r2_b_win, .Lr2b_w12 - .Ljtab_r2_b_win, .Lr2b_w13 - .Ljtab_r2_b_win
    .long .Lr2b_w14 - .Ljtab_r2_b_win, .Lr2b_w15 - .Ljtab_r2_b_win, .Lr2b_w16 - .Ljtab_r2_b_win, .Lr2b_w17 - .Ljtab_r2_b_win
    .long .Lr2b_w18 - .Ljtab_r2_b_win, .Lr2b_w19 - .Ljtab_r2_b_win, .Lr2b_w20 - .Ljtab_r2_b_win, .Lr2b_w21 - .Ljtab_r2_b_win
    .long .Lr2b_w22 - .Ljtab_r2_b_win, .Lr2b_w23 - .Ljtab_r2_b_win, .Lr2b_w24 - .Ljtab_r2_b_win, .Lr2b_w25 - .Ljtab_r2_b_win
    .long .Lr2b_w26 - .Ljtab_r2_b_win, .Lr2b_w27 - .Ljtab_r2_b_win, .Lr2b_w28 - .Ljtab_r2_b_win, .Lr2b_w29 - .Ljtab_r2_b_win
.p2align 2
.Ljtab_r2_b_pair:
    .long .Lr2b_p2 - .Ljtab_r2_b_pair, .Lr2b_p4 - .Ljtab_r2_b_pair, .Lr2b_p6 - .Ljtab_r2_b_pair, .Lr2b_p8 - .Ljtab_r2_b_pair
    .long .Lr2b_p10 - .Ljtab_r2_b_pair, .Lr2b_p12 - .Ljtab_r2_b_pair, .Lr2b_p14 - .Ljtab_r2_b_pair, .Lr2b_p16 - .Ljtab_r2_b_pair
    .long .Lr2b_p18 - .Ljtab_r2_b_pair, .Lr2b_p20 - .Ljtab_r2_b_pair, .Lr2b_p22 - .Ljtab_r2_b_pair, .Lr2b_p24 - .Ljtab_r2_b_pair
    .long .Lr2b_p26 - .Ljtab_r2_b_pair, .Lr2b_p28 - .Ljtab_r2_b_pair
.text
