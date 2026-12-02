// Port-5-neutral, zero-disp32, SMT-2 DSB-fit AVX-512 BLAKE3 Merkle kernels (Wave 5 v5+v6).
// All kernels keep 100% Port-0/Port-5 balance (vprord only, ZERO vpshufb, <2048 uops/loop):
//   flock_leaf_v5_m2            : 1 KiB leaves -> word-planes (M2: 0-disp32, 64b+shr, branchless blk 14/15)
//   flock_leaf_v6_128           : 128 B leaves -> word-planes (L1..L4: 0-disp32, 64b+shr, ~399 vs 465 cyc)
//   flock_parent_contig16_v6    : 64 B contiguous parents -> canonical Hash (folded IV, 0-P5 in+out, ~392 vs 463 cyc)
//   flock_parent_planes16_v6_fast: word-plane parents -> canonical Hash (folded IV, 0-seed, pipelined 0-P5 out drain)
//   flock_cut3_parents_v6       : fused L0 cut-3 parents 64->32->16 (folded IV, 1 prologue/vzeroupper, 0-disp32)
.text

// Emit 1 M2 scalar 64b+shr transpose pair using zero-disp32 addressing.
.macro v5_put_s base, rem, pair, sreg, sbase, lane, p
    .if ((\p) & 1) == 0
        .if (\rem) == 0
            mov r9, qword ptr [\base + 8*(\pair)]
        .elseif (\rem) == 1
            mov r9, qword ptr [\base + rbx + 8*(\pair)]
        .elseif (\rem) == 2
            mov r9, qword ptr [\base + 2*rbx + 8*(\pair)]
        .else
            mov r9, qword ptr [\base + rbp + 8*(\pair)]
        .endif
        mov dword ptr [\sreg + (\sbase) + 4*(\lane)], r9d
        shr r9, 32
        mov dword ptr [\sreg + (\sbase) + 64 + 4*(\lane)], r9d
    .else
        .if (\rem) == 0
            mov r10, qword ptr [\base + 8*(\pair)]
        .elseif (\rem) == 1
            mov r10, qword ptr [\base + rbx + 8*(\pair)]
        .elseif (\rem) == 2
            mov r10, qword ptr [\base + 2*rbx + 8*(\pair)]
        .else
            mov r10, qword ptr [\base + rbp + 8*(\pair)]
        .endif
        mov dword ptr [\sreg + (\sbase) + 4*(\lane)], r10d
        shr r10, 32
        mov dword ptr [\sreg + (\sbase) + 64 + 4*(\lane)], r10d
    .endif
.endm

.macro v5_put_b base, rem, pair, lane, p
    .if (\pair) == 0
        v5_put_s \base, \rem, \pair, rcx, -128, \lane, \p
    .elseif (\pair) == 1
        v5_put_s \base, \rem, \pair, rcx, 0, \lane, \p
    .elseif (\pair) == 2
        v5_put_s \base, \rem, \pair, rdx, -128, \lane, \p
    .elseif (\pair) == 3
        v5_put_s \base, \rem, \pair, rdx, 0, \lane, \p
    .elseif (\pair) == 4
        v5_put_s \base, \rem, \pair, r15, -128, \lane, \p
    .elseif (\pair) == 5
        v5_put_s \base, \rem, \pair, r15, 0, \lane, \p
    .elseif (\pair) == 6
        v5_put_s \base, \rem, \pair, r11, -128, \lane, \p
    .else
        v5_put_s \base, \rem, \pair, r11, 0, \lane, \p
    .endif
.endm

.macro v5_put p
    .if (\p) < 128
        .if (((\p) % 16) / 4) == 0
            v5_put_b r8,  ((\p) % 4), ((\p) / 16), ((\p) % 16), \p
        .elseif (((\p) % 16) / 4) == 1
            v5_put_b r12, ((\p) % 4), ((\p) / 16), ((\p) % 16), \p
        .elseif (((\p) % 16) / 4) == 2
            v5_put_b r13, ((\p) % 4), ((\p) / 16), ((\p) % 16), \p
        .else
            v5_put_b r14, ((\p) % 4), ((\p) / 16), ((\p) % 16), \p
        .endif
    .endif
.endm

// Zero-disp32 2-ahead prefetch during pos 0..15, then hand r11 over to buf_p67 (rsp+960) at pos 16.
.macro v5_pf pos
    .if (\pos) < 16
        .if ((\pos) & 3) == 0
            prefetcht0 [r11]
        .elseif ((\pos) & 3) == 1
            prefetcht0 [r11 + rbx]
        .elseif ((\pos) & 3) == 2
            prefetcht0 [r11 + 2*rbx]
        .else
            prefetcht0 [r11 + rbp]
            .if (\pos) < 15
                lea r11, [r11 + 4*rbx]
            .endif
        .endif
    .elseif (\pos) == 16
        mov r11, qword ptr [rsp + 56]
    .endif
.endm

// Scalar output un-transpose (0 Port-5 uops, 0 disp32): drains 128 dwords from out_buf -> prev_out
// across slots 0..31 (pos 22..27), 4 dwords per slot using r8 (out_buf) and r12/r13/r14/r11 (prev_out).
.macro v6_drain_one d, reg
    .if (((\d) / 16) < 4)
        mov \reg, dword ptr [r8 + (((\d) / 16) - 2)*64 + 4*((\d) % 16)]
    .else
        mov \reg, dword ptr [r8 + (((\d) / 16) - 6)*64 + 4*((\d) % 16)]
    .endif
    .if (((\d) % 16) / 4) == 0
        mov dword ptr [r12 + 32*((\d) % 4) + 4*((\d) / 16)], \reg
    .elseif (((\d) % 16) / 4) == 1
        mov dword ptr [r13 + 32*((\d) % 4) + 4*((\d) / 16)], \reg
    .elseif (((\d) % 16) / 4) == 2
        mov dword ptr [r14 + 32*((\d) % 4) + 4*((\d) / 16)], \reg
    .else
        mov dword ptr [r11 + 32*((\d) % 4) + 4*((\d) / 16)], \reg
    .endif
.endm

.macro v6_drain_slot slot, ob_off
    .if (\slot) == 0
        mov r12, qword ptr [rsp + 48]
        lea r13, [r12 + 2*rbx]
        lea r14, [r12 + 4*rbx]
        lea r11, [r13 + 4*rbx]
        mov r8,  qword ptr [rsp + (\ob_off)]
    .endif
    .if (\slot) == 16
        add r8, 256
    .endif
    .if (\slot) < 32
        v6_drain_one (4*(\slot) + 0), r9d
        v6_drain_one (4*(\slot) + 1), r10d
        v6_drain_one (4*(\slot) + 2), r9d
        v6_drain_one (4*(\slot) + 3), r10d
    .endif
.endm

// Auxiliary work hook for half-round `pos` slot `s` (s = 0..5):
//   kind=0: 1 KiB leaf M2 (v5_pf + v5_put)
//   kind=1: 128 B leaf v6 (v5_put only, r11 stays buf_p67)
//   kind=2: parent_contig16_v6 (v5_put on pos 0..21, v6_drain_slot on pos 22..27, ob_off=64)
//   kind=3: parent_planes16_v6_fast (v6_drain_slot on pos 22..27 only, ob_off=56)
//   kind=4: cut3_parents_v6 (no scalar aux work)
.macro v6_aux pos, s, kind
    .if (\kind) == 0
        v5_put (6*(\pos) + (\s))
    .elseif (\kind) == 1
        v5_put (6*(\pos) + (\s))
    .elseif (\kind) == 2
        .if (\pos) < 22
            v5_put (6*(\pos) + (\s))
        .else
            v6_drain_slot (6*((\pos) - 22) + (\s)), 64
        .endif
    .elseif (\kind) == 3
        .if (\pos) >= 22
            v6_drain_slot (6*((\pos) - 22) + (\s)), 56
        .endif
    .endif
.endm

// Folded Round-0 first half-round for CV-chained leaves (kind = 0 or 1).
.macro v5_mix_r0_h0 m0,m1,m2,m3,kind
    vpaddd zmm0, zmm0, zmm\m0
    vpaddd zmm1, zmm1, zmm\m1
    vpaddd zmm2, zmm2, zmm\m2
    .if (\kind) == 0
        v5_pf 0
    .endif
    vpaddd zmm3, zmm3, zmm\m3
    v6_aux 0, 0, \kind
    vpaddd zmm0, zmm0, zmm4
    vpaddd zmm1, zmm1, zmm5
    vpaddd zmm2, zmm2, zmm6
    vpaddd zmm3, zmm3, zmm7
    v6_aux 0, 1, \kind
    vpxord zmm14, zmm2, dword ptr [rsp + 4]{1to16}
    vpxord zmm15, zmm3, dword ptr [rsp]{1to16}
    vprord zmm12, zmm0, 16
    vprord zmm13, zmm1, 16
    v6_aux 0, 2, \kind
    vprord zmm14, zmm14, 16
    vprord zmm15, zmm15, 16
    vpaddd zmm8,  zmm12, dword ptr [rsp + 8]{1to16}
    vpaddd zmm9,  zmm13, dword ptr [rsp + 12]{1to16}
    v6_aux 0, 3, \kind
    vpaddd zmm10, zmm14, dword ptr [rsp + 16]{1to16}
    vpaddd zmm11, zmm15, dword ptr [rsp + 20]{1to16}
    vpxord zmm4, zmm4, zmm8
    vpxord zmm5, zmm5, zmm9
    v6_aux 0, 4, \kind
    vpxord zmm6, zmm6, zmm10
    vpxord zmm7, zmm7, zmm11
    vprord zmm4, zmm4, 12
    vprord zmm5, zmm5, 12
    vprord zmm6, zmm6, 12
    vprord zmm7, zmm7, 12
    v6_aux 0, 5, \kind
.endm

// Folded-IV Round-0 first half-round for 1-block parents (kind = 2, 3, 4):
//   [rsp+0]     = PARENT (4), [rsp+4] = LEN (64)
//   [rsp+8..20] = IV0..IV3, [rsp+24..36] = IV0+IV4 .. IV3+IV7 (saves 4 vpaddd + 4 vpbroadcastd!)
.macro v6_mix_r0_h0_parent m0,m1,m2,m3,kind
    vpaddd zmm0, zmm\m0, dword ptr [rsp + 24]{1to16}
    vpaddd zmm1, zmm\m1, dword ptr [rsp + 28]{1to16}
    vpaddd zmm2, zmm\m2, dword ptr [rsp + 32]{1to16}
    vpaddd zmm3, zmm\m3, dword ptr [rsp + 36]{1to16}
    v6_aux 0, 0, \kind
    vpxord zmm14, zmm2, dword ptr [rsp + 4]{1to16}
    vpxord zmm15, zmm3, dword ptr [rsp]{1to16}
    vprord zmm12, zmm0, 16
    vprord zmm13, zmm1, 16
    v6_aux 0, 1, \kind
    vprord zmm14, zmm14, 16
    vprord zmm15, zmm15, 16
    v6_aux 0, 2, \kind
    vpaddd zmm8,  zmm12, dword ptr [rsp + 8]{1to16}
    vpaddd zmm9,  zmm13, dword ptr [rsp + 12]{1to16}
    vpaddd zmm10, zmm14, dword ptr [rsp + 16]{1to16}
    vpaddd zmm11, zmm15, dword ptr [rsp + 20]{1to16}
    v6_aux 0, 3, \kind
    vpxord zmm4, zmm4, zmm8
    vpxord zmm5, zmm5, zmm9
    vpxord zmm6, zmm6, zmm10
    vpxord zmm7, zmm7, zmm11
    v6_aux 0, 4, \kind
    vprord zmm4, zmm4, 12
    vprord zmm5, zmm5, 12
    vprord zmm6, zmm6, 12
    vprord zmm7, zmm7, 12
    v6_aux 0, 5, \kind
.endm

// Standard half-round with 6 interleaved aux slots (+ prefetch for kind == 0).
.macro v5_mix b0,b1,b2,b3,c0,c1,c2,c3,d0,d1,d2,d3,m0,m1,m2,m3,rd,rb,pos,kind
    vpaddd zmm0, zmm0, zmm\m0
    vpaddd zmm1, zmm1, zmm\m1
    vpaddd zmm2, zmm2, zmm\m2
    .if (\kind) == 0
        v5_pf \pos
    .endif
    vpaddd zmm3, zmm3, zmm\m3
    v6_aux \pos, 0, \kind
    vpaddd zmm0, zmm0, zmm\b0
    vpaddd zmm1, zmm1, zmm\b1
    vpaddd zmm2, zmm2, zmm\b2
    vpaddd zmm3, zmm3, zmm\b3
    v6_aux \pos, 1, \kind
    vpxord zmm\d0, zmm\d0, zmm0
    vpxord zmm\d1, zmm\d1, zmm1
    vpxord zmm\d2, zmm\d2, zmm2
    vpxord zmm\d3, zmm\d3, zmm3
    v6_aux \pos, 2, \kind
    vprord zmm\d0, zmm\d0, \rd
    vprord zmm\d1, zmm\d1, \rd
    vprord zmm\d2, zmm\d2, \rd
    vprord zmm\d3, zmm\d3, \rd
    v6_aux \pos, 3, \kind
    vpaddd zmm\c0, zmm\c0, zmm\d0
    vpaddd zmm\c1, zmm\c1, zmm\d1
    vpaddd zmm\c2, zmm\c2, zmm\d2
    vpaddd zmm\c3, zmm\c3, zmm\d3
    v6_aux \pos, 4, \kind
    vpxord zmm\b0, zmm\b0, zmm\c0
    vpxord zmm\b1, zmm\b1, zmm\c1
    vpxord zmm\b2, zmm\b2, zmm\c2
    vpxord zmm\b3, zmm\b3, zmm\c3
    vprord zmm\b0, zmm\b0, \rb
    vprord zmm\b1, zmm\b1, \rb
    vprord zmm\b2, zmm\b2, \rb
    vprord zmm\b3, zmm\b3, \rb
    v6_aux \pos, 5, \kind
.endm

.macro v5_round0 x0,x1,x2,x3,x4,x5,x6,x7,x8,x9,x10,x11,x12,x13,x14,x15,kind
    .if (\kind) >= 2
        v6_mix_r0_h0_parent \x0,\x2,\x4,\x6,\kind
    .else
        v5_mix_r0_h0 \x0,\x2,\x4,\x6,\kind
    .endif
    v5_mix 4,5,6,7,8,9,10,11,12,13,14,15,\x1,\x3,\x5,\x7,8,7,1,\kind
    v5_mix 5,6,7,4,10,11,8,9,15,12,13,14,\x8,\x10,\x12,\x14,16,12,2,\kind
    v5_mix 5,6,7,4,10,11,8,9,15,12,13,14,\x9,\x11,\x13,\x15,8,7,3,\kind
.endm

.macro v5_round x0,x1,x2,x3,x4,x5,x6,x7,x8,x9,x10,x11,x12,x13,x14,x15,round,kind
    v5_mix 4,5,6,7,8,9,10,11,12,13,14,15,\x0,\x2,\x4,\x6,16,12,(4*\round+0),\kind
    v5_mix 4,5,6,7,8,9,10,11,12,13,14,15,\x1,\x3,\x5,\x7,8,7,(4*\round+1),\kind
    v5_mix 5,6,7,4,10,11,8,9,15,12,13,14,\x8,\x10,\x12,\x14,16,12,(4*\round+2),\kind
    v5_mix 5,6,7,4,10,11,8,9,15,12,13,14,\x9,\x11,\x13,\x15,8,7,(4*\round+3),\kind
.endm

.macro v6_compress_7r kind
    v5_round0 16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31,\kind
    v5_round  18,22,19,26,23,16,20,29,17,27,28,21,25,30,31,24,1,\kind
    v5_round  19,20,26,28,29,18,23,30,22,21,25,16,27,31,24,17,2,\kind
    v5_round  26,23,28,25,30,19,29,31,20,16,27,18,21,24,17,22,3,\kind
    v5_round  28,29,25,27,31,26,30,24,23,18,21,19,16,17,22,20,4,\kind
    v5_round  25,30,27,21,24,28,31,17,29,19,16,26,18,22,20,23,5,\kind
    v5_round  27,31,21,16,17,25,24,22,30,26,18,28,19,20,23,29,6,\kind
    vpxord zmm0, zmm0, zmm8
    vpxord zmm1, zmm1, zmm9
    vpxord zmm2, zmm2, zmm10
    vpxord zmm3, zmm3, zmm11
    vpxord zmm4, zmm4, zmm12
    vpxord zmm5, zmm5, zmm13
    vpxord zmm6, zmm6, zmm14
    vpxord zmm7, zmm7, zmm15
.endm

// Seed-loop helper for one lane of one pair (M2 64b+shr).
.macro v5_seed_lane base, rem, lane
    .if ((\lane) & 1) == 0
        .if (\rem) == 0
            mov r9, qword ptr [\base]
        .elseif (\rem) == 1
            mov r9, qword ptr [\base + rbx]
        .elseif (\rem) == 2
            mov r9, qword ptr [\base + 2*rbx]
        .else
            mov r9, qword ptr [\base + rbp]
        .endif
        mov dword ptr [r11 + 4*(\lane)], r9d
        shr r9, 32
        mov dword ptr [r11 + 64 + 4*(\lane)], r9d
    .else
        .if (\rem) == 0
            mov r10, qword ptr [\base]
        .elseif (\rem) == 1
            mov r10, qword ptr [\base + rbx]
        .elseif (\rem) == 2
            mov r10, qword ptr [\base + 2*rbx]
        .else
            mov r10, qword ptr [\base + rbp]
        .endif
        mov dword ptr [r11 + 4*(\lane)], r10d
        shr r10, 32
        mov dword ptr [r11 + 64 + 4*(\lane)], r10d
    .endif
.endm

.macro v5_seed_all label, buf_off=64
    lea r11, [rsp + (\buf_off)]
    mov eax, 8
\label:
    v5_seed_lane r8,  0, 0
    v5_seed_lane r8,  1, 1
    v5_seed_lane r8,  2, 2
    v5_seed_lane r8,  3, 3
    v5_seed_lane r12, 0, 4
    v5_seed_lane r12, 1, 5
    v5_seed_lane r12, 2, 6
    v5_seed_lane r12, 3, 7
    v5_seed_lane r13, 0, 8
    v5_seed_lane r13, 1, 9
    v5_seed_lane r13, 2, 10
    v5_seed_lane r13, 3, 11
    v5_seed_lane r14, 0, 12
    v5_seed_lane r14, 1, 13
    v5_seed_lane r14, 2, 14
    v5_seed_lane r14, 3, 15
    add r8,  8
    add r12, 8
    add r13, 8
    add r14, 8
    add r11, 128
    dec eax
    jne \label
.endm

// Deinterleave 16 parent left/right CV word-planes from [rdi + 0..1023].
.macro v6_p16_deint w, zl, zr
    vmovdqu32 zmm\zl, zmmword ptr [rdi + 64*(\w)]
    vmovdqu32 zmm10,  zmmword ptr [rdi + 512 + 64*(\w)]
    vmovdqa32 zmm\zr, zmm\zl
    vpermt2d  zmm\zl, zmm8, zmm10
    vpermt2d  zmm\zr, zmm9, zmm10
.endm

// In-register canonical 8x16 dword transpose -> 16 adjacent 32-byte Hash values in zmm0..7.
.macro v6_canon_transpose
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
.endm

// =============================================================================
// 1. flock_leaf_v5_m2(data, count, iv, out) — 1 KiB leaves -> word-planes (proven +24.5 bps)
// =============================================================================
.p2align 6
.globl flock_leaf_v5_m2
.hidden flock_leaf_v5_m2
.type flock_leaf_v5_m2,@function
flock_leaf_v5_m2:
    push rbp
    push rbx
    push r12
    push r13
    push r14
    push r15
    mov rax, rsp
    sub rsp, 1216
    and rsp, -64
    mov qword ptr [rsp + 1088], rax
    mov dword ptr [rsp + 4], 64
    mov dword ptr [rsp + 8],  0x6A09E667
    mov dword ptr [rsp + 12], 0xBB67AE85
    mov dword ptr [rsp + 16], 0x3C6EF372
    mov dword ptr [rsp + 20], 0xA54FF53A
    mov qword ptr [rsp + 40], rdx
    mov qword ptr [rsp + 48], rcx
    mov ebx, 1024
    mov ebp, 3072
    lea rcx, [rsp + 192]
    lea rdx, [rsp + 448]
    lea r15, [rsp + 704]
    lea rax, [rsp + 960]
    mov qword ptr [rsp + 56], rax

    mov r8, rdi
    lea r12, [r8 + 4*rbx]
    lea r13, [r12 + 4*rbx]
    lea r14, [r13 + 4*rbx]
    .irp breg,r8,r12,r13,r14
        prefetcht0 [\breg + 64]
        prefetcht0 [\breg + rbx + 64]
        prefetcht0 [\breg + 2*rbx + 64]
        prefetcht0 [\breg + rbp + 64]
    .endr
    v5_seed_all .Lv6_m2_seed

.p2align 5
.Lv6_m2_group:
    mov r9, qword ptr [rsp + 40]
    .irp i,0,1,2,3,4,5,6,7
        vpbroadcastd zmm\i, dword ptr [r9 + 4*\i]
    .endr
    lea r8, [rdi + 16384]
    lea r9, [rdi + 16448]
    cmp rsi, 16
    cmove r8, rdi
    cmove r9, rdi
    mov qword ptr [rsp + 24], r8
    mov qword ptr [rsp + 32], r9
    xor eax, eax

.p2align 5
.Lv6_m2_block:
    mov r10d, eax
    shl r10d, 6
    xor r9d, r9d
    test eax, eax
    sete r9b
    lea r8,  [rdi + r10 + 64]
    lea r11, [r8 + 64]
    cmp eax, 14
    cmove r11, qword ptr [rsp + 24]
    mov r10d, 2
    cmp eax, 15
    cmove r9d, r10d
    cmove r8,  qword ptr [rsp + 24]
    cmove r11, qword ptr [rsp + 32]
    mov dword ptr [rsp], r9d
    lea r12, [r8 + 4*rbx]
    lea r13, [r12 + 4*rbx]
    lea r14, [r13 + 4*rbx]
    .irp i,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31
        vmovdqa32 zmm\i, zmmword ptr [rsp + 64 + 64*(\i-16)]
    .endr
    v6_compress_7r 0
    inc eax
    cmp eax, 16
    jb .Lv6_m2_block

    mov r9, qword ptr [rsp + 48]
    .irp i,0,1,2,3,4,5,6,7
        vmovdqu32 zmmword ptr [r9 + 64*\i], zmm\i
    .endr
    add r9, 512
    mov qword ptr [rsp + 48], r9
    add rdi, 16384
    sub rsi, 16
    jne .Lv6_m2_group

    mov rsp, qword ptr [rsp + 1088]
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbx
    pop rbp
    vzeroupper
    ret
.size flock_leaf_v5_m2,.-flock_leaf_v5_m2

// =============================================================================
// 2. flock_leaf_v6_128(data, count, iv, out) — 128 B leaves -> word-planes (L1..L4)
// =============================================================================
.p2align 6
.globl flock_leaf_v6_128
.hidden flock_leaf_v6_128
.type flock_leaf_v6_128,@function
flock_leaf_v6_128:
    push rbp
    push rbx
    push r12
    push r13
    push r14
    push r15
    mov rax, rsp
    sub rsp, 1216
    and rsp, -64
    mov qword ptr [rsp + 1088], rax
    mov dword ptr [rsp + 4], 64
    mov dword ptr [rsp + 8],  0x6A09E667
    mov dword ptr [rsp + 12], 0xBB67AE85
    mov dword ptr [rsp + 16], 0x3C6EF372
    mov dword ptr [rsp + 20], 0xA54FF53A
    mov qword ptr [rsp + 40], rdx
    mov qword ptr [rsp + 48], rcx
    mov ebx, 128
    mov ebp, 384
    lea rcx, [rsp + 192]
    lea rdx, [rsp + 448]
    lea r15, [rsp + 704]

    mov r8, rdi
    lea r12, [r8 + 4*rbx]
    lea r13, [r12 + 4*rbx]
    lea r14, [r13 + 4*rbx]
    v5_seed_all .Lv6_128_seed
    lea r11, [rsp + 960]

.p2align 5
.Lv6_128_group:
    mov r9, qword ptr [rsp + 40]
    .irp i,0,1,2,3,4,5,6,7
        vpbroadcastd zmm\i, dword ptr [r9 + 4*\i]
    .endr
    lea r8, [rdi + 2048]
    cmp rsi, 16
    cmove r8, rdi
    mov qword ptr [rsp + 24], r8
    xor eax, eax

.p2align 5
.Lv6_128_block:
    lea r9d, [eax + 1]
    mov dword ptr [rsp], r9d
    lea r8, [rdi + 64]
    test eax, eax
    cmovne r8, qword ptr [rsp + 24]
    lea r12, [r8 + 4*rbx]
    lea r13, [r12 + 4*rbx]
    lea r14, [r13 + 4*rbx]
    .irp i,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31
        vmovdqa32 zmm\i, zmmword ptr [rsp + 64 + 64*(\i-16)]
    .endr
    v6_compress_7r 1
    inc eax
    cmp eax, 2
    jb .Lv6_128_block

    mov r9, qword ptr [rsp + 48]
    .irp i,0,1,2,3,4,5,6,7
        vmovdqu32 zmmword ptr [r9 + 64*\i], zmm\i
    .endr
    add r9, 512
    mov qword ptr [rsp + 48], r9
    add rdi, 2048
    sub rsi, 16
    jne .Lv6_128_group

    mov rsp, qword ptr [rsp + 1088]
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbx
    pop rbp
    vzeroupper
    ret
.size flock_leaf_v6_128,.-flock_leaf_v6_128

// =============================================================================
// 3. flock_parent_contig16_v6(data, count, iv, out) — contiguous 64 B parents -> canonical Hash
//    Folded IV0..3+IV4..7, 0-P5 input transpose (pos 0..21), 0-P5 output drain (pos 22..27).
// =============================================================================
.p2align 6
.globl flock_parent_contig16_v6
.hidden flock_parent_contig16_v6
.type flock_parent_contig16_v6,@function
flock_parent_contig16_v6:
    push rbp
    push rbx
    push r12
    push r13
    push r14
    push r15
    mov rax, rsp
    sub rsp, 2432
    and rsp, -64
    mov qword ptr [rsp + 72], rax
    mov dword ptr [rsp + 0],  4
    mov dword ptr [rsp + 4],  64
    mov dword ptr [rsp + 8],  0x6A09E667
    mov dword ptr [rsp + 12], 0xBB67AE85
    mov dword ptr [rsp + 16], 0x3C6EF372
    mov dword ptr [rsp + 20], 0xA54FF53A
    mov dword ptr [rsp + 24], 0xBB1838E6
    mov dword ptr [rsp + 28], 0x566D1711
    mov dword ptr [rsp + 32], 0x5BF2CD1D
    mov dword ptr [rsp + 36], 0x0130C253
    mov qword ptr [rsp + 40], rcx
    lea r9, [rsp + 1728]
    mov qword ptr [rsp + 48], r9
    lea r9, [rsp + 1024]
    mov qword ptr [rsp + 56], r9
    lea r9, [rsp + 1344]
    mov qword ptr [rsp + 64], r9
    mov qword ptr [rsp + 80], rdx
    mov ebx, 64
    mov ebp, 192
    lea rcx, [rsp + 256]
    lea rdx, [rsp + 512]
    lea r15, [rsp + 768]

    mov r8, rdi
    lea r12, [r8 + 4*rbx]
    lea r13, [r12 + 4*rbx]
    lea r14, [r13 + 4*rbx]
    v5_seed_all .Lv6_pc_seed, 128
    mov rax, qword ptr [rsp + 80]

.p2align 5
.Lv6_pc_loop:
    mov r11, qword ptr [rsp + 56]
    lea r8, [rdi + 1024]
    cmp rsi, 16
    cmove r8, rdi
    lea r12, [r8 + 4*rbx]
    lea r13, [r12 + 4*rbx]
    lea r14, [r13 + 4*rbx]
    vpbroadcastd zmm4, dword ptr [rax + 16]
    vpbroadcastd zmm5, dword ptr [rax + 20]
    vpbroadcastd zmm6, dword ptr [rax + 24]
    vpbroadcastd zmm7, dword ptr [rax + 28]
    .irp i,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31
        vmovdqa32 zmm\i, zmmword ptr [rsp + 128 + 64*(\i-16)]
    .endr
    v6_compress_7r 2
    .irp i,0,1,2,3,4,5,6,7
        vmovdqa32 zmmword ptr [rsp + 1216 + 64*\i], zmm\i
    .endr
    mov r9, qword ptr [rsp + 40]
    mov qword ptr [rsp + 48], r9
    add r9, 512
    mov qword ptr [rsp + 40], r9
    add rdi, 1024
    sub rsi, 16
    jne .Lv6_pc_loop

    // Final canonical output drain: out_buf [rsp+1216..1727] -> prev_out [rsp+48]
    mov r12, qword ptr [rsp + 48]
    lea r8, [rsp + 1216]
    xor ecx, ecx
.Lv6_pc_drain:
    .irp w,0,1,2,3,4,5,6,7
        mov r9d, dword ptr [r8 + 64*\w + 4*rcx]
        mov dword ptr [r12 + 4*\w], r9d
    .endr
    add r12, 32
    inc rcx
    cmp rcx, 16
    jb .Lv6_pc_drain

    mov rsp, qword ptr [rsp + 72]
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbx
    pop rbp
    vzeroupper
    ret
.size flock_parent_contig16_v6,.-flock_parent_contig16_v6

// =============================================================================
// 4. flock_parent_planes16_v6_fast(planes, parents, iv, out) — 0-seed, folded IV,
//    pipelined 0-P5 output drain on iters 0..N-2, in-register transpose on final iter.
// =============================================================================
.p2align 6
.globl flock_parent_planes16_v6_fast
.hidden flock_parent_planes16_v6_fast
.type flock_parent_planes16_v6_fast,@function
flock_parent_planes16_v6_fast:
    push rbp
    push rbx
    push r12
    push r13
    push r14
    push r15
    mov rax, rsp
    sub rsp, 1344
    and rsp, -64
    mov qword ptr [rsp + 1088], rax
    mov dword ptr [rsp + 0],  4
    mov dword ptr [rsp + 4],  64
    mov dword ptr [rsp + 8],  0x6A09E667
    mov dword ptr [rsp + 12], 0xBB67AE85
    mov dword ptr [rsp + 16], 0x3C6EF372
    mov dword ptr [rsp + 20], 0xA54FF53A
    mov dword ptr [rsp + 24], 0xBB1838E6
    mov dword ptr [rsp + 28], 0x566D1711
    mov dword ptr [rsp + 32], 0x5BF2CD1D
    mov dword ptr [rsp + 36], 0x0130C253
    mov qword ptr [rsp + 40], rcx
    lea r9, [rsp + 576]
    mov qword ptr [rsp + 48], r9
    lea r9, [rsp + 192]
    mov qword ptr [rsp + 56], r9
    vmovdqa32 zmm8, zmmword ptr [.Lv5_EVEN + rip]
    vmovdqa32 zmm9, zmmword ptr [.Lv5_ODD + rip]
    vmovdqa32 zmmword ptr [rsp + 1152], zmm8
    vmovdqa32 zmmword ptr [rsp + 1216], zmm9
    mov rax, rdx
    mov ebx, 64

.p2align 5
.Lv6_pf_loop:
    vmovdqa32 zmm8, zmmword ptr [rsp + 1152]
    vmovdqa32 zmm9, zmmword ptr [rsp + 1216]
    v6_p16_deint 0,16,24
    v6_p16_deint 1,17,25
    v6_p16_deint 2,18,26
    v6_p16_deint 3,19,27
    v6_p16_deint 4,20,28
    v6_p16_deint 5,21,29
    v6_p16_deint 6,22,30
    v6_p16_deint 7,23,31
    vpbroadcastd zmm4, dword ptr [rax + 16]
    vpbroadcastd zmm5, dword ptr [rax + 20]
    vpbroadcastd zmm6, dword ptr [rax + 24]
    vpbroadcastd zmm7, dword ptr [rax + 28]
    v6_compress_7r 3
    cmp rsi, 16
    je .Lv6_pf_last
    .irp i,0,1,2,3,4,5,6,7
        vmovdqa32 zmmword ptr [rsp + 64 + 64*\i], zmm\i
    .endr
    mov r9, qword ptr [rsp + 40]
    mov qword ptr [rsp + 48], r9
    add r9, 512
    mov qword ptr [rsp + 40], r9
    add rdi, 1024
    sub rsi, 16
    jmp .Lv6_pf_loop

.Lv6_pf_last:
    v6_canon_transpose
    mov r9, qword ptr [rsp + 40]
    .irp i,0,1,2,3,4,5,6,7
        vmovdqu32 zmmword ptr [r9 + 64*\i], zmm\i
    .endr
    mov rsp, qword ptr [rsp + 1088]
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbx
    pop rbp
    vzeroupper
    ret
.size flock_parent_planes16_v6_fast,.-flock_parent_planes16_v6_fast

// =============================================================================
// 5. flock_cut3_parents_v6(planes, iv, out) — fused L0 cut-3 64->32->16 parents
//    Single prologue/vzeroupper, folded IV0..3+IV4..7, 0-disp32 hot loop.
// =============================================================================
.p2align 6
.globl flock_cut3_parents_v6
.hidden flock_cut3_parents_v6
.type flock_cut3_parents_v6,@function
flock_cut3_parents_v6:
    mov rax, rsp
    sub rsp, 256
    and rsp, -64
    mov qword ptr [rsp + 192], rax
    mov dword ptr [rsp + 0],  4
    mov dword ptr [rsp + 4],  64
    mov dword ptr [rsp + 8],  0x6A09E667
    mov dword ptr [rsp + 12], 0xBB67AE85
    mov dword ptr [rsp + 16], 0x3C6EF372
    mov dword ptr [rsp + 20], 0xA54FF53A
    mov dword ptr [rsp + 24], 0xBB1838E6
    mov dword ptr [rsp + 28], 0x566D1711
    mov dword ptr [rsp + 32], 0x5BF2CD1D
    mov dword ptr [rsp + 36], 0x0130C253
    vmovdqa32 zmm8, zmmword ptr [.Lv5_EVEN + rip]
    vmovdqa32 zmm9, zmmword ptr [.Lv5_ODD + rip]
    vmovdqa32 zmmword ptr [rsp + 64],  zmm8
    vmovdqa32 zmmword ptr [rsp + 128], zmm9
    // rdi = planes base (kept in r10), rsi = iv, rdx = final canonical out (kept in r11)
    mov r10, rdi
    mov r11, rdx
    mov rcx, rdi
    mov eax, 7

.p2align 5
.Lv6_c3_loop:
    vmovdqa32 zmm8, zmmword ptr [rsp + 64]
    vmovdqa32 zmm9, zmmword ptr [rsp + 128]
    v6_p16_deint 0,16,24
    v6_p16_deint 1,17,25
    v6_p16_deint 2,18,26
    v6_p16_deint 3,19,27
    v6_p16_deint 4,20,28
    v6_p16_deint 5,21,29
    v6_p16_deint 6,22,30
    v6_p16_deint 7,23,31
    vpbroadcastd zmm4, dword ptr [rsi + 16]
    vpbroadcastd zmm5, dword ptr [rsi + 20]
    vpbroadcastd zmm6, dword ptr [rsi + 24]
    vpbroadcastd zmm7, dword ptr [rsi + 28]
    v6_compress_7r 4
    cmp eax, 1
    je .Lv6_c3_final
    .irp i,0,1,2,3,4,5,6,7
        vmovdqu32 zmmword ptr [rcx + 64*\i], zmm\i
    .endr
    add rdi, 1024
    add rcx, 512
    dec eax
    cmp eax, 3
    cmove rdi, r10
    cmove rcx, r10
    cmp eax, 1
    cmove rdi, r10
    jmp .Lv6_c3_loop

.Lv6_c3_final:
    v6_canon_transpose
    .irp i,0,1,2,3,4,5,6,7
        vmovdqu32 zmmword ptr [r11 + 64*\i], zmm\i
    .endr
    mov rsp, qword ptr [rsp + 192]
    vzeroupper
    ret
.size flock_cut3_parents_v6,.-flock_cut3_parents_v6

.purgem v5_put_s
.purgem v5_put_b
.purgem v5_put
.purgem v5_pf
.purgem v6_drain_one
.purgem v6_drain_slot
.purgem v6_aux
.purgem v5_mix_r0_h0
.purgem v6_mix_r0_h0_parent
.purgem v5_mix
.purgem v5_round0
.purgem v5_round
.purgem v6_compress_7r
.purgem v5_seed_lane
.purgem v5_seed_all
.purgem v6_p16_deint
.purgem v6_canon_transpose

.section .rodata
.p2align 6
.Lv5_EVEN:
    .long 0,2,4,6,8,10,12,14,16,18,20,22,24,26,28,30
.Lv5_ODD:
    .long 1,3,5,7,9,11,13,15,17,19,21,23,25,27,29,31
.section .note.GNU-stack,"",@progbits
