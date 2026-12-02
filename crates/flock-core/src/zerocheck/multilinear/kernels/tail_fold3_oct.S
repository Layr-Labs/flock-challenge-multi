// SPDX-License-Identifier: Apache-2.0 OR MIT
// Slice TAILv1 (`TAIL_LV1_DIRECT_ASM`): Zero-spill, 0-GFNI-red, 1:1 P5:P05 Golden Cove RS
// direct-ASM kernel for `fold3_oct_and_message_lookahead_wtab_x86` (`OUT_LM=B7=A31=true`).
// RDI = &mut TailFold3Ctx (64B-aligned): r[0..6](+0), r64[0..6](+448), kv0/1/6/7(+896),
// poly(+1152), acc[0..7](+1216, stride 192), tmp[0..15](+2752), ptrs/n_iters/nt_out(+3776).
// Clobbers: flags,rax,rcx,rdx,rsi,r8..r11,k1,k2,zmm0..31. Preserves rbx,rbp,r12..r15,rsp. No vzeroupper.
.text

.macro tf3_pf4 base, off
    prefetcht0 [\base+\off]; prefetcht0 [\base+\off+64]; prefetcht0 [\base+\off+128]; prefetcht0 [\base+\off+192]
.endm
.macro tf3_pf3 base, off
    prefetcht0 [\base+\off]; prefetcht0 [\base+\off+64]; prefetcht0 [\base+\off+128]
.endm
.macro tf3_tr4
    vshufi64x2 zmm4, zmm0, zmm1, 0x44; vshufi64x2 zmm5, zmm0, zmm1, 0xEE
    vshufi64x2 zmm6, zmm2, zmm3, 0x44; vshufi64x2 zmm7, zmm2, zmm3, 0xEE
    vshufi64x2 zmm0, zmm4, zmm6, 0x88; vshufi64x2 zmm1, zmm4, zmm6, 0xDD
    vshufi64x2 zmm2, zmm5, zmm7, 0x88; vshufi64x2 zmm3, zmm5, zmm7, 0xDD
.endm
.macro tf3_mul_acc2 x0, y0, x1, y1, acc_off
    vmovdqa64 zmm12, [rdi+\acc_off]; vmovdqa64 zmm13, [rdi+\acc_off+64]; vmovdqa64 zmm14, [rdi+\acc_off+128]
    vpclmulqdq zmm8, \x0, \y0, 0x01; vpclmulqdq zmm9, \x0, \y0, 0x10
    vpclmulqdq zmm4, \x0, \y0, 0x00; vpclmulqdq zmm5, \x1, \y1, 0x00
    vpclmulqdq zmm10, \x1, \y1, 0x01; vpternlogq zmm14, zmm8, zmm9, 0x96
    vpclmulqdq zmm11, \x1, \y1, 0x10
    vpclmulqdq zmm8, \x0, \y0, 0x11; vpternlogq zmm12, zmm4, zmm5, 0x96; vmovdqa64 [rdi+\acc_off], zmm12
    vpclmulqdq zmm9, \x1, \y1, 0x11; vpternlogq zmm14, zmm10, zmm11, 0x96; vmovdqa64 [rdi+\acc_off+128], zmm14
    vpternlogq zmm13, zmm8, zmm9, 0x96; vmovdqa64 [rdi+\acc_off+64], zmm13
.endm
// Same as tf3_mul_acc2, interleaving 4 XOR preps of next acc inputs (d0..d3 = src ^ [rdi+o0..o3]) 1:1 with CLMULs 0..3!
.macro tf3_mul_acc2_prep x0, y0, x1, y1, acc_off, d0, s0, o0, d1, s1, o1, d2, s2, o2, d3, s3, o3
    vmovdqa64 zmm12, [rdi+\acc_off]; vmovdqa64 zmm13, [rdi+\acc_off+64]; vmovdqa64 zmm14, [rdi+\acc_off+128]
    vpclmulqdq zmm8, \x0, \y0, 0x01; vpxorq \d0, \s0, [rdi+\o0]
    vpclmulqdq zmm9, \x0, \y0, 0x10; vpxorq \d1, \s1, [rdi+\o1]
    vpclmulqdq zmm4, \x0, \y0, 0x00; vpxorq \d2, \s2, [rdi+\o2]
    vpclmulqdq zmm5, \x1, \y1, 0x00; vpxorq \d3, \s3, [rdi+\o3]
    vpclmulqdq zmm10, \x1, \y1, 0x01; vpternlogq zmm14, zmm8, zmm9, 0x96
    vpclmulqdq zmm11, \x1, \y1, 0x10
    vpclmulqdq zmm8, \x0, \y0, 0x11; vpternlogq zmm12, zmm4, zmm5, 0x96; vmovdqa64 [rdi+\acc_off], zmm12
    vpclmulqdq zmm9, \x1, \y1, 0x11; vpternlogq zmm14, zmm10, zmm11, 0x96; vmovdqa64 [rdi+\acc_off+128], zmm14
    vpternlogq zmm13, zmm8, zmm9, 0x96; vmovdqa64 [rdi+\acc_off+64], zmm13
.endm

// Zero-steal 1:1 P5:P05 split-basis fold32_oct_regs_to_4_split (GFNI_RED=false).
.p2align 6
.Ltail_fold32_split:
    vpxorq zmm8, zmm0, zmm1
    vpclmulqdq zmm11, zmm8, zmm16, 0x00; vpxorq zmm9, zmm0, zmm2
    vpclmulqdq zmm12, zmm8, zmm23, 0x01; vpxorq zmm10, zmm0, zmm4
    vpclmulqdq zmm13, zmm8, zmm16, 0x10; vpternlogq zmm2, zmm8, zmm3, 0x96
    vpclmulqdq zmm14, zmm8, zmm23, 0x11; vpternlogq zmm8, zmm4, zmm5, 0x96
    vpclmulqdq zmm1,  zmm9, zmm17, 0x00; vpternlogq zmm0, zmm11, zmm12, 0x96
    vpclmulqdq zmm3,  zmm9, zmm24, 0x01; vpxorq zmm7, zmm6, zmm7
    vpclmulqdq zmm15, zmm9, zmm17, 0x10; vpxorq zmm13, zmm13, zmm14
    vpclmulqdq zmm31, zmm9, zmm24, 0x11; vpternlogq zmm7, zmm4, zmm5, 0x96
    vpclmulqdq zmm5,  zmm2, zmm18, 0x00; vpternlogq zmm0, zmm1, zmm3, 0x96
    vpclmulqdq zmm11, zmm2, zmm25, 0x01; vpternlogq zmm9, zmm4, zmm6, 0x96
    vpclmulqdq zmm12, zmm2, zmm18, 0x10; vpternlogq zmm13, zmm15, zmm31, 0x96
    vpclmulqdq zmm14, zmm2, zmm25, 0x11; vpxorq zmm7, zmm2, zmm7
    vpclmulqdq zmm1,  zmm10, zmm19, 0x00; vpternlogq zmm0, zmm5, zmm11, 0x96
    vpclmulqdq zmm3,  zmm10, zmm26, 0x01
    vpclmulqdq zmm15, zmm10, zmm19, 0x10; vpternlogq zmm13, zmm12, zmm14, 0x96
    vpclmulqdq zmm31, zmm10, zmm26, 0x11
    vpclmulqdq zmm5,  zmm8, zmm20, 0x00; vpternlogq zmm0, zmm1, zmm3, 0x96
    vpclmulqdq zmm11, zmm8, zmm27, 0x01
    vpclmulqdq zmm12, zmm8, zmm20, 0x10; vpternlogq zmm13, zmm15, zmm31, 0x96
    vpclmulqdq zmm14, zmm8, zmm27, 0x11
    vpclmulqdq zmm1,  zmm9, zmm21, 0x00; vpternlogq zmm0, zmm5, zmm11, 0x96
    vpclmulqdq zmm3,  zmm9, zmm28, 0x01
    vpclmulqdq zmm15, zmm9, zmm21, 0x10; vpternlogq zmm13, zmm12, zmm14, 0x96
    vpclmulqdq zmm31, zmm9, zmm28, 0x11
    vpclmulqdq zmm5,  zmm7, zmm22, 0x00; vpternlogq zmm0, zmm1, zmm3, 0x96
    vpclmulqdq zmm11, zmm7, zmm29, 0x01
    vpclmulqdq zmm12, zmm7, zmm22, 0x10; vpternlogq zmm13, zmm15, zmm31, 0x96
    vpclmulqdq zmm14, zmm7, zmm29, 0x11
    vpternlogq zmm13, zmm12, zmm14, 0x96
    vpslldq zmm1, zmm13, 8; vpternlogq zmm0, zmm5, zmm11, 0x96
    vpclmulqdq zmm2, zmm13, zmm30, 0x01
    vpternlogq zmm0, zmm1, zmm2, 0x96
    ret

.p2align 6
.Ltail_step8:
    xor ecx, ecx; mov rax, r8; lea rdx, [r8+1792]
.p2align 4
.Ltail_fa_loop:
    tf3_pf4 r8, 4096
    vmovdqu64 zmm0, [rax]; vmovdqu64 zmm1, [rax+64]; vmovdqu64 zmm2, [rax+128]; vmovdqu64 zmm3, [rax+192]
    vmovdqu64 zmm4, [rax+256]; vmovdqu64 zmm5, [rax+320]; vmovdqu64 zmm6, [rax+384]; vmovdqu64 zmm7{k1}{z}, [rdx]
    call .Ltail_fold32_split
    tf3_pf4 r8, 4352
    vmovdqa64 [rsi+rcx], zmm0
    add rax, 448; add rdx, 48; add r8, 512; add rcx, 64; cmp rcx, 256; jne .Ltail_fa_loop
    sub r8, 64
    vmovdqa64 zmm0, [rsi]; vmovdqa64 zmm1, [rsi+64]; vmovdqa64 zmm2, [rsi+128]; vmovdqa64 zmm3, [rsi+192]
    tf3_tr4
    test r14, r14; jnz .Ltail_st_a_nt
    vmovdqu64 [r10], zmm0; vmovdqu64 [r10+64], zmm1; vmovdqu64 [r10+128], zmm2; vmovdqu64 [r10+192], zmm3
    jmp .Ltail_mul_aw
.Ltail_st_a_nt:
    vmovntdq [r10], zmm0; vmovntdq [r10+64], zmm1; vmovntdq [r10+128], zmm2; vmovntdq [r10+192], zmm3
.Ltail_mul_aw:
    vmovdqu64 zmm14, [r12]; vmovdqu64 zmm15, [r12+64]
    vpclmulqdq zmm4, zmm0, zmm14, 0x00; vpclmulqdq zmm5, zmm0, zmm15, 0x01
    vpclmulqdq zmm6, zmm0, zmm14, 0x10; vpclmulqdq zmm7, zmm0, zmm15, 0x11
    vpclmulqdq zmm8, zmm1, zmm14, 0x00; vpxorq zmm4, zmm4, zmm5
    vpclmulqdq zmm9, zmm1, zmm15, 0x01; vpxorq zmm6, zmm6, zmm7
    vpclmulqdq zmm10, zmm1, zmm14, 0x10; vpclmulqdq zmm11, zmm1, zmm15, 0x11
    vpslldq zmm5, zmm6, 8; vpclmulqdq zmm7, zmm6, zmm30, 0x01
    vpclmulqdq zmm6, zmm2, zmm14, 0x00; vpxorq zmm8, zmm8, zmm9
    vpclmulqdq zmm9, zmm2, zmm15, 0x01; vpxorq zmm10, zmm10, zmm11
    vpclmulqdq zmm12, zmm2, zmm14, 0x10; vpternlogq zmm4, zmm5, zmm7, 0x96; vmovdqa64 [rsi], zmm4
    vpclmulqdq zmm13, zmm2, zmm15, 0x11
    vpslldq zmm5, zmm10, 8; vpclmulqdq zmm7, zmm10, zmm30, 0x01
    vpclmulqdq zmm4, zmm3, zmm14, 0x00; vpxorq zmm6, zmm6, zmm9
    vpclmulqdq zmm9, zmm3, zmm15, 0x01; vpxorq zmm12, zmm12, zmm13
    vpclmulqdq zmm10, zmm3, zmm14, 0x10; vpternlogq zmm8, zmm5, zmm7, 0x96; vmovdqa64 [rsi+64], zmm8
    vpclmulqdq zmm11, zmm3, zmm15, 0x11
    vpslldq zmm5, zmm12, 8; vpxorq zmm4, zmm4, zmm9
    vpclmulqdq zmm7, zmm12, zmm30, 0x01; vpxorq zmm10, zmm10, zmm11
    vpslldq zmm12, zmm10, 8; vpternlogq zmm6, zmm5, zmm7, 0x96; vmovdqa64 [rsi+128], zmm6
    vpclmulqdq zmm7, zmm10, zmm30, 0x01
    vpternlogq zmm4, zmm12, zmm7, 0x96; vmovdqa64 [rsi+192], zmm4

    xor ecx, ecx
.p2align 4
.Ltail_fb_loop:
    tf3_pf4 r9, 3584
    vmovdqu64 zmm2, [r9]; vmovdqu64 zmm3, [r9+64]; vmovdqu64 zmm4, [r9+128]; vmovdqu64 zmm5, [r9+192]
    vmovdqu64 zmm8, [r9+256]; vmovdqu64 zmm9, [r9+320]; vmovdqu64 zmm10, [r9+384]; vmovdqa64 zmm11, [rdi+1088]
    valignq zmm0, zmm8, [rdi+896], 6; valignq zmm1, zmm9, [rdi+960], 6
    valignq zmm6, zmm10, zmm8, 6; vmovdqa64 zmm6{k2}, [rdi+1024]
    vshufi64x2 zmm7, zmm9, zmm10, 0xEC; valignq zmm7, zmm11, zmm7, 2
    call .Ltail_fold32_split
    tf3_pf3 r9, 3840
    vmovdqa64 [rsi+rcx+256], zmm0
    add r9, 448; add rcx, 64; cmp rcx, 256; jne .Ltail_fb_loop
    vmovdqa64 zmm0, [rsi+256]; vmovdqa64 zmm1, [rsi+320]; vmovdqa64 zmm2, [rsi+384]; vmovdqa64 zmm3, [rsi+448]
    tf3_tr4
    vmovdqa64 [rsi+256], zmm0; vmovdqa64 [rsi+320], zmm1; vmovdqa64 [rsi+384], zmm2; vmovdqa64 [rsi+448], zmm3
    test r14, r14; jnz .Ltail_st_b_nt
    vmovdqu64 [r11], zmm0; vmovdqu64 [r11+64], zmm1; vmovdqu64 [r11+128], zmm2; vmovdqu64 [r11+192], zmm3
    jmp .Ltail_step8_done
.Ltail_st_b_nt:
    vmovntdq [r11], zmm0; vmovntdq [r11+64], zmm1; vmovntdq [r11+128], zmm2; vmovntdq [r11+192], zmm3
.Ltail_step8_done:
    add r10, 256; add r11, 256; add r12, 128
    ret

.p2align 6
.globl flock_tail_fold3_oct_step16
.hidden flock_tail_fold3_oct_step16
.type flock_tail_fold3_oct_step16,@function
flock_tail_fold3_oct_step16:
    push r12; push r13; push r14
    vmovdqa64 zmm16, [rdi];     vmovdqa64 zmm17, [rdi+64];  vmovdqa64 zmm18, [rdi+128]; vmovdqa64 zmm19, [rdi+192]
    vmovdqa64 zmm20, [rdi+256]; vmovdqa64 zmm21, [rdi+320]; vmovdqa64 zmm22, [rdi+384]
    vmovdqa64 zmm23, [rdi+448]; vmovdqa64 zmm24, [rdi+512]; vmovdqa64 zmm25, [rdi+576]; vmovdqa64 zmm26, [rdi+640]
    vmovdqa64 zmm27, [rdi+704]; vmovdqa64 zmm28, [rdi+768]; vmovdqa64 zmm29, [rdi+832]; vmovdqa64 zmm30, [rdi+1152]
    mov eax, 0x3F; kmovw k1, eax; mov eax, 0xC0; kmovw k2, eax
    mov r8, [rdi+3776]; mov r9, [rdi+3784]; mov r10, [rdi+3792]; mov r11, [rdi+3800]
    mov r12, [rdi+3808]; mov r13, [rdi+3816]; mov r14, [rdi+3824]
    test r13, r13; jz .Ltail_done

.p2align 4
.Ltail_iter_loop:
    lea rsi, [rdi+2752]; call .Ltail_step8
    lea rsi, [rdi+3264]; call .Ltail_step8

    // acc[0]: (a1w, b1, c1w, d1) in zmm0..3 | prep acc[1] (0^1) into (zmm6,7,15,31)
    vmovdqa64 zmm0, [rdi+2816]; vmovdqa64 zmm1, [rdi+3072]; vmovdqa64 zmm2, [rdi+3328]; vmovdqa64 zmm3, [rdi+3584]
    tf3_mul_acc2_prep zmm0, zmm1, zmm2, zmm3, 1216, zmm6, zmm0, 2752, zmm7, zmm1, 3008, zmm15, zmm2, 3264, zmm31, zmm3, 3520
    // acc[1]: (0^1) in (zmm6,7,15,31) | prep acc[6] o=(1^3) into zmm0..3 (zmm0..3 hold a1w,b1,c1w,d1!)
    tf3_mul_acc2_prep zmm6, zmm7, zmm15, zmm31, 1408, zmm0, zmm0, 2944, zmm1, zmm1, 3200, zmm2, zmm2, 3456, zmm3, zmm3, 3712
    // Save o=(1^3) into dead 1-slots (+2816, +3072, +3328, +3584), load (a3w,b3,c3w,d3) -> zmm0..3
    vmovdqa64 [rdi+2816], zmm0; vmovdqa64 [rdi+3072], zmm1; vmovdqa64 [rdi+3328], zmm2; vmovdqa64 [rdi+3584], zmm3
    vmovdqa64 zmm0, [rdi+2944]; vmovdqa64 zmm1, [rdi+3200]; vmovdqa64 zmm2, [rdi+3456]; vmovdqa64 zmm3, [rdi+3712]
    // acc[2]: (3) in zmm0..3 | prep acc[3] (2^3) into (zmm6,7,15,31)
    tf3_mul_acc2_prep zmm0, zmm1, zmm2, zmm3, 1600, zmm6, zmm0, 2880, zmm7, zmm1, 3136, zmm15, zmm2, 3392, zmm31, zmm3, 3648
    // acc[3]: (2^3) in (zmm6,7,15,31)
    vmovdqa64 zmm0, [rdi+2880]; vmovdqa64 zmm1, [rdi+3136]; vmovdqa64 zmm2, [rdi+3392]; vmovdqa64 zmm3, [rdi+3648]
    tf3_mul_acc2 zmm6, zmm7, zmm15, zmm31, 1792
    // acc[4]: (2) in zmm0..3 | prep acc[5] e=(0^2) into (zmm6,7,15,31)
    tf3_mul_acc2_prep zmm0, zmm1, zmm2, zmm3, 1984, zmm6, zmm0, 2752, zmm7, zmm1, 3008, zmm15, zmm2, 3264, zmm31, zmm3, 3520
    // acc[5]: e=(0^2) in (zmm6,7,15,31) | prep acc[7] e^o into zmm0..3 (o saved at +2816,+3072,+3328,+3584!)
    tf3_mul_acc2_prep zmm6, zmm7, zmm15, zmm31, 2176, zmm0, zmm6, 2816, zmm1, zmm7, 3072, zmm2, zmm15, 3328, zmm3, zmm31, 3584
    // acc[6]: o in (zmm6,7,15,31), acc[7]: e^o ALREADY in zmm0..3!
    vmovdqa64 zmm6, [rdi+2816]; vmovdqa64 zmm7, [rdi+3072]; vmovdqa64 zmm15, [rdi+3328]; vmovdqa64 zmm31, [rdi+3584]
    tf3_mul_acc2 zmm6, zmm7, zmm15, zmm31, 2368
    tf3_mul_acc2 zmm0, zmm1, zmm2, zmm3, 2560

    dec r13; jnz .Ltail_iter_loop
.Ltail_done:
    test r14, r14; jz .Ltail_ret
    sfence
.Ltail_ret:
    pop r14; pop r13; pop r12
    ret
.size flock_tail_fold3_oct_step16, .-flock_tail_fold3_oct_step16

.purgem tf3_pf4; .purgem tf3_pf3; .purgem tf3_tr4; .purgem tf3_mul_acc2; .purgem tf3_mul_acc2_prep
