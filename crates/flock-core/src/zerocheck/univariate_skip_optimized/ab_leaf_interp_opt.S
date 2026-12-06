// Interpolate the 78 Karatsuba leaves in rdi into coefficient rows in rsi.
// At half-width h, T = L + X^h H and P = T + X^h (T + M), where M is
// the product of the two sums of halves. All additions are lane-wise XOR.
// Four recursion levels share T between adjacent output ranges. Last-use
// inputs can be overwritten by the three-input XOR without a stack spill.
// Bank 0 writes degrees 0..28. Bank 2 writes 2..30. The other two rows in
// each destination belong to the caller. Input and output are disjoint.
.text

.globl flock_ab_leaf_interpolate0_opt
.type flock_ab_leaf_interpolate0_opt,@function
.p2align 5
flock_ab_leaf_interpolate0_opt:
vmovdqu64 zmm0, ZMMWORD PTR [rdi + 0]
vmovdqu64 ZMMWORD PTR [rsi + 0], zmm0
vmovdqu64 zmm1, ZMMWORD PTR [rdi + 128]
vmovdqu64 zmm2, ZMMWORD PTR [rdi + 64]
vpternlogq zmm1, zmm2, zmm0, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 64], zmm1
vmovdqu64 zmm3, ZMMWORD PTR [rdi + 192]
vpxorq zmm2, zmm2, zmm3
vmovdqu64 zmm4, ZMMWORD PTR [rdi + 384]
vpternlogq zmm4, zmm2, zmm0, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 128], zmm4
vmovdqu64 zmm5, ZMMWORD PTR [rdi + 384]
vmovdqu64 zmm6, ZMMWORD PTR [rdi + 448]
vpternlogq zmm5, zmm6, ZMMWORD PTR [rdi + 512], 0x96
vmovdqu64 zmm7, ZMMWORD PTR [rdi + 256]
vpternlogq zmm3, zmm7, ZMMWORD PTR [rdi + 320], 0x96
vpternlogq zmm5, zmm3, zmm1, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 192], zmm5
vpternlogq zmm6, zmm7, zmm2, 0x96
vmovdqu64 zmm2, ZMMWORD PTR [rdi + 576]
vpxorq zmm6, zmm6, zmm2
vmovdqu64 zmm8, ZMMWORD PTR [rdi + 1152]
vpternlogq zmm8, zmm6, zmm0, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 256], zmm8
vmovdqu64 zmm9, ZMMWORD PTR [rdi + 1280]
vmovdqu64 zmm10, ZMMWORD PTR [rdi + 1216]
vmovdqu64 zmm11, ZMMWORD PTR [rdi + 1152]
vpternlogq zmm9, zmm10, zmm11, 0x96
vmovdqu64 zmm12, ZMMWORD PTR [rdi + 704]
vmovdqu64 zmm13, ZMMWORD PTR [rdi + 640]
vpternlogq zmm12, zmm13, zmm2, 0x96
vpxorq zmm3, zmm3, zmm12
vmovdqa64 zmm14, zmm1
vpternlogq zmm14, zmm3, zmm9, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 320], zmm14
vmovdqu64 zmm15, ZMMWORD PTR [rdi + 1344]
vpxorq zmm10, zmm10, zmm15
vmovdqu64 zmm16, ZMMWORD PTR [rdi + 1536]
vpternlogq zmm11, zmm10, zmm16, 0x96
vmovdqu64 zmm17, ZMMWORD PTR [rdi + 768]
vpxorq zmm13, zmm13, zmm17
vmovdqu64 zmm18, ZMMWORD PTR [rdi + 960]
vpternlogq zmm2, zmm13, zmm18, 0x96
vpxorq zmm7, zmm7, zmm2
vpternlogq zmm11, zmm7, zmm4, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 384], zmm11
vmovdqu64 zmm2, ZMMWORD PTR [rdi + 1600]
vpternlogq zmm16, zmm2, ZMMWORD PTR [rdi + 1664], 0x96
vmovdqu64 zmm19, ZMMWORD PTR [rdi + 1408]
vpternlogq zmm15, zmm19, ZMMWORD PTR [rdi + 1472], 0x96
vpternlogq zmm9, zmm15, zmm16, 0x96
vmovdqu64 zmm16, ZMMWORD PTR [rdi + 1024]
vpternlogq zmm18, zmm16, ZMMWORD PTR [rdi + 1088], 0x96
vmovdqu64 zmm20, ZMMWORD PTR [rdi + 832]
vpternlogq zmm17, zmm20, ZMMWORD PTR [rdi + 896], 0x96
vpternlogq zmm12, zmm17, zmm18, 0x96
vpternlogq zmm9, zmm12, zmm5, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 448], zmm9
vpternlogq zmm2, zmm19, zmm10, 0x96
vpternlogq zmm16, zmm20, zmm13, 0x96
vpternlogq zmm6, zmm16, zmm2, 0x96
vmovdqu64 zmm2, ZMMWORD PTR [rdi + 1728]
vpxorq zmm6, zmm6, zmm2
vmovdqu64 zmm10, ZMMWORD PTR [rdi + 3264]
vpternlogq zmm0, zmm6, zmm10, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 512], zmm0
vmovdqu64 zmm0, ZMMWORD PTR [rdi + 3392]
vmovdqu64 zmm13, ZMMWORD PTR [rdi + 3328]
vpternlogq zmm0, zmm13, zmm10, 0x96
vmovdqu64 zmm18, ZMMWORD PTR [rdi + 1856]
vmovdqu64 zmm21, ZMMWORD PTR [rdi + 1792]
vpternlogq zmm18, zmm21, zmm2, 0x96
vpternlogq zmm3, zmm17, zmm15, 0x96
vpxorq zmm3, zmm3, zmm18
vpternlogq zmm1, zmm3, zmm0, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 576], zmm1
vmovdqu64 zmm1, ZMMWORD PTR [rdi + 3456]
vpxorq zmm13, zmm13, zmm1
vmovdqu64 zmm15, ZMMWORD PTR [rdi + 3648]
vpternlogq zmm15, zmm13, zmm10, 0x96
vmovdqu64 zmm22, ZMMWORD PTR [rdi + 1920]
vpxorq zmm21, zmm21, zmm22
vmovdqu64 zmm23, ZMMWORD PTR [rdi + 2112]
vpternlogq zmm23, zmm21, zmm2, 0x96
vpternlogq zmm19, zmm20, zmm7, 0x96
vpxorq zmm19, zmm19, zmm23
vpternlogq zmm4, zmm19, zmm15, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 640], zmm4
vmovdqu64 zmm4, ZMMWORD PTR [rdi + 3648]
vmovdqu64 zmm7, ZMMWORD PTR [rdi + 3712]
vpternlogq zmm4, zmm7, ZMMWORD PTR [rdi + 3776], 0x96
vmovdqu64 zmm24, ZMMWORD PTR [rdi + 3520]
vpternlogq zmm1, zmm24, ZMMWORD PTR [rdi + 3584], 0x96
vpternlogq zmm4, zmm1, zmm0, 0x96
vmovdqu64 zmm25, ZMMWORD PTR [rdi + 2112]
vmovdqu64 zmm26, ZMMWORD PTR [rdi + 2176]
vpternlogq zmm25, zmm26, ZMMWORD PTR [rdi + 2240], 0x96
vmovdqu64 zmm27, ZMMWORD PTR [rdi + 1984]
vpternlogq zmm22, zmm27, ZMMWORD PTR [rdi + 2048], 0x96
vpternlogq zmm25, zmm22, zmm18, 0x96
vpxorq zmm12, zmm12, zmm25
vpternlogq zmm5, zmm12, zmm4, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 704], zmm5
vpternlogq zmm7, zmm24, zmm13, 0x96
vmovdqu64 zmm5, ZMMWORD PTR [rdi + 3840]
vpxorq zmm7, zmm7, zmm5
vmovdqu64 zmm13, ZMMWORD PTR [rdi + 4416]
vpternlogq zmm10, zmm7, zmm13, 0x96
vpternlogq zmm26, zmm27, zmm21, 0x96
vmovdqu64 zmm21, ZMMWORD PTR [rdi + 2304]
vpxorq zmm26, zmm26, zmm21
vmovdqu64 zmm28, ZMMWORD PTR [rdi + 2688]
vpternlogq zmm2, zmm26, zmm28, 0x96
vpxorq zmm16, zmm16, zmm2
vpternlogq zmm8, zmm16, zmm10, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 768], zmm8
vmovdqu64 zmm2, ZMMWORD PTR [rdi + 4544]
vmovdqu64 zmm8, ZMMWORD PTR [rdi + 4480]
vpternlogq zmm2, zmm8, zmm13, 0x96
vmovdqu64 zmm10, ZMMWORD PTR [rdi + 3968]
vmovdqu64 zmm29, ZMMWORD PTR [rdi + 3904]
vpternlogq zmm10, zmm29, zmm5, 0x96
vpxorq zmm1, zmm1, zmm10
vpternlogq zmm0, zmm1, zmm2, 0x96
vmovdqu64 zmm30, ZMMWORD PTR [rdi + 2816]
vpternlogq zmm30, zmm28, ZMMWORD PTR [rdi + 2752], 0x96
vmovdqu64 zmm31, ZMMWORD PTR [rdi + 2432]
vpternlogq zmm31, zmm21, ZMMWORD PTR [rdi + 2368], 0x96
vpxorq zmm22, zmm22, zmm31
vpternlogq zmm18, zmm22, zmm30, 0x96
vpxorq zmm17, zmm17, zmm18
vpternlogq zmm14, zmm17, zmm0, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 832], zmm14
vmovdqu64 zmm0, ZMMWORD PTR [rdi + 4608]
vpxorq zmm8, zmm8, zmm0
vpternlogq zmm13, zmm8, ZMMWORD PTR [rdi + 4800], 0x96
vpxorq zmm29, zmm29, ZMMWORD PTR [rdi + 4032]
vpternlogq zmm5, zmm29, ZMMWORD PTR [rdi + 4224], 0x96
vpxorq zmm24, zmm24, zmm5
vpternlogq zmm15, zmm24, zmm13, 0x96
vmovdqu64 zmm5, ZMMWORD PTR [rdi + 2880]
vpxorq zmm13, zmm5, ZMMWORD PTR [rdi + 2752]
vpternlogq zmm28, zmm13, ZMMWORD PTR [rdi + 3072], 0x96
vmovdqu64 zmm14, ZMMWORD PTR [rdi + 2496]
vpternlogq zmm21, zmm14, ZMMWORD PTR [rdi + 2368], 0x96
vpxorq zmm27, zmm27, zmm21
vpternlogq zmm23, zmm27, zmm28, 0x96
vpxorq zmm20, zmm20, zmm23
vpternlogq zmm11, zmm20, zmm15, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 896], zmm11
vmovdqu64 zmm11, ZMMWORD PTR [rdi + 4800]
vmovdqu64 zmm15, ZMMWORD PTR [rdi + 4864]
vpternlogq zmm11, zmm15, ZMMWORD PTR [rdi + 4928], 0x96
vmovdqu64 zmm18, ZMMWORD PTR [rdi + 4672]
vpternlogq zmm0, zmm18, ZMMWORD PTR [rdi + 4736], 0x96
vpternlogq zmm2, zmm0, zmm11, 0x96
vmovdqu64 zmm11, ZMMWORD PTR [rdi + 4224]
vmovdqu64 zmm21, ZMMWORD PTR [rdi + 4288]
vpternlogq zmm11, zmm21, ZMMWORD PTR [rdi + 4352], 0x96
vmovdqu64 zmm23, ZMMWORD PTR [rdi + 4032]
vmovdqu64 zmm28, ZMMWORD PTR [rdi + 4096]
vpternlogq zmm23, zmm28, ZMMWORD PTR [rdi + 4160], 0x96
vpternlogq zmm10, zmm23, zmm11, 0x96
vpternlogq zmm4, zmm10, zmm2, 0x96
vmovdqu64 zmm2, ZMMWORD PTR [rdi + 3072]
vmovdqu64 zmm11, ZMMWORD PTR [rdi + 3136]
vpternlogq zmm2, zmm11, ZMMWORD PTR [rdi + 3200], 0x96
vmovdqu64 zmm11, ZMMWORD PTR [rdi + 2944]
vpternlogq zmm5, zmm11, ZMMWORD PTR [rdi + 3008], 0x96
vpternlogq zmm30, zmm5, zmm2, 0x96
vmovdqu64 zmm2, ZMMWORD PTR [rdi + 2560]
vpternlogq zmm14, zmm2, ZMMWORD PTR [rdi + 2624], 0x96
vpxorq zmm31, zmm31, zmm14
vmovdqu64 ZMMWORD PTR [rsi + 1728], zmm31
vpternlogq zmm25, zmm31, zmm30, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 1472], zmm25
vpternlogq zmm25, zmm9, zmm4, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 960], zmm25
vpternlogq zmm15, zmm18, zmm8, 0x96
vpternlogq zmm21, zmm28, zmm29, 0x96
vpternlogq zmm7, zmm21, zmm15, 0x96
vpternlogq zmm13, zmm11, ZMMWORD PTR [rdi + 3136], 0x96
vpxorq zmm2, zmm2, ZMMWORD PTR [rdi + 2368]
vmovdqu64 ZMMWORD PTR [rsi + 1792], zmm2
vpternlogq zmm26, zmm2, zmm13, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 1536], zmm26
vpternlogq zmm26, zmm6, zmm7, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 1024], zmm26
vpternlogq zmm1, zmm23, zmm0, 0x96
vpxorq zmm22, zmm22, zmm5
vmovdqu64 ZMMWORD PTR [rsi + 1600], zmm22
vpternlogq zmm22, zmm3, zmm1, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 1088], zmm22
vpternlogq zmm18, zmm28, zmm24, 0x96
vpxorq zmm27, zmm27, zmm11
vmovdqu64 ZMMWORD PTR [rsi + 1664], zmm27
vpternlogq zmm27, zmm19, zmm18, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 1152], zmm27
vpternlogq zmm31, zmm12, zmm10, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 1216], zmm31
vpternlogq zmm2, zmm16, zmm21, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 1280], zmm2
vpxorq zmm17, zmm17, zmm23
vmovdqu64 ZMMWORD PTR [rsi + 1344], zmm17
vpxorq zmm20, zmm20, zmm28
vmovdqu64 ZMMWORD PTR [rsi + 1408], zmm20
ret
.size flock_ab_leaf_interpolate0_opt, .-flock_ab_leaf_interpolate0_opt

.globl flock_ab_leaf_interpolate2_opt
.type flock_ab_leaf_interpolate2_opt,@function
.p2align 5
flock_ab_leaf_interpolate2_opt:
vmovdqu64 zmm0, ZMMWORD PTR [rdi + 0]
vmovdqu64 zmm1, ZMMWORD PTR [rdi + 192]
vpxorq zmm2, zmm0, zmm1
vmovdqu64 ZMMWORD PTR [rsi + 128], zmm2
vmovdqu64 zmm3, ZMMWORD PTR [rdi + 128]
vmovdqu64 zmm4, ZMMWORD PTR [rdi + 64]
vpternlogq zmm3, zmm4, zmm0, 0x96
vmovdqu64 zmm5, ZMMWORD PTR [rdi + 256]
vpternlogq zmm1, zmm5, ZMMWORD PTR [rdi + 320], 0x96
vpxorq zmm1, zmm3, zmm1
vmovdqu64 ZMMWORD PTR [rsi + 192], zmm1
vpternlogq zmm0, zmm4, zmm5, 0x96
vmovdqu64 zmm5, ZMMWORD PTR [rdi + 384]
vpxorq zmm0, zmm0, zmm5
vmovdqu64 zmm6, ZMMWORD PTR [rdi + 960]
vpxorq zmm7, zmm0, zmm6
vmovdqu64 ZMMWORD PTR [rsi + 256], zmm7
vmovdqu64 zmm8, ZMMWORD PTR [rdi + 512]
vmovdqu64 zmm9, ZMMWORD PTR [rdi + 448]
vpternlogq zmm8, zmm9, zmm5, 0x96
vpxorq zmm3, zmm3, zmm8
vmovdqu64 zmm10, ZMMWORD PTR [rdi + 1088]
vmovdqu64 zmm11, ZMMWORD PTR [rdi + 1024]
vpternlogq zmm10, zmm11, zmm6, 0x96
vpxorq zmm12, zmm3, zmm10
vmovdqu64 ZMMWORD PTR [rsi + 320], zmm12
vmovdqu64 zmm13, ZMMWORD PTR [rdi + 576]
vpxorq zmm9, zmm9, zmm13
vmovdqu64 zmm14, ZMMWORD PTR [rdi + 768]
vpternlogq zmm5, zmm9, zmm14, 0x96
vpxorq zmm4, zmm4, zmm5
vmovdqu64 zmm5, ZMMWORD PTR [rdi + 1152]
vpxorq zmm11, zmm11, zmm5
vmovdqu64 zmm15, ZMMWORD PTR [rdi + 1344]
vpternlogq zmm6, zmm11, zmm15, 0x96
vpternlogq zmm6, zmm4, zmm2, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 384], zmm6
vmovdqu64 zmm16, ZMMWORD PTR [rdi + 640]
vpternlogq zmm13, zmm16, ZMMWORD PTR [rdi + 704], 0x96
vmovdqu64 zmm17, ZMMWORD PTR [rdi + 832]
vpternlogq zmm14, zmm17, ZMMWORD PTR [rdi + 896], 0x96
vpternlogq zmm8, zmm13, zmm14, 0x96
vmovdqu64 zmm14, ZMMWORD PTR [rdi + 1216]
vpternlogq zmm5, zmm14, ZMMWORD PTR [rdi + 1280], 0x96
vmovdqu64 zmm18, ZMMWORD PTR [rdi + 1408]
vpternlogq zmm15, zmm18, ZMMWORD PTR [rdi + 1472], 0x96
vpternlogq zmm10, zmm5, zmm15, 0x96
vpternlogq zmm10, zmm8, zmm1, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 448], zmm10
vpternlogq zmm17, zmm16, zmm9, 0x96
vpternlogq zmm18, zmm14, zmm11, 0x96
vpternlogq zmm0, zmm17, zmm18, 0x96
vmovdqu64 zmm9, ZMMWORD PTR [rdi + 1536]
vpxorq zmm0, zmm0, zmm9
vmovdqu64 zmm11, ZMMWORD PTR [rdi + 3264]
vpxorq zmm15, zmm0, zmm11
vmovdqu64 ZMMWORD PTR [rsi + 512], zmm15
vpternlogq zmm3, zmm13, zmm5, 0x96
vmovdqu64 zmm5, ZMMWORD PTR [rdi + 1664]
vmovdqu64 zmm15, ZMMWORD PTR [rdi + 1600]
vpternlogq zmm5, zmm15, zmm9, 0x96
vpxorq zmm3, zmm3, zmm5
vmovdqu64 zmm18, ZMMWORD PTR [rdi + 3392]
vmovdqu64 zmm19, ZMMWORD PTR [rdi + 3328]
vpternlogq zmm18, zmm19, zmm11, 0x96
vpxorq zmm20, zmm3, zmm18
vmovdqu64 ZMMWORD PTR [rsi + 576], zmm20
vpternlogq zmm14, zmm16, zmm4, 0x96
vmovdqu64 zmm4, ZMMWORD PTR [rdi + 1728]
vpxorq zmm15, zmm15, zmm4
vmovdqu64 zmm20, ZMMWORD PTR [rdi + 1920]
vpternlogq zmm20, zmm15, zmm9, 0x96
vpxorq zmm14, zmm14, zmm20
vmovdqu64 zmm21, ZMMWORD PTR [rdi + 3456]
vpxorq zmm19, zmm19, zmm21
vmovdqu64 zmm22, ZMMWORD PTR [rdi + 3648]
vpternlogq zmm22, zmm19, zmm11, 0x96
vpternlogq zmm2, zmm14, zmm22, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 640], zmm2
vmovdqu64 zmm2, ZMMWORD PTR [rdi + 1792]
vpternlogq zmm4, zmm2, ZMMWORD PTR [rdi + 1856], 0x96
vmovdqu64 zmm23, ZMMWORD PTR [rdi + 1920]
vmovdqu64 zmm24, ZMMWORD PTR [rdi + 1984]
vpternlogq zmm23, zmm24, ZMMWORD PTR [rdi + 2048], 0x96
vpternlogq zmm23, zmm4, zmm5, 0x96
vpxorq zmm8, zmm8, zmm23
vmovdqu64 zmm25, ZMMWORD PTR [rdi + 3520]
vpternlogq zmm21, zmm25, ZMMWORD PTR [rdi + 3584], 0x96
vmovdqu64 zmm26, ZMMWORD PTR [rdi + 3648]
vmovdqu64 zmm27, ZMMWORD PTR [rdi + 3712]
vpternlogq zmm26, zmm27, ZMMWORD PTR [rdi + 3776], 0x96
vpternlogq zmm26, zmm21, zmm18, 0x96
vpternlogq zmm1, zmm8, zmm26, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 704], zmm1
vpternlogq zmm24, zmm2, zmm15, 0x96
vmovdqu64 zmm1, ZMMWORD PTR [rdi + 2112]
vpxorq zmm24, zmm24, zmm1
vmovdqu64 zmm15, ZMMWORD PTR [rdi + 2688]
vpternlogq zmm9, zmm24, zmm15, 0x96
vpxorq zmm17, zmm17, zmm9
vpternlogq zmm27, zmm25, zmm19, 0x96
vmovdqu64 zmm9, ZMMWORD PTR [rdi + 3840]
vpxorq zmm27, zmm27, zmm9
vmovdqu64 zmm19, ZMMWORD PTR [rdi + 4416]
vpternlogq zmm11, zmm27, zmm19, 0x96
vpternlogq zmm7, zmm17, zmm11, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 768], zmm7
vmovdqu64 zmm7, ZMMWORD PTR [rdi + 2240]
vmovdqu64 zmm11, ZMMWORD PTR [rdi + 2176]
vpternlogq zmm7, zmm11, zmm1, 0x96
vpxorq zmm4, zmm4, zmm7
vmovdqu64 zmm28, ZMMWORD PTR [rdi + 2816]
vmovdqu64 zmm29, ZMMWORD PTR [rdi + 2752]
vpternlogq zmm28, zmm29, zmm15, 0x96
vpternlogq zmm5, zmm4, zmm28, 0x96
vpxorq zmm13, zmm13, zmm5
vmovdqu64 zmm5, ZMMWORD PTR [rdi + 3968]
vpternlogq zmm5, zmm9, ZMMWORD PTR [rdi + 3904], 0x96
vpxorq zmm21, zmm21, zmm5
vmovdqu64 zmm30, ZMMWORD PTR [rdi + 4544]
vpternlogq zmm30, zmm19, ZMMWORD PTR [rdi + 4480], 0x96
vpternlogq zmm18, zmm21, zmm30, 0x96
vpternlogq zmm12, zmm13, zmm18, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 832], zmm12
vmovdqu64 zmm12, ZMMWORD PTR [rdi + 2304]
vpxorq zmm11, zmm11, zmm12
vpternlogq zmm1, zmm11, ZMMWORD PTR [rdi + 2496], 0x96
vpxorq zmm2, zmm2, zmm1
vmovdqu64 zmm1, ZMMWORD PTR [rdi + 2880]
vpxorq zmm29, zmm29, zmm1
vpternlogq zmm15, zmm29, ZMMWORD PTR [rdi + 3072], 0x96
vpternlogq zmm20, zmm2, zmm15, 0x96
vpxorq zmm16, zmm16, zmm20
vmovdqu64 zmm15, ZMMWORD PTR [rdi + 4032]
vpxorq zmm18, zmm15, ZMMWORD PTR [rdi + 3904]
vpternlogq zmm9, zmm18, ZMMWORD PTR [rdi + 4224], 0x96
vpxorq zmm25, zmm25, zmm9
vmovdqu64 zmm9, ZMMWORD PTR [rdi + 4608]
vpxorq zmm20, zmm9, ZMMWORD PTR [rdi + 4480]
vpternlogq zmm19, zmm20, ZMMWORD PTR [rdi + 4800], 0x96
vpternlogq zmm22, zmm25, zmm19, 0x96
vpternlogq zmm6, zmm16, zmm22, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 896], zmm6
vmovdqu64 zmm6, ZMMWORD PTR [rdi + 2368]
vmovdqu64 ZMMWORD PTR [rsi + 1920], zmm6
vpternlogq zmm12, zmm6, ZMMWORD PTR [rdi + 2432], 0x96
vmovdqu64 ZMMWORD PTR [rsi + 1856], zmm12
vmovdqu64 zmm19, ZMMWORD PTR [rdi + 2496]
vmovdqu64 zmm22, ZMMWORD PTR [rdi + 2560]
vpternlogq zmm19, zmm22, ZMMWORD PTR [rdi + 2624], 0x96
vpternlogq zmm7, zmm12, zmm19, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 1728], zmm7
vmovdqu64 zmm19, ZMMWORD PTR [rdi + 2944]
vpternlogq zmm1, zmm19, ZMMWORD PTR [rdi + 3008], 0x96
vmovdqu64 zmm31, ZMMWORD PTR [rdi + 3072]
vmovdqu64 zmm19, ZMMWORD PTR [rdi + 3136]
vpternlogq zmm31, zmm19, ZMMWORD PTR [rdi + 3200], 0x96
vpternlogq zmm28, zmm1, zmm31, 0x96
vpternlogq zmm23, zmm7, zmm28, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 1472], zmm23
vmovdqu64 zmm28, ZMMWORD PTR [rdi + 4096]
vpternlogq zmm15, zmm28, ZMMWORD PTR [rdi + 4160], 0x96
vmovdqu64 zmm31, ZMMWORD PTR [rdi + 4224]
vmovdqu64 zmm28, ZMMWORD PTR [rdi + 4288]
vpternlogq zmm31, zmm28, ZMMWORD PTR [rdi + 4352], 0x96
vpternlogq zmm5, zmm15, zmm31, 0x96
vmovdqu64 zmm31, ZMMWORD PTR [rdi + 4672]
vpternlogq zmm9, zmm31, ZMMWORD PTR [rdi + 4736], 0x96
vmovdqu64 zmm31, ZMMWORD PTR [rdi + 4800]
vmovdqu64 zmm28, ZMMWORD PTR [rdi + 4864]
vpternlogq zmm31, zmm28, ZMMWORD PTR [rdi + 4928], 0x96
vpternlogq zmm30, zmm9, zmm31, 0x96
vpternlogq zmm26, zmm5, zmm30, 0x96
vpternlogq zmm23, zmm10, zmm26, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 960], zmm23
vpternlogq zmm22, zmm6, zmm11, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 1792], zmm22
vmovdqu64 zmm10, ZMMWORD PTR [rdi + 2944]
vpternlogq zmm19, zmm10, zmm29, 0x96
vpternlogq zmm24, zmm22, zmm19, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 1536], zmm24
vmovdqu64 zmm11, ZMMWORD PTR [rdi + 4096]
vpternlogq zmm18, zmm11, ZMMWORD PTR [rdi + 4288], 0x96
vmovdqu64 zmm19, ZMMWORD PTR [rdi + 4672]
vpternlogq zmm28, zmm19, zmm20, 0x96
vpternlogq zmm27, zmm18, zmm28, 0x96
vpternlogq zmm24, zmm0, zmm27, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 1024], zmm24
vpternlogq zmm4, zmm12, zmm1, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 1600], zmm4
vpternlogq zmm21, zmm15, zmm9, 0x96
vpternlogq zmm4, zmm3, zmm21, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 1088], zmm4
vpternlogq zmm10, zmm6, zmm2, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 1664], zmm10
vpternlogq zmm19, zmm11, zmm25, 0x96
vpternlogq zmm10, zmm14, zmm19, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 1152], zmm10
vpternlogq zmm7, zmm8, zmm5, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 1216], zmm7
vpternlogq zmm22, zmm17, zmm18, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 1280], zmm22
vpternlogq zmm12, zmm13, zmm15, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 1344], zmm12
vpternlogq zmm6, zmm16, zmm11, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 1408], zmm6
ret
.size flock_ab_leaf_interpolate2_opt, .-flock_ab_leaf_interpolate2_opt
