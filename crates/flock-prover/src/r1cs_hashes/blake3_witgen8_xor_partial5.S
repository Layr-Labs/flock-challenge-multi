// Clean-room zero-GPR partial-B kernel for modes 5 and 12 (via bitrev8 symmetry).
// A-side: Rank-22 cost-44 (e-man07 c84cbde1); B-side: Rank-19/18/16/14/12/8 0-GPR GFNI.
.text

.p2align 6
.globl flock_partial_gpr_free5_first
.hidden flock_partial_gpr_free5_first
.type flock_partial_gpr_free5_first,@function
flock_partial_gpr_free5_first:
vpxorq zmm24,zmm24,zmm24
vpxorq zmm25,zmm25,zmm25
vpxorq zmm26,zmm26,zmm26
vpxorq zmm27,zmm27,zmm27
vpxorq zmm28,zmm28,zmm28
vpxorq zmm29,zmm29,zmm29
vpxorq zmm30,zmm30,zmm30
vpxorq zmm31,zmm31,zmm31
.p2align 6
.globl flock_partial_gpr_free5_next
.hidden flock_partial_gpr_free5_next
.type flock_partial_gpr_free5_next,@function
flock_partial_gpr_free5_next:
vmovdqu64 zmm0,ZMMWORD PTR [rdx+0x580]
vpbroadcastq zmm1,QWORD PTR [rdi+0x38]
vpbroadcastq zmm2,QWORD PTR [rdi]
vgf2p8affineqb zmm1,zmm1,zmm0,0x0
vgf2p8affineqb zmm3,zmm2,ZMMWORD PTR [rdx+0x480],0x0
vpbroadcastq zmm4,QWORD PTR [rdi+0x18]
vgf2p8affineqb zmm5,zmm4,ZMMWORD PTR [rdx+0x640],0x0
vpternlogq zmm3,zmm1,zmm5,0x96
vpbroadcastq zmm6,QWORD PTR [rdi+0x20]
vpbroadcastq zmm7,QWORD PTR [rdi+0x28]
vgf2p8affineqb zmm8,zmm6,zmm0,0x0
vpternlogq zmm6,zmm4,zmm7,0x96
vpbroadcastq zmm9,QWORD PTR [rdi+0x10]
vgf2p8affineqb zmm0,zmm7,zmm0,0x0
vgf2p8affineqb zmm10,zmm9,ZMMWORD PTR [rdx+0x700],0x0
vpbroadcastq zmm11,QWORD PTR [rdi+0x8]
vpternlogq zmm9,zmm2,zmm11,0x96
vpbroadcastq zmm12,QWORD PTR [rdi+0x30]
vpternlogq zmm7,zmm12,zmm9,0x96
vgf2p8affineqb zmm7,zmm7,ZMMWORD PTR [rdx+0x440],0x0
vpxorq zmm13,zmm11,zmm6
vgf2p8affineqb zmm14,zmm13,ZMMWORD PTR [rdx+0x400],0x0
vpternlogq zmm14,zmm7,zmm3,0x96
vgf2p8affineqb zmm9,zmm9,ZMMWORD PTR [rdx+0x7c0],0x0
vgf2p8affineqb zmm15,zmm12,ZMMWORD PTR [rdx+0x780],0x0
vpternlogq zmm12,zmm2,zmm4,0x96
vgf2p8affineqb zmm12,zmm12,ZMMWORD PTR [rdx+0x5c0],0x0
vgf2p8affineqb zmm4,zmm4,ZMMWORD PTR [rdx+0x540],0x0
vgf2p8affineqb zmm16,zmm11,ZMMWORD PTR [rdx+0x600],0x0
vpternlogq zmm16,zmm15,zmm14,0x96
vgf2p8affineqb zmm17,zmm6,ZMMWORD PTR [rdx+0x600],0x0
vpternlogq zmm12,zmm17,zmm14,0x96
vgf2p8affineqb zmm18,zmm6,ZMMWORD PTR [rdx+0x800],0x0
vpternlogq zmm6,zmm2,zmm11,0x96
vgf2p8affineqb zmm11,zmm11,ZMMWORD PTR [rdx+0x680],0x0
vgf2p8affineqb zmm6,zmm6,ZMMWORD PTR [rdx+0x4c0],0x0
vgf2p8affineqb zmm2,zmm2,ZMMWORD PTR [rdx+0x840],0x0
vpternlogq zmm6,zmm9,zmm12,0x96
vpternlogq zmm9,zmm18,zmm16,0x96
vpternlogq zmm2,zmm10,zmm16,0x96
vgf2p8affineqb zmm19,zmm13,ZMMWORD PTR [rdx+0x6c0],0x0
vpternlogq zmm10,zmm19,zmm12,0x96
vgf2p8affineqb zmm20,zmm13,ZMMWORD PTR [rdx+0x500],0x0
vpternlogq zmm18,zmm20,zmm4,0x96
vpternlogq zmm20,zmm8,zmm9,0x96
vpternlogq zmm19,zmm2,zmm18,0x96
vgf2p8affineqb zmm1,zmm13,ZMMWORD PTR [rdx+0x740],0x0
vpternlogq zmm8,zmm1,zmm2,0x96
vpternlogq zmm9,zmm4,zmm11,0x96
vgf2p8affineqb zmm13,zmm13,ZMMWORD PTR [rdx+0x480],0x0
vpternlogq zmm11,zmm13,zmm10,0x96
vpternlogq zmm4,zmm0,zmm10,0x96
vpternlogq zmm0,zmm18,zmm6,0x96
vpbroadcastq zmm1,QWORD PTR [rsi+0x28]
vpbroadcastq zmm2,QWORD PTR [rsi+0x10]
vgf2p8affineqb zmm3,zmm2,ZMMWORD PTR [rcx+0xa80],0x0
vgf2p8affineqb zmm2,zmm2,ZMMWORD PTR [rcx+0xa40],0x0
vgf2p8affineqb zmm5,zmm1,ZMMWORD PTR [rcx+0x400],0x0
vpbroadcastq zmm7,QWORD PTR [rsi]
vgf2p8affineqb zmm7,zmm7,ZMMWORD PTR [rcx+0x9c0],0x1
vpxorq zmm7,zmm7,zmm5
vpternlogq zmm3,zmm2,zmm7,0x96
vgf2p8mulb zmm8,zmm8,zmm3
vpxorq zmm29,zmm29,zmm8
vgf2p8affineqb zmm5,zmm1,ZMMWORD PTR [rcx+0x180],0x0
vpbroadcastq zmm8,QWORD PTR [rsi+0x20]
vgf2p8affineqb zmm10,zmm8,ZMMWORD PTR [rcx],0x0
vpternlogq zmm3,zmm10,zmm5,0x96
vgf2p8mulb zmm9,zmm9,zmm3
vpxorq zmm31,zmm31,zmm9
vgf2p8affineqb zmm8,zmm8,ZMMWORD PTR [rcx+0x3c0],0x1
vpbroadcastq zmm3,QWORD PTR [rsi+0x18]
vgf2p8affineqb zmm9,zmm3,ZMMWORD PTR [rcx+0x40],0x0
vpternlogq zmm9,zmm10,zmm7,0x96
vgf2p8mulb zmm0,zmm0,zmm9
vpxorq zmm28,zmm28,zmm0
vgf2p8affineqb zmm3,zmm3,ZMMWORD PTR [rcx+0xc0],0x0
vpbroadcastq zmm0,QWORD PTR [rsi+0x8]
vgf2p8affineqb zmm7,zmm0,ZMMWORD PTR [rcx],0x0
vpternlogq zmm7,zmm5,zmm9,0x96
vgf2p8mulb zmm11,zmm11,zmm7
vpxorq zmm30,zmm30,zmm11
vgf2p8affineqb zmm0,zmm0,ZMMWORD PTR [rcx+0x380],0x1
vgf2p8affineqb zmm5,zmm1,ZMMWORD PTR [rcx+0x1c0],0x0
vgf2p8affineqb zmm7,zmm1,ZMMWORD PTR [rcx+0xa00],0x0
vpternlogq zmm7,zmm8,zmm2,0x96
vgf2p8mulb zmm6,zmm6,zmm7
vpxorq zmm26,zmm26,zmm6
vpternlogq zmm2,zmm0,zmm5,0x96
vgf2p8mulb zmm4,zmm4,zmm2
vpxorq zmm24,zmm24,zmm4
vpternlogq zmm8,zmm5,zmm3,0x96
vgf2p8mulb zmm20,zmm20,zmm8
vpxorq zmm25,zmm25,zmm20
vgf2p8affineqb zmm1,zmm1,ZMMWORD PTR [rcx+0x440],0x0
vpternlogq zmm0,zmm3,zmm1,0x96
vgf2p8mulb zmm19,zmm19,zmm0
vpxorq zmm27,zmm27,zmm19
ret
.size flock_partial_gpr_free5_next,.-flock_partial_gpr_free5_next
.size flock_partial_gpr_free5_first,.-flock_partial_gpr_free5_first

.section .note.GNU-stack,"",@progbits
