// Fused DSB-resident 0-spill prepare16+BLAKE3-16x shift-free tile pair generator.
.section .rodata
.p2align 6
.Lgen16_idx_half:
.byte 28,24,20,16,12,8,4,0,29,25,21,17,13,9,5,1
.byte 30,26,22,18,14,10,6,2,31,27,23,19,15,11,7,3
.byte 60,56,52,48,44,40,36,32,61,57,53,49,45,41,37,33
.byte 62,58,54,50,46,42,38,34,63,59,55,51,47,43,39,35
.Lgen16_tr8:
.quad 0x8040201008040201,0x8040201008040201,0x8040201008040201,0x8040201008040201,0x8040201008040201,0x8040201008040201,0x8040201008040201,0x8040201008040201
.Lgen16_lane_offs:
.quad 0x0,0xab8c75b918783400,0xe31d6e461e0d0000,0x8ea9e3ff36853400,0xc63adc8c3c1a0000,0x71c7524554923400,0xa9584ad25a270000,0x54e4c08b729f3400
.Lgen16_even_idx:
.long 0,2,4,6,8,10,12,14,16,18,20,22,24,26,28,30
.Lgen16_qconsts:
.quad 0x9e3779b97f4a7c15, 0xbf58476d1ce4e5b9, 0x94d049bb133111eb, 0x5718eb7230f06800, 0x736ae31d6e461e0d
.Lgen16_dconsts:
.long 0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 64, 11, 0x7fffffff, 1
.p2align 4
.Lgen16_sched:
.short 0,64,128,192,256,320,384,448,512,576,640,704,768,832,896,960
.short 128,384,192,640,448,0,256,832,64,704,768,320,576,896,960,512
.short 192,256,640,768,832,128,448,896,384,320,576,0,704,960,512,64
.short 640,448,768,576,896,192,832,960,256,0,704,128,320,512,64,384
.short 768,832,576,704,960,640,896,512,448,128,320,192,0,64,384,256
.short 576,896,704,320,512,768,960,64,832,192,0,640,128,384,256,448
.short 704,960,320,0,64,576,512,384,896,640,128,768,192,256,448,832
.text
.macro smix2_pub d0, d1, do_pub, plo, phi, poff
 vpaddq zmm18, zmm8, zmm10
 vpaddq zmm19, zmm9, zmm10
 vpaddq zmm8, zmm18, zmm10
 vpaddq zmm9, zmm19, zmm10
 vpsrlq zmm20, zmm18, 30
 vpsrlq zmm21, zmm19, 30
 vpsrlq zmm22, zmm8, 30
 vpsrlq zmm23, zmm9, 30
 vpxorq zmm18, zmm18, zmm20
 vpxorq zmm19, zmm19, zmm21
 vpxorq zmm24, zmm8, zmm22
 vpxorq zmm25, zmm9, zmm23
 .if \do_pub
  vshufi64x2 zmm26, zmm\plo, zmm\phi, 0x44
  vshufi64x2 zmm27, zmm\plo, zmm\phi, 0xEE
 .endif
 vpmullq zmm18, zmm18, zmm11
 vpmullq zmm19, zmm19, zmm11
 vpmullq zmm24, zmm24, zmm11
 vpmullq zmm25, zmm25, zmm11
 .if \do_pub
  vpermb zmm26, zmm16, zmm26
  vpermb zmm27, zmm16, zmm27
 .endif
 vpsrlq zmm20, zmm18, 27
 vpsrlq zmm21, zmm19, 27
 vpsrlq zmm22, zmm24, 27
 vpsrlq zmm23, zmm25, 27
 vpxorq zmm18, zmm18, zmm20
 vpxorq zmm19, zmm19, zmm21
 vpxorq zmm24, zmm24, zmm22
 vpxorq zmm25, zmm25, zmm23
 vpmullq zmm18, zmm18, zmm12
 vpmullq zmm19, zmm19, zmm12
 vpmullq zmm24, zmm24, zmm12
 vpmullq zmm25, zmm25, zmm12
 vpsrlq zmm20, zmm18, 31
 vpsrlq zmm21, zmm19, 31
 vpsrlq zmm22, zmm24, 31
 vpsrlq zmm23, zmm25, 31
 vpxorq zmm\d0, zmm18, zmm20
 vpxorq zmm19, zmm19, zmm21
 vpxorq zmm\d1, zmm24, zmm22
 vpxorq zmm25, zmm25, zmm23
 vpermt2d zmm\d0, zmm13, zmm19
 vpermt2d zmm\d1, zmm13, zmm25
 .if \do_pub
  vgf2p8affineqb zmm26, zmm17, zmm26, 0
  vgf2p8affineqb zmm27, zmm17, zmm27, 0
  vmovdqa64 [r11 + \poff], zmm26
  vmovdqa64 [r11 + \poff + 64], zmm27
 .endif
.endm
.macro g16_pair a0, b0, c0, d0, a1, b1, c1, d1, m_base, is_g0
 movzx eax, WORD PTR [rdx + \m_base]
 movzx r8d, WORD PTR [rdx + \m_base + 4]
 movzx r9d, WORD PTR [rdx + \m_base + 2]
 movzx r10d, WORD PTR [rdx + \m_base + 6]
 vmovdqa64 zmm18, [rsp + rax]
 vmovdqa64 zmm19, [rsp + r8]
 vpaddd zmm20, zmm\a0, zmm\b0
 vpaddd zmm22, zmm\a1, zmm\b1
 vpternlogd zmm\a0, zmm\b0, zmm20, 0x42
 vpternlogd zmm\a1, zmm\b1, zmm22, 0x42
 .if \is_g0
  vpandd zmm\a0, zmm\a0, zmm28
  vpternlogd zmm28, zmm28, zmm28, 0xff
 .endif
 vpaddd zmm21, zmm20, zmm18
 vpaddd zmm23, zmm22, zmm19
 vpternlogd zmm20, zmm18, zmm21, 0x42
 vpternlogd zmm22, zmm19, zmm23, 0x42
 vshufi64x2 zmm24, zmm\a0, zmm20, 0x44
 vshufi64x2 zmm25, zmm\a0, zmm20, 0xEE
 vpxord zmm\d0, zmm\d0, zmm21
 vshufi64x2 zmm26, zmm\a1, zmm22, 0x44
 vshufi64x2 zmm27, zmm\a1, zmm22, 0xEE
 vpxord zmm\d1, zmm\d1, zmm23
 vprold zmm\d0, zmm\d0, 16
 vpermb zmm24, zmm16, zmm24
 vprold zmm\d1, zmm\d1, 16
 vpermb zmm25, zmm16, zmm25
 vpaddd zmm30, zmm\c0, zmm\d0
 vpermb zmm26, zmm16, zmm26
 vpaddd zmm31, zmm\c1, zmm\d1
 vpermb zmm27, zmm16, zmm27
 vgf2p8affineqb zmm24, zmm17, zmm24, 0
 vpternlogd zmm\c0, zmm\d0, zmm30, 0x42
 vgf2p8affineqb zmm25, zmm17, zmm25, 0
 vpternlogd zmm\c1, zmm\d1, zmm31, 0x42
 vgf2p8affineqb zmm26, zmm17, zmm26, 0
 vpxord zmm\b0, zmm\b0, zmm30
 vgf2p8affineqb zmm27, zmm17, zmm27, 0
 vpxord zmm\b1, zmm\b1, zmm31
 vprold zmm\b0, zmm\b0, 20
 vmovdqa64 [rsi + 0], zmm24
 vmovdqa64 [rsi + 64], zmm25
 vprold zmm\b1, zmm\b1, 20
 vmovdqa64 [rsi + 384], zmm26
 vmovdqa64 [rsi + 448], zmm27
 vmovdqa64 zmm18, [rsp + r9]
 vmovdqa64 zmm19, [rsp + r10]
 vpaddd zmm20, zmm21, zmm\b0
 vpaddd zmm22, zmm23, zmm\b1
 vpternlogd zmm21, zmm\b0, zmm20, 0x42
 vpternlogd zmm23, zmm\b1, zmm22, 0x42
 vshufi64x2 zmm24, zmm\c0, zmm21, 0x44
 vshufi64x2 zmm25, zmm\c0, zmm21, 0xEE
 vpaddd zmm\a0, zmm20, zmm18
 vshufi64x2 zmm26, zmm\c1, zmm23, 0x44
 vshufi64x2 zmm27, zmm\c1, zmm23, 0xEE
 vpaddd zmm\a1, zmm22, zmm19
 vpternlogd zmm20, zmm18, zmm\a0, 0x42
 vpermb zmm24, zmm16, zmm24
 vpternlogd zmm22, zmm19, zmm\a1, 0x42
 vpermb zmm25, zmm16, zmm25
 vpxord zmm\d0, zmm\d0, zmm\a0
 vpermb zmm26, zmm16, zmm26
 vpxord zmm\d1, zmm\d1, zmm\a1
 vpermb zmm27, zmm16, zmm27
 vprold zmm\d0, zmm\d0, 24
 vgf2p8affineqb zmm24, zmm17, zmm24, 0
 vprold zmm\d1, zmm\d1, 24
 vgf2p8affineqb zmm25, zmm17, zmm25, 0
 vpaddd zmm\c0, zmm30, zmm\d0
 vgf2p8affineqb zmm26, zmm17, zmm26, 0
 vpaddd zmm\c1, zmm31, zmm\d1
 vgf2p8affineqb zmm27, zmm17, zmm27, 0
 vpternlogd zmm30, zmm\d0, zmm\c0, 0x42
 vmovdqa64 [rsi + 128], zmm24
 vmovdqa64 [rsi + 192], zmm25
 vpternlogd zmm31, zmm\d1, zmm\c1, 0x42
 vmovdqa64 [rsi + 512], zmm26
 vmovdqa64 [rsi + 576], zmm27
 vshufi64x2 zmm24, zmm20, zmm30, 0x44
 vshufi64x2 zmm25, zmm20, zmm30, 0xEE
 vpxord zmm\b0, zmm\b0, zmm\c0
 vshufi64x2 zmm26, zmm22, zmm31, 0x44
 vshufi64x2 zmm27, zmm22, zmm31, 0xEE
 vpxord zmm\b1, zmm\b1, zmm\c1
 vprold zmm\b0, zmm\b0, 25
 vpermb zmm24, zmm16, zmm24
 vprold zmm\b1, zmm\b1, 25
 vpermb zmm25, zmm16, zmm25
 vpermb zmm26, zmm16, zmm26
 vpermb zmm27, zmm16, zmm27
 vgf2p8affineqb zmm24, zmm17, zmm24, 0
 vgf2p8affineqb zmm25, zmm17, zmm25, 0
 vgf2p8affineqb zmm26, zmm17, zmm26, 0
 vgf2p8affineqb zmm27, zmm17, zmm27, 0
 vmovdqa64 [rsi + 256], zmm24
 vmovdqa64 [rsi + 320], zmm25
 vmovdqa64 [rsi + 640], zmm26
 vmovdqa64 [rsi + 704], zmm27
 add rsi, 768
.endm
.p2align 5
.globl flock_generate_pair_tile_sf_asm
.hidden flock_generate_pair_tile_sf_asm
.type flock_generate_pair_tile_sf_asm,@function
flock_generate_pair_tile_sf_asm:
 push rbp
 mov rbp, rsp
 and rsp, -64
 sub rsp, 1024
 mov r11, rdx
 imul rsi, QWORD PTR [rip + .Lgen16_qconsts + 32]
 add rdi, rsi
 vpbroadcastq zmm8, rdi
 vpaddq zmm8, zmm8, [rip + .Lgen16_lane_offs]
 vpaddq zmm9, zmm8, QWORD PTR [rip + .Lgen16_qconsts + 24]{1to8}
 vpbroadcastq zmm10, QWORD PTR [rip + .Lgen16_qconsts + 0]
 vpbroadcastq zmm11, QWORD PTR [rip + .Lgen16_qconsts + 8]
 vpbroadcastq zmm12, QWORD PTR [rip + .Lgen16_qconsts + 16]
 vmovdqa64 zmm13, [rip + .Lgen16_even_idx]
 vmovdqa64 zmm16, [rip + .Lgen16_idx_half]
 vmovdqa64 zmm17, [rip + .Lgen16_tr8]
 smix2_pub 0, 1, 0, 0, 0, 0
 smix2_pub 2, 3, 1, 0, 1, 0
 smix2_pub 4, 5, 1, 2, 3, 128
 smix2_pub 6, 7, 1, 4, 5, 256
 smix2_pub 28, 29, 1, 6, 7, 384
 vmovdqa64 [rsp + 0], zmm28
 vmovdqa64 [rsp + 64], zmm29
 vpslld zmm30, zmm28, 1
 vpord zmm30, zmm30, DWORD PTR [rip + .Lgen16_dconsts + 28]{1to16}
 vpshldd zmm31, zmm29, zmm28, 1
 vmovdqa64 zmm14, zmm29
 mov rsi, r11
 add r11, 512
 lea rax, [rsp + 128]
 mov ecx, 7
.p2align 4
.Lgen16_m_loop:
 smix2_pub 28, 29, 1, 30, 31, 0
 vmovdqa64 [rax], zmm28
 vmovdqa64 [rax + 64], zmm29
 vpshldd zmm30, zmm28, zmm14, 1
 vpshldd zmm31, zmm29, zmm28, 1
 vmovdqa64 zmm14, zmm29
 add rax, 128
 add r11, 128
 dec ecx
 jnz .Lgen16_m_loop
 vpaddq zmm8, zmm8, zmm10
 vpaddq zmm9, zmm9, zmm10
 vpsrlq zmm20, zmm8, 30
 vpsrlq zmm21, zmm9, 30
 vpxorq zmm18, zmm8, zmm20
 vpxorq zmm19, zmm9, zmm21
 vshufi64x2 zmm26, zmm30, zmm31, 0x44
 vshufi64x2 zmm27, zmm30, zmm31, 0xEE
 vpmullq zmm18, zmm18, zmm11
 vpmullq zmm19, zmm19, zmm11
 vpermb zmm26, zmm16, zmm26
 vpermb zmm27, zmm16, zmm27
 vpsrlq zmm20, zmm18, 27
 vpsrlq zmm21, zmm19, 27
 vpxorq zmm18, zmm18, zmm20
 vpxorq zmm19, zmm19, zmm21
 vpmullq zmm18, zmm18, zmm12
 vpmullq zmm19, zmm19, zmm12
 vgf2p8affineqb zmm26, zmm17, zmm26, 0
 vgf2p8affineqb zmm27, zmm17, zmm27, 0
 vmovdqa64 [r11], zmm26
 vmovdqa64 [r11 + 64], zmm27
 vpsrlq zmm20, zmm18, 31
 vpsrlq zmm21, zmm19, 31
 vpxorq zmm12, zmm18, zmm20
 vpxorq zmm19, zmm19, zmm21
 vpermt2d zmm12, zmm13, zmm19
 vpshldd zmm30, zmm12, zmm14, 1
 vpsrld zmm31, zmm12, 31
 vshufi64x2 zmm26, zmm30, zmm31, 0x44
 vshufi64x2 zmm27, zmm30, zmm31, 0xEE
 vpermb zmm26, zmm16, zmm26
 vpermb zmm27, zmm16, zmm27
 vgf2p8affineqb zmm26, zmm17, zmm26, 0
 vgf2p8affineqb zmm27, zmm17, zmm27, 0
 vmovdqa64 [r11 + 128], zmm26
 vmovdqa64 [r11 + 192], zmm27
 add rsi, 1664
 vpbroadcastd zmm8, DWORD PTR [rip + .Lgen16_dconsts + 0]
 vpbroadcastd zmm9, DWORD PTR [rip + .Lgen16_dconsts + 4]
 vpbroadcastd zmm10, DWORD PTR [rip + .Lgen16_dconsts + 8]
 vpbroadcastd zmm11, DWORD PTR [rip + .Lgen16_dconsts + 12]
 vpxord zmm13, zmm13, zmm13
 vpbroadcastd zmm14, DWORD PTR [rip + .Lgen16_dconsts + 16]
 vpbroadcastd zmm15, DWORD PTR [rip + .Lgen16_dconsts + 20]
 vpbroadcastd zmm28, DWORD PTR [rip + .Lgen16_dconsts + 24]
 lea rdx, [rip + .Lgen16_sched]
 mov ecx, 7
.p2align 5
.Lgen16_round_loop:
 g16_pair 0, 4, 8, 12,  1, 5, 9, 13,  0, 1
 g16_pair 2, 6, 10, 14, 3, 7, 11, 15, 8, 0
 g16_pair 0, 5, 10, 15, 1, 6, 11, 12, 16, 0
 g16_pair 2, 7, 8, 13,  3, 4, 9, 14,  24, 0
 add rdx, 32
 dec ecx
 jnz .Lgen16_round_loop
 mov rsp, rbp
 pop rbp
 ret
.size flock_generate_pair_tile_sf_asm, .-flock_generate_pair_tile_sf_asm
.purgem smix2_pub
.purgem g16_pair
