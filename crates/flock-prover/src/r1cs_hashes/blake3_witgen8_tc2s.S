// Fused zero-reload AVX-512 TC2 octa-row projection wrapper (blocks 2..=29).
// Replaces the 28-way monomorphized Rust wrapper `project_octa_tc2_uop_row_inner`:
// - Loads `ar_row[0..7]` ONCE (into zmm0..7) and `br_row[0..7]` ONCE (into zmm8..15),
//   fusing A-pack, `tr8x16_and_row_zmm`, B-stage, and B-pack with zero reloads.
// - Keeps `OCTA_PACK_INDEX_ROW` pinned in zmm21 across all 8 `_rs` kernel calls
//   and keeps `m`/`p`/`ar_row`/`a_dst`/`b_stage`/`b_dst`/`pair_buf`/`p_base`/`p_s_lo`/`p_s_hi`
//   pinned in GPRs across all 8 steps (all `_rs` kernels preserve every GPR and zmm21).
//
// Signature (SysV AMD64):
//   flock_tc2s_row(blk: rdi, a_dst: rsi, b_dst: rdx, ar_row: rcx, br_row: r8, extra: r9)
//   Tc2sExtra: +0 compact_z, +8 z_stride_bytes, +16 b_stage, +24 ab_pend,
//              +32 m, +40 out_bias, +48 out_stride
//   AbPend:    +0 v[8], +512 base, +520 stride, +528 cq, +529 live, +530 tc2, +536 tc2_base

.section .rodata
.p2align 6
.Ltc2s_TC_COLUMN:
    .byte 0,16,32,48,8,24,40,56,1,17,33,49,9,25,41,57
    .byte 2,18,34,50,10,26,42,58,3,19,35,51,11,27,43,59
    .byte 4,20,36,52,12,28,44,60,5,21,37,53,13,29,45,61
    .byte 6,22,38,54,14,30,46,62,7,23,39,55,15,31,47,63
.Ltc2s_TC_INDEX_ROW:
    .byte 0,16,32,48,8,24,40,56,1,17,33,49,9,25,41,57
    .byte 2,18,34,50,10,26,42,58,3,19,35,51,11,27,43,59
    .byte 4,20,36,52,12,28,44,60,5,21,37,53,13,29,45,61
    .byte 6,22,38,54,14,30,46,62,7,23,39,55,15,31,47,63
.Ltc2s_TC_INDEX_REV_ROW:
    .byte 7,23,39,55,15,31,47,63,6,22,38,54,14,30,46,62
    .byte 5,21,37,53,13,29,45,61,4,20,36,52,12,28,44,60
    .byte 3,19,35,51,11,27,43,59,2,18,34,50,10,26,42,58
    .byte 1,17,33,49,9,25,41,57,0,16,32,48,8,24,40,56
.Ltc2s_OCTA_ROT0:
    .byte 0,8,16,24,32,40,48,56,1,9,17,25,33,41,49,57
    .byte 2,10,18,26,34,42,50,58,3,11,19,27,35,43,51,59
    .byte 4,12,20,28,36,44,52,60,5,13,21,29,37,45,53,61
    .byte 6,14,22,30,38,46,54,62,7,15,23,31,39,47,55,63
.Ltc2s_OCTA_ROT1:
    .byte 1,9,17,25,33,41,49,57,2,10,18,26,34,42,50,58
    .byte 3,11,19,27,35,43,51,59,4,12,20,28,36,44,52,60
    .byte 5,13,21,29,37,45,53,61,6,14,22,30,38,46,54,62
    .byte 7,15,23,31,39,47,55,63,0,8,16,24,32,40,48,56
.Ltc2s_OCTA_ROT2:
    .byte 2,10,18,26,34,42,50,58,3,11,19,27,35,43,51,59
    .byte 4,12,20,28,36,44,52,60,5,13,21,29,37,45,53,61
    .byte 6,14,22,30,38,46,54,62,7,15,23,31,39,47,55,63
    .byte 0,8,16,24,32,40,48,56,1,9,17,25,33,41,49,57
.Ltc2s_OCTA_ROT3:
    .byte 3,11,19,27,35,43,51,59,4,12,20,28,36,44,52,60
    .byte 5,13,21,29,37,45,53,61,6,14,22,30,38,46,54,62
    .byte 7,15,23,31,39,47,55,63,0,8,16,24,32,40,48,56
    .byte 1,9,17,25,33,41,49,57,2,10,18,26,34,42,50,58
.Ltc2s_OCTA_ROT4:
    .byte 4,12,20,28,36,44,52,60,5,13,21,29,37,45,53,61
    .byte 6,14,22,30,38,46,54,62,7,15,23,31,39,47,55,63
    .byte 0,8,16,24,32,40,48,56,1,9,17,25,33,41,49,57
    .byte 2,10,18,26,34,42,50,58,3,11,19,27,35,43,51,59
.Ltc2s_OCTA_ROT5:
    .byte 5,13,21,29,37,45,53,61,6,14,22,30,38,46,54,62
    .byte 7,15,23,31,39,47,55,63,0,8,16,24,32,40,48,56
    .byte 1,9,17,25,33,41,49,57,2,10,18,26,34,42,50,58
    .byte 3,11,19,27,35,43,51,59,4,12,20,28,36,44,52,60
.Ltc2s_OCTA_ROT6:
    .byte 6,14,22,30,38,46,54,62,7,15,23,31,39,47,55,63
    .byte 0,8,16,24,32,40,48,56,1,9,17,25,33,41,49,57
    .byte 2,10,18,26,34,42,50,58,3,11,19,27,35,43,51,59
    .byte 4,12,20,28,36,44,52,60,5,13,21,29,37,45,53,61
.Ltc2s_OCTA_ROT7:
    .byte 7,15,23,31,39,47,55,63,0,8,16,24,32,40,48,56
    .byte 1,9,17,25,33,41,49,57,2,10,18,26,34,42,50,58
    .byte 3,11,19,27,35,43,51,59,4,12,20,28,36,44,52,60
    .byte 5,13,21,29,37,45,53,61,6,14,22,30,38,46,54,62
.p2align 3
.Ltc2s_BASIS:    .quad 0x0102040810204080
.Ltc2s_RANK21:   .quad 0x1f8b41829622aacc
.Ltc2s_SUB_2:   .quad 0x311c0f331a0c303f
.Ltc2s_SUB_3:   .quad 0x19061a0c0a1c141f
.Ltc2s_SUB_4:   .quad 0x0f030509060a0c08
.Ltc2s_SUB_5:   .quad 0x0000070501060204
.Ltc2s_SUB_9:   .quad 0x8c38f0cc58300cfc
.Ltc2s_SUB_10:   .quad 0x98605830503828f8
.Ltc2s_SUB_11:   .quad 0xf0c0a09060503010
.Ltc2s_SUB_12:   .quad 0x0000e0a080604020
.p2align 2
.Ltc2s_jtab:
    .long .Ltc2s_blk2 - .Ltc2s_jtab
    .long .Ltc2s_blk3 - .Ltc2s_jtab
    .long .Ltc2s_blk4 - .Ltc2s_jtab
    .long .Ltc2s_blk5 - .Ltc2s_jtab
    .long .Ltc2s_blk6 - .Ltc2s_jtab
    .long .Ltc2s_blk7 - .Ltc2s_jtab
    .long .Ltc2s_blk8 - .Ltc2s_jtab
    .long .Ltc2s_blk9 - .Ltc2s_jtab
    .long .Ltc2s_blk10 - .Ltc2s_jtab
    .long .Ltc2s_blk11 - .Ltc2s_jtab
    .long .Ltc2s_blk12 - .Ltc2s_jtab
    .long .Ltc2s_blk13 - .Ltc2s_jtab
    .long .Ltc2s_blk14 - .Ltc2s_jtab
    .long .Ltc2s_blk15 - .Ltc2s_jtab
    .long .Ltc2s_blk16 - .Ltc2s_jtab
    .long .Ltc2s_blk17 - .Ltc2s_jtab
    .long .Ltc2s_blk18 - .Ltc2s_jtab
    .long .Ltc2s_blk19 - .Ltc2s_jtab
    .long .Ltc2s_blk20 - .Ltc2s_jtab
    .long .Ltc2s_blk21 - .Ltc2s_jtab
    .long .Ltc2s_blk22 - .Ltc2s_jtab
    .long .Ltc2s_blk23 - .Ltc2s_jtab
    .long .Ltc2s_blk24 - .Ltc2s_jtab
    .long .Ltc2s_blk25 - .Ltc2s_jtab
    .long .Ltc2s_blk26 - .Ltc2s_jtab
    .long .Ltc2s_blk27 - .Ltc2s_jtab
    .long .Ltc2s_blk28 - .Ltc2s_jtab
    .long .Ltc2s_blk29 - .Ltc2s_jtab

.text
// Pack dense B row from zmm(8+j) into [rsp + 512 + 64*j]
.macro tc2_bp_dense j
    vgf2p8affineqb zmm1, zmm16, zmm\j, 0
    vgf2p8affineqb zmm1, zmm17, zmm1, 0
    vpermb zmm1, zmm18, zmm1
    vmovdqa64 [rsp + 512 + 64*(\j - 8)], zmm1
.endm

// Pack partial_prep B row from zmm(8+j) with subset constant label
.macro tc2_bp_part j, sublbl
    vgf2p8affineqb zmm1, zmm16, zmm\j, 0xff
    vpbroadcastq zmm2, QWORD PTR [rip + \sublbl]
    vgf2p8affineqb zmm1, zmm2, zmm1, 0
    vpermb zmm1, zmm18, zmm1
    vmovdqa64 [rsp + 512 + 64*(\j - 8)], zmm1
.endm

// Pack mode 6/7 or 13/14 B row from zmm(8+j)
.macro tc2_bp_idx j, idxlbl
    vmovdqa64 zmm1, [rip + \idxlbl]
    vpermb zmm1, zmm1, zmm\j
    vpternlogq zmm1, zmm1, zmm1, 0x55
    vmovdqa64 [rsp + 512 + 64*(\j - 8)], zmm1
.endm

// Stage B row from zmm(8+j) into [r14 + off]
.macro tc2_bst0 j, off
    vpermb zmm0, zmm21, zmm\j
    vmovdqu64 [r14 + \off], zmm0
.endm

.macro tc2_bstr j, rotlbl, off
    vmovdqa64 zmm0, [rip + \rotlbl]
    vpermb zmm0, zmm0, zmm\j
    vmovdqu64 [r14 + \off], zmm0
.endm

// Emit A NT line for step j (zmm21 = OCTA_PACK_INDEX_ROW)
.macro tc2_pub_a j
    vpermb zmm0, zmm21, [r12 + 64*\j]
    vmovntdq [r13 + 64*\j], zmm0
.endm

// Emit B paced NT line: [r14 + st_off] -> [r15 + dst_off]
.macro tc2_pub_b st_off, dst_off
    vmovdqa64 zmm0, [r14 + \st_off]
    vmovntdq [r15 + \dst_off], zmm0
.endm

// Emit pending ab_inner NT line for step j (blk >= 3)
.macro tc2_pend j
.if \j == 0
    vmovdqa64 zmm0, [rbp]
    vmovntdq [r8], zmm0
.elseif (\j & 1) == 0
    add r8, r11
    vmovdqa64 zmm0, [rbp + 64*\j]
    vmovntdq [r8], zmm0
.else
    vmovdqa64 zmm0, [rbp + 64*\j]
    vmovntdq [r8 + r9], zmm0
.endif
.endm

// Kernel call helper: sets rdi/rsi/rdx from k, optional rcx, calls sym
.macro tc2_call k, sym, rc=0
.if \k == 0
    mov rdi, rsp
    lea rsi, [rsp + 512]
    mov rdx, rbx
.else
    lea rdi, [rsp + 64*\k]
    lea rsi, [rsp + 512 + 64*\k]
    lea rdx, [rbx + 1152*\k]
.endif
.if \rc == 1
    mov rcx, rbx
.elseif \rc == 2
    lea rcx, [rbx + 10240]
.elseif \rc == 3
    lea rcx, [rbx + 13376]
.endif
    call \sym
.endm

.p2align 6
.globl flock_tc2s_row
.hidden flock_tc2s_row
.type flock_tc2s_row,@function
flock_tc2s_row:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rsp
    sub rsp, 1600
    and rsp, -64
    mov [rsp + 1536], rax
    mov [rsp + 1544], rdi
    mov [rsp + 1552], r9
    mov r13, rsi
    mov r15, rdx
    mov r12, rcx
    mov r14, [r9 + 16]
    mov rbp, [r9 + 24]
    mov rbx, [r9 + 32]
    lea r10, [rsp + 1024]

    // Fused head: load ar_row[0..7] once into zmm0..7
    vmovdqa64 zmm0, [r12]
    vmovdqa64 zmm1, [r12 + 64]
    vmovdqa64 zmm2, [r12 + 128]
    vmovdqa64 zmm3, [r12 + 192]
    vmovdqa64 zmm4, [r12 + 256]
    vmovdqa64 zmm5, [r12 + 320]
    vmovdqa64 zmm6, [r12 + 384]
    vmovdqa64 zmm7, [r12 + 448]

    vpbroadcastq zmm16, QWORD PTR [rip + .Ltc2s_BASIS]
    vpbroadcastq zmm17, QWORD PTR [rip + .Ltc2s_RANK21]
    vmovdqa64 zmm18, [rip + .Ltc2s_TC_COLUMN]

    // Pack ap[0..7] into [rsp + 0..448] (2-wide interleaved)
    vgf2p8affineqb zmm19, zmm16, zmm0, 0
    vgf2p8affineqb zmm20, zmm16, zmm1, 0
    vgf2p8affineqb zmm19, zmm17, zmm19, 0
    vgf2p8affineqb zmm20, zmm17, zmm20, 0
    vpermb zmm19, zmm18, zmm19
    vpermb zmm20, zmm18, zmm20
    vmovdqa64 [rsp],      zmm19
    vmovdqa64 [rsp + 64], zmm20

    vgf2p8affineqb zmm19, zmm16, zmm2, 0
    vgf2p8affineqb zmm20, zmm16, zmm3, 0
    vgf2p8affineqb zmm19, zmm17, zmm19, 0
    vgf2p8affineqb zmm20, zmm17, zmm20, 0
    vpermb zmm19, zmm18, zmm19
    vpermb zmm20, zmm18, zmm20
    vmovdqa64 [rsp + 128], zmm19
    vmovdqa64 [rsp + 192], zmm20

    vgf2p8affineqb zmm19, zmm16, zmm4, 0
    vgf2p8affineqb zmm20, zmm16, zmm5, 0
    vgf2p8affineqb zmm19, zmm17, zmm19, 0
    vgf2p8affineqb zmm20, zmm17, zmm20, 0
    vpermb zmm19, zmm18, zmm19
    vpermb zmm20, zmm18, zmm20
    vmovdqa64 [rsp + 256], zmm19
    vmovdqa64 [rsp + 320], zmm20

    vgf2p8affineqb zmm19, zmm16, zmm6, 0
    vgf2p8affineqb zmm20, zmm16, zmm7, 0
    vgf2p8affineqb zmm19, zmm17, zmm19, 0
    vgf2p8affineqb zmm20, zmm17, zmm20, 0
    vpermb zmm19, zmm18, zmm19
    vpermb zmm20, zmm18, zmm20
    vmovdqa64 [rsp + 384], zmm19
    vmovdqa64 [rsp + 448], zmm20

    // Load br_row[0..7] once into zmm8..15 and fuse z = ar_row & br_row
    vmovdqa64 zmm8,  [r8]
    vmovdqa64 zmm9,  [r8 + 64]
    vmovdqa64 zmm10, [r8 + 128]
    vmovdqa64 zmm11, [r8 + 192]
    vmovdqa64 zmm12, [r8 + 256]
    vmovdqa64 zmm13, [r8 + 320]
    vmovdqa64 zmm14, [r8 + 384]
    vmovdqa64 zmm15, [r8 + 448]

    vpandq zmm0, zmm0, zmm8
    vpandq zmm1, zmm1, zmm9
    vpandq zmm2, zmm2, zmm10
    vpandq zmm3, zmm3, zmm11
    vpandq zmm4, zmm4, zmm12
    vpandq zmm5, zmm5, zmm13
    vpandq zmm6, zmm6, zmm14
    vpandq zmm7, zmm7, zmm15

    // tr8x8_qword_zmm(zmm0..7) -> store compact_z[0..7] (preserves zmm8..18!)
    mov rax, [r9]
    mov rdx, [r9 + 8]
    vpunpcklqdq zmm19, zmm0, zmm1
    vpunpckhqdq zmm20, zmm0, zmm1
    vpunpcklqdq zmm22, zmm2, zmm3
    vpunpckhqdq zmm23, zmm2, zmm3
    vpunpcklqdq zmm24, zmm4, zmm5
    vpunpckhqdq zmm25, zmm4, zmm5
    vpunpcklqdq zmm26, zmm6, zmm7
    vpunpckhqdq zmm27, zmm6, zmm7

    vshufi64x2 zmm0, zmm19, zmm22, 0x44
    vshufi64x2 zmm1, zmm19, zmm22, 0xee
    vshufi64x2 zmm2, zmm24, zmm26, 0x44
    vshufi64x2 zmm3, zmm24, zmm26, 0xee
    vshufi64x2 zmm4, zmm20, zmm23, 0x44
    vshufi64x2 zmm5, zmm20, zmm23, 0xee
    vshufi64x2 zmm6, zmm25, zmm27, 0x44
    vshufi64x2 zmm7, zmm25, zmm27, 0xee

    vshufi64x2 zmm19, zmm0, zmm2, 0x88
    vshufi64x2 zmm20, zmm4, zmm6, 0x88
    vshufi64x2 zmm22, zmm0, zmm2, 0xdd
    vshufi64x2 zmm23, zmm4, zmm6, 0xdd
    vshufi64x2 zmm24, zmm1, zmm3, 0x88
    vshufi64x2 zmm25, zmm5, zmm7, 0x88
    vshufi64x2 zmm26, zmm1, zmm3, 0xdd
    vshufi64x2 zmm27, zmm5, zmm7, 0xdd

    vmovdqu64 [rax], zmm19
    add rax, rdx
    vmovdqu64 [rax], zmm20
    add rax, rdx
    vmovdqu64 [rax], zmm22
    add rax, rdx
    vmovdqu64 [rax], zmm23
    add rax, rdx
    vmovdqu64 [rax], zmm24
    add rax, rdx
    vmovdqu64 [rax], zmm25
    add rax, rdx
    vmovdqu64 [rax], zmm26
    add rax, rdx
    vmovdqu64 [rax], zmm27

    // Pin OCTA_PACK_INDEX_ROW in zmm21 and load AbPend stream strides into r8/r9/r11
    vmovdqa64 zmm21, [rip + .Ltc2s_OCTA_ROT0]
    mov r8,  [rbp + 512]
    mov r9,  [rbp + 520]
    shl r9,  11
    mov r11, r9
    shl r11, 5

    // Jump to block handler (blk = rdi in 2..=29)
    lea rax, [rip + .Ltc2s_jtab]
    movsxd rcx, DWORD PTR [rax + rdi*4 - 8]
    add rax, rcx
    jmp rax

.p2align 4
.Ltc2s_blk2:
    tc2_bst0 10, 0
    tc2_bp_dense 10
    tc2_bst0 11, 64
    tc2_bp_dense 11
    tc2_bst0 12, 128
    tc2_bp_dense 12
    tc2_bstr 13, .Ltc2s_OCTA_ROT7, 192
    tc2_bp_idx 13, .Ltc2s_TC_INDEX_ROW
    tc2_bst0 14, 200
    tc2_bp_dense 14
    tc2_bst0 15, 264
    tc2_bp_dense 15
    tc2_pub_a 0
    tc2_call 7, flock_family19_mixedp20_first_rs, 1
    tc2_pub_a 1
    tc2_call 6, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 2
    tc2_call 4, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 3
    tc2_pub_b 0, 0
    tc2_call 3, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 4
    tc2_pub_b 64, 64
    tc2_call 2, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 5
    tc2_pub_b 128, 128
    tc2_call 5, flock_partial_gpr_free7_next_rs, 2
    tc2_pub_a 6
    tc2_pub_b 192, 192
    tc2_pub_a 7
    tc2_pub_b 256, 256
    vmovdqa64 zmm0, [r14 + 320]
    vmovdqa64 [r14], zmm0
    jmp .Ltc2s_epilogue_pend
.p2align 4
.Ltc2s_blk3:
    tc2_bst0 8, 8
    tc2_bp_dense 8
    tc2_bstr 9, .Ltc2s_OCTA_ROT6, 64
    tc2_bp_idx 9, .Ltc2s_TC_INDEX_ROW
    tc2_bst0 10, 80
    tc2_bp_dense 10
    tc2_bst0 11, 144
    tc2_bp_dense 11
    tc2_bst0 12, 208
    tc2_bp_part 12, .Ltc2s_SUB_9
    tc2_bstr 13, .Ltc2s_OCTA_ROT5, 256
    tc2_bp_part 13, .Ltc2s_SUB_5
    tc2_bst0 14, 280
    tc2_bp_dense 14
    tc2_bst0 15, 344
    tc2_bp_dense 15
    tc2_pub_a 0
    tc2_pend 0
    tc2_call 7, flock_family19_mixedp20_first_rs, 1
    tc2_pub_a 1
    tc2_pend 1
    tc2_call 6, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 2
    tc2_pub_b 0, 320
    tc2_pend 2
    tc2_call 3, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 3
    tc2_pub_b 64, 384
    tc2_pend 3
    tc2_call 2, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 4
    tc2_pub_b 128, 448
    tc2_pend 4
    tc2_call 0, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 5
    tc2_pub_b 192, 512
    tc2_pend 5
    tc2_call 5, flock_partial_gpr_free5_next_rs, 2
    tc2_pub_a 6
    tc2_pub_b 256, 576
    tc2_pend 6
    tc2_call 4, flock_partial_gpr_free2_next_rs, 3
    tc2_pub_a 7
    tc2_pub_b 320, 640
    vmovdqa64 zmm0, [r14 + 384]
    vmovdqa64 [r14], zmm0
    tc2_pend 7
    tc2_call 1, flock_partial_gpr_free6_next_rs, 2
    jmp .Ltc2s_epilogue_pend
.p2align 4
.Ltc2s_blk4:
    tc2_bst0 8, 24
    tc2_bp_part 8, .Ltc2s_SUB_9
    tc2_bstr 9, .Ltc2s_OCTA_ROT5, 72
    tc2_bp_part 9, .Ltc2s_SUB_5
    tc2_bst0 10, 96
    tc2_bp_dense 10
    tc2_bst0 11, 160
    tc2_bp_dense 11
    tc2_bst0 12, 224
    tc2_bp_part 12, .Ltc2s_SUB_10
    tc2_bstr 13, .Ltc2s_OCTA_ROT4, 264
    tc2_bp_part 13, .Ltc2s_SUB_4
    tc2_bst0 14, 296
    tc2_bp_dense 14
    tc2_bst0 15, 360
    tc2_bp_dense 15
    tc2_pub_a 0
    tc2_pend 0
    tc2_call 7, flock_family19_mixedp20_first_rs, 1
    tc2_pub_a 1
    tc2_pend 1
    tc2_call 6, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 2
    tc2_pub_b 0, 704
    tc2_pend 2
    tc2_call 3, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 3
    tc2_pub_b 64, 768
    tc2_pend 3
    tc2_call 2, flock_family19_mixedp20_next_rs, 0
    tc2_pub_a 4
    tc2_pub_b 128, 832
    tc2_pend 4
    tc2_call 5, flock_partial_gpr_free4_next_rs, 2
    tc2_pub_a 5
    tc2_pub_b 192, 896
    tc2_pend 5
    tc2_call 4, flock_partial_gpr_free3_next_rs, 3
    tc2_pub_a 6
    tc2_pub_b 256, 960
    tc2_pend 6
    tc2_call 1, flock_partial_gpr_free5_next_rs, 2
    tc2_pub_a 7
    tc2_pub_b 320, 1024
    vmovdqa64 zmm0, [r14 + 384]
    vmovdqa64 [r14], zmm0
    tc2_pend 7
    tc2_call 0, flock_partial_gpr_free2_next_rs, 3
    jmp .Ltc2s_epilogue_pend
.p2align 4
.Ltc2s_blk5:
    tc2_bst0 8, 40
    tc2_bp_part 8, .Ltc2s_SUB_11
    tc2_bstr 9, .Ltc2s_OCTA_ROT3, 72
    tc2_bp_part 9, .Ltc2s_SUB_3
    tc2_bst0 10, 112
    tc2_bp_dense 10
    tc2_bst0 11, 176
    tc2_bp_dense 11
    tc2_bst0 12, 240
    tc2_bp_part 12, .Ltc2s_SUB_12
    tc2_bstr 13, .Ltc2s_OCTA_ROT2, 264
    tc2_bp_part 13, .Ltc2s_SUB_2
    tc2_bst0 14, 312
    tc2_bp_dense 14
    tc2_bst0 15, 376
    tc2_bp_dense 15
    tc2_pub_a 0
    tc2_pend 0
    tc2_call 7, flock_family19_mixedp20_first_rs, 1
    tc2_pub_a 1
    tc2_pend 1
    tc2_call 6, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 2
    tc2_pub_b 0, 1088
    tc2_pend 2
    tc2_call 3, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 3
    tc2_pub_b 64, 1152
    tc2_pend 3
    tc2_call 2, flock_family19_mixedp20_next_rs, 0
    tc2_pub_a 4
    tc2_pub_b 128, 1216
    tc2_pend 4
    tc2_call 5, flock_partial_gpr_free2_next_rs, 2
    tc2_pub_a 5
    tc2_pub_b 192, 1280
    tc2_pend 5
    tc2_call 4, flock_partial_gpr_free5_next_rs, 3
    tc2_pub_a 6
    tc2_pub_b 256, 1344
    tc2_pend 6
    tc2_call 1, flock_partial_gpr_free3_next_rs, 2
    tc2_pub_a 7
    tc2_pub_b 320, 1408
    vmovdqa64 zmm0, [r14 + 384]
    vmovdqa64 [r14], zmm0
    tc2_pend 7
    tc2_call 0, flock_partial_gpr_free4_next_rs, 3
    jmp .Ltc2s_epilogue_pend
.p2align 4
.Ltc2s_blk6:
    tc2_bst0 8, 56
    tc2_bp_part 8, .Ltc2s_SUB_12
    tc2_bstr 9, .Ltc2s_OCTA_ROT2, 80
    tc2_bp_part 9, .Ltc2s_SUB_2
    tc2_bst0 10, 128
    tc2_bp_dense 10
    tc2_bst0 11, 192
    tc2_bp_dense 11
    tc2_bst0 12, 256
    tc2_bp_idx 12, .Ltc2s_TC_INDEX_REV_ROW
    tc2_bstr 13, .Ltc2s_OCTA_ROT1, 272
    tc2_bp_dense 13
    tc2_bst0 14, 328
    tc2_bp_dense 14
    tc2_bst0 15, 392
    tc2_bp_dense 15
    tc2_pub_a 0
    tc2_pend 0
    tc2_call 7, flock_family19_mixedp20_first_rs, 1
    tc2_pub_a 1
    tc2_pub_b 0, 1472
    tc2_pend 1
    tc2_call 6, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 2
    tc2_pub_b 64, 1536
    tc2_pend 2
    tc2_call 5, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 3
    tc2_pub_b 128, 1600
    tc2_pend 3
    tc2_call 3, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 4
    tc2_pub_b 192, 1664
    tc2_pend 4
    tc2_call 2, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 5
    tc2_pub_b 256, 1728
    tc2_pend 5
    tc2_call 4, flock_partial_gpr_free6_next_rs, 3
    tc2_pub_a 6
    tc2_pub_b 320, 1792
    tc2_pend 6
    tc2_call 1, flock_partial_gpr_free2_next_rs, 2
    tc2_pub_a 7
    tc2_pub_b 384, 1856
    vmovdqa64 zmm0, [r14 + 448]
    vmovdqa64 [r14], zmm0
    tc2_pend 7
    tc2_call 0, flock_partial_gpr_free5_next_rs, 3
    jmp .Ltc2s_epilogue_pend
.p2align 4
.Ltc2s_blk7:
    tc2_bst0 8, 8
    tc2_bp_idx 8, .Ltc2s_TC_INDEX_REV_ROW
    tc2_bst0 9, 16
    tc2_bp_dense 9
    tc2_bst0 10, 80
    tc2_bp_dense 10
    tc2_bst0 11, 144
    tc2_bp_dense 11
    tc2_bstr 12, .Ltc2s_OCTA_ROT7, 208
    tc2_bp_idx 12, .Ltc2s_TC_INDEX_ROW
    tc2_bst0 13, 216
    tc2_bp_dense 13
    tc2_bst0 14, 280
    tc2_bp_dense 14
    tc2_bst0 15, 344
    tc2_bp_dense 15
    tc2_pub_a 0
    tc2_pend 0
    tc2_call 7, flock_family19_mixedp20_first_rs, 1
    tc2_pub_a 1
    tc2_pend 1
    tc2_call 6, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 2
    tc2_pub_b 0, 1920
    tc2_pend 2
    tc2_call 5, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 3
    tc2_pub_b 64, 1984
    tc2_pend 3
    tc2_call 3, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 4
    tc2_pub_b 128, 2048
    tc2_pend 4
    tc2_call 2, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 5
    tc2_pub_b 192, 2112
    tc2_pend 5
    tc2_call 1, flock_family19_mixedp20_next_rs, 0
    tc2_pub_a 6
    tc2_pub_b 256, 2176
    tc2_pend 6
    tc2_call 4, flock_partial_gpr_free7_next_rs, 2
    tc2_pub_a 7
    tc2_pub_b 320, 2240
    vmovdqa64 zmm0, [r14 + 384]
    vmovdqa64 [r14], zmm0
    tc2_pend 7
    tc2_call 0, flock_partial_gpr_free7_next_rs, 3
    jmp .Ltc2s_epilogue_pend
.p2align 4
.Ltc2s_blk8:
    tc2_bstr 8, .Ltc2s_OCTA_ROT7, 24
    tc2_bp_idx 8, .Ltc2s_TC_INDEX_ROW
    tc2_bst0 9, 32
    tc2_bp_dense 9
    tc2_bst0 10, 96
    tc2_bp_dense 10
    tc2_bst0 11, 160
    tc2_bp_dense 11
    tc2_bstr 12, .Ltc2s_OCTA_ROT6, 216
    tc2_bp_idx 12, .Ltc2s_TC_INDEX_ROW
    tc2_bst0 13, 232
    tc2_bp_dense 13
    tc2_bst0 14, 296
    tc2_bp_dense 14
    tc2_bst0 15, 360
    tc2_bp_part 15, .Ltc2s_SUB_9
    tc2_pub_a 0
    tc2_pend 0
    tc2_call 6, flock_family19_mixedp20_first_rs, 1
    tc2_pub_a 1
    tc2_pend 1
    tc2_call 5, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 2
    tc2_pub_b 0, 2304
    tc2_pend 2
    tc2_call 3, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 3
    tc2_pub_b 64, 2368
    tc2_pend 3
    tc2_call 2, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 4
    tc2_pub_b 128, 2432
    tc2_pend 4
    tc2_call 1, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 5
    tc2_pub_b 192, 2496
    tc2_pend 5
    tc2_call 7, flock_partial_gpr_free2_next_rs, 3
    tc2_pub_a 6
    tc2_pub_b 256, 2560
    tc2_pend 6
    tc2_call 4, flock_partial_gpr_free6_next_rs, 2
    tc2_pub_a 7
    tc2_pub_b 320, 2624
    vmovdqa64 zmm0, [r14 + 384]
    vmovdqa64 [r14], zmm0
    tc2_pend 7
    tc2_call 0, flock_partial_gpr_free7_next_rs, 0
    jmp .Ltc2s_epilogue_pend
.p2align 4
.Ltc2s_blk9:
    tc2_bstr 8, .Ltc2s_OCTA_ROT5, 24
    tc2_bp_part 8, .Ltc2s_SUB_5
    tc2_bst0 9, 48
    tc2_bp_dense 9
    tc2_bst0 10, 112
    tc2_bp_dense 10
    tc2_bst0 11, 176
    tc2_bp_part 11, .Ltc2s_SUB_10
    tc2_bstr 12, .Ltc2s_OCTA_ROT4, 216
    tc2_bp_part 12, .Ltc2s_SUB_4
    tc2_bst0 13, 248
    tc2_bp_dense 13
    tc2_bst0 14, 312
    tc2_bp_dense 14
    tc2_bst0 15, 376
    tc2_bp_part 15, .Ltc2s_SUB_10
    tc2_pub_a 0
    tc2_pend 0
    tc2_call 6, flock_family19_mixedp20_first_rs, 1
    tc2_pub_a 1
    tc2_pend 1
    tc2_call 5, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 2
    tc2_pub_b 0, 2688
    tc2_pend 2
    tc2_call 2, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 3
    tc2_pub_b 64, 2752
    tc2_pend 3
    tc2_call 1, flock_family19_mixedp20_next_rs, 0
    tc2_pub_a 4
    tc2_pub_b 128, 2816
    tc2_pend 4
    tc2_call 7, flock_partial_gpr_free3_next_rs, 3
    tc2_pub_a 5
    tc2_pub_b 192, 2880
    tc2_pend 5
    tc2_call 4, flock_partial_gpr_free4_next_rs, 2
    tc2_pub_a 6
    tc2_pub_b 256, 2944
    tc2_pend 6
    tc2_call 3, flock_partial_gpr_free3_next_rs, 3
    tc2_pub_a 7
    tc2_pub_b 320, 3008
    vmovdqa64 zmm0, [r14 + 384]
    vmovdqa64 [r14], zmm0
    tc2_pend 7
    tc2_call 0, flock_partial_gpr_free5_next_rs, 2
    jmp .Ltc2s_epilogue_pend
.p2align 4
.Ltc2s_blk10:
    tc2_bstr 8, .Ltc2s_OCTA_ROT4, 32
    tc2_bp_part 8, .Ltc2s_SUB_4
    tc2_bst0 9, 64
    tc2_bp_dense 9
    tc2_bst0 10, 128
    tc2_bp_dense 10
    tc2_bst0 11, 192
    tc2_bp_part 11, .Ltc2s_SUB_11
    tc2_bstr 12, .Ltc2s_OCTA_ROT3, 224
    tc2_bp_part 12, .Ltc2s_SUB_3
    tc2_bst0 13, 264
    tc2_bp_dense 13
    tc2_bst0 14, 328
    tc2_bp_dense 14
    tc2_bst0 15, 392
    tc2_bp_part 15, .Ltc2s_SUB_12
    tc2_pub_a 0
    tc2_pend 0
    tc2_call 6, flock_family19_mixedp20_first_rs, 1
    tc2_pub_a 1
    tc2_pend 1
    tc2_call 5, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 2
    tc2_pub_b 0, 3072
    tc2_pend 2
    tc2_call 2, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 3
    tc2_pub_b 64, 3136
    tc2_pend 3
    tc2_call 1, flock_family19_mixedp20_next_rs, 0
    tc2_pub_a 4
    tc2_pub_b 128, 3200
    tc2_pend 4
    tc2_call 7, flock_partial_gpr_free5_next_rs, 3
    tc2_pub_a 5
    tc2_pub_b 192, 3264
    tc2_pend 5
    tc2_call 4, flock_partial_gpr_free3_next_rs, 2
    tc2_pub_a 6
    tc2_pub_b 256, 3328
    tc2_pend 6
    tc2_call 3, flock_partial_gpr_free4_next_rs, 3
    tc2_pub_a 7
    tc2_pub_b 320, 3392
    vmovdqa64 zmm0, [r14 + 384]
    vmovdqa64 [r14], zmm0
    tc2_pend 7
    tc2_call 0, flock_partial_gpr_free4_next_rs, 2
    jmp .Ltc2s_epilogue_pend
.p2align 4
.Ltc2s_blk11:
    tc2_bstr 8, .Ltc2s_OCTA_ROT2, 32
    tc2_bp_part 8, .Ltc2s_SUB_2
    tc2_bst0 9, 80
    tc2_bp_dense 9
    tc2_bst0 10, 144
    tc2_bp_dense 10
    tc2_bst0 11, 208
    tc2_bp_idx 11, .Ltc2s_TC_INDEX_REV_ROW
    tc2_bstr 12, .Ltc2s_OCTA_ROT1, 224
    tc2_bp_dense 12
    tc2_bst0 13, 280
    tc2_bp_dense 13
    tc2_bst0 14, 344
    tc2_bp_dense 14
    tc2_bst0 15, 408
    tc2_bp_idx 15, .Ltc2s_TC_INDEX_REV_ROW
    tc2_pub_a 0
    tc2_pend 0
    tc2_call 6, flock_family19_mixedp20_first_rs, 1
    tc2_pub_a 1
    tc2_pend 1
    tc2_call 5, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 2
    tc2_pub_b 0, 3456
    tc2_pend 2
    tc2_call 4, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 3
    tc2_pub_b 64, 3520
    tc2_pend 3
    tc2_call 2, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 4
    tc2_pub_b 128, 3584
    tc2_pend 4
    tc2_call 1, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 5
    tc2_pub_b 192, 3648
    tc2_pend 5
    tc2_call 7, flock_partial_gpr_free6_next_rs, 3
    tc2_pub_a 6
    tc2_pub_b 256, 3712
    tc2_pend 6
    tc2_call 3, flock_partial_gpr_free6_next_rs, 0
    tc2_pub_a 7
    tc2_pub_b 320, 3776
    vmovdqa64 zmm0, [r14 + 384]
    vmovdqa64 [r14], zmm0
    tc2_pend 7
    tc2_call 0, flock_partial_gpr_free2_next_rs, 2
    jmp .Ltc2s_epilogue_pend
.p2align 4
.Ltc2s_blk12:
    tc2_bstr 8, .Ltc2s_OCTA_ROT1, 40
    tc2_bp_dense 8
    tc2_bst0 9, 96
    tc2_bp_dense 9
    tc2_bst0 10, 160
    tc2_bp_dense 10
    tc2_bst0 11, 224
    tc2_bp_idx 11, .Ltc2s_TC_INDEX_REV_ROW
    tc2_bst0 12, 232
    tc2_bp_dense 12
    tc2_bst0 13, 296
    tc2_bp_dense 13
    tc2_bst0 14, 360
    tc2_bp_dense 14
    tc2_bstr 15, .Ltc2s_OCTA_ROT7, 424
    tc2_bp_idx 15, .Ltc2s_TC_INDEX_ROW
    tc2_pub_a 0
    tc2_pend 0
    tc2_call 6, flock_family19_mixedp20_first_rs, 1
    tc2_pub_a 1
    tc2_pend 1
    tc2_call 5, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 2
    tc2_pub_b 0, 3840
    tc2_pend 2
    tc2_call 4, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 3
    tc2_pub_b 64, 3904
    tc2_pend 3
    tc2_call 2, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 4
    tc2_pub_b 128, 3968
    tc2_pend 4
    tc2_call 1, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 5
    tc2_pub_b 192, 4032
    tc2_pend 5
    tc2_call 0, flock_family19_mixedp20_next_rs, 0
    tc2_pub_a 6
    tc2_pub_b 256, 4096
    tc2_pend 6
    tc2_call 7, flock_partial_gpr_free7_next_rs, 2
    tc2_pub_a 7
    tc2_pub_b 320, 4160
    vmovdqa64 zmm0, [r14 + 384]
    vmovdqa64 [r14], zmm0
    tc2_pend 7
    tc2_call 3, flock_partial_gpr_free7_next_rs, 3
    jmp .Ltc2s_epilogue_pend
.p2align 4
.Ltc2s_blk13:
    tc2_bst0 8, 48
    tc2_bp_dense 8
    tc2_bst0 9, 112
    tc2_bp_dense 9
    tc2_bst0 10, 176
    tc2_bp_dense 10
    tc2_bstr 11, .Ltc2s_OCTA_ROT6, 232
    tc2_bp_idx 11, .Ltc2s_TC_INDEX_ROW
    tc2_bst0 12, 248
    tc2_bp_dense 12
    tc2_bst0 13, 312
    tc2_bp_dense 13
    tc2_bst0 14, 376
    tc2_bp_dense 14
    tc2_bstr 15, .Ltc2s_OCTA_ROT6, 432
    tc2_bp_idx 15, .Ltc2s_TC_INDEX_ROW
    tc2_pub_a 0
    tc2_pend 0
    tc2_call 6, flock_family19_mixedp20_first_rs, 1
    tc2_pub_a 1
    tc2_pub_b 0, 4224
    tc2_pend 1
    tc2_call 5, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 2
    tc2_pub_b 64, 4288
    tc2_pend 2
    tc2_call 4, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 3
    tc2_pub_b 128, 4352
    tc2_pend 3
    tc2_call 2, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 4
    tc2_pub_b 192, 4416
    tc2_pend 4
    tc2_call 1, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 5
    tc2_pub_b 256, 4480
    tc2_pend 5
    tc2_call 0, flock_family19_mixedp20_next_rs, 0
    tc2_pub_a 6
    tc2_pub_b 320, 4544
    tc2_pend 6
    tc2_call 7, flock_partial_gpr_free6_next_rs, 2
    tc2_pub_a 7
    tc2_pub_b 384, 4608
    tc2_pend 7
    tc2_call 3, flock_partial_gpr_free6_next_rs, 0
    jmp .Ltc2s_epilogue_pend
.p2align 4
.Ltc2s_blk14:
    tc2_bst0 8, 0
    tc2_bp_dense 8
    tc2_bst0 9, 64
    tc2_bp_dense 9
    tc2_bst0 10, 128
    tc2_bp_part 10, .Ltc2s_SUB_9
    tc2_bstr 11, .Ltc2s_OCTA_ROT5, 176
    tc2_bp_part 11, .Ltc2s_SUB_5
    tc2_bst0 12, 200
    tc2_bp_dense 12
    tc2_bst0 13, 264
    tc2_bp_dense 13
    tc2_bst0 14, 328
    tc2_bp_part 14, .Ltc2s_SUB_10
    tc2_bstr 15, .Ltc2s_OCTA_ROT4, 368
    tc2_bp_part 15, .Ltc2s_SUB_4
    tc2_pub_a 0
    tc2_pend 0
    tc2_call 5, flock_family19_mixedp20_first_rs, 1
    tc2_pub_a 1
    tc2_pend 1
    tc2_call 4, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 2
    tc2_pub_b 0, 4672
    tc2_pend 2
    tc2_call 1, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 3
    tc2_pub_b 64, 4736
    tc2_pend 3
    tc2_call 0, flock_family19_mixedp20_next_rs, 0
    tc2_pub_a 4
    tc2_pub_b 128, 4800
    tc2_pend 4
    tc2_call 7, flock_partial_gpr_free4_next_rs, 2
    tc2_pub_a 5
    tc2_pub_b 192, 4864
    tc2_pend 5
    tc2_call 6, flock_partial_gpr_free3_next_rs, 3
    tc2_pub_a 6
    tc2_pub_b 256, 4928
    tc2_pend 6
    tc2_call 3, flock_partial_gpr_free5_next_rs, 2
    tc2_pub_a 7
    tc2_pub_b 320, 4992
    vmovdqa64 zmm0, [r14 + 384]
    vmovdqa64 [r14], zmm0
    tc2_pend 7
    tc2_call 2, flock_partial_gpr_free2_next_rs, 3
    jmp .Ltc2s_epilogue_pend
.p2align 4
.Ltc2s_blk15:
    tc2_bst0 8, 16
    tc2_bp_dense 8
    tc2_bst0 9, 80
    tc2_bp_dense 9
    tc2_bst0 10, 144
    tc2_bp_part 10, .Ltc2s_SUB_11
    tc2_bstr 11, .Ltc2s_OCTA_ROT3, 176
    tc2_bp_part 11, .Ltc2s_SUB_3
    tc2_bst0 12, 216
    tc2_bp_dense 12
    tc2_bst0 13, 280
    tc2_bp_dense 13
    tc2_bst0 14, 344
    tc2_bp_part 14, .Ltc2s_SUB_11
    tc2_bstr 15, .Ltc2s_OCTA_ROT3, 376
    tc2_bp_part 15, .Ltc2s_SUB_3
    tc2_pub_a 0
    tc2_pend 0
    tc2_call 5, flock_family19_mixedp20_first_rs, 1
    tc2_pub_a 1
    tc2_pend 1
    tc2_call 4, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 2
    tc2_pub_b 0, 5056
    tc2_pend 2
    tc2_call 1, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 3
    tc2_pub_b 64, 5120
    tc2_pend 3
    tc2_call 0, flock_family19_mixedp20_next_rs, 0
    tc2_pub_a 4
    tc2_pub_b 128, 5184
    tc2_pend 4
    tc2_call 7, flock_partial_gpr_free3_next_rs, 2
    tc2_pub_a 5
    tc2_pub_b 192, 5248
    tc2_pend 5
    tc2_call 6, flock_partial_gpr_free4_next_rs, 3
    tc2_pub_a 6
    tc2_pub_b 256, 5312
    tc2_pend 6
    tc2_call 3, flock_partial_gpr_free3_next_rs, 2
    tc2_pub_a 7
    tc2_pub_b 320, 5376
    vmovdqa64 zmm0, [r14 + 384]
    vmovdqa64 [r14], zmm0
    tc2_pend 7
    tc2_call 2, flock_partial_gpr_free4_next_rs, 3
    jmp .Ltc2s_epilogue_pend
.p2align 4
.Ltc2s_blk16:
    tc2_bst0 8, 32
    tc2_bp_dense 8
    tc2_bst0 9, 96
    tc2_bp_dense 9
    tc2_bst0 10, 160
    tc2_bp_part 10, .Ltc2s_SUB_12
    tc2_bstr 11, .Ltc2s_OCTA_ROT2, 184
    tc2_bp_part 11, .Ltc2s_SUB_2
    tc2_bst0 12, 232
    tc2_bp_dense 12
    tc2_bst0 13, 296
    tc2_bp_dense 13
    tc2_bst0 14, 360
    tc2_bp_idx 14, .Ltc2s_TC_INDEX_REV_ROW
    tc2_bstr 15, .Ltc2s_OCTA_ROT1, 376
    tc2_bp_dense 15
    tc2_pub_a 0
    tc2_pend 0
    tc2_call 7, flock_family19_mixedp20_first_rs, 1
    tc2_pub_a 1
    tc2_pend 1
    tc2_call 5, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 2
    tc2_pub_b 0, 5440
    tc2_pend 2
    tc2_call 4, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 3
    tc2_pub_b 64, 5504
    tc2_pend 3
    tc2_call 1, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 4
    tc2_pub_b 128, 5568
    tc2_pend 4
    tc2_call 0, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 5
    tc2_pub_b 192, 5632
    tc2_pend 5
    tc2_call 6, flock_partial_gpr_free6_next_rs, 3
    tc2_pub_a 6
    tc2_pub_b 256, 5696
    tc2_pend 6
    tc2_call 3, flock_partial_gpr_free2_next_rs, 2
    tc2_pub_a 7
    tc2_pub_b 320, 5760
    vmovdqa64 zmm0, [r14 + 384]
    vmovdqa64 [r14], zmm0
    tc2_pend 7
    tc2_call 2, flock_partial_gpr_free5_next_rs, 3
    jmp .Ltc2s_epilogue_pend
.p2align 4
.Ltc2s_blk17:
    tc2_bst0 8, 48
    tc2_bp_dense 8
    tc2_bst0 9, 112
    tc2_bp_dense 9
    tc2_bst0 10, 176
    tc2_bp_idx 10, .Ltc2s_TC_INDEX_REV_ROW
    tc2_bst0 11, 184
    tc2_bp_dense 11
    tc2_bst0 12, 248
    tc2_bp_dense 12
    tc2_bst0 13, 312
    tc2_bp_dense 13
    tc2_bst0 14, 376
    tc2_bp_idx 14, .Ltc2s_TC_INDEX_REV_ROW
    tc2_bst0 15, 384
    tc2_bp_dense 15
    tc2_pub_a 0
    tc2_pend 0
    tc2_call 7, flock_family19_mixedp20_first_rs, 1
    tc2_pub_a 1
    tc2_pub_b 0, 5824
    tc2_pend 1
    tc2_call 5, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 2
    tc2_pub_b 64, 5888
    tc2_pend 2
    tc2_call 4, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 3
    tc2_pub_b 128, 5952
    tc2_pend 3
    tc2_call 3, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 4
    tc2_pub_b 192, 6016
    tc2_pend 4
    tc2_call 1, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 5
    tc2_pub_b 256, 6080
    tc2_pend 5
    tc2_call 0, flock_family19_mixedp20_next_rs, 0
    tc2_pub_a 6
    tc2_pub_b 320, 6144
    tc2_pend 6
    tc2_call 6, flock_partial_gpr_free7_next_rs, 3
    tc2_pub_a 7
    tc2_pub_b 384, 6208
    tc2_pend 7
    tc2_call 2, flock_partial_gpr_free7_next_rs, 0
    jmp .Ltc2s_epilogue_pend
.p2align 4
.Ltc2s_blk18:
    tc2_bst0 8, 0
    tc2_bp_dense 8
    tc2_bst0 9, 64
    tc2_bp_dense 9
    tc2_bstr 10, .Ltc2s_OCTA_ROT7, 128
    tc2_bp_idx 10, .Ltc2s_TC_INDEX_ROW
    tc2_bst0 11, 136
    tc2_bp_dense 11
    tc2_bst0 12, 200
    tc2_bp_dense 12
    tc2_bst0 13, 264
    tc2_bp_dense 13
    tc2_bstr 14, .Ltc2s_OCTA_ROT6, 320
    tc2_bp_idx 14, .Ltc2s_TC_INDEX_ROW
    tc2_bst0 15, 336
    tc2_bp_dense 15
    tc2_pub_a 0
    tc2_pend 0
    tc2_call 7, flock_family19_mixedp20_first_rs, 1
    tc2_pub_a 1
    tc2_pend 1
    tc2_call 5, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 2
    tc2_pub_b 0, 6272
    tc2_pend 2
    tc2_call 4, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 3
    tc2_pub_b 64, 6336
    tc2_pend 3
    tc2_call 3, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 4
    tc2_pub_b 128, 6400
    tc2_pend 4
    tc2_call 1, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 5
    tc2_pub_b 192, 6464
    tc2_pend 5
    tc2_call 0, flock_family19_mixedp20_next_rs, 0
    tc2_pub_a 6
    tc2_pub_b 256, 6528
    tc2_pend 6
    tc2_call 6, flock_partial_gpr_free6_next_rs, 2
    tc2_pub_a 7
    tc2_pub_b 320, 6592
    vmovdqa64 zmm0, [r14 + 384]
    vmovdqa64 [r14], zmm0
    tc2_pend 7
    tc2_call 2, flock_partial_gpr_free7_next_rs, 0
    jmp .Ltc2s_epilogue_pend
.p2align 4
.Ltc2s_blk19:
    tc2_bst0 8, 16
    tc2_bp_dense 8
    tc2_bst0 9, 80
    tc2_bp_part 9, .Ltc2s_SUB_9
    tc2_bstr 10, .Ltc2s_OCTA_ROT5, 128
    tc2_bp_part 10, .Ltc2s_SUB_5
    tc2_bst0 11, 152
    tc2_bp_dense 11
    tc2_bst0 12, 216
    tc2_bp_dense 12
    tc2_bst0 13, 280
    tc2_bp_part 13, .Ltc2s_SUB_9
    tc2_bstr 14, .Ltc2s_OCTA_ROT5, 328
    tc2_bp_part 14, .Ltc2s_SUB_5
    tc2_bst0 15, 352
    tc2_bp_dense 15
    tc2_pub_a 0
    tc2_pend 0
    tc2_call 7, flock_family19_mixedp20_first_rs, 1
    tc2_pub_a 1
    tc2_pend 1
    tc2_call 4, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 2
    tc2_pub_b 0, 6656
    tc2_pend 2
    tc2_call 3, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 3
    tc2_pub_b 64, 6720
    tc2_pend 3
    tc2_call 0, flock_family19_mixedp20_next_rs, 0
    tc2_pub_a 4
    tc2_pub_b 128, 6784
    tc2_pend 4
    tc2_call 6, flock_partial_gpr_free5_next_rs, 2
    tc2_pub_a 5
    tc2_pub_b 192, 6848
    tc2_pend 5
    tc2_call 5, flock_partial_gpr_free2_next_rs, 3
    tc2_pub_a 6
    tc2_pub_b 256, 6912
    tc2_pend 6
    tc2_call 2, flock_partial_gpr_free5_next_rs, 2
    tc2_pub_a 7
    tc2_pub_b 320, 6976
    vmovdqa64 zmm0, [r14 + 384]
    vmovdqa64 [r14], zmm0
    tc2_pend 7
    tc2_call 1, flock_partial_gpr_free2_next_rs, 3
    jmp .Ltc2s_epilogue_pend
.p2align 4
.Ltc2s_blk20:
    tc2_bst0 8, 32
    tc2_bp_dense 8
    tc2_bst0 9, 96
    tc2_bp_part 9, .Ltc2s_SUB_10
    tc2_bstr 10, .Ltc2s_OCTA_ROT4, 136
    tc2_bp_part 10, .Ltc2s_SUB_4
    tc2_bst0 11, 168
    tc2_bp_dense 11
    tc2_bst0 12, 232
    tc2_bp_dense 12
    tc2_bst0 13, 296
    tc2_bp_part 13, .Ltc2s_SUB_11
    tc2_bstr 14, .Ltc2s_OCTA_ROT3, 328
    tc2_bp_part 14, .Ltc2s_SUB_3
    tc2_bst0 15, 368
    tc2_bp_dense 15
    tc2_pub_a 0
    tc2_pend 0
    tc2_call 7, flock_family19_mixedp20_first_rs, 1
    tc2_pub_a 1
    tc2_pend 1
    tc2_call 4, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 2
    tc2_pub_b 0, 7040
    tc2_pend 2
    tc2_call 3, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 3
    tc2_pub_b 64, 7104
    tc2_pend 3
    tc2_call 0, flock_family19_mixedp20_next_rs, 0
    tc2_pub_a 4
    tc2_pub_b 128, 7168
    tc2_pend 4
    tc2_call 6, flock_partial_gpr_free3_next_rs, 2
    tc2_pub_a 5
    tc2_pub_b 192, 7232
    tc2_pend 5
    tc2_call 5, flock_partial_gpr_free4_next_rs, 3
    tc2_pub_a 6
    tc2_pub_b 256, 7296
    tc2_pend 6
    tc2_call 2, flock_partial_gpr_free4_next_rs, 2
    tc2_pub_a 7
    tc2_pub_b 320, 7360
    vmovdqa64 zmm0, [r14 + 384]
    vmovdqa64 [r14], zmm0
    tc2_pend 7
    tc2_call 1, flock_partial_gpr_free3_next_rs, 3
    jmp .Ltc2s_epilogue_pend
.p2align 4
.Ltc2s_blk21:
    tc2_bst0 8, 48
    tc2_bp_dense 8
    tc2_bst0 9, 112
    tc2_bp_part 9, .Ltc2s_SUB_12
    tc2_bstr 10, .Ltc2s_OCTA_ROT2, 136
    tc2_bp_part 10, .Ltc2s_SUB_2
    tc2_bst0 11, 184
    tc2_bp_dense 11
    tc2_bst0 12, 248
    tc2_bp_dense 12
    tc2_bst0 13, 312
    tc2_bp_part 13, .Ltc2s_SUB_12
    tc2_bstr 14, .Ltc2s_OCTA_ROT2, 336
    tc2_bp_part 14, .Ltc2s_SUB_2
    tc2_bst0 15, 384
    tc2_bp_dense 15
    tc2_pub_a 0
    tc2_pend 0
    tc2_call 7, flock_family19_mixedp20_first_rs, 1
    tc2_pub_a 1
    tc2_pub_b 0, 7424
    tc2_pend 1
    tc2_call 4, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 2
    tc2_pub_b 64, 7488
    tc2_pend 2
    tc2_call 3, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 3
    tc2_pub_b 128, 7552
    tc2_pend 3
    tc2_call 0, flock_family19_mixedp20_next_rs, 0
    tc2_pub_a 4
    tc2_pub_b 192, 7616
    tc2_pend 4
    tc2_call 6, flock_partial_gpr_free2_next_rs, 2
    tc2_pub_a 5
    tc2_pub_b 256, 7680
    tc2_pend 5
    tc2_call 5, flock_partial_gpr_free5_next_rs, 3
    tc2_pub_a 6
    tc2_pub_b 320, 7744
    tc2_pend 6
    tc2_call 2, flock_partial_gpr_free2_next_rs, 2
    tc2_pub_a 7
    tc2_pub_b 384, 7808
    tc2_pend 7
    tc2_call 1, flock_partial_gpr_free5_next_rs, 3
    jmp .Ltc2s_epilogue_pend
.p2align 4
.Ltc2s_blk22:
    tc2_bst0 8, 0
    tc2_bp_dense 8
    tc2_bst0 9, 64
    tc2_bp_idx 9, .Ltc2s_TC_INDEX_REV_ROW
    tc2_bstr 10, .Ltc2s_OCTA_ROT1, 80
    tc2_bp_dense 10
    tc2_bst0 11, 136
    tc2_bp_dense 11
    tc2_bst0 12, 200
    tc2_bp_dense 12
    tc2_bst0 13, 264
    tc2_bp_idx 13, .Ltc2s_TC_INDEX_REV_ROW
    tc2_bst0 14, 272
    tc2_bp_dense 14
    tc2_bst0 15, 336
    tc2_bp_dense 15
    tc2_pub_a 0
    tc2_pend 0
    tc2_call 7, flock_family19_mixedp20_first_rs, 1
    tc2_pub_a 1
    tc2_pend 1
    tc2_call 6, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 2
    tc2_pub_b 0, 7872
    tc2_pend 2
    tc2_call 4, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 3
    tc2_pub_b 64, 7936
    tc2_pend 3
    tc2_call 3, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 4
    tc2_pub_b 128, 8000
    tc2_pend 4
    tc2_call 2, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 5
    tc2_pub_b 192, 8064
    tc2_pend 5
    tc2_call 0, flock_family19_mixedp20_next_rs, 0
    tc2_pub_a 6
    tc2_pub_b 256, 8128
    tc2_pend 6
    tc2_call 5, flock_partial_gpr_free7_next_rs, 3
    tc2_pub_a 7
    tc2_pub_b 320, 8192
    vmovdqa64 zmm0, [r14 + 384]
    vmovdqa64 [r14], zmm0
    tc2_pend 7
    tc2_call 1, flock_partial_gpr_free6_next_rs, 0
    jmp .Ltc2s_epilogue_pend
.p2align 4
.Ltc2s_blk23:
    tc2_bst0 8, 16
    tc2_bp_dense 8
    tc2_bstr 9, .Ltc2s_OCTA_ROT7, 80
    tc2_bp_idx 9, .Ltc2s_TC_INDEX_ROW
    tc2_bst0 10, 88
    tc2_bp_dense 10
    tc2_bst0 11, 152
    tc2_bp_dense 11
    tc2_bst0 12, 216
    tc2_bp_dense 12
    tc2_bstr 13, .Ltc2s_OCTA_ROT7, 280
    tc2_bp_idx 13, .Ltc2s_TC_INDEX_ROW
    tc2_bst0 14, 288
    tc2_bp_dense 14
    tc2_bst0 15, 352
    tc2_bp_dense 15
    tc2_pub_a 0
    tc2_pend 0
    tc2_call 7, flock_family19_mixedp20_first_rs, 1
    tc2_pub_a 1
    tc2_pend 1
    tc2_call 6, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 2
    tc2_pub_b 0, 8256
    tc2_pend 2
    tc2_call 4, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 3
    tc2_pub_b 64, 8320
    tc2_pend 3
    tc2_call 3, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 4
    tc2_pub_b 128, 8384
    tc2_pend 4
    tc2_call 2, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 5
    tc2_pub_b 192, 8448
    tc2_pend 5
    tc2_call 0, flock_family19_mixedp20_next_rs, 0
    tc2_pub_a 6
    tc2_pub_b 256, 8512
    tc2_pend 6
    tc2_call 5, flock_partial_gpr_free7_next_rs, 2
    tc2_pub_a 7
    tc2_pub_b 320, 8576
    vmovdqa64 zmm0, [r14 + 384]
    vmovdqa64 [r14], zmm0
    tc2_pend 7
    tc2_call 1, flock_partial_gpr_free7_next_rs, 0
    jmp .Ltc2s_epilogue_pend
.p2align 4
.Ltc2s_blk24:
    tc2_bst0 8, 32
    tc2_bp_dense 8
    tc2_bstr 9, .Ltc2s_OCTA_ROT6, 88
    tc2_bp_idx 9, .Ltc2s_TC_INDEX_ROW
    tc2_bst0 10, 104
    tc2_bp_dense 10
    tc2_bst0 11, 168
    tc2_bp_dense 11
    tc2_bst0 12, 232
    tc2_bp_part 12, .Ltc2s_SUB_9
    tc2_bstr 13, .Ltc2s_OCTA_ROT5, 280
    tc2_bp_part 13, .Ltc2s_SUB_5
    tc2_bst0 14, 304
    tc2_bp_dense 14
    tc2_bst0 15, 368
    tc2_bp_dense 15
    tc2_pub_a 0
    tc2_pend 0
    tc2_call 7, flock_family19_mixedp20_first_rs, 1
    tc2_pub_a 1
    tc2_pend 1
    tc2_call 6, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 2
    tc2_pub_b 0, 8640
    tc2_pend 2
    tc2_call 3, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 3
    tc2_pub_b 64, 8704
    tc2_pend 3
    tc2_call 2, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 4
    tc2_pub_b 128, 8768
    tc2_pend 4
    tc2_call 0, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 5
    tc2_pub_b 192, 8832
    tc2_pend 5
    tc2_call 5, flock_partial_gpr_free5_next_rs, 2
    tc2_pub_a 6
    tc2_pub_b 256, 8896
    tc2_pend 6
    tc2_call 4, flock_partial_gpr_free2_next_rs, 3
    tc2_pub_a 7
    tc2_pub_b 320, 8960
    vmovdqa64 zmm0, [r14 + 384]
    vmovdqa64 [r14], zmm0
    tc2_pend 7
    tc2_call 1, flock_partial_gpr_free6_next_rs, 2
    jmp .Ltc2s_epilogue_pend
.p2align 4
.Ltc2s_blk25:
    tc2_bst0 8, 48
    tc2_bp_part 8, .Ltc2s_SUB_10
    tc2_bstr 9, .Ltc2s_OCTA_ROT4, 88
    tc2_bp_part 9, .Ltc2s_SUB_4
    tc2_bst0 10, 120
    tc2_bp_dense 10
    tc2_bst0 11, 184
    tc2_bp_dense 11
    tc2_bst0 12, 248
    tc2_bp_part 12, .Ltc2s_SUB_10
    tc2_bstr 13, .Ltc2s_OCTA_ROT4, 288
    tc2_bp_part 13, .Ltc2s_SUB_4
    tc2_bst0 14, 320
    tc2_bp_dense 14
    tc2_bst0 15, 384
    tc2_bp_dense 15
    tc2_pub_a 0
    tc2_pend 0
    tc2_call 7, flock_family19_mixedp20_first_rs, 1
    tc2_pub_a 1
    tc2_pub_b 0, 9024
    tc2_pend 1
    tc2_call 6, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 2
    tc2_pub_b 64, 9088
    tc2_pend 2
    tc2_call 3, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 3
    tc2_pub_b 128, 9152
    tc2_pend 3
    tc2_call 2, flock_family19_mixedp20_next_rs, 0
    tc2_pub_a 4
    tc2_pub_b 192, 9216
    tc2_pend 4
    tc2_call 5, flock_partial_gpr_free4_next_rs, 2
    tc2_pub_a 5
    tc2_pub_b 256, 9280
    tc2_pend 5
    tc2_call 4, flock_partial_gpr_free3_next_rs, 3
    tc2_pub_a 6
    tc2_pub_b 320, 9344
    tc2_pend 6
    tc2_call 1, flock_partial_gpr_free4_next_rs, 2
    tc2_pub_a 7
    tc2_pub_b 384, 9408
    tc2_pend 7
    tc2_call 0, flock_partial_gpr_free3_next_rs, 3
    jmp .Ltc2s_epilogue_pend
.p2align 4
.Ltc2s_blk26:
    tc2_bst0 8, 0
    tc2_bp_part 8, .Ltc2s_SUB_11
    tc2_bstr 9, .Ltc2s_OCTA_ROT3, 32
    tc2_bp_part 9, .Ltc2s_SUB_3
    tc2_bst0 10, 72
    tc2_bp_dense 10
    tc2_bst0 11, 136
    tc2_bp_dense 11
    tc2_bst0 12, 200
    tc2_bp_part 12, .Ltc2s_SUB_12
    tc2_bstr 13, .Ltc2s_OCTA_ROT2, 224
    tc2_bp_part 13, .Ltc2s_SUB_2
    tc2_bst0 14, 272
    tc2_bp_dense 14
    tc2_bst0 15, 336
    tc2_bp_dense 15
    tc2_pub_a 0
    tc2_pend 0
    tc2_call 7, flock_family19_mixedp20_first_rs, 1
    tc2_pub_a 1
    tc2_pend 1
    tc2_call 6, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 2
    tc2_pub_b 0, 9472
    tc2_pend 2
    tc2_call 3, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 3
    tc2_pub_b 64, 9536
    tc2_pend 3
    tc2_call 2, flock_family19_mixedp20_next_rs, 0
    tc2_pub_a 4
    tc2_pub_b 128, 9600
    tc2_pend 4
    tc2_call 5, flock_partial_gpr_free2_next_rs, 2
    tc2_pub_a 5
    tc2_pub_b 192, 9664
    tc2_pend 5
    tc2_call 4, flock_partial_gpr_free5_next_rs, 3
    tc2_pub_a 6
    tc2_pub_b 256, 9728
    tc2_pend 6
    tc2_call 1, flock_partial_gpr_free3_next_rs, 2
    tc2_pub_a 7
    tc2_pub_b 320, 9792
    vmovdqa64 zmm0, [r14 + 384]
    vmovdqa64 [r14], zmm0
    tc2_pend 7
    tc2_call 0, flock_partial_gpr_free4_next_rs, 3
    jmp .Ltc2s_epilogue_pend
.p2align 4
.Ltc2s_blk27:
    tc2_bst0 8, 16
    tc2_bp_idx 8, .Ltc2s_TC_INDEX_REV_ROW
    tc2_bstr 9, .Ltc2s_OCTA_ROT1, 32
    tc2_bp_dense 9
    tc2_bst0 10, 88
    tc2_bp_dense 10
    tc2_bst0 11, 152
    tc2_bp_dense 11
    tc2_bst0 12, 216
    tc2_bp_idx 12, .Ltc2s_TC_INDEX_REV_ROW
    tc2_bstr 13, .Ltc2s_OCTA_ROT1, 232
    tc2_bp_dense 13
    tc2_bst0 14, 288
    tc2_bp_dense 14
    tc2_bst0 15, 352
    tc2_bp_dense 15
    tc2_pub_a 0
    tc2_pend 0
    tc2_call 7, flock_family19_mixedp20_first_rs, 1
    tc2_pub_a 1
    tc2_pend 1
    tc2_call 6, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 2
    tc2_pub_b 0, 9856
    tc2_pend 2
    tc2_call 5, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 3
    tc2_pub_b 64, 9920
    tc2_pend 3
    tc2_call 3, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 4
    tc2_pub_b 128, 9984
    tc2_pend 4
    tc2_call 2, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 5
    tc2_pub_b 192, 10048
    tc2_pend 5
    tc2_call 1, flock_family19_mixedp20_next_rs, 0
    tc2_pub_a 6
    tc2_pub_b 256, 10112
    tc2_pend 6
    tc2_call 4, flock_partial_gpr_free6_next_rs, 3
    tc2_pub_a 7
    tc2_pub_b 320, 10176
    vmovdqa64 zmm0, [r14 + 384]
    vmovdqa64 [r14], zmm0
    tc2_pend 7
    tc2_call 0, flock_partial_gpr_free6_next_rs, 0
    jmp .Ltc2s_epilogue_pend
.p2align 4
.Ltc2s_blk28:
    tc2_bst0 8, 32
    tc2_bp_idx 8, .Ltc2s_TC_INDEX_REV_ROW
    tc2_bst0 9, 40
    tc2_bp_dense 9
    tc2_bst0 10, 104
    tc2_bp_dense 10
    tc2_bst0 11, 168
    tc2_bp_dense 11
    tc2_bstr 12, .Ltc2s_OCTA_ROT7, 232
    tc2_bp_idx 12, .Ltc2s_TC_INDEX_ROW
    tc2_bst0 13, 240
    tc2_bp_dense 13
    tc2_bst0 14, 304
    tc2_bp_dense 14
    tc2_bst0 15, 368
    tc2_bp_dense 15
    tc2_pub_a 0
    tc2_pend 0
    tc2_call 7, flock_family19_mixedp20_first_rs, 1
    tc2_pub_a 1
    tc2_pend 1
    tc2_call 6, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 2
    tc2_pub_b 0, 10240
    tc2_pend 2
    tc2_call 5, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 3
    tc2_pub_b 64, 10304
    tc2_pend 3
    tc2_call 3, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 4
    tc2_pub_b 128, 10368
    tc2_pend 4
    tc2_call 2, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 5
    tc2_pub_b 192, 10432
    tc2_pend 5
    tc2_call 1, flock_family19_mixedp20_next_rs, 0
    tc2_pub_a 6
    tc2_pub_b 256, 10496
    tc2_pend 6
    tc2_call 4, flock_partial_gpr_free7_next_rs, 2
    tc2_pub_a 7
    tc2_pub_b 320, 10560
    vmovdqa64 zmm0, [r14 + 384]
    vmovdqa64 [r14], zmm0
    tc2_pend 7
    tc2_call 0, flock_partial_gpr_free7_next_rs, 3
    jmp .Ltc2s_epilogue_pend
.p2align 4
.Ltc2s_blk29:
    tc2_bstr 8, .Ltc2s_OCTA_ROT6, 40
    tc2_bp_idx 8, .Ltc2s_TC_INDEX_ROW
    tc2_bst0 9, 56
    tc2_bp_dense 9
    tc2_bst0 10, 120
    tc2_bp_dense 10
    tc2_bst0 11, 184
    tc2_bp_dense 11
    tc2_pub_a 0
    tc2_pend 0
    tc2_pub_a 1
    tc2_pend 1
    tc2_pub_a 2
    tc2_pend 2
    tc2_pub_a 3
    tc2_pend 3
    tc2_pub_a 4
    tc2_pub_b 0, 10624
    tc2_pend 4
    tc2_call 3, flock_family19_mixedp20_first_rs, 1
    tc2_pub_a 5
    tc2_pub_b 64, 10688
    tc2_pend 5
    tc2_call 2, flock_family19_mixedp20_store_rs, 0
    tc2_pub_a 6
    tc2_pub_b 128, 10752
    tc2_pend 6
    tc2_call 1, flock_family19_mixedp20_tern_rs, 0
    tc2_pub_a 7
    tc2_pub_b 192, 10816
    tc2_pend 7
    tc2_call 0, flock_partial_gpr_free6_next_rs, 2

// blk == 29 falls straight through here: stream zmm24..31 to tc2_base, clear live=0
.Ltc2s_epilogue_blk29:
    mov byte ptr [rbp + 529], 0
    mov r9,  [rsp + 1552]
    mov rax, [rbp + 536]
    mov rcx, [r9 + 40]
    add rax, 1856
    sub rax, rcx
    mov rdx, [r9 + 48]
    shl rdx, 11
    mov r8,  rdx
    shl r8,  5
    vmovntdq [rax], zmm24
    vmovntdq [rax + rdx], zmm25
    add rax, r8
    vmovntdq [rax], zmm26
    vmovntdq [rax + rdx], zmm27
    add rax, r8
    vmovntdq [rax], zmm28
    vmovntdq [rax + rdx], zmm29
    add rax, r8
    vmovntdq [rax], zmm30
    vmovntdq [rax + rdx], zmm31
    mov rsp, [rsp + 1536]
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret

.p2align 4
.Ltc2s_epilogue_pend:
    vmovdqa64 [rbp],       zmm24
    vmovdqa64 [rbp + 64],  zmm25
    vmovdqa64 [rbp + 128], zmm26
    vmovdqa64 [rbp + 192], zmm27
    vmovdqa64 [rbp + 256], zmm28
    vmovdqa64 [rbp + 320], zmm29
    vmovdqa64 [rbp + 384], zmm30
    vmovdqa64 [rbp + 448], zmm31
    mov rdi, [rsp + 1544]
    mov r9,  [rsp + 1552]
    shl rdi, 6
    sub rdi, [r9 + 40]
    add rdi, [rbp + 536]
    mov [rbp + 512], rdi
    mov rax, [r9 + 48]
    mov [rbp + 520], rax
    mov byte ptr [rbp + 528], 1
    mov byte ptr [rbp + 529], 1
    mov byte ptr [rbp + 530], 1
    mov rsp, [rsp + 1536]
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.size flock_tc2s_row, .-flock_tc2s_row

.purgem tc2_bp_dense
.purgem tc2_bp_part
.purgem tc2_bp_idx
.purgem tc2_bst0
.purgem tc2_bstr
.purgem tc2_pub_a
.purgem tc2_pub_b
.purgem tc2_pend
.purgem tc2_call
.section .note.GNU-stack,"",@progbits
