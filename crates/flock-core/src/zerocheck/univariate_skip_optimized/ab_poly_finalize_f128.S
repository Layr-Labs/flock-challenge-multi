.section .rodata
.p2align 6
.Lpf_idx_contig:
.byte 56,48,40,32,24,16,8,0, 60,52,44,36,28,20,12,4
.byte 57,49,41,33,25,17,9,1, 61,53,45,37,29,21,13,5
.byte 58,50,42,34,26,18,10,2, 62,54,46,38,30,22,14,6
.byte 59,51,43,35,27,19,11,3, 63,55,47,39,31,23,15,7
.p2align 4
.Lpf_poly87:
.quad 0x0000000000000087, 0
.Lpf_mask_q0:
.quad 0x00000000ffffffff, 0

.text

.macro ab_pf_bt_store reg, h0, h1, imm, chunk, q
vshufi64x2 \reg, \h0, \h1, \imm
vpermb \reg, zmm24, \reg
vgf2p8affineqb \reg, zmm25, \reg, 0
vmovdqa64 [rcx + (\chunk)*256 + (\q)*64], \reg
.endm

.macro ab_pf_grp q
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
ab_pf_bt_store zmm8,  zmm0, zmm4, 0x88, 0, \q
ab_pf_bt_store zmm9,  zmm1, zmm5, 0x88, 1, \q
ab_pf_bt_store zmm10, zmm2, zmm6, 0x88, 2, \q
ab_pf_bt_store zmm11, zmm3, zmm7, 0x88, 3, \q
ab_pf_bt_store zmm12, zmm0, zmm4, 0xDD, 4, \q
ab_pf_bt_store zmm13, zmm1, zmm5, 0xDD, 5, \q
ab_pf_bt_store zmm14, zmm2, zmm6, 0xDD, 6, \q
ab_pf_bt_store zmm15, zmm3, zmm7, 0xDD, 7, \q
.endm

.macro ab_pf_half unpack_bw, out_off
\unpack_bw zmm4, zmm0, zmm1
\unpack_bw zmm5, zmm2, zmm3
vpunpcklwd zmm6, zmm4, zmm5
vpunpckhwd zmm7, zmm4, zmm5
vpandq zmm8, zmm6, zmm22
vpsllq zmm8, zmm8, xmm21
vpandq zmm4, zmm6, zmm23
vpsrlq zmm5, zmm6, 32
vpandq zmm6, zmm7, zmm23
vpsrlq zmm7, zmm7, 32
vpclmulqdq zmm10, zmm4, zmm25, 0x01
vpclmulqdq zmm9,  zmm4, zmm25, 0x11
vpclmulqdq zmm11, zmm5, zmm24, 0x00
vpclmulqdq zmm12, zmm5, zmm26, 0x01
vpternlogq zmm8,  zmm10, zmm11, 0x96
vpclmulqdq zmm13, zmm5, zmm24, 0x10
vpclmulqdq zmm14, zmm5, zmm26, 0x11
vpternlogq zmm9,  zmm13, zmm14, 0x96
vpclmulqdq zmm10, zmm6, zmm27, 0x00
vpclmulqdq zmm11, zmm6, zmm29, 0x01
vpternlogq zmm8,  zmm12, zmm10, 0x96
vpclmulqdq zmm13, zmm6, zmm27, 0x10
vpclmulqdq zmm14, zmm6, zmm29, 0x11
vpternlogq zmm9,  zmm13, zmm14, 0x96
vpclmulqdq zmm10, zmm7, zmm28, 0x00
vpclmulqdq zmm12, zmm7, zmm30, 0x01
vpternlogq zmm8,  zmm11, zmm10, 0x96
vpclmulqdq zmm13, zmm7, zmm28, 0x10
vpclmulqdq zmm14, zmm7, zmm30, 0x11
vpternlogq zmm9,  zmm13, zmm14, 0x96
vpclmulqdq zmm15, zmm9, zmm31, 0x01
vpslldq zmm9, zmm9, 8
vpternlogq zmm8,  zmm12, zmm15, 0x96
vpxorq zmm8, zmm8, zmm9
vmovdqu64 [rdx + \out_off], zmm8
.endm

/* void flock_ab_poly_finalize_f128(
 *   rdi = const u8 *poly   (29 * 64 B),
 *   rsi = const u64 *phi8  (8 * 16 B, b=0..7),
 *   rdx = u8 *out          (16 * 64 B = [F128; 64]),
 *   rcx = u8 *tmp          (64-B aligned, 2048 B scratch),
 *   r8  = usize shift      (0 for bank0, 2 for bank2))
 */
.globl flock_ab_poly_finalize_f128
.type flock_ab_poly_finalize_f128,@function
.p2align 5
flock_ab_poly_finalize_f128:
vmovdqa64 zmm24, [rip + .Lpf_idx_contig]
mov rax, 0x8040201008040201
vpbroadcastq zmm25, rax
ab_pf_grp 0
ab_pf_grp 1
ab_pf_grp 2
/* Group 3: rows 24..28 only (rows 29..31 are identically zero) */
vpxorq zmm26, zmm26, zmm26
vmovdqu64 zmm0, [rdi + 24*64]
vmovdqu64 zmm1, [rdi + 25*64]
vmovdqu64 zmm2, [rdi + 26*64]
vmovdqu64 zmm3, [rdi + 27*64]
vmovdqu64 zmm4, [rdi + 28*64]
vpunpcklqdq zmm8,  zmm0, zmm1
vpunpckhqdq zmm9,  zmm0, zmm1
vpunpcklqdq zmm10, zmm2, zmm3
vpunpckhqdq zmm11, zmm2, zmm3
vpunpcklqdq zmm12, zmm4, zmm26
vpunpckhqdq zmm13, zmm4, zmm26
vshufi64x2 zmm0, zmm8,  zmm10, 0x88
vshufi64x2 zmm2, zmm8,  zmm10, 0xDD
vshufi64x2 zmm1, zmm9,  zmm11, 0x88
vshufi64x2 zmm3, zmm9,  zmm11, 0xDD
vshufi64x2 zmm4, zmm12, zmm26, 0x88
vshufi64x2 zmm6, zmm12, zmm26, 0xDD
vshufi64x2 zmm5, zmm13, zmm26, 0x88
vshufi64x2 zmm7, zmm13, zmm26, 0xDD
ab_pf_bt_store zmm8,  zmm0, zmm4, 0x88, 0, 3
ab_pf_bt_store zmm9,  zmm1, zmm5, 0x88, 1, 3
ab_pf_bt_store zmm10, zmm2, zmm6, 0x88, 2, 3
ab_pf_bt_store zmm11, zmm3, zmm7, 0x88, 3, 3
ab_pf_bt_store zmm12, zmm0, zmm4, 0xDD, 4, 3
ab_pf_bt_store zmm13, zmm1, zmm5, 0xDD, 5, 3
ab_pf_bt_store zmm14, zmm2, zmm6, 0xDD, 6, 3
ab_pf_bt_store zmm15, zmm3, zmm7, 0xDD, 7, 3

/* Step 2: 8 chunks x 2 halves = 16 ZMMs ([F128; 64]) */
vbroadcasti32x4 zmm24, XMMWORD PTR [rsi + 16]
vbroadcasti32x4 zmm25, XMMWORD PTR [rsi + 32]
vbroadcasti32x4 zmm26, XMMWORD PTR [rsi + 48]
vbroadcasti32x4 zmm27, XMMWORD PTR [rsi + 64]
vbroadcasti32x4 zmm28, XMMWORD PTR [rsi + 80]
vbroadcasti32x4 zmm29, XMMWORD PTR [rsi + 96]
vbroadcasti32x4 zmm30, XMMWORD PTR [rsi + 112]
vbroadcasti32x4 zmm31, XMMWORD PTR [rip + .Lpf_poly87]
vpbroadcastq zmm23, QWORD PTR [rip + .Lpf_mask_q0]
vbroadcasti32x4 zmm22, XMMWORD PTR [rip + .Lpf_mask_q0]
vmovq xmm21, r8
mov r9d, 8
.p2align 5
.Lpf_loop:
vmovdqa64 zmm0, [rcx + 0]
vmovdqa64 zmm1, [rcx + 64]
vmovdqa64 zmm2, [rcx + 128]
vmovdqa64 zmm3, [rcx + 192]
ab_pf_half vpunpcklbw, 0
ab_pf_half vpunpckhbw, 64
add rcx, 256
add rdx, 128
dec r9d
jnz .Lpf_loop
ret
.size flock_ab_poly_finalize_f128,.-flock_ab_poly_finalize_f128

.purgem ab_pf_bt_store
.purgem ab_pf_grp
.purgem ab_pf_half
