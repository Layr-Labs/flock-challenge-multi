// Original pipelined 16-lane AVX-512 BLAKE3 1 KiB leaf & plane-parent kernels (Slice 12v3).
// Leaf kernel (`flock_leaf_scalar_pipe16_v3`):
// - Word-outer 64-bit scalar loads (`mov r9/r10, [r8+1024*lane+8*pair]` + `shr 32`) cut L1D
//   scalar reads in half (256 -> 128/blk) while writing sequential cache lines [rsp+0..1023]
//   (1 KiB single buffer = 2 KiB SMT-2 L1D; finishes in half-round 25 -> 0 STLF stalls!).
// - 16x in-bounds `prefetcht0` two blocks ahead hides 1024 B-strided L2/L3/DRAM latency.
// - Round-0 EVEX broadcast-memory folding eliminates 10 vector setup ops/blk.
// Parent kernels (`flock_parent_planes16_fast` / `flock_parent_planes16_keep`):
// - Zero stack frame, zero callee-saved pushes, hardcoded PARENT/len=64/ctr=0, Round-0 folding.
.text

// Emit one 64-bit word-pair transpose (2 dwords of 1 lane -> 2 sequential cache lines)
// using alternating GPRs r9 (even p) and r10 (odd p). Total 128 pairs (p = 0..127),
// emitted at 6 pairs/half-round so all 16 stack lines finish by half-round 21
// (>200 instructions / >100 core cycles before next block's vmovdqa32 zmm16..31 -> 0 STLF!).
.macro v3_put p
    .if (\p) < 128
        .if ((\p) & 1) == 0
            mov r9, qword ptr [r8 + 1024*((\p)%16) + 8*((\p)/16)]
            mov dword ptr [rsp + 128*((\p)/16) + 4*((\p)%16)], r9d
            shr r9, 32
            mov dword ptr [rsp + 128*((\p)/16) + 64 + 4*((\p)%16)], r9d
        .else
            mov r10, qword ptr [r8 + 1024*((\p)%16) + 8*((\p)/16)]
            mov dword ptr [rsp + 128*((\p)/16) + 4*((\p)%16)], r10d
            shr r10, 32
            mov dword ptr [rsp + 128*((\p)/16) + 64 + 4*((\p)%16)], r10d
        .endif
    .endif
.endm

// Prefetch 1 cache line (lane = pos) two blocks ahead for half-rounds 0..15.
.macro v3_pf pos
    .if (\pos) < 16
        prefetcht0 [r11 + 1024*(\pos)]
    .endif
.endm

// Folded Round-0 first half-round (pos = 0): eliminates vpbroadcastd zmm8..15 & 2 vpxord!
.macro v3_mix_r0_h0 m0,m1,m2,m3
    vpaddd zmm0, zmm0, zmm\m0
    vpaddd zmm1, zmm1, zmm\m1
    vpaddd zmm2, zmm2, zmm\m2
    v3_pf 0
    vpaddd zmm3, zmm3, zmm\m3
    v3_put 0
    vpaddd zmm0, zmm0, zmm4
    vpaddd zmm1, zmm1, zmm5
    vpaddd zmm2, zmm2, zmm6
    vpaddd zmm3, zmm3, zmm7
    v3_put 1
    vpxord zmm14, zmm2, dword ptr [.Lv3_LEN+rip]{{1to16}}
    vpxord zmm15, zmm3, dword ptr [rsp+1024]{{1to16}}
    vprord zmm12, zmm0, 16
    vprord zmm13, zmm1, 16
    v3_put 2
    vprord zmm14, zmm14, 16
    vprord zmm15, zmm15, 16
    vpaddd zmm8, zmm12, dword ptr [.Lv3_IV0+rip]{{1to16}}
    vpaddd zmm9, zmm13, dword ptr [.Lv3_IV1+rip]{{1to16}}
    v3_put 3
    vpaddd zmm10, zmm14, dword ptr [.Lv3_IV2+rip]{{1to16}}
    vpaddd zmm11, zmm15, dword ptr [.Lv3_IV3+rip]{{1to16}}
    vpxord zmm4, zmm4, zmm8
    vpxord zmm5, zmm5, zmm9
    v3_put 4
    vpxord zmm6, zmm6, zmm10
    vpxord zmm7, zmm7, zmm11
    vprord zmm4, zmm4, 12
    vprord zmm5, zmm5, 12
    vprord zmm6, zmm6, 12
    vprord zmm7, zmm7, 12
    v3_put 5
.endm

// Standard half-round with 6 interleaved 64-bit word-pair transposes + 1 prefetch.
.macro v3_mix b0,b1,b2,b3,c0,c1,c2,c3,d0,d1,d2,d3,m0,m1,m2,m3,rd,rb,pos
    vpaddd zmm0, zmm0, zmm\m0
    vpaddd zmm1, zmm1, zmm\m1
    vpaddd zmm2, zmm2, zmm\m2
    v3_pf \pos
    vpaddd zmm3, zmm3, zmm\m3
    v3_put (6*(\pos)+0)
    vpaddd zmm0, zmm0, zmm\b0
    vpaddd zmm1, zmm1, zmm\b1
    vpaddd zmm2, zmm2, zmm\b2
    vpaddd zmm3, zmm3, zmm\b3
    v3_put (6*(\pos)+1)
    vpxord zmm\d0, zmm\d0, zmm0
    vpxord zmm\d1, zmm\d1, zmm1
    vpxord zmm\d2, zmm\d2, zmm2
    vpxord zmm\d3, zmm\d3, zmm3
    v3_put (6*(\pos)+2)
    vprord zmm\d0, zmm\d0, \rd
    vprord zmm\d1, zmm\d1, \rd
    vprord zmm\d2, zmm\d2, \rd
    vprord zmm\d3, zmm\d3, \rd
    v3_put (6*(\pos)+3)
    vpaddd zmm\c0, zmm\c0, zmm\d0
    vpaddd zmm\c1, zmm\c1, zmm\d1
    vpaddd zmm\c2, zmm\c2, zmm\d2
    vpaddd zmm\c3, zmm\c3, zmm\d3
    v3_put (6*(\pos)+4)
    vpxord zmm\b0, zmm\b0, zmm\c0
    vpxord zmm\b1, zmm\b1, zmm\c1
    vpxord zmm\b2, zmm\b2, zmm\c2
    vpxord zmm\b3, zmm\b3, zmm\c3
    vprord zmm\b0, zmm\b0, \rb
    vprord zmm\b1, zmm\b1, \rb
    vprord zmm\b2, zmm\b2, \rb
    vprord zmm\b3, zmm\b3, \rb
    v3_put (6*(\pos)+5)
.endm

.macro v3_round0 x0,x1,x2,x3,x4,x5,x6,x7,x8,x9,x10,x11,x12,x13,x14,x15
    v3_mix_r0_h0 \x0,\x2,\x4,\x6
    v3_mix 4,5,6,7,8,9,10,11,12,13,14,15,\x1,\x3,\x5,\x7,8,7,1
    v3_mix 5,6,7,4,10,11,8,9,15,12,13,14,\x8,\x10,\x12,\x14,16,12,2
    v3_mix 5,6,7,4,10,11,8,9,15,12,13,14,\x9,\x11,\x13,\x15,8,7,3
.endm

.macro v3_round x0,x1,x2,x3,x4,x5,x6,x7,x8,x9,x10,x11,x12,x13,x14,x15,round
    v3_mix 4,5,6,7,8,9,10,11,12,13,14,15,\x0,\x2,\x4,\x6,16,12,(4*\round+0)
    v3_mix 4,5,6,7,8,9,10,11,12,13,14,15,\x1,\x3,\x5,\x7,8,7,(4*\round+1)
    v3_mix 5,6,7,4,10,11,8,9,15,12,13,14,\x8,\x10,\x12,\x14,16,12,(4*\round+2)
    v3_mix 5,6,7,4,10,11,8,9,15,12,13,14,\x9,\x11,\x13,\x15,8,7,(4*\round+3)
.endm

// void flock_leaf_scalar_pipe16_v3(const u8 *data, usize count, const u32 *iv, u8 *out)
.p2align 6
.globl flock_leaf_scalar_pipe16_v3
.hidden flock_leaf_scalar_pipe16_v3
.type flock_leaf_scalar_pipe16_v3,@function
flock_leaf_scalar_pipe16_v3:
    push rbp
    mov rbp, rsp
    sub rsp, 1088
    and rsp, -64
    // Seed word planes for block 0 of group 0 using 64-bit loads (8 iters x 16 lanes),
    // and prefetch block 1 of all 16 lanes into L1D.
    .irp lane,0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15
        prefetcht0 [rdi + 1024*\lane + 64]
    .endr
    mov r8, rdi
    mov r11, rsp
    mov eax, 8
.Lv3_seed_pair:
    .irp lane,0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15
        .if (\lane & 1) == 0
            mov r9, qword ptr [r8 + 1024*\lane]
            mov dword ptr [r11 + 4*\lane], r9d
            shr r9, 32
            mov dword ptr [r11 + 64 + 4*\lane], r9d
        .else
            mov r10, qword ptr [r8 + 1024*\lane]
            mov dword ptr [r11 + 4*\lane], r10d
            shr r10, 32
            mov dword ptr [r11 + 64 + 4*\lane], r10d
        .endif
    .endr
    add r8, 8
    add r11, 128
    dec eax
    jne .Lv3_seed_pair
.p2align 5
.Lv3_group:
    .irp i,0,1,2,3,4,5,6,7
        vpbroadcastd zmm\i, dword ptr [rdx + 4*\i]
    .endr
    xor eax, eax
.p2align 5
.Lv3_block:
    // Compute flags (1 for blk 0, 0 for blk 1..14, 2 for blk 15) before 16 ZMM loads -> 0 STLF!
    xor r9d, r9d
    test eax, eax
    sete r9b
    mov r10d, 2
    cmp eax, 960
    cmove r9d, r10d
    mov dword ptr [rsp+1024], r9d
    // Compute in-bounds next-block load ptr (r8) and 2-ahead prefetch ptr (r11).
    lea r8, [rdi + rax + 64]
    lea r11, [rdi + rax + 128]
    cmp eax, 896
    jb .Lv3_ptrs_ok
    lea r11, [rdi + 16384]
    cmp eax, 960
    jne .Lv3_chk_last
    mov r8, r11
    lea r11, [rdi + 16448]
.Lv3_chk_last:
    cmp rsi, 16
    cmove r11, rdi
    jne .Lv3_ptrs_ok
    cmp eax, 960
    cmove r8, rdi
.Lv3_ptrs_ok:
    .irp i,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31
        vmovdqa32 zmm\i, zmmword ptr [rsp + 64*(\i-16)]
    .endr
    v3_round0 16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31
    v3_round  18,22,19,26,23,16,20,29,17,27,28,21,25,30,31,24,1
    v3_round  19,20,26,28,29,18,23,30,22,21,25,16,27,31,24,17,2
    v3_round  26,23,28,25,30,19,29,31,20,16,27,18,21,24,17,22,3
    v3_round  28,29,25,27,31,26,30,24,23,18,21,19,16,17,22,20,4
    v3_round  25,30,27,21,24,28,31,17,29,19,16,26,18,22,20,23,5
    v3_round  27,31,21,16,17,25,24,22,30,26,18,28,19,20,23,29,6
    vpxord zmm0, zmm0, zmm8
    vpxord zmm1, zmm1, zmm9
    vpxord zmm2, zmm2, zmm10
    vpxord zmm3, zmm3, zmm11
    vpxord zmm4, zmm4, zmm12
    vpxord zmm5, zmm5, zmm13
    vpxord zmm6, zmm6, zmm14
    vpxord zmm7, zmm7, zmm15
    add eax, 64
    cmp eax, 1024
    jb .Lv3_block
    .irp i,0,1,2,3,4,5,6,7
        vmovdqu32 zmmword ptr [rcx + 64*\i], zmm\i
    .endr
    add rdi, 16384
    add rcx, 512
    sub rsi, 16
    jne .Lv3_group
    mov rsp, rbp
    pop rbp
    vzeroupper
    ret
.size flock_leaf_scalar_pipe16_v3,.-flock_leaf_scalar_pipe16_v3

// =============================================================================
// Ultra-compact zero-stack, zero-callee-save 16-lane BLAKE3 plane-parent kernels
//   flock_parent_planes16_fast(planes_in: rdi, parent_count: rsi, iv: rdx, out_canon: rcx)
//   flock_parent_planes16_keep(planes_in: rdi, parent_count: rsi, iv: rdx, out_planes: rcx)
// Safe for in-place `out_planes == planes_in` (reads 1024 B before writing 512 B per batch).
// =============================================================================
.macro v3p_mix b0,b1,b2,b3,c0,c1,c2,c3,d0,d1,d2,d3,m0,m1,m2,m3,rd,rb
    vpaddd zmm0, zmm0, zmm\m0
    vpaddd zmm1, zmm1, zmm\m1
    vpaddd zmm2, zmm2, zmm\m2
    vpaddd zmm3, zmm3, zmm\m3
    vpaddd zmm0, zmm0, zmm\b0
    vpaddd zmm1, zmm1, zmm\b1
    vpaddd zmm2, zmm2, zmm\b2
    vpaddd zmm3, zmm3, zmm\b3
    vpxord zmm\d0, zmm\d0, zmm0
    vpxord zmm\d1, zmm\d1, zmm1
    vpxord zmm\d2, zmm\d2, zmm2
    vpxord zmm\d3, zmm\d3, zmm3
    vprord zmm\d0, zmm\d0, \rd
    vprord zmm\d1, zmm\d1, \rd
    vprord zmm\d2, zmm\d2, \rd
    vprord zmm\d3, zmm\d3, \rd
    vpaddd zmm\c0, zmm\c0, zmm\d0
    vpaddd zmm\c1, zmm\c1, zmm\d1
    vpaddd zmm\c2, zmm\c2, zmm\d2
    vpaddd zmm\c3, zmm\c3, zmm\d3
    vpxord zmm\b0, zmm\b0, zmm\c0
    vpxord zmm\b1, zmm\b1, zmm\c1
    vpxord zmm\b2, zmm\b2, zmm\c2
    vpxord zmm\b3, zmm\b3, zmm\c3
    vprord zmm\b0, zmm\b0, \rb
    vprord zmm\b1, zmm\b1, \rb
    vprord zmm\b2, zmm\b2, \rb
    vprord zmm\b3, zmm\b3, \rb
.endm

.macro v3p_round x0,x1,x2,x3,x4,x5,x6,x7,x8,x9,x10,x11,x12,x13,x14,x15
    v3p_mix 4,5,6,7,8,9,10,11,12,13,14,15,\x0,\x2,\x4,\x6,16,12
    v3p_mix 4,5,6,7,8,9,10,11,12,13,14,15,\x1,\x3,\x5,\x7,8,7
    v3p_mix 5,6,7,4,10,11,8,9,15,12,13,14,\x8,\x10,\x12,\x14,16,12
    v3p_mix 5,6,7,4,10,11,8,9,15,12,13,14,\x9,\x11,\x13,\x15,8,7
.endm

.macro v3p_deint w, lo, hi
    vmovdqu32 zmm\lo, zmmword ptr [rdi + 64*\w]
    vmovdqu32 zmm10, zmmword ptr [rdi + 512 + 64*\w]
    vmovdqa32 zmm\hi, zmm\lo
    vpermt2d zmm\lo, zmm8, zmm10
    vpermt2d zmm\hi, zmm9, zmm10
.endm

.p2align 6
.globl flock_parent_planes16_fast
.hidden flock_parent_planes16_fast
.type flock_parent_planes16_fast,@function
flock_parent_planes16_fast:
    xor r8d, r8d
    jmp .Lv3p_common
.globl flock_parent_planes16_keep
.hidden flock_parent_planes16_keep
.type flock_parent_planes16_keep,@function
flock_parent_planes16_keep:
    mov r8d, 1
.Lv3p_common:
.p2align 5
.Lv3p_loop:
    vmovdqa32 zmm8, zmmword ptr [.Lv3_EVEN+rip]
    vmovdqa32 zmm9, zmmword ptr [.Lv3_ODD+rip]
    v3p_deint 0,16,24
    v3p_deint 1,17,25
    v3p_deint 2,18,26
    v3p_deint 3,19,27
    v3p_deint 4,20,28
    v3p_deint 5,21,29
    v3p_deint 6,22,30
    v3p_deint 7,23,31
    .irp i,0,1,2,3,4,5,6,7
        vpbroadcastd zmm\i, dword ptr [rdx + 4*\i]
    .endr
    // Folded Round-0 first half-round (len=64, flags=BLAKE3_PARENT=4, ctr=0)
    vpaddd zmm0, zmm0, zmm16
    vpaddd zmm1, zmm1, zmm18
    vpaddd zmm2, zmm2, zmm20
    vpaddd zmm3, zmm3, zmm22
    vpaddd zmm0, zmm0, zmm4
    vpaddd zmm1, zmm1, zmm5
    vpaddd zmm2, zmm2, zmm6
    vpaddd zmm3, zmm3, zmm7
    vpxord zmm14, zmm2, dword ptr [.Lv3_LEN+rip]{{1to16}}
    vpxord zmm15, zmm3, dword ptr [.Lv3_PARENT+rip]{{1to16}}
    vprord zmm12, zmm0, 16
    vprord zmm13, zmm1, 16
    vprord zmm14, zmm14, 16
    vprord zmm15, zmm15, 16
    vpaddd zmm8, zmm12, dword ptr [.Lv3_IV0+rip]{{1to16}}
    vpaddd zmm9, zmm13, dword ptr [.Lv3_IV1+rip]{{1to16}}
    vpaddd zmm10, zmm14, dword ptr [.Lv3_IV2+rip]{{1to16}}
    vpaddd zmm11, zmm15, dword ptr [.Lv3_IV3+rip]{{1to16}}
    vpxord zmm4, zmm4, zmm8
    vpxord zmm5, zmm5, zmm9
    vpxord zmm6, zmm6, zmm10
    vpxord zmm7, zmm7, zmm11
    vprord zmm4, zmm4, 12
    vprord zmm5, zmm5, 12
    vprord zmm6, zmm6, 12
    vprord zmm7, zmm7, 12
    v3p_mix 4,5,6,7,8,9,10,11,12,13,14,15,17,19,21,23,8,7
    v3p_mix 5,6,7,4,10,11,8,9,15,12,13,14,24,26,28,30,16,12
    v3p_mix 5,6,7,4,10,11,8,9,15,12,13,14,25,27,29,31,8,7
    v3p_round 18,22,19,26,23,16,20,29,17,27,28,21,25,30,31,24
    v3p_round 19,20,26,28,29,18,23,30,22,21,25,16,27,31,24,17
    v3p_round 26,23,28,25,30,19,29,31,20,16,27,18,21,24,17,22
    v3p_round 28,29,25,27,31,26,30,24,23,18,21,19,16,17,22,20
    v3p_round 25,30,27,21,24,28,31,17,29,19,16,26,18,22,20,23
    v3p_round 27,31,21,16,17,25,24,22,30,26,18,28,19,20,23,29
    vpxord zmm0, zmm0, zmm8
    vpxord zmm1, zmm1, zmm9
    vpxord zmm2, zmm2, zmm10
    vpxord zmm3, zmm3, zmm11
    vpxord zmm4, zmm4, zmm12
    vpxord zmm5, zmm5, zmm13
    vpxord zmm6, zmm6, zmm14
    vpxord zmm7, zmm7, zmm15
    test r8d, r8d
    jnz .Lv3p_store
    // Canonical 8x16 dword transpose -> 16 adjacent 32-byte Hash values
    vpunpckldq zmm16, zmm0, zmm1
    vpunpckhdq zmm17, zmm0, zmm1
    vpunpckldq zmm18, zmm2, zmm3
    vpunpckhdq zmm19, zmm2, zmm3
    vpunpckldq zmm20, zmm4, zmm5
    vpunpckhdq zmm21, zmm4, zmm5
    vpunpckldq zmm22, zmm6, zmm7
    vpunpckhdq zmm23, zmm6, zmm7
    vpunpcklqdq zmm0, zmm16, zmm18
    vpunpckhqdq zmm1, zmm16, zmm18
    vpunpcklqdq zmm2, zmm17, zmm19
    vpunpckhqdq zmm3, zmm17, zmm19
    vpunpcklqdq zmm4, zmm20, zmm22
    vpunpckhqdq zmm5, zmm20, zmm22
    vpunpcklqdq zmm6, zmm21, zmm23
    vpunpckhqdq zmm7, zmm21, zmm23
    vshufi32x4 zmm16, zmm0, zmm4, 0x88
    vshufi32x4 zmm17, zmm1, zmm5, 0x88
    vshufi32x4 zmm18, zmm2, zmm6, 0x88
    vshufi32x4 zmm19, zmm3, zmm7, 0x88
    vshufi32x4 zmm20, zmm0, zmm4, 0xDD
    vshufi32x4 zmm21, zmm1, zmm5, 0xDD
    vshufi32x4 zmm22, zmm2, zmm6, 0xDD
    vshufi32x4 zmm23, zmm3, zmm7, 0xDD
    vshufi32x4 zmm0, zmm16, zmm17, 0x88
    vshufi32x4 zmm1, zmm18, zmm19, 0x88
    vshufi32x4 zmm2, zmm20, zmm21, 0x88
    vshufi32x4 zmm3, zmm22, zmm23, 0x88
    vshufi32x4 zmm4, zmm16, zmm17, 0xDD
    vshufi32x4 zmm5, zmm18, zmm19, 0xDD
    vshufi32x4 zmm6, zmm20, zmm21, 0xDD
    vshufi32x4 zmm7, zmm22, zmm23, 0xDD
.Lv3p_store:
    .irp i,0,1,2,3,4,5,6,7
        vmovdqu32 zmmword ptr [rcx + 64*\i], zmm\i
    .endr
    add rdi, 1024
    add rcx, 512
    sub rsi, 16
    jne .Lv3p_loop
    vzeroupper
    ret
.size flock_parent_planes16_keep,.-flock_parent_planes16_keep
.size flock_parent_planes16_fast,.-flock_parent_planes16_fast

.purgem v3_put
.purgem v3_pf
.purgem v3_mix_r0_h0
.purgem v3_mix
.purgem v3_round0
.purgem v3_round
.purgem v3p_mix
.purgem v3p_round
.purgem v3p_deint

.section .rodata
.p2align 6
.Lv3_EVEN:
    .long 0,2,4,6,8,10,12,14,16,18,20,22,24,26,28,30
.Lv3_ODD:
    .long 1,3,5,7,9,11,13,15,17,19,21,23,25,27,29,31
.Lv3_IV0:    .long 0x6A09E667
.Lv3_IV1:    .long 0xBB67AE85
.Lv3_IV2:    .long 0x3C6EF372
.Lv3_IV3:    .long 0xA54FF53A
.Lv3_LEN:    .long 64
.Lv3_PARENT: .long 4
.section .note.GNU-stack,"",@progbits
