// 100% original zero-spill, zero-stack-frame AVX-512 VPTERNLOGQ
// memory-fused leaf interpolation kernels (replaces compiler-spilled
// sub rsp, 2432 frames in ab_leaf_accum_nv.S).
.text

.globl flock_ab_leaf_interpolate0_opt
.type flock_ab_leaf_interpolate0_opt,@function
.p2align 5
flock_ab_leaf_interpolate0_opt:
vmovdqu64 zmm0, ZMMWORD PTR [rdi + 0]
vmovdqu64 ZMMWORD PTR [rsi + 0], zmm0
vpxorq zmm0, zmm0, ZMMWORD PTR [rdi + 64]
vmovdqu64 zmm1, ZMMWORD PTR [rdi + 192]
vpxorq zmm2, zmm1, ZMMWORD PTR [rdi + 256]
vpxorq zmm3, zmm0, zmm2
vmovdqu64 zmm4, ZMMWORD PTR [rdi + 576]
vpxorq zmm5, zmm4, ZMMWORD PTR [rdi + 640]
vmovdqu64 zmm6, ZMMWORD PTR [rdi + 768]
vpxorq zmm7, zmm6, ZMMWORD PTR [rdi + 832]
vpxorq zmm8, zmm5, zmm7
vpxorq zmm9, zmm3, zmm8
vpxorq zmm10, zmm9, ZMMWORD PTR [rdi + 3264]
vmovdqu64 zmm11, ZMMWORD PTR [rdi + 1728]
vpxorq zmm12, zmm11, ZMMWORD PTR [rdi + 1792]
vmovdqu64 zmm13, ZMMWORD PTR [rdi + 1856]
vpternlogq zmm13, zmm12, ZMMWORD PTR [rdi + 3328], 0x96
vmovdqu64 zmm14, ZMMWORD PTR [rdi + 1408]
vpxorq zmm15, zmm14, ZMMWORD PTR [rdi + 1344]
vpxorq zmm16, zmm15, ZMMWORD PTR [rdi + 1472]
vpternlogq zmm13, zmm10, zmm16, 0x96
vmovdqu64 zmm17, ZMMWORD PTR [rdi + 128]
vpxorq zmm18, zmm17, ZMMWORD PTR [rdi + 320]
vmovdqu64 zmm19, ZMMWORD PTR [rdi + 704]
vpxorq zmm20, zmm19, ZMMWORD PTR [rdi + 896]
vpxorq zmm21, zmm18, zmm20
vpxorq zmm22, zmm21, ZMMWORD PTR [rdi + 3392]
vpxorq zmm13, zmm13, zmm22
vmovdqu64 ZMMWORD PTR [rsi + 576], zmm13
vmovdqu64 zmm23, ZMMWORD PTR [rdi + 384]
vpxorq zmm24, zmm23, ZMMWORD PTR [rdi + 960]
vpxorq zmm25, zmm24, ZMMWORD PTR [rdi + 1536]
vpxorq zmm9, zmm9, zmm21
vpternlogq zmm9, zmm25, zmm16, 0x96
vmovdqu64 zmm26, ZMMWORD PTR [rdi + 448]
vpxorq zmm27, zmm26, ZMMWORD PTR [rdi + 1024]
vpxorq zmm28, zmm27, ZMMWORD PTR [rdi + 1600]
vmovdqu64 zmm29, ZMMWORD PTR [rdi + 512]
vpxorq zmm30, zmm29, ZMMWORD PTR [rdi + 1088]
vpternlogq zmm9, zmm28, zmm30, 0x96
vmovdqu64 zmm31, ZMMWORD PTR [rdi + 1216]
vpxorq zmm13, zmm31, ZMMWORD PTR [rdi + 1152]
vpxorq zmm21, zmm13, ZMMWORD PTR [rdi + 1280]
vpxorq zmm4, zmm21, ZMMWORD PTR [rdi + 1664]
vpxorq zmm9, zmm9, zmm4
vmovdqu64 ZMMWORD PTR [rsi + 448], zmm9
vpternlogq zmm11, zmm10, zmm28, 0x96
vpxorq zmm31, zmm31, zmm15
vpxorq zmm11, zmm11, zmm31
vmovdqu64 ZMMWORD PTR [rsi + 512], zmm11
vpxorq zmm17, zmm17, zmm0
vmovdqu64 ZMMWORD PTR [rsi + 64], zmm17
vpternlogq zmm29, zmm23, zmm18, 0x96
vpxorq zmm26, zmm26, zmm3
vpxorq zmm29, zmm29, zmm26
vmovdqu64 ZMMWORD PTR [rsi + 192], zmm29
vpternlogq zmm19, zmm18, zmm21, 0x96
vpxorq zmm5, zmm5, zmm3
vpxorq zmm19, zmm19, zmm5
vmovdqu64 ZMMWORD PTR [rsi + 320], zmm19
vmovdqu64 zmm3, ZMMWORD PTR [rdi + 3456]
vpxorq zmm9, zmm3, ZMMWORD PTR [rdi + 3328]
vpxorq zmm10, zmm9, zmm10
vpxorq zmm11, zmm10, ZMMWORD PTR [rdi + 3648]
vpxorq zmm15, zmm14, ZMMWORD PTR [rdi + 1920]
vpternlogq zmm15, zmm11, zmm12, 0x96
vpxorq zmm24, zmm24, ZMMWORD PTR [rdi + 2112]
vpxorq zmm15, zmm15, zmm24
vmovdqu64 ZMMWORD PTR [rsi + 640], zmm15
vpternlogq zmm1, zmm23, zmm0, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 128], zmm1
vmovdqu64 zmm0, ZMMWORD PTR [rdi + 1984]
vpxorq zmm1, zmm0, ZMMWORD PTR [rdi + 1920]
vpxorq zmm12, zmm1, zmm12
vpxorq zmm27, zmm12, zmm27
vmovdqu64 zmm15, ZMMWORD PTR [rdi + 3712]
vpternlogq zmm15, zmm27, ZMMWORD PTR [rdi + 2176], 0x96
vmovdqu64 zmm17, ZMMWORD PTR [rdi + 3520]
vpxorq zmm18, zmm17, ZMMWORD PTR [rdi + 2240]
vmovdqu64 zmm19, ZMMWORD PTR [rdi + 2048]
vpxorq zmm23, zmm19, ZMMWORD PTR [rdi + 1856]
vpternlogq zmm18, zmm23, ZMMWORD PTR [rdi + 3584], 0x96
vpternlogq zmm18, zmm15, zmm24, 0x96
vpxorq zmm30, zmm11, zmm30
vpternlogq zmm30, zmm22, ZMMWORD PTR [rdi + 3776], 0x96
vpxorq zmm18, zmm18, zmm30
vmovdqu64 ZMMWORD PTR [rsi + 704], zmm18
vpxorq zmm13, zmm13, ZMMWORD PTR [rdi + 1344]
vpternlogq zmm6, zmm13, zmm25, 0x96
vpxorq zmm6, zmm6, zmm5
vmovdqu64 ZMMWORD PTR [rsi + 384], zmm6
vmovdqu64 zmm5, ZMMWORD PTR [rdi + 1152]
vpxorq zmm6, zmm5, ZMMWORD PTR [rdi + 2304]
vmovdqu64 zmm18, ZMMWORD PTR [rdi + 2688]
vpternlogq zmm18, zmm6, ZMMWORD PTR [rdi + 4416], 0x96
vpxorq zmm17, zmm17, ZMMWORD PTR [rdi + 3840]
vpternlogq zmm18, zmm17, zmm10, 0x96
vpxorq zmm18, zmm18, zmm15
vmovdqu64 ZMMWORD PTR [rsi + 768], zmm18
vpternlogq zmm5, zmm26, ZMMWORD PTR [rdi + 576], 0x96
vmovdqu64 ZMMWORD PTR [rsi + 256], zmm5
vmovdqu64 zmm5, ZMMWORD PTR [rdi + 2944]
vpternlogq zmm5, zmm0, ZMMWORD PTR [rdi + 2496], 0x96
vmovdqu64 zmm0, ZMMWORD PTR [rdi + 2368]
vpxorq zmm6, zmm0, ZMMWORD PTR [rdi + 2304]
vpxorq zmm5, zmm5, zmm6
vmovdqu64 ZMMWORD PTR [rsi + 1664], zmm5
vpxorq zmm12, zmm6, zmm12
vpxorq zmm5, zmm12, ZMMWORD PTR [rdi + 3904]
vpxorq zmm17, zmm5, zmm17
vpxorq zmm15, zmm17, ZMMWORD PTR [rdi + 4480]
vpxorq zmm18, zmm15, ZMMWORD PTR [rdi + 4416]
vmovdqu64 zmm24, ZMMWORD PTR [rdi + 4032]
vpxorq zmm26, zmm24, ZMMWORD PTR [rdi + 4608]
vpternlogq zmm26, zmm18, zmm11, 0x96
vmovdqu64 zmm11, ZMMWORD PTR [rdi + 2688]
vpxorq zmm27, zmm11, ZMMWORD PTR [rdi + 2752]
vpxorq zmm29, zmm27, ZMMWORD PTR [rdi + 2880]
vpternlogq zmm26, zmm29, zmm13, 0x96
vmovdqu64 zmm13, ZMMWORD PTR [rdi + 2496]
vpxorq zmm3, zmm13, ZMMWORD PTR [rdi + 2112]
vpxorq zmm13, zmm3, ZMMWORD PTR [rdi + 3072]
vpxorq zmm25, zmm13, zmm25
vmovdqu64 zmm19, ZMMWORD PTR [rdi + 4800]
vpternlogq zmm19, zmm25, ZMMWORD PTR [rdi + 4224], 0x96
vpxorq zmm26, zmm26, zmm19
vmovdqu64 ZMMWORD PTR [rsi + 896], zmm26
vpxorq zmm23, zmm23, ZMMWORD PTR [rdi + 2432]
vpternlogq zmm27, zmm23, ZMMWORD PTR [rdi + 2816], 0x96
vmovdqu64 zmm25, ZMMWORD PTR [rdi + 3968]
vpxorq zmm26, zmm25, ZMMWORD PTR [rdi + 3584]
vpxorq zmm18, zmm26, zmm18
vpternlogq zmm18, zmm27, ZMMWORD PTR [rdi + 4544], 0x96
vpternlogq zmm21, zmm10, zmm22, 0x96
vpxorq zmm21, zmm18, zmm21
vmovdqu64 ZMMWORD PTR [rsi + 832], zmm21
vpxorq zmm14, zmm14, ZMMWORD PTR [rdi + 256]
vmovdqu64 zmm10, ZMMWORD PTR [rdi + 4672]
vpternlogq zmm10, zmm14, ZMMWORD PTR [rdi + 2944], 0x96
vpxorq zmm24, zmm24, ZMMWORD PTR [rdi + 4096]
vpternlogq zmm10, zmm24, zmm17, 0x96
vpxorq zmm3, zmm8, zmm3
vmovdqu64 zmm14, ZMMWORD PTR [rdi + 960]
vpternlogq zmm14, zmm3, ZMMWORD PTR [rdi + 4224], 0x96
vpxorq zmm10, zmm10, zmm14
vmovdqu64 ZMMWORD PTR [rsi + 1152], zmm10
vmovdqu64 zmm3, ZMMWORD PTR [rdi + 2560]
vpxorq zmm10, zmm3, ZMMWORD PTR [rdi + 2176]
vpxorq zmm5, zmm10, zmm5
vmovdqu64 zmm21, ZMMWORD PTR [rdi + 1024]
vpternlogq zmm21, zmm5, ZMMWORD PTR [rdi + 4288], 0x96
vpxorq zmm11, zmm11, ZMMWORD PTR [rdi + 640]
vpternlogq zmm11, zmm7, zmm24, 0x96
vpxorq zmm11, zmm21, zmm11
vmovdqu64 ZMMWORD PTR [rsi + 1280], zmm11
vmovdqu64 zmm5, ZMMWORD PTR [rdi + 2880]
vpxorq zmm5, zmm5, ZMMWORD PTR [rdi + 2944]
vpxorq zmm10, zmm10, ZMMWORD PTR [rdi + 3136]
vmovdqu64 zmm11, ZMMWORD PTR [rdi + 2752]
vpternlogq zmm11, zmm5, zmm10, 0x96
vpternlogq zmm9, zmm24, ZMMWORD PTR [rdi + 64], 0x96
vpternlogq zmm9, zmm15, zmm31, 0x96
vpxorq zmm2, zmm2, zmm8
vpternlogq zmm9, zmm11, zmm2, 0x96
vmovdqu64 zmm8, ZMMWORD PTR [rdi + 4608]
vpxorq zmm8, zmm8, ZMMWORD PTR [rdi + 4672]
vmovdqu64 zmm15, ZMMWORD PTR [rdi + 3712]
vpternlogq zmm15, zmm8, ZMMWORD PTR [rdi + 4288], 0x96
vpternlogq zmm15, zmm28, ZMMWORD PTR [rdi + 4864], 0x96
vpxorq zmm9, zmm9, zmm15
vmovdqu64 ZMMWORD PTR [rsi + 1024], zmm9
vpxorq zmm24, zmm24, ZMMWORD PTR [rdi + 4160]
vpxorq zmm9, zmm24, ZMMWORD PTR [rdi + 4352]
vmovdqu64 zmm22, ZMMWORD PTR [rdi + 3840]
vpternlogq zmm22, zmm25, ZMMWORD PTR [rdi + 1088], 0x96
vmovdqu64 zmm25, ZMMWORD PTR [rdi + 2624]
vpxorq zmm28, zmm25, ZMMWORD PTR [rdi + 2240]
vpternlogq zmm22, zmm9, zmm28, 0x96
vpxorq zmm20, zmm20, zmm23
vpternlogq zmm22, zmm20, zmm14, 0x96
vpxorq zmm22, zmm22, zmm21
vmovdqu64 ZMMWORD PTR [rsi + 1216], zmm22
vmovdqu64 zmm14, ZMMWORD PTR [rdi + 4096]
vpternlogq zmm14, zmm29, ZMMWORD PTR [rdi + 832], 0x96
vpxorq zmm13, zmm12, zmm13
vpxorq zmm14, zmm14, zmm13
vmovdqu64 ZMMWORD PTR [rsi + 1408], zmm14
vpxorq zmm0, zmm0, zmm3
vmovdqu64 ZMMWORD PTR [rsi + 1792], zmm0
vpxorq zmm5, zmm5, ZMMWORD PTR [rdi + 3008]
vpxorq zmm10, zmm10, zmm28
vpternlogq zmm10, zmm5, ZMMWORD PTR [rdi + 3200], 0x96
vpternlogq zmm13, zmm10, zmm27, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 1472], zmm13
vpxorq zmm7, zmm7, ZMMWORD PTR [rdi + 896]
vpternlogq zmm7, zmm12, zmm24, 0x96
vpxorq zmm7, zmm7, zmm27
vmovdqu64 ZMMWORD PTR [rsi + 1344], zmm7
vmovdqu64 zmm0, ZMMWORD PTR [rdi + 2048]
vpternlogq zmm0, zmm1, zmm5, 0x96
vpxorq zmm7, zmm6, ZMMWORD PTR [rdi + 2432]
vpxorq zmm0, zmm0, zmm7
vmovdqu64 ZMMWORD PTR [rsi + 1600], zmm0
vmovdqu64 zmm0, ZMMWORD PTR [rdi + 320]
vpternlogq zmm0, zmm17, ZMMWORD PTR [rdi + 3456], 0x96
vpternlogq zmm0, zmm5, zmm24, 0x96
vpternlogq zmm0, zmm26, zmm8, 0x96
vpxorq zmm16, zmm16, ZMMWORD PTR [rdi + 4736]
vpternlogq zmm0, zmm16, zmm2, 0x96
vpxorq zmm0, zmm0, zmm20
vmovdqu64 ZMMWORD PTR [rsi + 1088], zmm0
vpternlogq zmm3, zmm25, ZMMWORD PTR [rdi + 2496], 0x96
vpxorq zmm3, zmm3, zmm7
vmovdqu64 ZMMWORD PTR [rsi + 1728], zmm3
vpternlogq zmm1, zmm6, ZMMWORD PTR [rdi + 1792], 0x96
vpxorq zmm1, zmm1, zmm11
vmovdqu64 ZMMWORD PTR [rsi + 1536], zmm1
vpxorq zmm4, zmm4, ZMMWORD PTR [rdi + 4928]
vpternlogq zmm4, zmm9, zmm16, 0x96
vpternlogq zmm4, zmm10, zmm30, 0x96
vpternlogq zmm4, zmm19, zmm18, 0x96
vpxorq zmm4, zmm4, zmm15
vmovdqu64 ZMMWORD PTR [rsi + 960], zmm4
ret
.size flock_ab_leaf_interpolate0_opt, .-flock_ab_leaf_interpolate0_opt

.globl flock_ab_leaf_interpolate2_opt
.type flock_ab_leaf_interpolate2_opt,@function
.p2align 5
flock_ab_leaf_interpolate2_opt:
vmovdqu64 zmm0, ZMMWORD PTR [rdi + 2368]
vmovdqu64 ZMMWORD PTR [rsi + 1920], zmm0
vmovdqu64 zmm1, ZMMWORD PTR [rdi + 0]
vpxorq zmm2, zmm1, ZMMWORD PTR [rdi + 192]
vmovdqu64 ZMMWORD PTR [rsi + 128], zmm2
vpxorq zmm1, zmm1, ZMMWORD PTR [rdi + 64]
vpxorq zmm3, zmm1, ZMMWORD PTR [rdi + 256]
vmovdqu64 zmm4, ZMMWORD PTR [rdi + 128]
vmovdqu64 zmm5, ZMMWORD PTR [rdi + 320]
vpternlogq zmm5, zmm4, ZMMWORD PTR [rdi + 192], 0x96
vpxorq zmm5, zmm3, zmm5
vmovdqu64 ZMMWORD PTR [rsi + 192], zmm5
vpxorq zmm0, zmm0, ZMMWORD PTR [rdi + 2304]
vpxorq zmm6, zmm0, ZMMWORD PTR [rdi + 2432]
vmovdqu64 ZMMWORD PTR [rsi + 1856], zmm6
vmovdqu64 zmm7, ZMMWORD PTR [rdi + 2240]
vpxorq zmm8, zmm7, ZMMWORD PTR [rdi + 2560]
vpternlogq zmm6, zmm8, ZMMWORD PTR [rdi + 2624], 0x96
vmovdqu64 zmm9, ZMMWORD PTR [rdi + 2176]
vpxorq zmm10, zmm9, ZMMWORD PTR [rdi + 2112]
vpxorq zmm11, zmm10, ZMMWORD PTR [rdi + 2496]
vpxorq zmm6, zmm6, zmm11
vmovdqu64 ZMMWORD PTR [rsi + 1728], zmm6
vmovdqu64 zmm12, ZMMWORD PTR [rdi + 960]
vpternlogq zmm12, zmm3, ZMMWORD PTR [rdi + 384], 0x96
vmovdqu64 ZMMWORD PTR [rsi + 256], zmm12
vmovdqu64 zmm13, ZMMWORD PTR [rdi + 1792]
vpxorq zmm14, zmm13, ZMMWORD PTR [rdi + 1728]
vpxorq zmm10, zmm14, zmm10
vpxorq zmm15, zmm10, zmm0
vpxorq zmm16, zmm15, ZMMWORD PTR [rdi + 4096]
vpxorq zmm17, zmm16, ZMMWORD PTR [rdi + 4032]
vmovdqu64 zmm18, ZMMWORD PTR [rdi + 3904]
vpxorq zmm19, zmm18, ZMMWORD PTR [rdi + 3840]
vpxorq zmm20, zmm17, zmm19
vpxorq zmm21, zmm20, ZMMWORD PTR [rdi + 4672]
vmovdqu64 zmm22, ZMMWORD PTR [rdi + 2944]
vmovdqu64 zmm23, ZMMWORD PTR [rdi + 1216]
vpternlogq zmm23, zmm22, ZMMWORD PTR [rdi + 64], 0x96
vpternlogq zmm23, zmm21, ZMMWORD PTR [rdi + 3520], 0x96
vmovdqu64 zmm24, ZMMWORD PTR [rdi + 640]
vpxorq zmm25, zmm24, ZMMWORD PTR [rdi + 576]
vmovdqu64 zmm26, ZMMWORD PTR [rdi + 1600]
vpxorq zmm27, zmm26, ZMMWORD PTR [rdi + 1536]
vpxorq zmm28, zmm25, zmm27
vmovdqu64 zmm29, ZMMWORD PTR [rdi + 1920]
vpxorq zmm30, zmm29, ZMMWORD PTR [rdi + 2496]
vmovdqu64 zmm31, ZMMWORD PTR [rdi + 4224]
vpternlogq zmm31, zmm30, ZMMWORD PTR [rdi + 768], 0x96
vmovdqu64 zmm2, ZMMWORD PTR [rdi + 448]
vpxorq zmm3, zmm2, ZMMWORD PTR [rdi + 384]
vpternlogq zmm31, zmm28, zmm3, 0x96
vpxorq zmm23, zmm23, zmm31
vmovdqu64 ZMMWORD PTR [rsi + 1152], zmm23
vmovdqu64 zmm5, ZMMWORD PTR [rdi + 512]
vpxorq zmm6, zmm5, ZMMWORD PTR [rdi + 896]
vpternlogq zmm6, zmm20, ZMMWORD PTR [rdi + 3968], 0x96
vmovdqu64 zmm8, ZMMWORD PTR [rdi + 2048]
vpxorq zmm12, zmm8, ZMMWORD PTR [rdi + 2624]
vmovdqu64 zmm20, ZMMWORD PTR [rdi + 4160]
vpxorq zmm23, zmm20, ZMMWORD PTR [rdi + 4352]
vpternlogq zmm6, zmm12, zmm23, 0x96
vpxorq zmm7, zmm7, ZMMWORD PTR [rdi + 1856]
vpxorq zmm29, zmm7, ZMMWORD PTR [rdi + 2432]
vmovdqu64 zmm8, ZMMWORD PTR [rdi + 1664]
vpxorq zmm4, zmm8, ZMMWORD PTR [rdi + 704]
vpxorq zmm8, zmm29, zmm4
vmovdqu64 zmm5, ZMMWORD PTR [rdi + 2560]
vpxorq zmm24, zmm5, ZMMWORD PTR [rdi + 1984]
vmovdqu64 zmm5, ZMMWORD PTR [rdi + 4288]
vpternlogq zmm5, zmm24, ZMMWORD PTR [rdi + 832], 0x96
vpternlogq zmm6, zmm8, zmm5, 0x96
vpxorq zmm6, zmm6, zmm31
vmovdqu64 ZMMWORD PTR [rsi + 1216], zmm6
vpxorq zmm6, zmm22, ZMMWORD PTR [rdi + 2880]
vpternlogq zmm29, zmm6, ZMMWORD PTR [rdi + 3008], 0x96
vpxorq zmm31, zmm29, zmm15
vmovdqu64 ZMMWORD PTR [rsi + 1600], zmm31
vpternlogq zmm13, zmm22, zmm0, 0x96
vpxorq zmm13, zmm13, zmm11
vmovdqu64 ZMMWORD PTR [rsi + 1664], zmm13
vpxorq zmm2, zmm2, ZMMWORD PTR [rdi + 2688]
vpxorq zmm17, zmm28, zmm17
vpternlogq zmm2, zmm17, zmm18, 0x96
vpxorq zmm2, zmm2, zmm5
vmovdqu64 ZMMWORD PTR [rsi + 1280], zmm2
vpxorq zmm24, zmm24, ZMMWORD PTR [rdi + 3136]
vpxorq zmm15, zmm24, zmm15
vpxorq zmm6, zmm6, ZMMWORD PTR [rdi + 2752]
vpternlogq zmm26, zmm15, zmm6, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 1536], zmm26
vmovdqu64 zmm2, ZMMWORD PTR [rdi + 2688]
vpxorq zmm5, zmm2, ZMMWORD PTR [rdi + 2752]
vpxorq zmm11, zmm5, ZMMWORD PTR [rdi + 2816]
vpternlogq zmm17, zmm11, zmm20, 0x96
vpxorq zmm17, zmm17, zmm8
vmovdqu64 ZMMWORD PTR [rsi + 1344], zmm17
vpternlogq zmm9, zmm0, ZMMWORD PTR [rdi + 2560], 0x96
vmovdqu64 ZMMWORD PTR [rsi + 1792], zmm9
vpxorq zmm5, zmm5, ZMMWORD PTR [rdi + 2880]
vpternlogq zmm16, zmm5, ZMMWORD PTR [rdi + 640], 0x96
vpxorq zmm30, zmm30, ZMMWORD PTR [rdi + 3072]
vpxorq zmm27, zmm30, zmm27
vpxorq zmm16, zmm16, zmm27
vmovdqu64 ZMMWORD PTR [rsi + 1408], zmm16
vmovdqu64 zmm0, ZMMWORD PTR [rdi + 1024]
vpxorq zmm8, zmm0, ZMMWORD PTR [rdi + 960]
vpxorq zmm9, zmm8, ZMMWORD PTR [rdi + 1088]
vpxorq zmm1, zmm1, zmm3
vmovdqu64 zmm3, ZMMWORD PTR [rdi + 128]
vpxorq zmm3, zmm3, ZMMWORD PTR [rdi + 512]
vmovdqa64 zmm13, zmm9
vpternlogq zmm13, zmm1, zmm3, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 320], zmm13
vpxorq zmm12, zmm29, zmm12
vpternlogq zmm12, zmm11, ZMMWORD PTR [rdi + 3200], 0x96
vpternlogq zmm27, zmm15, ZMMWORD PTR [rdi + 1664], 0x96
vpxorq zmm27, zmm12, zmm27
vmovdqu64 ZMMWORD PTR [rsi + 1472], zmm27
vpxorq zmm28, zmm1, zmm28
vpternlogq zmm20, zmm28, ZMMWORD PTR [rdi + 4608], 0x96
vpxorq zmm4, zmm3, zmm4
vpternlogq zmm20, zmm4, zmm29, 0x96
vmovdqu64 zmm13, ZMMWORD PTR [rdi + 1216]
vpxorq zmm15, zmm13, ZMMWORD PTR [rdi + 1152]
vpxorq zmm16, zmm15, ZMMWORD PTR [rdi + 1280]
vpxorq zmm17, zmm16, ZMMWORD PTR [rdi + 4736]
vmovdqu64 zmm18, ZMMWORD PTR [rdi + 3584]
vpxorq zmm22, zmm18, ZMMWORD PTR [rdi + 3968]
vpternlogq zmm20, zmm17, zmm22, 0x96
vmovdqu64 zmm26, ZMMWORD PTR [rdi + 3456]
vpxorq zmm27, zmm26, ZMMWORD PTR [rdi + 3520]
vpxorq zmm29, zmm27, zmm21
vpxorq zmm20, zmm20, zmm29
vmovdqu64 ZMMWORD PTR [rsi + 1088], zmm20
vpxorq zmm7, zmm7, ZMMWORD PTR [rdi + 4480]
vpternlogq zmm7, zmm9, zmm11, 0x96
vpxorq zmm4, zmm4, ZMMWORD PTR [rdi + 3392]
vpxorq zmm10, zmm10, zmm19
vpternlogq zmm7, zmm4, zmm10, 0x96
vpxorq zmm28, zmm28, ZMMWORD PTR [rdi + 3328]
vpxorq zmm11, zmm28, ZMMWORD PTR [rdi + 3264]
vpxorq zmm27, zmm11, zmm27
vpxorq zmm19, zmm27, ZMMWORD PTR [rdi + 4416]
vpternlogq zmm22, zmm19, ZMMWORD PTR [rdi + 4544], 0x96
vpxorq zmm7, zmm7, zmm22
vmovdqu64 ZMMWORD PTR [rsi + 832], zmm7
vmovdqu64 zmm7, ZMMWORD PTR [rdi + 4480]
vpxorq zmm7, zmm7, ZMMWORD PTR [rdi + 4608]
vpxorq zmm0, zmm0, zmm15
vpternlogq zmm28, zmm7, zmm0, 0x96
vpternlogq zmm28, zmm6, zmm29, 0x96
vmovdqu64 zmm6, ZMMWORD PTR [rdi + 256]
vpxorq zmm6, zmm6, ZMMWORD PTR [rdi + 832]
vpxorq zmm15, zmm6, ZMMWORD PTR [rdi + 1408]
vmovdqu64 zmm20, ZMMWORD PTR [rdi + 4288]
vpternlogq zmm20, zmm24, ZMMWORD PTR [rdi + 3712], 0x96
vpternlogq zmm20, zmm15, ZMMWORD PTR [rdi + 4864], 0x96
vpxorq zmm28, zmm28, zmm20
vmovdqu64 ZMMWORD PTR [rsi + 1024], zmm28
vpxorq zmm24, zmm4, ZMMWORD PTR [rdi + 3776]
vpternlogq zmm21, zmm24, ZMMWORD PTR [rdi + 4928], 0x96
vpternlogq zmm21, zmm23, zmm17, 0x96
vmovdqu64 zmm17, ZMMWORD PTR [rdi + 320]
vpxorq zmm17, zmm17, ZMMWORD PTR [rdi + 896]
vpternlogq zmm9, zmm17, ZMMWORD PTR [rdi + 1472], 0x96
vpternlogq zmm21, zmm9, zmm22, 0x96
vpternlogq zmm21, zmm12, zmm20, 0x96
vmovdqu64 zmm12, ZMMWORD PTR [rdi + 192]
vpxorq zmm12, zmm12, ZMMWORD PTR [rdi + 768]
vpxorq zmm20, zmm12, ZMMWORD PTR [rdi + 1344]
vpxorq zmm22, zmm20, ZMMWORD PTR [rdi + 4800]
vmovdqu64 zmm23, ZMMWORD PTR [rdi + 4224]
vpternlogq zmm23, zmm22, ZMMWORD PTR [rdi + 3648], 0x96
vpternlogq zmm23, zmm7, zmm30, 0x96
vpxorq zmm21, zmm21, zmm23
vmovdqu64 ZMMWORD PTR [rsi + 960], zmm21
vmovdqu64 zmm7, ZMMWORD PTR [rdi + 1536]
vpternlogq zmm7, zmm0, ZMMWORD PTR [rdi + 3264], 0x96
vpternlogq zmm25, zmm1, zmm15, 0x96
vpxorq zmm7, zmm7, zmm25
vmovdqu64 ZMMWORD PTR [rsi + 512], zmm7
vmovdqu64 zmm0, ZMMWORD PTR [rdi + 1856]
vpternlogq zmm0, zmm18, ZMMWORD PTR [rdi + 2048], 0x96
vpternlogq zmm0, zmm27, zmm17, 0x96
vmovdqu64 zmm7, ZMMWORD PTR [rdi + 1920]
vpternlogq zmm7, zmm12, ZMMWORD PTR [rdi + 3648], 0x96
vpternlogq zmm0, zmm7, zmm24, 0x96
vpxorq zmm14, zmm14, zmm6
vmovdqu64 zmm6, ZMMWORD PTR [rdi + 1984]
vpternlogq zmm6, zmm14, ZMMWORD PTR [rdi + 3712], 0x96
vpxorq zmm0, zmm0, zmm6
vmovdqu64 ZMMWORD PTR [rsi + 704], zmm0
vpxorq zmm13, zmm13, ZMMWORD PTR [rdi + 1728]
vpternlogq zmm13, zmm26, zmm11, 0x96
vpxorq zmm13, zmm13, zmm7
vmovdqu64 ZMMWORD PTR [rsi + 640], zmm13
vpternlogq zmm11, zmm16, zmm4, 0x96
vmovdqu64 ZMMWORD PTR [rsi + 576], zmm11
vmovdqu64 zmm0, ZMMWORD PTR [rdi + 960]
vpternlogq zmm0, zmm2, ZMMWORD PTR [rdi + 2112], 0x96
vpternlogq zmm0, zmm19, ZMMWORD PTR [rdi + 3840], 0x96
vpxorq zmm0, zmm0, zmm6
vmovdqu64 ZMMWORD PTR [rsi + 768], zmm0
vpternlogq zmm3, zmm16, ZMMWORD PTR [rdi + 704], 0x96
vpternlogq zmm3, zmm20, zmm25, 0x96
vpxorq zmm3, zmm3, zmm9
vmovdqu64 ZMMWORD PTR [rsi + 448], zmm3
vmovdqu64 zmm0, ZMMWORD PTR [rdi + 2304]
vpxorq zmm0, zmm0, ZMMWORD PTR [rdi + 4032]
vpxorq zmm8, zmm8, ZMMWORD PTR [rdi + 1152]
vpternlogq zmm0, zmm8, zmm19, 0x96
vpternlogq zmm0, zmm5, zmm10, 0x96
vpxorq zmm0, zmm0, zmm23
vmovdqu64 ZMMWORD PTR [rsi + 896], zmm0
vpternlogq zmm1, zmm20, ZMMWORD PTR [rdi + 576], 0x96
vpxorq zmm1, zmm1, zmm8
vmovdqu64 ZMMWORD PTR [rsi + 384], zmm1
ret
.size flock_ab_leaf_interpolate2_opt, .-flock_ab_leaf_interpolate2_opt
