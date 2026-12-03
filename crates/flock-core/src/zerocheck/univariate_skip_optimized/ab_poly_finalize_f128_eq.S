.section .rodata
.p2align 6
.Lpf_eq_idx_contig:
.byte 56,48,40,32,24,16,8,0, 60,52,44,36,28,20,12,4
.byte 57,49,41,33,25,17,9,1, 61,53,45,37,29,21,13,5
.byte 58,50,42,34,26,18,10,2, 62,54,46,38,30,22,14,6
.byte 59,51,43,35,27,19,11,3, 63,55,47,39,31,23,15,7
/* The last group has five rows. Each selector takes the four low rows
 * from their packed half and the fifth directly from its source vector.
 * Opmask bits clear the three absent rows in each eight-byte matrix. */
.Lpf_eq_tail_idx:
/* Within a qword, GFNI reads rows 7 down to 0. Row 4 comes from the
 * second table, whose byte indices begin at 64. Rows 3..0 occupy
 * qword offsets 40, 32, 8 and 0 in the first table. The upper four
 * chunks select the odd 128-bit lanes of that table, 16 bytes later. */
.irp chunk,0,1,2,3,4,5,6,7
    .irp col,0,4,1,5,2,6,3,7
        .byte 0, 0, 0, 64+8*\chunk+\col
        .byte 40+16*(\chunk/4)+\col, 32+16*(\chunk/4)+\col
        .byte 8+16*(\chunk/4)+\col, 16*(\chunk/4)+\col
    .endr
.endr
.p2align 4
.Lpf_eq_mask_q0:
.quad 0x00000000ffffffff, 0

.text

.macro ab_pf_eq_bt_store reg, h0, h1, imm, chunk, q
vshufi64x2 \reg, \h0, \h1, \imm
vpermb \reg, zmm24, \reg
vgf2p8affineqb \reg, zmm25, \reg, 0
vmovdqa64 [rcx + (\chunk)*256 + (\q)*64], \reg
.endm

.macro ab_pf_eq_tail_chunk half, chunk
vmovdqa64 zmm8, [rip + .Lpf_eq_tail_idx + (\chunk)*64]
vpermi2b zmm8 {k1} {z}, \half, zmm4
vgf2p8affineqb zmm8, zmm25, zmm8, 0
vmovdqa64 [rcx + (\chunk)*256 + 192], zmm8
.endm

.macro ab_pf_eq_grp q
vmovdqu64 zmm0, [rdi + ((\q)*8 + 0)*64]
vmovdqu64 zmm1, [rdi + ((\q)*8 + 1)*64]
vmovdqu64 zmm2, [rdi + ((\q)*8 + 2)*64]
vmovdqu64 zmm3, [rdi + ((\q)*8 + 3)*64]
vmovdqu64 zmm4, [rdi + ((\q)*8 + 4)*64]
vmovdqu64 zmm5, [rdi + ((\q)*8 + 5)*64]
vmovdqu64 zmm6, [rdi + ((\q)*8 + 6)*64]
vmovdqu64 zmm7, [rdi + ((\q)*8 + 7)*64]
vpunpcklqdq zmm8,  zmm0, zmm1
vpunpckhqdq zmm9,  zmm0, zmm1
vpunpcklqdq zmm10, zmm2, zmm3
vpunpckhqdq zmm11, zmm2, zmm3
vpunpcklqdq zmm12, zmm4, zmm5
vpunpckhqdq zmm13, zmm4, zmm5
vpunpcklqdq zmm14, zmm6, zmm7
vpunpckhqdq zmm15, zmm6, zmm7
vshufi64x2 zmm0, zmm8,  zmm10, 0x88
vshufi64x2 zmm2, zmm8,  zmm10, 0xDD
vshufi64x2 zmm1, zmm9,  zmm11, 0x88
vshufi64x2 zmm3, zmm9,  zmm11, 0xDD
vshufi64x2 zmm4, zmm12, zmm14, 0x88
vshufi64x2 zmm6, zmm12, zmm14, 0xDD
vshufi64x2 zmm5, zmm13, zmm15, 0x88
vshufi64x2 zmm7, zmm13, zmm15, 0xDD
ab_pf_eq_bt_store zmm8,  zmm0, zmm4, 0x88, 0, \q
ab_pf_eq_bt_store zmm9,  zmm1, zmm5, 0x88, 1, \q
ab_pf_eq_bt_store zmm10, zmm2, zmm6, 0x88, 2, \q
ab_pf_eq_bt_store zmm11, zmm3, zmm7, 0x88, 3, \q
ab_pf_eq_bt_store zmm12, zmm0, zmm4, 0xDD, 4, \q
ab_pf_eq_bt_store zmm13, zmm1, zmm5, 0xDD, 5, \q
ab_pf_eq_bt_store zmm14, zmm2, zmm6, 0xDD, 6, \q
ab_pf_eq_bt_store zmm15, zmm3, zmm7, 0xDD, 7, \q
.endm

/*
 * Accumulate one 4-F128 ZMM half directly into unreduced (acc_lo, acc_hi):
 *   acc_lo ^= sum_{b=0..7} clmul(w_b, Psi[u][b].lo)
 *   acc_hi ^= sum_{b=0..7} clmul(w_b, Psi[u][b].hi)
 * where Psi[u][b] = eq_bot[u] * phi8_basis[b] in GF(2^128) and each w_b < 2^29.
 * Both acc_lo and acc_hi stay strictly < deg 92 across all 128 u's, so a single
 * mod-0x87 reduction at the end of the band is 0-ULP exact.
 */
.macro ab_pf_eq_half unpack_bw, acc_off
\unpack_bw zmm4, zmm0, zmm1
\unpack_bw zmm5, zmm2, zmm3
vpunpcklwd zmm6, zmm4, zmm5
vpunpckhwd zmm7, zmm4, zmm5
vpandq zmm4, zmm6, zmm23
vpsrlq zmm5, zmm6, 32
vpandq zmm6, zmm7, zmm23
vpsrlq zmm7, zmm7, 32
vpclmulqdq zmm8,  zmm4, zmm24, 0x00
vpclmulqdq zmm9,  zmm4, zmm24, 0x10
vpclmulqdq zmm10, zmm4, zmm26, 0x01
vpclmulqdq zmm11, zmm4, zmm26, 0x11
vpclmulqdq zmm12, zmm5, zmm25, 0x00
vpclmulqdq zmm13, zmm5, zmm25, 0x10
vpternlogq zmm8,  zmm10, zmm12, 0x96
vpternlogq zmm9,  zmm11, zmm13, 0x96
vpclmulqdq zmm10, zmm5, zmm27, 0x01
vpclmulqdq zmm11, zmm5, zmm27, 0x11
vpclmulqdq zmm12, zmm6, zmm28, 0x00
vpclmulqdq zmm13, zmm6, zmm28, 0x10
vpternlogq zmm8,  zmm10, zmm12, 0x96
vpternlogq zmm9,  zmm11, zmm13, 0x96
vpclmulqdq zmm10, zmm6, zmm30, 0x01
vpclmulqdq zmm11, zmm6, zmm30, 0x11
vpclmulqdq zmm12, zmm7, zmm29, 0x00
vpclmulqdq zmm13, zmm7, zmm29, 0x10
vpternlogq zmm8,  zmm10, zmm12, 0x96
vpternlogq zmm9,  zmm11, zmm13, 0x96
vpclmulqdq zmm10, zmm7, zmm31, 0x01
vpclmulqdq zmm11, zmm7, zmm31, 0x11
vpternlogq zmm8,  zmm10, [rdx + \acc_off], 0x96
vpternlogq zmm9,  zmm11, [rdx + \acc_off + 64], 0x96
vmovdqa64 [rdx + \acc_off], zmm8
vmovdqa64 [rdx + \acc_off + 64], zmm9
.endm

.macro ab_pf_eq_step1
vmovdqa64 zmm24, [rip + .Lpf_eq_idx_contig]
mov rax, 0x8040201008040201
vpbroadcastq zmm25, rax
ab_pf_eq_grp 0
ab_pf_eq_grp 1
ab_pf_eq_grp 2
/* Group 3: rows 24..28 only (rows 29..31 are identically zero) */
vmovdqu64 zmm0, [rdi + 24*64]
vmovdqu64 zmm1, [rdi + 25*64]
vmovdqu64 zmm2, [rdi + 26*64]
vmovdqu64 zmm3, [rdi + 27*64]
vmovdqu64 zmm4, [rdi + 28*64]
vpunpcklqdq zmm8,  zmm0, zmm1
vpunpckhqdq zmm9,  zmm0, zmm1
vpunpcklqdq zmm10, zmm2, zmm3
vpunpckhqdq zmm11, zmm2, zmm3
vshufi64x2 zmm0, zmm8,  zmm10, 0x88
vshufi64x2 zmm2, zmm8,  zmm10, 0xDD
vshufi64x2 zmm1, zmm9,  zmm11, 0x88
vshufi64x2 zmm3, zmm9,  zmm11, 0xDD
mov rax, 0xf8f8f8f8f8f8f8f8
kmovq k1, rax
ab_pf_eq_tail_chunk zmm0, 0
ab_pf_eq_tail_chunk zmm1, 1
ab_pf_eq_tail_chunk zmm2, 2
ab_pf_eq_tail_chunk zmm3, 3
ab_pf_eq_tail_chunk zmm0, 4
ab_pf_eq_tail_chunk zmm1, 5
ab_pf_eq_tail_chunk zmm2, 6
ab_pf_eq_tail_chunk zmm3, 7
vbroadcasti32x4 zmm24, XMMWORD PTR [rsi + 0]
vbroadcasti32x4 zmm25, XMMWORD PTR [rsi + 16]
vbroadcasti32x4 zmm26, XMMWORD PTR [rsi + 32]
vbroadcasti32x4 zmm27, XMMWORD PTR [rsi + 48]
vbroadcasti32x4 zmm28, XMMWORD PTR [rsi + 64]
vbroadcasti32x4 zmm29, XMMWORD PTR [rsi + 80]
vbroadcasti32x4 zmm30, XMMWORD PTR [rsi + 96]
vbroadcasti32x4 zmm31, XMMWORD PTR [rsi + 112]
vpbroadcastq zmm23, QWORD PTR [rip + .Lpf_eq_mask_q0]
.endm

.macro ab_pf_eq_rs_body has_prev
vmovdqa64 zmm0, [rcx + 0]; vmovdqa64 zmm1, [rcx + 64]; vmovdqa64 zmm2, [rcx + 128]; vmovdqa64 zmm3, [rcx + 192]
.if \has_prev
vpunpcklbw zmm4, zmm0, zmm1; vpternlogq zmm20, zmm10, zmm12, 0x96
vpunpcklbw zmm5, zmm2, zmm3; vpternlogq zmm21, zmm11, zmm13, 0x96
vpunpckhbw zmm16, zmm0, zmm1; vpternlogq zmm20, zmm14, [rdx - 128], 0x96
vpunpckhbw zmm17, zmm2, zmm3; vpternlogq zmm21, zmm15, [rdx - 64], 0x96
vmovdqa64 [rdx - 128], zmm20; vmovdqa64 [rdx - 64], zmm21
.else
vpunpcklbw zmm4, zmm0, zmm1; vpunpcklbw zmm5, zmm2, zmm3
vpunpckhbw zmm16, zmm0, zmm1; vpunpckhbw zmm17, zmm2, zmm3
.endif
vpunpcklwd zmm6, zmm4, zmm5; vpunpckhwd zmm7, zmm4, zmm5
vpunpcklwd zmm2, zmm16, zmm17; vpsrlq zmm5, zmm6, 32
vpunpckhwd zmm3, zmm16, zmm17; vpandq zmm4, zmm6, zmm23
vpclmulqdq zmm8,  zmm4, zmm24, 0x00; vpsrlq zmm18, zmm7, 32
vpclmulqdq zmm9,  zmm4, zmm24, 0x10; vpandq zmm6, zmm7, zmm23
vpclmulqdq zmm10, zmm4, zmm26, 0x01; vpsrlq zmm1, zmm2, 32
vpclmulqdq zmm11, zmm4, zmm26, 0x11; vpandq zmm0, zmm2, zmm23
vpclmulqdq zmm12, zmm5, zmm25, 0x00; vpsrlq zmm19, zmm3, 32
vpclmulqdq zmm13, zmm5, zmm25, 0x10; vpandq zmm2, zmm3, zmm23
vpclmulqdq zmm14, zmm5, zmm27, 0x01; vpclmulqdq zmm15, zmm5, zmm27, 0x11
vpclmulqdq zmm16, zmm6, zmm28, 0x00; vpternlogq zmm8,  zmm10, zmm12, 0x96
vpclmulqdq zmm17, zmm6, zmm28, 0x10; vpternlogq zmm9,  zmm11, zmm13, 0x96
vpclmulqdq zmm10, zmm6, zmm30, 0x01; vpclmulqdq zmm11, zmm6, zmm30, 0x11
vpclmulqdq zmm12, zmm18, zmm29, 0x00; vpternlogq zmm8,  zmm14, zmm16, 0x96
vpclmulqdq zmm13, zmm18, zmm29, 0x10; vpternlogq zmm9,  zmm15, zmm17, 0x96
vpclmulqdq zmm14, zmm18, zmm31, 0x01; vpclmulqdq zmm15, zmm18, zmm31, 0x11
vpclmulqdq zmm20, zmm0, zmm24, 0x00; vpternlogq zmm8,  zmm10, zmm12, 0x96
vpclmulqdq zmm21, zmm0, zmm24, 0x10; vpternlogq zmm9,  zmm11, zmm13, 0x96
vpclmulqdq zmm10, zmm0, zmm26, 0x01; vpternlogq zmm8,  zmm14, [rdx + 0], 0x96
vpclmulqdq zmm11, zmm0, zmm26, 0x11; vpternlogq zmm9,  zmm15, [rdx + 64], 0x96
vmovdqa64 [rdx + 0], zmm8; vmovdqa64 [rdx + 64], zmm9
vpclmulqdq zmm12, zmm1, zmm25, 0x00; vpclmulqdq zmm13, zmm1, zmm25, 0x10
vpclmulqdq zmm14, zmm1, zmm27, 0x01; vpclmulqdq zmm15, zmm1, zmm27, 0x11
vpclmulqdq zmm16, zmm2, zmm28, 0x00; vpternlogq zmm20, zmm10, zmm12, 0x96
vpclmulqdq zmm17, zmm2, zmm28, 0x10; vpternlogq zmm21, zmm11, zmm13, 0x96
vpclmulqdq zmm10, zmm2, zmm30, 0x01; vpclmulqdq zmm11, zmm2, zmm30, 0x11
vpclmulqdq zmm12, zmm19, zmm29, 0x00; vpternlogq zmm20, zmm14, zmm16, 0x96
vpclmulqdq zmm13, zmm19, zmm29, 0x10; vpternlogq zmm21, zmm15, zmm17, 0x96
vpclmulqdq zmm14, zmm19, zmm31, 0x01; vpclmulqdq zmm15, zmm19, zmm31, 0x11
add rcx, 256; add rdx, 256
.endm

/* void flock_ab_poly_finalize_f128_eq(
 *   rdi = const u8 *poly   (29 * 64 B),
 *   rsi = const u8 *psi8   (8 * 16 B = [F128; 8], eq_bot[u] * phi8_basis[0..8]),
 *   rdx = u8 *acc_2k       (64-B aligned, 32 * 64 B = 16 * (acc_lo, acc_hi)),
 *   rcx = u8 *tmp_2k       (64-B aligned, 2048 B scratch))
 */
.globl flock_ab_poly_finalize_f128_eq
.type flock_ab_poly_finalize_f128_eq,@function
.p2align 5
flock_ab_poly_finalize_f128_eq:
ab_pf_eq_step1
mov r9d, 8
.p2align 5
.Lpf_eq_loop:
vmovdqa64 zmm0, [rcx + 0]
vmovdqa64 zmm1, [rcx + 64]
vmovdqa64 zmm2, [rcx + 128]
vmovdqa64 zmm3, [rcx + 192]
ab_pf_eq_half vpunpcklbw, 0
ab_pf_eq_half vpunpckhbw, 128
add rcx, 256
add rdx, 256
dec r9d
jnz .Lpf_eq_loop
ret
.size flock_ab_poly_finalize_f128_eq,.-flock_ab_poly_finalize_f128_eq

/* Zero-Port-5-steal software-pipelined Golden Cove RS variant (40.00 cyc/iter, 0.0 P5 steals). */
.globl flock_ab_poly_finalize_f128_eq_rs
.type flock_ab_poly_finalize_f128_eq_rs,@function
.p2align 5
flock_ab_poly_finalize_f128_eq_rs:
ab_pf_eq_step1
ab_pf_eq_rs_body 0
mov r9d, 7
.p2align 5
.Lpf_eq_rs_loop:
ab_pf_eq_rs_body 1
dec r9d
jnz .Lpf_eq_rs_loop
vpternlogq zmm20, zmm10, zmm12, 0x96
vpternlogq zmm21, zmm11, zmm13, 0x96
vpternlogq zmm20, zmm14, [rdx - 128], 0x96
vpternlogq zmm21, zmm15, [rdx - 64], 0x96
vmovdqa64 [rdx - 128], zmm20
vmovdqa64 [rdx - 64], zmm21
ret
.size flock_ab_poly_finalize_f128_eq_rs,.-flock_ab_poly_finalize_f128_eq_rs

.purgem ab_pf_eq_tail_chunk
.purgem ab_pf_eq_bt_store
.purgem ab_pf_eq_grp
.purgem ab_pf_eq_half
.purgem ab_pf_eq_step1
.purgem ab_pf_eq_rs_body
