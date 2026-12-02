// SPDX-License-Identifier: Apache-2.0 OR MIT
// Compact, zero-spill, direct-octet, 2-lane paired Rounds 3+4+5 octa-cascade
// engine (NT_OUT=true, B7=true, A31=true, FAST_CLEAN=true):
//   - Single 8 KiB in-place buffer buf[4][32] replacing ra(4K)+rb(4K)+tiles(8K)
//     (-8 KiB stack -> 2-SMT working set fits inside 48 KiB L1D)
//   - Direct-octet transpose (ea, oa, eb, ob) eliminates 224 P5 shuffles/octa
//     and 74 redundant build_tiles ZMM loads/octa
//   - 2-lane paired mul_acc2 across all 26 accumulators (acc_ev[8], acc_od[8],
//     acc7[10]) cuts accumulator stack RMWs by -28% and XORs by -192/octa
//   - 4-way sub-pair P0(GFNI) <-> P5(VPCLMULQDQ) interleaving with eaw/oaw
//     hard-pinned in ZMM16..31 across a_pair2/b_pair2_jt calls (0 ZMM spills)
//   - True 4-insn zero-.rodata a31_pack_fast and 100% 1-byte EVEX disp8*64
//
// R345OctaCtx layout (320 B, 64B-aligned):
//   +0:   buf          (*mut __m512i: 8192 B = 4 pairs x 32 ZMMs)
//   +8:   acc          (*mut R345DirectAccBuf: ev@+0, od@+1536, acc7@+3072)
//   +16:  a7s          (*mut __m512i: 2048 B = 8 lanes x 4 ZMMs)
//   +24:  eqs          (*const F128: 256 B = 8 lanes x [e, e64])
//   +32:  cfold8       (*const CFoldMats8)
//   +40:  b_kappa8     (*const OctaBC8Kappa)
//   +48:  b_canon      (*const F128: 4 canonical B F128s)
//   +56:  b_plan       (*const u32: OCTA_B_PAIR_PLAN, fallback if use_jt == 0)
//   +64:  ab           (*const u8: next octa A ptr, or 0 on last octa)
//   +72:  bb           (*const u8: next octa B ptr)
//   +80:  a_grp_bytes  (usize: 1984 * (x_lo / 64))
//   +88:  a_slot_bytes (usize: 448 * j)
//   +96:  b_off_bytes  (usize: 28 * x_lo)
//   +104: j            (usize: octa & 3)
//   +112: use_jt       (usize: 1 = b_pair2_jt, 0 = legacy b_pair2)
//   +128: w_octa       ([u64; 8]: 64B-aligned w_octa vector)
//   +192: a_out[8]     ([*mut F128; 8])
//   +256: b_out[8]     ([*mut F128; 8])
//
// Called via inline asm; no vzeroupper.

.text

// ---- ghash_mul_x4_split: dst = v * (t, t_x64) mod (x^128 + x^7 + x^2 + x + 1) ----
// Clobbers s0, s1, s2, s3. poly_reg holds broadcast 0x87 in low qwords.
.macro r345_ghash_mul_split dst, v, t, t64, poly, s0, s1, s2, s3
    vpclmulqdq \s0, \v, \t, 0x00
    vpclmulqdq \s1, \v, \t64, 0x01
    vpxorq \s0, \s0, \s1
    vpclmulqdq \s2, \v, \t, 0x10
    vpclmulqdq \s3, \v, \t64, 0x11
    vpxorq \s2, \s2, \s3
    vpslldq \s1, \s2, 8
    vpclmulqdq \dst, \s2, \poly, 0x01
    vpternlogq \dst, \s0, \s1, 0x96
.endm

// ---- Paired WideGhashX4::mul_acc2 into [base + off + 0/64/128] ----
// Uses only 4 scratch ZMMs (t0..t3).
.macro r345_mul_acc2 base, off, x0, y0, x1, y1, t0, t1, t2, t3
    vpclmulqdq \t0, \x0, \y0, 0x00
    vpclmulqdq \t1, \x1, \y1, 0x00
    vpclmulqdq \t2, \x0, \y0, 0x11
    vpclmulqdq \t3, \x1, \y1, 0x11
    vpternlogq \t0, \t1, [\base + \off], 0x96
    vpternlogq \t2, \t3, [\base + \off + 64], 0x96
    vmovdqa64 [\base + \off], \t0
    vmovdqa64 [\base + \off + 64], \t2
    vpclmulqdq \t0, \x0, \y0, 0x01
    vpclmulqdq \t1, \x0, \y0, 0x10
    vpclmulqdq \t2, \x1, \y1, 0x01
    vpclmulqdq \t3, \x1, \y1, 0x10
    vpternlogq \t0, \t1, [\base + \off + 128], 0x96
    vpternlogq \t0, \t2, \t3, 0x96
    vmovdqa64 [\base + \off + 128], \t0
.endm

// ============================================================================
// flock_r345_transpose_inplace(RDI = buf[4][32], RSI = &b_canon[0])
// Restores structural constants A[31]=0, B[0,1,30,31]=b_canon[0..3] and
// transposes all 16 direct-octet 8-ZMM groups in place (0 extra stack, 0 double loads).
// Clobbers: flags, RAX, RCX, RDX, ZMM0..23. Preserves RDI, RSI, RBX, RBP, R8..15, ZMM24..31.
// ============================================================================
.p2align 6
.globl flock_r345_transpose_inplace
.hidden flock_r345_transpose_inplace
.type flock_r345_transpose_inplace,@function
flock_r345_transpose_inplace:
    vpxord zmm0, zmm0, zmm0
    vmovdqa64 [rdi + 7040], zmm0
    vmovdqa64 [rdi + 7104], zmm0
    vbroadcasti32x4 zmm1, xmmword ptr [rsi]
    vmovdqa64 [rdi + 1024], zmm1
    vmovdqa64 [rdi + 1088], zmm1
    vbroadcasti32x4 zmm2, xmmword ptr [rsi + 16]
    vmovdqa64 [rdi + 1152], zmm2
    vmovdqa64 [rdi + 1216], zmm2
    vbroadcasti32x4 zmm3, xmmword ptr [rsi + 32]
    vmovdqa64 [rdi + 7936], zmm3
    vmovdqa64 [rdi + 8000], zmm3
    vbroadcasti32x4 zmm4, xmmword ptr [rsi + 48]
    vmovdqa64 [rdi + 8064], zmm4
    vmovdqa64 [rdi + 8128], zmm4

    mov rax, rdi
    mov ecx, 16
.p2align 4
.Lr345_tr_loop:
    vmovdqa64 zmm0, [rax]
    vmovdqa64 zmm1, [rax + 2048]
    vmovdqa64 zmm2, [rax + 4096]
    vmovdqa64 zmm3, [rax + 6144]
    vmovdqa64 zmm4, [rax + 64]
    vmovdqa64 zmm5, [rax + 2112]
    vmovdqa64 zmm6, [rax + 4160]
    vmovdqa64 zmm7, [rax + 6208]

    vshufi64x2 zmm8,  zmm0, zmm1, 0x44
    vshufi64x2 zmm9,  zmm0, zmm1, 0xEE
    vshufi64x2 zmm10, zmm2, zmm3, 0x44
    vshufi64x2 zmm11, zmm2, zmm3, 0xEE
    vshufi64x2 zmm12, zmm8, zmm10, 0x88
    vshufi64x2 zmm13, zmm8, zmm10, 0xDD
    vshufi64x2 zmm14, zmm9, zmm11, 0x88
    vshufi64x2 zmm15, zmm9, zmm11, 0xDD

    vshufi64x2 zmm8,  zmm4, zmm5, 0x44
    vshufi64x2 zmm9,  zmm4, zmm5, 0xEE
    vshufi64x2 zmm10, zmm6, zmm7, 0x44
    vshufi64x2 zmm11, zmm6, zmm7, 0xEE
    vshufi64x2 zmm16, zmm8, zmm10, 0x88
    vshufi64x2 zmm17, zmm8, zmm10, 0xDD
    vshufi64x2 zmm18, zmm9, zmm11, 0x88
    vshufi64x2 zmm19, zmm9, zmm11, 0xDD

    vmovdqa64 [rax],        zmm12
    vmovdqa64 [rax + 64],   zmm13
    vmovdqa64 [rax + 2048], zmm14
    vmovdqa64 [rax + 2112], zmm15
    vmovdqa64 [rax + 4096], zmm16
    vmovdqa64 [rax + 4160], zmm17
    vmovdqa64 [rax + 6144], zmm18
    vmovdqa64 [rax + 6208], zmm19

    add rax, 128
    dec ecx
    jnz .Lr345_tr_loop
    ret
.size flock_r345_transpose_inplace, .-flock_r345_transpose_inplace

// ============================================================================
// Shared 8-corner paired accumulator:
//   Inputs:  RCX = &acc[0] (8 x 192 B = 1536 B)
//            ZMM0..3   = b0[0..3] (clobbered)
//            ZMM4..7   = b1[0..3] (clobbered)
//            ZMM16..19 = a0[0..3] (preserved)
//            ZMM24..27 = a1[0..3] (preserved)
//   Preserves ALL GPRs and ZMM16..31. Clobbers ZMM0..15.
// ============================================================================
.p2align 5
.Lr345_acc8_pair2:
    // Corner 0: (a1, b1)
    r345_mul_acc2 rcx, 0,    zmm17, zmm1, zmm25, zmm5, zmm8, zmm9, zmm10, zmm11
    // Corner 2: (a3, b3)
    r345_mul_acc2 rcx, 384,  zmm19, zmm3, zmm27, zmm7, zmm8, zmm9, zmm10, zmm11
    // Corner 4: (a2, b2)
    r345_mul_acc2 rcx, 768,  zmm18, zmm2, zmm26, zmm6, zmm8, zmm9, zmm10, zmm11
    // Corner 1: (a0^a1, b0^b1)
    vpxorq zmm8,  zmm16, zmm17
    vpxorq zmm9,  zmm0,  zmm1
    vpxorq zmm10, zmm24, zmm25
    vpxorq zmm11, zmm4,  zmm5
    r345_mul_acc2 rcx, 192,  zmm8, zmm9, zmm10, zmm11, zmm12, zmm13, zmm14, zmm15
    // Corner 3: (a2^a3, b2^b3)
    vpxorq zmm8,  zmm18, zmm19
    vpxorq zmm9,  zmm2,  zmm3
    vpxorq zmm10, zmm26, zmm27
    vpxorq zmm11, zmm6,  zmm7
    r345_mul_acc2 rcx, 576,  zmm8, zmm9, zmm10, zmm11, zmm12, zmm13, zmm14, zmm15
    // Fold b0/b1 in place: e_b = b0^b2, o_b = b1^b3; build e_a = a0^a2, o_a = a1^a3
    vpxorq zmm0,  zmm0,  zmm2
    vpxorq zmm1,  zmm1,  zmm3
    vpxorq zmm4,  zmm4,  zmm6
    vpxorq zmm5,  zmm5,  zmm7
    vpxorq zmm2,  zmm16, zmm18
    vpxorq zmm3,  zmm17, zmm19
    vpxorq zmm6,  zmm24, zmm26
    vpxorq zmm7,  zmm25, zmm27
    // Corner 5: (e_a, e_b)
    r345_mul_acc2 rcx, 960,  zmm2, zmm0, zmm6, zmm4, zmm8, zmm9, zmm10, zmm11
    // Corner 6: (o_a, o_b)
    r345_mul_acc2 rcx, 1152, zmm3, zmm1, zmm7, zmm5, zmm8, zmm9, zmm10, zmm11
    // Corner 7: (e_a^o_a, e_b^o_b)
    vpxorq zmm2,  zmm2,  zmm3
    vpxorq zmm0,  zmm0,  zmm1
    vpxorq zmm6,  zmm6,  zmm7
    vpxorq zmm4,  zmm4,  zmm5
    r345_mul_acc2 rcx, 1344, zmm2, zmm0, zmm6, zmm4, zmm8, zmm9, zmm10, zmm11
    ret

// ============================================================================
// Single-lane A31 NT stream + a31_pack_fast + weight multiply (ea, oa -> eaw, oaw)
//   Inputs:  RBX = ctx, RDI = buf_lane_base (&buf[p][sub]), RCX = lane (0..7)
//            ZMM14 = poly (0x87), ZMM15 = w_octa (both preserved)
//   Returns: ZMM16..19 = eaw[0..3], ZMM20..23 = oaw[0..3]
//   Preserves: RBX, RBP, R12..15, ZMM14, ZMM15, ZMM24..31.
// ============================================================================
.p2align 5
.Lr345_lane_a_weight:
    mov rax, [rbx + 192 + 8*rcx]
    add rax, [rbx + 80]
    mov rdx, [rbx + 88]
    lea rsi, [rax + rdx]

    vmovdqa64 zmm0, [rdi]
    vmovdqa64 zmm1, [rdi + 128]
    vmovdqa64 zmm2, [rdi + 256]
    vmovdqa64 zmm3, [rdi + 384]
    vmovdqa64 zmm4, [rdi + 512]
    vmovdqa64 zmm5, [rdi + 640]
    vmovdqa64 zmm6, [rdi + 768]
    vmovdqa64 zmm7, [rdi + 896]

    vmovntdq [rsi],       zmm0
    vmovntdq [rsi + 64],  zmm1
    vmovntdq [rsi + 128], zmm2
    vmovntdq [rsi + 192], zmm3
    vmovntdq [rsi + 256], zmm4
    vmovntdq [rsi + 320], zmm5
    vmovntdq [rsi + 384], zmm6

    mov r8, rcx
    shl r8, 8
    add r8, [rbx + 16]
    mov r9, [rbx + 104]
    cmp r9, 3
    je .Lr345_a31_j3
    shl r9, 6
    vmovdqa64 [r8 + r9], zmm7
    jmp .Lr345_a31_done

.p2align 4
.Lr345_a31_j3:
    vmovdqa64 zmm8,  [r8]
    vmovdqa64 zmm9,  [r8 + 64]
    vmovdqa64 zmm10, [r8 + 128]
    vinserti32x4 zmm11, zmm8, xmm9, 3
    vshufi64x2   zmm12, zmm9, zmm10, 0x49
    valignq      zmm13, zmm10, zmm10, 6
    valignq      zmm13, zmm7, zmm13, 6
    vmovntdq [rax + 1792], zmm11
    vmovntdq [rax + 1856], zmm12
    vmovntdq [rax + 1920], zmm13

.p2align 4
.Lr345_a31_done:
    mov r8, rcx
    shl r8, 5
    add r8, [rbx + 24]
    vbroadcasti32x4 zmm8, xmmword ptr [r8]
    vbroadcasti32x4 zmm9, xmmword ptr [r8 + 16]
    r345_ghash_mul_split zmm12, zmm15, zmm8, zmm9, zmm14, zmm10, zmm11, zmm16, zmm17
    vpslldq zmm13, zmm12, 8
    vpclmulqdq zmm10, zmm12, zmm14, 0x01
    vpxorq zmm13, zmm13, zmm10

    r345_ghash_mul_split zmm16, zmm0, zmm12, zmm13, zmm14, zmm8, zmm9, zmm10, zmm11
    r345_ghash_mul_split zmm17, zmm1, zmm12, zmm13, zmm14, zmm8, zmm9, zmm10, zmm11
    r345_ghash_mul_split zmm18, zmm2, zmm12, zmm13, zmm14, zmm8, zmm9, zmm10, zmm11
    r345_ghash_mul_split zmm19, zmm3, zmm12, zmm13, zmm14, zmm8, zmm9, zmm10, zmm11
    r345_ghash_mul_split zmm20, zmm4, zmm12, zmm13, zmm14, zmm8, zmm9, zmm10, zmm11
    r345_ghash_mul_split zmm21, zmm5, zmm12, zmm13, zmm14, zmm8, zmm9, zmm10, zmm11
    r345_ghash_mul_split zmm22, zmm6, zmm12, zmm13, zmm14, zmm8, zmm9, zmm10, zmm11
    r345_ghash_mul_split zmm23, zmm7, zmm12, zmm13, zmm14, zmm8, zmm9, zmm10, zmm11
    ret

// ============================================================================
// Prefetch helpers (keep hot loop tiny)
// ============================================================================
.p2align 4
.Lr345_pf16:
    prefetcht0 [rax]
    prefetcht0 [rax + 64]
    prefetcht0 [rax + 128]
    prefetcht0 [rax + 192]
    prefetcht0 [rax + 256]
    prefetcht0 [rax + 320]
    prefetcht0 [rax + 384]
    prefetcht0 [rax + 448]
    prefetcht0 [rax + 512]
    prefetcht0 [rax + 576]
    prefetcht0 [rax + 640]
    prefetcht0 [rax + 704]
    prefetcht0 [rax + 768]
    prefetcht0 [rax + 832]
    prefetcht0 [rax + 896]
    prefetcht0 [rax + 960]
    ret

// ============================================================================
// Fold one B pair pi (EDX in 0..13) with 13-line prefetch, returning ZMM8..11.
//   Inputs: RBX = ctx, RBP = bb, RSI = cfold8, EDX = pi (0..13)
//   Preserves: RBX, RBP, RSI, R12..15, ZMM12..31.
// ============================================================================
.p2align 4
.Lr345_fold_b_pair:
    mov eax, edx
    shl eax, 4
    lea r11, [rip + .Lr345_b_pair_meta]
    add r11, rax
    mov eax, dword ptr [r11 + 8]
    lea rax, [rbp + rax]
    prefetcht0 [rax]
    prefetcht0 [rax + 64]
    prefetcht0 [rax + 128]
    prefetcht0 [rax + 192]
    prefetcht0 [rax + 256]
    prefetcht0 [rax + 320]
    prefetcht0 [rax + 384]
    prefetcht0 [rax + 448]
    prefetcht0 [rax + 512]
    prefetcht0 [rax + 576]
    prefetcht0 [rax + 640]
    prefetcht0 [rax + 704]
    prefetcht0 [rax + 768]
    mov eax, dword ptr [r11]
    lea rdi, [rbp + rax]
    mov eax, dword ptr [r11 + 4]
    lea r9, [rbp + rax]
    mov eax, dword ptr [r11 + 12]
    mov rcx, [rbx + 40]
    add rcx, rax
    cmp qword ptr [rbx + 112], 0
    je .Lr345_fold_b_legacy
    jmp flock_gfni_c8_octa_b_pair2_jt_register_result
.Lr345_fold_b_legacy:
    shl rdx, 6
    add rdx, [rbx + 56]
    jmp flock_gfni_c8_octa_b_pair2_register_result

// ============================================================================
// flock_r345_octa_step_nt(RDI = &R345OctaCtx)
// Processes all 8 lanes (4 pairs) of current octa in buf[4][32], interleaving
// the next octa's A & B GFNI folds into freed slots of buf[p], and runs
// flock_r345_transpose_inplace if ctx.ab != NULL.
// SysV callee-saved GPRs preserved. Clobbers ZMM0..31, caller-saved GPRs.
// ============================================================================
.p2align 6
.globl flock_r345_octa_step_nt
.hidden flock_r345_octa_step_nt
.type flock_r345_octa_step_nt,@function
flock_r345_octa_step_nt:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    sub rsp, 8

    mov rbx, rdi
    mov r12, [rbx]
    mov r13, [rbx + 8]
    xor r14d, r14d
    mov r15, [rbx + 64]
    mov rbp, [rbx + 72]

.p2align 4
.Lr345_pair_loop:
    // --- P5 Burst 1: weight + A31 NT stream for lane l1 (2p+1) then l0 (2p) ---
    vpbroadcastq zmm14, qword ptr [rip + .Lr345_ghash_poly]
    vmovdqa64 zmm15, [rbx + 128]

    lea rcx, [r14 + r14 + 1]
    lea rdi, [r12 + 64]
    call .Lr345_lane_a_weight
    vmovdqa64 zmm24, zmm16
    vmovdqa64 zmm25, zmm17
    vmovdqa64 zmm26, zmm18
    vmovdqa64 zmm27, zmm19
    vmovdqa64 zmm28, zmm20
    vmovdqa64 zmm29, zmm21
    vmovdqa64 zmm30, zmm22
    vmovdqa64 zmm31, zmm23

    lea rcx, [r14 + r14]
    mov rdi, r12
    call .Lr345_lane_a_weight

    // --- P0 Burst 1: fold next-octa A windows (8p+0..3) into buf[p][0..8] ---
    test r15, r15
    jz .Lr345_skip_a1
    mov rsi, [rbx + 32]
    lea rax, [r15 + 2048]
    call .Lr345_pf16
    mov rdi, r15
    call flock_gfni_c8_octa_pair2_register_result
    vmovdqa64 [r12],       zmm8
    vmovdqa64 [r12 + 64],  zmm9
    vmovdqa64 [r12 + 128], zmm10
    vmovdqa64 [r12 + 192], zmm11
    lea rax, [r15 + 3072]
    cmp r14, 3
    je .Lr345_pf_a30
    call .Lr345_pf16
    jmp .Lr345_call_a1b
.Lr345_pf_a30:
    prefetcht0 [rax]
.Lr345_call_a1b:
    lea rdi, [r15 + 1024]
    call flock_gfni_c8_octa_pair2_register_result
    vmovdqa64 [r12 + 256], zmm8
    vmovdqa64 [r12 + 320], zmm9
    vmovdqa64 [r12 + 384], zmm10
    vmovdqa64 [r12 + 448], zmm11
.Lr345_skip_a1:

    // --- P5 Burst 2: B7 NT part 1 (eb[2,3]) + acc_ev[0..7] + z0/z1 ---
    mov rax, [rbx + 96]
    lea rdx, [r14 + r14]
    mov rdi, [rbx + 256 + 8*rdx]
    add rdi, rax
    mov rsi, [rbx + 264 + 8*rdx]
    add rsi, rax
    vmovdqa64 zmm0, [r12 + 1024]
    vmovdqa64 zmm1, [r12 + 1152]
    vmovdqa64 zmm2, [r12 + 1280]
    vmovdqa64 zmm3, [r12 + 1408]
    vmovdqa64 zmm4, [r12 + 1088]
    vmovdqa64 zmm5, [r12 + 1216]
    vmovdqa64 zmm6, [r12 + 1344]
    vmovdqa64 zmm7, [r12 + 1472]
    vmovntdq [rdi],      zmm2
    vmovntdq [rdi + 64], zmm3
    vmovntdq [rsi],      zmm6
    vmovntdq [rsi + 64], zmm7
    mov rcx, r13
    call .Lr345_acc8_pair2
    vpxorq zmm16, zmm16, zmm20
    vpxorq zmm17, zmm17, zmm21
    vpxorq zmm18, zmm18, zmm22
    vpxorq zmm19, zmm19, zmm23
    vpxorq zmm24, zmm24, zmm28
    vpxorq zmm25, zmm25, zmm29
    vpxorq zmm26, zmm26, zmm30
    vpxorq zmm27, zmm27, zmm31

    // --- P0 Burst 2: fold next-octa A windows (8p+4..7) into buf[p][8..16] ---
    test r15, r15
    jz .Lr345_skip_a2
    mov rsi, [rbx + 32]
    cmp r14, 3
    je .Lr345_a2_last_p
    lea rax, [r15 + 4096]
    call .Lr345_pf16
    lea rdi, [r15 + 2048]
    call flock_gfni_c8_octa_pair2_register_result
    vmovdqa64 [r12 + 512], zmm8
    vmovdqa64 [r12 + 576], zmm9
    vmovdqa64 [r12 + 640], zmm10
    vmovdqa64 [r12 + 704], zmm11
    lea rax, [r15 + 5120]
    call .Lr345_pf16
    lea rdi, [r15 + 3072]
    call flock_gfni_c8_octa_pair2_register_result
    vmovdqa64 [r12 + 768], zmm8
    vmovdqa64 [r12 + 832], zmm9
    vmovdqa64 [r12 + 896], zmm10
    vmovdqa64 [r12 + 960], zmm11
    jmp .Lr345_skip_a2
.Lr345_a2_last_p:
    lea rax, [r15 + 3136]
    call .Lr345_pf16
    lea rdi, [r15 + 2048]
    call flock_gfni_c8_octa_pair2_register_result
    vmovdqa64 [r12 + 512], zmm8
    vmovdqa64 [r12 + 576], zmm9
    vmovdqa64 [r12 + 640], zmm10
    vmovdqa64 [r12 + 704], zmm11
    lea rax, [r15 + 4160]
    call .Lr345_pf16
    lea rdi, [r15 + 3072]
    call flock_gfni_c8_octa_g0_register_result
    vmovdqa64 [r12 + 768], zmm8
    vmovdqa64 [r12 + 832], zmm9
.Lr345_skip_a2:

    // --- P5 Burst 3: B7 NT part 2 + y0/y1 + acc7[1..9] ---
    mov rax, [rbx + 96]
    lea rdx, [r14 + r14]
    mov rdi, [rbx + 256 + 8*rdx]
    add rdi, rax
    mov rsi, [rbx + 264 + 8*rdx]
    add rsi, rax
    vmovdqa64 zmm0, [r12 + 1536]
    vmovdqa64 zmm1, [r12 + 1664]
    vmovdqa64 zmm2, [r12 + 1792]
    vmovdqa64 zmm3, [r12 + 1920]
    vmovdqa64 zmm4, [r12 + 1600]
    vmovdqa64 zmm5, [r12 + 1728]
    vmovdqa64 zmm6, [r12 + 1856]
    vmovdqa64 zmm7, [r12 + 1984]

    vmovntdq [rdi + 128], zmm0
    vmovntdq [rdi + 192], zmm1
    valignq zmm8, zmm2, [r12 + 1024], 2
    valignq zmm9, zmm3, [r12 + 1152], 2
    vshufi64x2 zmm10, zmm2, zmm3, 0x99
    vmovntdq [rdi + 256], zmm8
    vmovntdq [rdi + 320], zmm9
    vmovntdq [rdi + 384], zmm10

    vmovntdq [rsi + 128], zmm4
    vmovntdq [rsi + 192], zmm5
    valignq zmm8, zmm6, [r12 + 1088], 2
    valignq zmm9, zmm7, [r12 + 1216], 2
    vshufi64x2 zmm10, zmm6, zmm7, 0x99
    vmovntdq [rsi + 256], zmm8
    vmovntdq [rsi + 320], zmm9
    vmovntdq [rsi + 384], zmm10

    vpxorq zmm0, zmm0, [r12 + 1024]
    vpxorq zmm1, zmm1, [r12 + 1152]
    vpxorq zmm2, zmm2, [r12 + 1280]
    vpxorq zmm3, zmm3, [r12 + 1408]
    vpxorq zmm4, zmm4, [r12 + 1088]
    vpxorq zmm5, zmm5, [r12 + 1216]
    vpxorq zmm6, zmm6, [r12 + 1344]
    vpxorq zmm7, zmm7, [r12 + 1472]

    // acc7[1] @ r13 + 3264 = (z0[0]*y0[0] + z1[0]*y1[0])
    r345_mul_acc2 r13, 3264, zmm16, zmm0, zmm24, zmm4, zmm8, zmm9, zmm10, zmm11
    lea rcx, [r13 + 3456]
    call .Lr345_acc8_pair2

    // --- P0 Burst 3: fold next-octa B windows (8p+0..3) into buf[p][16..24] ---
    test r15, r15
    jz .Lr345_skip_b1
    mov rsi, [rbx + 32]
    test r14, r14
    jz .Lr345_b1_second
    lea edx, [4*r14 - 1]
    call .Lr345_fold_b_pair
    vmovdqa64 [r12 + 1024], zmm8
    vmovdqa64 [r12 + 1088], zmm9
    vmovdqa64 [r12 + 1152], zmm10
    vmovdqa64 [r12 + 1216], zmm11
.Lr345_b1_second:
    lea edx, [4*r14]
    call .Lr345_fold_b_pair
    vmovdqa64 [r12 + 1280], zmm8
    vmovdqa64 [r12 + 1344], zmm9
    vmovdqa64 [r12 + 1408], zmm10
    vmovdqa64 [r12 + 1472], zmm11
.Lr345_skip_b1:

    // --- P5 Burst 4: acc7[0] + acc_od[0..7] ---
    vmovdqa64 zmm16, zmm20
    vmovdqa64 zmm17, zmm21
    vmovdqa64 zmm18, zmm22
    vmovdqa64 zmm19, zmm23
    vmovdqa64 zmm24, zmm28
    vmovdqa64 zmm25, zmm29
    vmovdqa64 zmm26, zmm30
    vmovdqa64 zmm27, zmm31
    vmovdqa64 zmm0, [r12 + 1536]
    vmovdqa64 zmm1, [r12 + 1664]
    vmovdqa64 zmm2, [r12 + 1792]
    vmovdqa64 zmm3, [r12 + 1920]
    vmovdqa64 zmm4, [r12 + 1600]
    vmovdqa64 zmm5, [r12 + 1728]
    vmovdqa64 zmm6, [r12 + 1856]
    vmovdqa64 zmm7, [r12 + 1984]

    // acc7[0] @ r13 + 3072 = (oaw0[0]*ob0[0] + oaw1[0]*ob1[0])
    r345_mul_acc2 r13, 3072, zmm16, zmm0, zmm24, zmm4, zmm8, zmm9, zmm10, zmm11
    lea rcx, [r13 + 1536]
    call .Lr345_acc8_pair2

    // --- P0 Burst 4: fold next-octa B windows (8p+4..7) into buf[p][24..32] ---
    test r15, r15
    jz .Lr345_skip_b2
    mov rsi, [rbx + 32]
    lea edx, [4*r14 + 1]
    call .Lr345_fold_b_pair
    vmovdqa64 [r12 + 1536], zmm8
    vmovdqa64 [r12 + 1600], zmm9
    vmovdqa64 [r12 + 1664], zmm10
    vmovdqa64 [r12 + 1728], zmm11
    cmp r14, 3
    je .Lr345_skip_b2
    lea edx, [4*r14 + 2]
    call .Lr345_fold_b_pair
    vmovdqa64 [r12 + 1792], zmm8
    vmovdqa64 [r12 + 1856], zmm9
    vmovdqa64 [r12 + 1920], zmm10
    vmovdqa64 [r12 + 1984], zmm11
.Lr345_skip_b2:

    add r12, 2048
    test r15, r15
    jz .Lr345_no_ab_inc
    add r15, 4096
.Lr345_no_ab_inc:
    inc r14
    cmp r14, 4
    jb .Lr345_pair_loop

    test r15, r15
    jz .Lr345_done
    mov rdi, [rbx]
    mov rsi, [rbx + 48]
    call flock_r345_transpose_inplace

.Lr345_done:
    add rsp, 8
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.size flock_r345_octa_step_nt, .-flock_r345_octa_step_nt

// ============================================================================
// Quarter-step SMT-ROB P0(GFNI) <-> P5(VPCLMULQDQ) micro-interleaved engine
// (`R345_INTERLEAVE`):
//   Splits every `a_pair2` (256 GFNI) into 4 x 64-GFNI quarters (+ 4 smoothed
//   prefetches/quarter instead of 16-line LFB-stomping bursts), interleaving
//   2 corners (16 CLMUL) of acc_ev / acc7[2..9] / acc_od after each quarter
//   (~215 uops/slice < 256 SMT ROB; P0=64 cyc, P5=58 cyc). All 26 accumulators
//   hide behind A1+A2 (3 x a_pair2 for all p=0..3), next-p lane_a_weight hides
//   behind A2#2 + B1/B2, and 75% of transpose_inplace hides behind p=3 B1/B2.
// ============================================================================

.macro r345_a_pair2_step off_d, off_m
    vpbroadcastq zmm4, [rdi + \off_d]
    vpbroadcastq zmm5, [rdi + 512 + \off_d]
    vmovdqu64 zmm6, [rsi + \off_m]
    vmovdqu64 zmm7, [rsi + 4096 + \off_m]
    vgf2p8affineqb zmm0, zmm4, zmm6, 0
    vgf2p8affineqb zmm1, zmm4, zmm7, 0
    vgf2p8affineqb zmm2, zmm5, zmm6, 0
    vgf2p8affineqb zmm3, zmm5, zmm7, 0
    vpbroadcastq zmm4, [rdi + \off_d + 8]
    vpbroadcastq zmm5, [rdi + 512 + \off_d + 8]
    vmovdqu64 zmm6, [rsi + \off_m + 64]
    vgf2p8affineqb zmm7, zmm4, zmm6, 0
    vpternlogq zmm8, zmm0, zmm7, 0x96
    vgf2p8affineqb zmm7, zmm5, zmm6, 0
    vpternlogq zmm10, zmm2, zmm7, 0x96
    vmovdqu64 zmm6, [rsi + 4096 + \off_m + 64]
    vgf2p8affineqb zmm7, zmm4, zmm6, 0
    vpternlogq zmm9, zmm1, zmm7, 0x96
    vgf2p8affineqb zmm7, zmm5, zmm6, 0
    vpternlogq zmm11, zmm3, zmm7, 0x96
.endm

// One 32-GFNI slice (2 iterations) + 2 smoothed prefetcht0s (for 5-slice 2,4,4,4,2 A-pairs).
// Advances RDI += 64, RSI += 512, R8 += 128.
// Clobbers: flags, ECX, ZMM0..7. Preserves: ZMM8..31 and all other GPRs.
.p2align 5
.Lr345_a_pair2_q2:
    prefetcht0 [r8]
    prefetcht0 [r8 + 64]
    add r8, 128
    mov ecx, 2
    jmp .Lr345_a_pair2_q4_loop

// One 64-GFNI quarter of a_pair2 + 4 smoothed prefetcht0s.
// Advances RDI += 128, RSI += 1024, R8 += 256.
// Clobbers: flags, ECX, ZMM0..7. Preserves: ZMM8..31 and all other GPRs.
.p2align 5
.Lr345_a_pair2_q4:
    prefetcht0 [r8]
    prefetcht0 [r8 + 64]
    prefetcht0 [r8 + 128]
    prefetcht0 [r8 + 192]
    add r8, 256
    mov ecx, 4
.p2align 4
.Lr345_a_pair2_q4_loop:
    r345_a_pair2_step 0, 0
    r345_a_pair2_step 16, 128
    add rdi, 32
    add rsi, 256
    dec ecx
    jnz .Lr345_a_pair2_q4_loop
    ret

// Finalize a_pair2 (ZMM8..11 -> 4x vpermi2b -> store 256 B at [r9]).
// Clobbers: ZMM0..3, ZMM8..11. Preserves: ZMM12..31 and ALL GPRs.
.p2align 4
.Lr345_a_pair2_fini:
    vmovdqa64 zmm0, [rip + .Lr345_c8_out_lo]
    vmovdqa64 zmm1, [rip + .Lr345_c8_out_hi]
    vmovdqa64 zmm2, zmm0
    vmovdqa64 zmm3, zmm1
    vpermi2b zmm0, zmm8, zmm9
    vpermi2b zmm1, zmm8, zmm9
    vpermi2b zmm2, zmm10, zmm11
    vpermi2b zmm3, zmm10, zmm11
    vmovdqa64 [r9],       zmm0
    vmovdqa64 [r9 + 64],  zmm1
    vmovdqa64 [r9 + 128], zmm2
    vmovdqa64 [r9 + 192], zmm3
    ret

// 2-corner micro-accumulators (16 CLMUL each):
//   Inputs: R10 = b_base (b0@+0,128,256,384; b1@+64,192,320,448)
//           R11 = acc_base (8 x 192 B), ZMM16..19 = a0[0..3], ZMM24..27 = a1[0..3]
//   Preserves: ALL GPRs, ZMM8..11 (a_pair2 sums), ZMM16..31.
//   p45 writes (e_b0, e_b1, e_a0, e_a1) -> ZMM12..15; p67 consumes ZMM12..15.
.p2align 4
.Lr345_acc_p01:
    vmovdqa64 zmm0, [r10 + 128]
    vmovdqa64 zmm1, [r10 + 192]
    r345_mul_acc2 r11, 0, zmm17, zmm0, zmm25, zmm1, zmm4, zmm5, zmm6, zmm7
    vpxorq zmm0, zmm0, [r10]
    vpxorq zmm1, zmm1, [r10 + 64]
    vpxorq zmm2, zmm16, zmm17
    vpxorq zmm3, zmm24, zmm25
    r345_mul_acc2 r11, 192, zmm2, zmm0, zmm3, zmm1, zmm4, zmm5, zmm6, zmm7
    ret

.p2align 4
.Lr345_acc_p23:
    vmovdqa64 zmm0, [r10 + 384]
    vmovdqa64 zmm1, [r10 + 448]
    r345_mul_acc2 r11, 384, zmm19, zmm0, zmm27, zmm1, zmm4, zmm5, zmm6, zmm7
    vpxorq zmm0, zmm0, [r10 + 256]
    vpxorq zmm1, zmm1, [r10 + 320]
    vpxorq zmm2, zmm18, zmm19
    vpxorq zmm3, zmm26, zmm27
    r345_mul_acc2 r11, 576, zmm2, zmm0, zmm3, zmm1, zmm4, zmm5, zmm6, zmm7
    ret

.p2align 4
.Lr345_acc_p45:
    vmovdqa64 zmm12, [r10 + 256]
    vmovdqa64 zmm13, [r10 + 320]
    r345_mul_acc2 r11, 768, zmm18, zmm12, zmm26, zmm13, zmm4, zmm5, zmm6, zmm7
    vpxorq zmm12, zmm12, [r10]
    vpxorq zmm13, zmm13, [r10 + 64]
    vpxorq zmm14, zmm16, zmm18
    vpxorq zmm15, zmm24, zmm26
    r345_mul_acc2 r11, 960, zmm14, zmm12, zmm15, zmm13, zmm4, zmm5, zmm6, zmm7
    ret

.p2align 4
.Lr345_acc_p67:
    vmovdqa64 zmm0, [r10 + 128]
    vmovdqa64 zmm1, [r10 + 192]
    vpxorq zmm0, zmm0, [r10 + 384]
    vpxorq zmm1, zmm1, [r10 + 448]
    vpxorq zmm2, zmm17, zmm19
    vpxorq zmm3, zmm25, zmm27
    r345_mul_acc2 r11, 1152, zmm2, zmm0, zmm3, zmm1, zmm4, zmm5, zmm6, zmm7
    vpxorq zmm0, zmm0, zmm12
    vpxorq zmm1, zmm1, zmm13
    vpxorq zmm2, zmm2, zmm14
    vpxorq zmm3, zmm3, zmm15
    r345_mul_acc2 r11, 1344, zmm2, zmm0, zmm3, zmm1, zmm4, zmm5, zmm6, zmm7
    ret

// Shared A31 NT stream + a31_pack_fast + w_eq/w_eq64 setup for lane R11 at buf base R10:
// Sets ZMM12=w_eq, ZMM13=w_eq64, ZMM14=poly, ZMM15=w_octa.
// Clobbers: flags, RAX, RCX, RDX, ZMM0..7, ZMM12..15.
// Preserves: RBX, RBP, RDI, RSI, R8, R9, R10, R11, R12..15, ZMM8..11, ZMM16..31.
.p2align 4
.Lr345_lane_nt_and_weq:
    mov rax, [rbx + 192 + 8*r11]
    add rax, [rbx + 80]
    mov rdx, [rbx + 88]
    lea rcx, [rax + rdx]
    vmovdqa64 zmm0, [r10]
    vmovdqa64 zmm1, [r10 + 128]
    vmovdqa64 zmm2, [r10 + 256]
    vmovdqa64 zmm3, [r10 + 384]
    vmovdqa64 zmm4, [r10 + 512]
    vmovdqa64 zmm5, [r10 + 640]
    vmovdqa64 zmm6, [r10 + 768]
    vmovdqa64 zmm7, [r10 + 896]
    vmovntdq [rcx],       zmm0
    vmovntdq [rcx + 64],  zmm1
    vmovntdq [rcx + 128], zmm2
    vmovntdq [rcx + 192], zmm3
    vmovntdq [rcx + 256], zmm4
    vmovntdq [rcx + 320], zmm5
    vmovntdq [rcx + 384], zmm6
    mov rcx, r11
    shl rcx, 8
    add rcx, [rbx + 16]
    mov rdx, [rbx + 104]
    cmp rdx, 3
    je .Lr345_iw_j3
    shl rdx, 6
    vmovdqa64 [rcx + rdx], zmm7
    jmp .Lr345_iw_eq
.Lr345_iw_j3:
    vmovdqa64 zmm0, [rcx]
    vmovdqa64 zmm1, [rcx + 64]
    vmovdqa64 zmm2, [rcx + 128]
    vinserti32x4 zmm3, zmm0, xmm1, 3
    vshufi64x2   zmm4, zmm1, zmm2, 0x49
    valignq      zmm5, zmm2, zmm2, 6
    valignq      zmm5, zmm7, zmm5, 6
    vmovntdq [rax + 1792], zmm3
    vmovntdq [rax + 1856], zmm4
    vmovntdq [rax + 1920], zmm5
.Lr345_iw_eq:
    vpbroadcastq zmm14, qword ptr [rip + .Lr345_ghash_poly]
    vmovdqa64 zmm15, [rbx + 128]
    mov rcx, r11
    shl rcx, 5
    add rcx, [rbx + 24]
    vbroadcasti32x4 zmm0, xmmword ptr [rcx]
    vbroadcasti32x4 zmm1, xmmword ptr [rcx + 16]
    r345_ghash_mul_split zmm12, zmm15, zmm0, zmm1, zmm14, zmm2, zmm3, zmm4, zmm5
    vpslldq zmm13, zmm12, 8
    vpclmulqdq zmm2, zmm12, zmm14, 0x01
    vpxorq zmm13, zmm13, zmm2
    ret

// Shared Mid-A helper: B7 NT all 14 stores + z = eaw^oaw + y = eb^ob -> buf[p][16..24] + acc7[1].
// Inputs: RBX = ctx, R12 = &buf[p][0], R13 = acc, R14 = p, ZMM16..31 = (eaw0,oaw0,eaw1,oaw1).
.p2align 4
.Lr345_mid_a:
    mov rax, [rbx + 96]
    lea rdx, [r14 + r14]
    mov rdi, [rbx + 256 + 8*rdx]
    add rdi, rax
    mov rsi, [rbx + 264 + 8*rdx]
    add rsi, rax
    vmovdqa64 zmm0, [r12 + 1536]
    vmovdqa64 zmm1, [r12 + 1664]
    vmovdqa64 zmm2, [r12 + 1792]
    vmovdqa64 zmm3, [r12 + 1920]
    vmovdqa64 zmm4, [r12 + 1600]
    vmovdqa64 zmm5, [r12 + 1728]
    vmovdqa64 zmm6, [r12 + 1856]
    vmovdqa64 zmm7, [r12 + 1984]

    vmovdqa64 zmm8,  [r12 + 1280]
    vmovdqa64 zmm9,  [r12 + 1408]
    vmovdqa64 zmm10, [r12 + 1344]
    vmovdqa64 zmm11, [r12 + 1472]
    vmovntdq [rdi],       zmm8
    vmovntdq [rdi + 64],  zmm9
    vmovntdq [rdi + 128], zmm0
    vmovntdq [rdi + 192], zmm1
    vmovntdq [rsi],       zmm10
    vmovntdq [rsi + 64],  zmm11
    vmovntdq [rsi + 128], zmm4
    vmovntdq [rsi + 192], zmm5

    valignq zmm12, zmm2, [r12 + 1024], 2
    valignq zmm13, zmm3, [r12 + 1152], 2
    vshufi64x2 zmm14, zmm2, zmm3, 0x99
    vmovntdq [rdi + 256], zmm12
    vmovntdq [rdi + 320], zmm13
    vmovntdq [rdi + 384], zmm14

    valignq zmm12, zmm6, [r12 + 1088], 2
    valignq zmm13, zmm7, [r12 + 1216], 2
    vshufi64x2 zmm14, zmm6, zmm7, 0x99
    vmovntdq [rsi + 256], zmm12
    vmovntdq [rsi + 320], zmm13
    vmovntdq [rsi + 384], zmm14

    vpxorq zmm16, zmm16, zmm20
    vpxorq zmm17, zmm17, zmm21
    vpxorq zmm18, zmm18, zmm22
    vpxorq zmm19, zmm19, zmm23
    vpxorq zmm24, zmm24, zmm28
    vpxorq zmm25, zmm25, zmm29
    vpxorq zmm26, zmm26, zmm30
    vpxorq zmm27, zmm27, zmm31

    vpxorq zmm0, zmm0, [r12 + 1024]
    vpxorq zmm1, zmm1, [r12 + 1152]
    vpxorq zmm2, zmm2, zmm8
    vpxorq zmm3, zmm3, zmm9
    vpxorq zmm4, zmm4, [r12 + 1088]
    vpxorq zmm5, zmm5, [r12 + 1216]
    vpxorq zmm6, zmm6, zmm10
    vpxorq zmm7, zmm7, zmm11
    vmovdqa64 [r12 + 1024], zmm0
    vmovdqa64 [r12 + 1152], zmm1
    vmovdqa64 [r12 + 1280], zmm2
    vmovdqa64 [r12 + 1408], zmm3
    vmovdqa64 [r12 + 1088], zmm4
    vmovdqa64 [r12 + 1216], zmm5
    vmovdqa64 [r12 + 1344], zmm6
    vmovdqa64 [r12 + 1472], zmm7
    r345_mul_acc2 r13, 3264, zmm16, zmm0, zmm24, zmm4, zmm8, zmm9, zmm10, zmm11
    ret

// Shared Promote helper: oaw0,oaw1 -> ZMM16..19, ZMM24..27 + acc7[0].
.p2align 4
.Lr345_promote_acc7_0:
    vmovdqa64 zmm16, zmm20
    vmovdqa64 zmm17, zmm21
    vmovdqa64 zmm18, zmm22
    vmovdqa64 zmm19, zmm23
    vmovdqa64 zmm24, zmm28
    vmovdqa64 zmm25, zmm29
    vmovdqa64 zmm26, zmm30
    vmovdqa64 zmm27, zmm31
    vmovdqa64 zmm0, [r12 + 1536]
    vmovdqa64 zmm4, [r12 + 1600]
    r345_mul_acc2 r13, 3072, zmm16, zmm0, zmm24, zmm4, zmm8, zmm9, zmm10, zmm11
    ret

// ============================================================================
// Full A + B zero-stall SMT-ROB P0(GFNI) <-> P5(CLMUL/SHUF) engine
// (`R345_B_INTERLEAVE`):
//   1. Eliminates the +104 cyc p=0 entry stall by hiding initial lane_w1/lane_w0
//      inside p=0 A1#1 (with deferred A1#1 output in ZMM16..19) and p=0 A1#2.
//   2. Uses 5-slice (48+48+48+48+64 GFNI) A-pair interleaving so every A-pair
//      ends with a clean 64-GFNI tail, eliminating fini+acc_p67+Mid-A/Promote
//      P5 collisions (+188 cyc saved across 4 pairs).
//   3. Hides 100% of all 8 lane_a_weight calls + p=0 acc_od + 15/16 transpose
//      groups inside A1/A2 and B1/B2 (via flock_gfni_c8_octa_b_pair2_jt_hook),
//      leaving only 1 transpose group (16 shuffles) at octa exit.
//   4. Smooths all 14 x 13-line B prefetches (4+4+5) and p=3's 16-line A
//      prefetch (4+4+4+4) to eliminate every >5-line LFB burst.
// ============================================================================

// Compact local macros (zero codegen change) to keep source tar lean:
.macro r345_wmul dst, off
    vmovdqa64 zmm0, [r10 + \off]
    r345_ghash_mul_split \dst, zmm0, zmm12, zmm13, zmm14, zmm2, zmm3, zmm4, zmm5
.endm

.macro r345_store_z8_11 off
    vmovdqa64 [r12 + \off],       zmm8
    vmovdqa64 [r12 + \off + 64],  zmm9
    vmovdqa64 [r12 + \off + 128], zmm10
    vmovdqa64 [r12 + \off + 192], zmm11
.endm

.macro r345v2_call_a src_off, pf_off, dst_off, b_off, acc_off, fn
    lea rdi, [r15 + \src_off]
    mov rsi, [rbx + 32]
    lea r8,  [r15 + \pf_off]
    lea r9,  [r12 + \dst_off]
    lea r10, [r12 + \b_off]
    lea r11, [r13 + \acc_off]
    call \fn
.endm

.macro r345v2_call_b pi, hook, dst_off
    mov edx, \pi
    lea rax, [rip + \hook]
    call .Lr345v2_fold_b_pair_hook
    r345_store_z8_11 \dst_off
.endm

.macro r345v2_call_b_null pi, dst_off
    mov edx, \pi
    xor eax, eax
    call .Lr345v2_fold_b_pair_hook
    r345_store_z8_11 \dst_off
.endm

.macro r345v2_pf4 off
    prefetcht0 [r15 + \off]
    prefetcht0 [r15 + \off + 64]
    prefetcht0 [r15 + \off + 128]
    prefetcht0 [r15 + \off + 192]
.endm

// 5-slice (32+64+64+64+32 GFNI) a_pair2 <-> 8-corner paired accumulator (64 CLMUL):
//   64-GFNI spacing between every 16-CLMUL pair keeps each 256-uop SMT ROB window
//   to <= 1 acc pair (0 P5 pile-up) and 32-GFNI tails prevent Mid-A/Promote collision.
.p2align 5
.Lr345v2_a_pair2_with_acc8:
    vpxord zmm8, zmm8, zmm8
    vpxord zmm9, zmm9, zmm9
    vpxord zmm10, zmm10, zmm10
    vpxord zmm11, zmm11, zmm11
    call .Lr345_a_pair2_q2
    call .Lr345_acc_p01
    call .Lr345_a_pair2_q4
    call .Lr345_acc_p23
    call .Lr345_a_pair2_q4
    call .Lr345_acc_p45
    call .Lr345_a_pair2_q4
    call .Lr345_acc_p67
    call .Lr345_a_pair2_q2
    jmp .Lr345_a_pair2_fini

// 5-slice (32+64+64+64+32 GFNI) a_pair2 <-> single-lane A31 NT + weight -> ZMM24..31:
//   If R9 != 0: stores finalized a_pair2 to [R9 + 0..192].
//   If R9 == 0: returns finalized a_pair2 in ZMM16..19 (deferred for p=0 A1#1).
.p2align 5
.Lr345v2_a_pair2_with_lane_w1:
    vpxord zmm8, zmm8, zmm8
    vpxord zmm9, zmm9, zmm9
    vpxord zmm10, zmm10, zmm10
    vpxord zmm11, zmm11, zmm11
    call .Lr345_a_pair2_q2
    call .Lr345_lane_nt_and_weq
    call .Lr345_a_pair2_q4
    r345_wmul zmm24, 0
    r345_wmul zmm25, 128
    r345_wmul zmm26, 256
    call .Lr345_a_pair2_q4
    r345_wmul zmm27, 384
    r345_wmul zmm28, 512
    r345_wmul zmm29, 640
    call .Lr345_a_pair2_q4
    r345_wmul zmm30, 768
    r345_wmul zmm31, 896
    call .Lr345_a_pair2_q2
    test r9, r9
    jnz .Lr345_a_pair2_fini
    vmovdqa64 zmm16, [rip + .Lr345_c8_out_lo]
    vmovdqa64 zmm17, [rip + .Lr345_c8_out_hi]
    vmovdqa64 zmm18, zmm16
    vmovdqa64 zmm19, zmm17
    vpermi2b zmm16, zmm8, zmm9
    vpermi2b zmm17, zmm8, zmm9
    vpermi2b zmm18, zmm10, zmm11
    vpermi2b zmm19, zmm10, zmm11
    ret

// 5-slice (32+64+64+64+32 GFNI) p=0 A1#2 <-> lane 0 NT + weight -> ZMM16..23; flushes deferred A1#1.
.p2align 5
.Lr345v2_p0_a12_with_lane_w0:
    vpxord zmm8, zmm8, zmm8
    vpxord zmm9, zmm9, zmm9
    vpxord zmm10, zmm10, zmm10
    vpxord zmm11, zmm11, zmm11
    call .Lr345_a_pair2_q2
    call .Lr345_lane_nt_and_weq
    call .Lr345_a_pair2_q4
    r345_wmul zmm20, 0
    r345_wmul zmm21, 128
    vmovdqa64 [r10],       zmm16
    vmovdqa64 [r10 + 64],  zmm17
    vmovdqa64 [r10 + 128], zmm18
    vmovdqa64 [r10 + 192], zmm19
    vmovdqa64 zmm16, zmm20
    vmovdqa64 zmm17, zmm21
    r345_wmul zmm18, 256
    call .Lr345_a_pair2_q4
    r345_wmul zmm19, 384
    r345_wmul zmm20, 512
    r345_wmul zmm21, 640
    call .Lr345_a_pair2_q4
    r345_wmul zmm22, 768
    r345_wmul zmm23, 896
    call .Lr345_a_pair2_q2
    jmp .Lr345_a_pair2_fini

// 5-slice (32+64+64+64+32 GFNI) p=1 A1#1 <-> lane 3 oaw1[0..3] + full lane 2 -> ZMM16..23.
.p2align 5
.Lr345v2_p1_a11_w1p2_and_w0:
    vpxord zmm8, zmm8, zmm8
    vpxord zmm9, zmm9, zmm9
    vpxord zmm10, zmm10, zmm10
    vpxord zmm11, zmm11, zmm11
    call .Lr345_a_pair2_q2
    r345_wmul zmm28, 576
    r345_wmul zmm29, 704
    r345_wmul zmm30, 832
    r345_wmul zmm31, 960
    call .Lr345_a_pair2_q4
    call .Lr345_lane_nt_and_weq
    r345_wmul zmm16, 0
    r345_wmul zmm17, 128
    call .Lr345_a_pair2_q4
    r345_wmul zmm18, 256
    r345_wmul zmm19, 384
    r345_wmul zmm20, 512
    call .Lr345_a_pair2_q4
    r345_wmul zmm21, 640
    r345_wmul zmm22, 768
    r345_wmul zmm23, 896
    call .Lr345_a_pair2_q2
    jmp .Lr345_a_pair2_fini

// Register-safe in-place transpose of ECX direct-octet groups starting at RAX:
// Uses ONLY ZMM0..7, ZMM20..23, ZMM28..31; preserves ZMM8..19, ZMM24..27 & all GPRs except RAX, ECX.
.p2align 4
.Lr345_tr_safe:
    vmovdqa64 zmm0,  [rax]
    vmovdqa64 zmm1,  [rax + 2048]
    vmovdqa64 zmm2,  [rax + 4096]
    vmovdqa64 zmm3,  [rax + 6144]
    vmovdqa64 zmm20, [rax + 64]
    vmovdqa64 zmm21, [rax + 2112]
    vmovdqa64 zmm22, [rax + 4160]
    vmovdqa64 zmm23, [rax + 6208]

    vshufi64x2 zmm4,  zmm0, zmm1, 0x44
    vshufi64x2 zmm5,  zmm0, zmm1, 0xEE
    vshufi64x2 zmm6,  zmm2, zmm3, 0x44
    vshufi64x2 zmm7,  zmm2, zmm3, 0xEE
    vshufi64x2 zmm0,  zmm4, zmm6, 0x88
    vshufi64x2 zmm1,  zmm4, zmm6, 0xDD
    vshufi64x2 zmm2,  zmm5, zmm7, 0x88
    vshufi64x2 zmm3,  zmm5, zmm7, 0xDD
    vmovdqa64 [rax],        zmm0
    vmovdqa64 [rax + 64],   zmm1
    vmovdqa64 [rax + 2048], zmm2
    vmovdqa64 [rax + 2112], zmm3

    vshufi64x2 zmm4,  zmm20, zmm21, 0x44
    vshufi64x2 zmm5,  zmm20, zmm21, 0xEE
    vshufi64x2 zmm6,  zmm22, zmm23, 0x44
    vshufi64x2 zmm7,  zmm22, zmm23, 0xEE
    vshufi64x2 zmm0,  zmm4,  zmm6,  0x88
    vshufi64x2 zmm1,  zmm4,  zmm6,  0xDD
    vshufi64x2 zmm2,  zmm5,  zmm7,  0x88
    vshufi64x2 zmm3,  zmm5,  zmm7,  0xDD
    vmovdqa64 [rax + 4096], zmm0
    vmovdqa64 [rax + 4160], zmm1
    vmovdqa64 [rax + 6144], zmm2
    vmovdqa64 [rax + 6208], zmm3

    add rax, 128
    dec ecx
    jnz .Lr345_tr_safe
    ret

// Midpoint hooks for B1/B2 (all preserve RBX, RBP, RDI, RSI, R8, R9, R12..15, ZMM8..11):
.p2align 4
.Lr345v2_hook_acc_od_03:
    lea r10, [r12 + 1536]
    lea r11, [r13 + 1536]
    call .Lr345_acc_p01
    jmp .Lr345_acc_p23

.p2align 4
.Lr345v2_hook_acc_od_47:
    lea r10, [r12 + 1536]
    lea r11, [r13 + 1536]
    call .Lr345_acc_p45
    jmp .Lr345_acc_p67

.p2align 4
.Lr345v2_hook_lane_w1_p1:
    lea r10, [r12 + 2112]
    lea r11, [r14 + r14 + 3]
    call .Lr345_lane_nt_and_weq
    r345_wmul zmm24, 0
    r345_wmul zmm25, 128
    r345_wmul zmm26, 256
    r345_wmul zmm27, 384
    ret

.p2align 4
.Lr345v2_hook_lane_w1_p2:
    lea r10, [r12 + 2112]
    r345_wmul zmm28, 512
    r345_wmul zmm29, 640
    r345_wmul zmm30, 768
    r345_wmul zmm31, 896
    ret

.p2align 4
.Lr345v2_hook_lane_w0_p1:
    lea r10, [r12 + 2048]
    lea r11, [r14 + r14 + 2]
    call .Lr345_lane_nt_and_weq
    r345_wmul zmm16, 0
    r345_wmul zmm17, 128
    r345_wmul zmm18, 256
    r345_wmul zmm19, 384
    ret

.p2align 4
.Lr345v2_hook_lane_w0_p2:
    lea r10, [r12 + 2048]
    r345_wmul zmm20, 512
    r345_wmul zmm21, 640
    r345_wmul zmm22, 768
    r345_wmul zmm23, 896
    ret

.p2align 4
.Lr345v2_hook_p3_b11:
    mov rax, [rbx]
    add rax, 128
    mov ecx, 3
    jmp .Lr345_tr_safe

.p2align 4
.Lr345v2_hook_p3_b21:
    mov rax, [rbx]
    add rax, 768
    mov ecx, 3
    jmp .Lr345_tr_safe

.p2align 4
.Lr345v2_hook_p3_b12:
    mov rax, [rbx]
    add rax, 1152
    mov ecx, 1
    call .Lr345_tr_safe
    mov rax, [rbx]
    add rax, 1792
    mov ecx, 2
    jmp .Lr345_tr_safe

// Fold B pair pi (EDX in 0..13) with smoothed 4+4+5 prefetch and midpoint hook RAX.
.p2align 4
.Lr345v2_fold_b_pair_hook:
    mov r8, rax
    mov eax, edx
    shl eax, 4
    lea r10, [rip + .Lr345_b_pair_meta]
    add r10, rax
    mov eax, dword ptr [r10 + 8]
    lea r11, [rbp + rax]
    mov eax, dword ptr [r10]
    lea rdi, [rbp + rax]
    mov eax, dword ptr [r10 + 4]
    lea r9, [rbp + rax]
    mov eax, dword ptr [r10 + 12]
    mov rcx, [rbx + 40]
    add rcx, rax
    mov rsi, [rbx + 32]
    mov rax, r8
    jmp flock_gfni_c8_octa_b_pair2_jt_hook

// ============================================================================
// flock_r345_octa_step_nt_interleaved_v2(RDI = *const R345OctaCtx)
// Identical semantics to flock_r345_octa_step_nt; falls back to
// flock_r345_octa_step_nt on last octa (ab == 0) and to
// flock_r345_octa_step_nt_interleaved when use_jt == 0.
// ============================================================================
.p2align 6
.globl flock_r345_octa_step_nt_interleaved_v2
.hidden flock_r345_octa_step_nt_interleaved_v2
.type flock_r345_octa_step_nt_interleaved_v2,@function
flock_r345_octa_step_nt_interleaved_v2:
    cmp qword ptr [rdi + 64], 0
    je flock_r345_octa_step_nt
    cmp qword ptr [rdi + 112], 0
    je flock_r345_octa_step_nt

    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    sub rsp, 8

    mov rbx, rdi
    mov r12, [rbx]
    mov r13, [rbx + 8]
    xor r14d, r14d
    mov r15, [rbx + 64]
    mov rbp, [rbx + 72]

    // ==================== p = 0 ====================
    mov rdi, r15
    mov rsi, [rbx + 32]
    lea r8,  [r15 + 2048]
    xor r9d, r9d
    lea r10, [r12 + 64]
    mov r11d, 1
    call .Lr345v2_a_pair2_with_lane_w1

    lea rdi, [r15 + 1024]
    mov rsi, [rbx + 32]
    lea r8,  [r15 + 3072]
    lea r9,  [r12 + 256]
    mov r10, r12
    xor r11d, r11d
    call .Lr345v2_p0_a12_with_lane_w0

    r345v2_call_a 2048, 4096, 512, 1024, 0, .Lr345v2_a_pair2_with_acc8
    call .Lr345_mid_a
    r345v2_call_a 3072, 5120, 768, 1024, 3456, .Lr345v2_a_pair2_with_acc8
    call .Lr345_promote_acc7_0

    r345v2_call_b 0, .Lr345v2_hook_acc_od_03, 1280
    r345v2_call_b 1, .Lr345v2_hook_acc_od_47, 1536
    r345v2_call_b 2, .Lr345v2_hook_lane_w1_p1, 1792

    // ==================== p = 1 ====================
    add r12, 2048
    add r15, 4096
    mov r14d, 1

    mov rdi, r15
    mov rsi, [rbx + 32]
    lea r8,  [r15 + 2048]
    mov r9,  r12
    mov r10, r12
    mov r11d, 2
    call .Lr345v2_p1_a11_w1p2_and_w0

    r345v2_call_a 1024, 3072, 256, 1024, 0, .Lr345v2_a_pair2_with_acc8
    call .Lr345_mid_a
    r345v2_call_a 2048, 4096, 512, 1024, 3456, .Lr345v2_a_pair2_with_acc8
    call .Lr345_promote_acc7_0
    r345v2_call_a 3072, 5120, 768, 1536, 1536, .Lr345v2_a_pair2_with_acc8

    r345v2_call_b 3, .Lr345v2_hook_lane_w1_p1, 1024
    r345v2_call_b 4, .Lr345v2_hook_lane_w1_p2, 1280
    r345v2_call_b 5, .Lr345v2_hook_lane_w0_p1, 1536
    r345v2_call_b 6, .Lr345v2_hook_lane_w0_p2, 1792

    // ==================== p = 2 ====================
    add r12, 2048
    add r15, 4096
    mov r14d, 2

    r345v2_call_a 0, 2048, 0, 1024, 0, .Lr345v2_a_pair2_with_acc8
    call .Lr345_mid_a
    r345v2_call_a 1024, 3072, 256, 1024, 3456, .Lr345v2_a_pair2_with_acc8
    call .Lr345_promote_acc7_0
    r345v2_call_a 2048, 4096, 512, 1536, 1536, .Lr345v2_a_pair2_with_acc8

    lea rdi, [r15 + 3072]
    mov rsi, [rbx + 32]
    lea r8,  [r15 + 5120]
    lea r9,  [r12 + 768]
    lea r10, [r12 + 2112]
    mov r11d, 7
    call .Lr345v2_a_pair2_with_lane_w1

    r345v2_call_b 7, .Lr345v2_hook_lane_w0_p1, 1024
    r345v2_call_b 8, .Lr345v2_hook_lane_w0_p2, 1280
    r345v2_call_b_null 9, 1536
    r345v2_call_b_null 10, 1792

    // ==================== p = 3 ====================
    add r12, 2048
    add r15, 4096
    mov r14d, 3

    r345v2_call_a 0, 2048, 0, 1024, 0, .Lr345v2_a_pair2_with_acc8
    call .Lr345_mid_a
    r345v2_call_a 1024, 3072, 256, 1024, 3456, .Lr345v2_a_pair2_with_acc8
    call .Lr345_promote_acc7_0
    r345v2_call_a 2048, 3136, 512, 1536, 1536, .Lr345v2_a_pair2_with_acc8

    // A2#2 (g0, 16 GFNI) + zero A[31] + restore B[30,31] + 4 A-PF + tr1(A 0)
    r345v2_pf4 4160
    lea rdi, [r15 + 3072]
    mov rsi, [rbx + 32]
    call flock_gfni_c8_octa_g0_register_result
    vmovdqa64 [r12 + 768], zmm8
    vmovdqa64 [r12 + 832], zmm9
    vpxord zmm0, zmm0, zmm0
    vmovdqa64 [r12 + 896], zmm0
    vmovdqa64 [r12 + 960], zmm0
    mov rax, [rbx]
    mov rsi, [rbx + 48]
    vbroadcasti32x4 zmm3, xmmword ptr [rsi + 32]
    vmovdqa64 [rax + 7936], zmm3
    vmovdqa64 [rax + 8000], zmm3
    vbroadcasti32x4 zmm4, xmmword ptr [rsi + 48]
    vmovdqa64 [rax + 8064], zmm4
    vmovdqa64 [rax + 8128], zmm4
    mov ecx, 1
    call .Lr345_tr_safe

    // B1#1 (pi=11) <-> tr3(A 1..3), restore B[0,1] + 4 A-PF + tr2(A 4..5)
    r345v2_call_b 11, .Lr345v2_hook_p3_b11, 1024
    r345v2_pf4 4416
    mov rax, [rbx]
    mov rsi, [rbx + 48]
    vbroadcasti32x4 zmm1, xmmword ptr [rsi]
    vmovdqa64 [rax + 1024], zmm1
    vmovdqa64 [rax + 1088], zmm1
    vbroadcasti32x4 zmm2, xmmword ptr [rsi + 16]
    vmovdqa64 [rax + 1152], zmm2
    vmovdqa64 [rax + 1216], zmm2
    add rax, 512
    mov ecx, 2
    call .Lr345_tr_safe

    // B2#1 (pi=13, prefetched by pi=11) <-> tr3(A 6..7, eb 8) + 4 A-PF + tr2(ob 12..13)
    r345v2_call_b 13, .Lr345v2_hook_p3_b21, 1536
    r345v2_pf4 4672
    mov rax, [rbx]
    add rax, 1536
    mov ecx, 2
    call .Lr345_tr_safe

    // B1#2 (pi=12, prefetched by pi=10) <-> tr3(eb 9, ob 14..15) + 4 A-PF + final tr2(eb 10..11)
    r345v2_call_b 12, .Lr345v2_hook_p3_b12, 1280
    r345v2_pf4 4928
    mov rax, [rbx]
    add rax, 1280
    mov ecx, 2
    call .Lr345_tr_safe

    add rsp, 8
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.size flock_r345_octa_step_nt_interleaved_v2, .-flock_r345_octa_step_nt_interleaved_v2

// ============================================================================
// Slice R345v4 (`flock_r345_octa_loop_v4`): Sub-RS48 1-corner A-interleaving
// + split mid_a + 3-hook B-interleaving + in-ASM octa loop deferring final
// tr_safe(eb 10..11) into next octa's p=0 A1#1 (zero P0-idle octa boundary).
// Inputs: RDI = &mut R345OctaCtx, RSI = wt_ptr, RDX = n_interleaved_octas (>0).
// ============================================================================
.p2align 5
.Lr345_a_pair2_q1:
    prefetcht0 [r8]
    add r8, 64
    r345_a_pair2_step 0, 0
    r345_a_pair2_step 16, 128
    add rdi, 32
    add rsi, 256
    ret

// Slice R345v4: 1-corner A-slices, 1-wmul/slice lane_w, 3-hook B-pairs, in-ASM loop.
.p2align 4
.Lv4_c0:
    vmovdqa64 zmm0,[r10+128]; vmovdqa64 zmm1,[r10+192]
    r345_mul_acc2 r11,0,zmm17,zmm0,zmm25,zmm1,zmm4,zmm5,zmm6,zmm7; ret
.p2align 4
.Lv4_c1:
    vmovdqa64 zmm0,[r10]; vmovdqa64 zmm1,[r10+64]; vpxorq zmm0,zmm0,[r10+128]; vpxorq zmm1,zmm1,[r10+192]
    vpxorq zmm2,zmm16,zmm17; vpxorq zmm3,zmm24,zmm25
    r345_mul_acc2 r11,192,zmm2,zmm0,zmm3,zmm1,zmm4,zmm5,zmm6,zmm7; ret
.p2align 4
.Lv4_c2:
    vmovdqa64 zmm0,[r10+384]; vmovdqa64 zmm1,[r10+448]
    r345_mul_acc2 r11,384,zmm19,zmm0,zmm27,zmm1,zmm4,zmm5,zmm6,zmm7; ret
.p2align 4
.Lv4_c3:
    vmovdqa64 zmm0,[r10+256]; vmovdqa64 zmm1,[r10+320]; vpxorq zmm0,zmm0,[r10+384]; vpxorq zmm1,zmm1,[r10+448]
    vpxorq zmm2,zmm18,zmm19; vpxorq zmm3,zmm26,zmm27
    r345_mul_acc2 r11,576,zmm2,zmm0,zmm3,zmm1,zmm4,zmm5,zmm6,zmm7; ret
.p2align 4
.Lv4_c4:
    vmovdqa64 zmm12,[r10+256]; vmovdqa64 zmm13,[r10+320]
    r345_mul_acc2 r11,768,zmm18,zmm12,zmm26,zmm13,zmm4,zmm5,zmm6,zmm7
    vpxorq zmm12,zmm12,[r10]; vpxorq zmm13,zmm13,[r10+64]; vpxorq zmm14,zmm16,zmm18; vpxorq zmm15,zmm24,zmm26; ret
.p2align 4
.Lv4_c5:
    r345_mul_acc2 r11,960,zmm14,zmm12,zmm15,zmm13,zmm4,zmm5,zmm6,zmm7; ret
.p2align 4
.Lv4_c6:
    vmovdqa64 zmm0,[r10+128]; vmovdqa64 zmm1,[r10+192]; vpxorq zmm0,zmm0,[r10+384]; vpxorq zmm1,zmm1,[r10+448]
    vpxorq zmm2,zmm17,zmm19; vpxorq zmm3,zmm25,zmm27
    r345_mul_acc2 r11,1152,zmm2,zmm0,zmm3,zmm1,zmm4,zmm5,zmm6,zmm7; ret
.p2align 4
.Lv4_c7:
    vmovdqa64 zmm0,[r10+128]; vpternlogq zmm0,zmm12,[r10+384],0x96
    vmovdqa64 zmm1,[r10+192]; vpternlogq zmm1,zmm13,[r10+448],0x96
    vmovdqa64 zmm2,zmm14; vpternlogq zmm2,zmm17,zmm19,0x96
    vmovdqa64 zmm3,zmm15; vpternlogq zmm3,zmm25,zmm27,0x96
    r345_mul_acc2 r11,1344,zmm2,zmm0,zmm3,zmm1,zmm4,zmm5,zmm6,zmm7; ret

.macro v4_mid_nt lbl, po, bo
.p2align 4
\lbl:
    lea rdx,[r14+r14]; mov rax,[rbx+\po+8*rdx]; add rax,[rbx+96]
    vmovdqa64 zmm0,[r12+\bo+512]; vmovdqa64 zmm1,[r12+\bo+640]; vmovdqa64 zmm2,[r12+\bo+768]; vmovdqa64 zmm3,[r12+\bo+896]
    vmovdqa64 zmm4,[r12+\bo+256]; vmovdqa64 zmm5,[r12+\bo+384]
    vmovntdq [rax],zmm4; vmovntdq [rax+64],zmm5; vmovntdq [rax+128],zmm0; vmovntdq [rax+192],zmm1
    valignq zmm6,zmm2,[r12+\bo],2; valignq zmm7,zmm3,[r12+\bo+128],2; vshufi64x2 zmm0,zmm2,zmm3,0x99
    vmovntdq [rax+256],zmm6; vmovntdq [rax+320],zmm7; vmovntdq [rax+384],zmm0; ret
.endm
v4_mid_nt .Lv4_nt0, 256, 1024
v4_mid_nt .Lv4_nt1, 264, 1088
.p2align 4
.Lv4_zy0:
    vpxorq zmm16,zmm16,zmm20; vpxorq zmm17,zmm17,zmm21; vpxorq zmm18,zmm18,zmm22; vpxorq zmm19,zmm19,zmm23
    vpxorq zmm24,zmm24,zmm28; vpxorq zmm25,zmm25,zmm29; vpxorq zmm26,zmm26,zmm30; vpxorq zmm27,zmm27,zmm31
    vmovdqa64 zmm0,[r12+1536]; vpxorq zmm0,zmm0,[r12+1024]; vmovdqa64 [r12+1024],zmm0
    vmovdqa64 zmm1,[r12+1664]; vpxorq zmm1,zmm1,[r12+1152]; vmovdqa64 [r12+1152],zmm1
    vmovdqa64 zmm2,[r12+1792]; vpxorq zmm2,zmm2,[r12+1280]; vmovdqa64 [r12+1280],zmm2
    vmovdqa64 zmm3,[r12+1920]; vpxorq zmm3,zmm3,[r12+1408]; vmovdqa64 [r12+1408],zmm3; ret
.p2align 4
.Lv4_y1:
    vmovdqa64 zmm4,[r12+1600]; vpxorq zmm4,zmm4,[r12+1088]; vmovdqa64 [r12+1088],zmm4
    vmovdqa64 zmm5,[r12+1728]; vpxorq zmm5,zmm5,[r12+1216]; vmovdqa64 [r12+1216],zmm5
    vmovdqa64 zmm6,[r12+1856]; vpxorq zmm6,zmm6,[r12+1344]; vmovdqa64 [r12+1344],zmm6
    vmovdqa64 zmm7,[r12+1984]; vpxorq zmm7,zmm7,[r12+1472]; vmovdqa64 [r12+1472],zmm7
    vmovdqa64 zmm0,[r12+1024]; r345_mul_acc2 r13,3264,zmm16,zmm0,zmm24,zmm4,zmm1,zmm2,zmm3,zmm5; ret

.macro v4_z8
    vpxord zmm8,zmm8,zmm8; vpxord zmm9,zmm9,zmm9; vpxord zmm10,zmm10,zmm10; vpxord zmm11,zmm11,zmm11
.endm
.macro v4_q1c fn
    call .Lr345_a_pair2_q1; call \fn
.endm
.macro v4_q2c fn
    call .Lr345_a_pair2_q2; call \fn
.endm
.macro v4_q1w r, o
    call .Lr345_a_pair2_q1; r345_wmul \r, \o
.endm
.macro v4_q2w r, o
    call .Lr345_a_pair2_q2; r345_wmul \r, \o
.endm

.p2align 5
.Lv4_acc8:
    v4_z8; v4_q1c .Lv4_c0; v4_q2c .Lv4_c1; v4_q2c .Lv4_c2; v4_q2c .Lv4_c3
    v4_q2c .Lv4_c4; v4_q2c .Lv4_c5; v4_q2c .Lv4_c6; v4_q2c .Lv4_c7
    call .Lr345_a_pair2_q1; jmp .Lr345_a_pair2_fini
.p2align 5
.Lv4_acc_ev:
    v4_z8; v4_q1c .Lv4_c0; v4_q2c .Lv4_c1; v4_q1c .Lv4_nt0; v4_q1c .Lv4_c2; v4_q2c .Lv4_c3
    v4_q2c .Lv4_c4; v4_q1c .Lv4_nt1; v4_q1c .Lv4_c5; v4_q2c .Lv4_c6; v4_q2c .Lv4_c7
    call .Lr345_a_pair2_q1; call .Lr345_a_pair2_fini; jmp .Lv4_zy0
.p2align 5
.Lv4_acc7:
    v4_z8; v4_q1c .Lv4_y1; v4_q1c .Lv4_c0; v4_q1c .Lv4_c1; v4_q2c .Lv4_c2; v4_q2c .Lv4_c3
    v4_q2c .Lv4_c4; v4_q2c .Lv4_c5; v4_q2c .Lv4_c6; v4_q2c .Lv4_c7
    call .Lr345_a_pair2_q1; call .Lr345_a_pair2_fini; jmp .Lr345_promote_acc7_0
.p2align 5
.Lv4_p0a1:
    v4_z8; call .Lr345_a_pair2_q1
    cmp qword ptr [rsp+24],0; jz .Lv4_nt0s; lea rax,[r12+1280]; mov ecx,1; call .Lr345_tr_safe
.Lv4_nt0s:
    call .Lr345_a_pair2_q2
    cmp qword ptr [rsp+24],0; jz .Lv4_nt1s; lea rax,[r12+1408]; mov ecx,1; call .Lr345_tr_safe
.Lv4_nt1s:
    v4_q2c .Lr345_lane_nt_and_weq
    v4_q1w zmm24,0; v4_q1w zmm25,128; v4_q1w zmm26,256; v4_q1w zmm27,384
    v4_q2w zmm28,512; v4_q2w zmm29,640; v4_q2w zmm30,768; v4_q1w zmm31,896
    vmovdqa64 zmm16,[rip + .Lr345_c8_out_lo]; vmovdqa64 zmm17,[rip + .Lr345_c8_out_hi]
    vmovdqa64 zmm18,zmm16; vmovdqa64 zmm19,zmm17
    vpermi2b zmm16,zmm8,zmm9; vpermi2b zmm17,zmm8,zmm9; vpermi2b zmm18,zmm10,zmm11; vpermi2b zmm19,zmm10,zmm11; ret
.p2align 5
.Lv4_p0a2:
    v4_z8; call .Lr345_a_pair2_q1
    cmp qword ptr [rsp+24],0; jz .Lv4_nt2s; lea rax,[r12+1792]; mov ecx,1; call .Lr345_tr_safe
.Lv4_nt2s:
    call .Lr345_a_pair2_q2
    cmp qword ptr [rsp+24],0; jz .Lv4_nt3s; lea rax,[r12+1920]; mov ecx,1; call .Lr345_tr_safe
.Lv4_nt3s:
    v4_q2c .Lr345_lane_nt_and_weq; v4_q1w zmm20,0; v4_q1w zmm21,128
    vmovdqa64 [r10],zmm16; vmovdqa64 [r10+64],zmm17; vmovdqa64 [r10+128],zmm18; vmovdqa64 [r10+192],zmm19
    vmovdqa64 zmm16,zmm20; vmovdqa64 zmm17,zmm21
    v4_q1w zmm18,256; v4_q1w zmm19,384; v4_q2w zmm20,512; v4_q2w zmm21,640; v4_q2w zmm22,768; v4_q1w zmm23,896
    jmp .Lr345_a_pair2_fini
.p2align 5
.Lv4_p1a1:
    v4_z8; v4_q1w zmm29,704; v4_q1w zmm30,832; v4_q1w zmm31,960; v4_q1c .Lr345_lane_nt_and_weq
    v4_q1w zmm16,0; v4_q1w zmm17,128; v4_q1w zmm18,256; v4_q1w zmm19,384
    v4_q2w zmm20,512; v4_q2w zmm21,640; v4_q2w zmm22,768; v4_q2w zmm23,896; jmp .Lr345_a_pair2_fini
.p2align 5
.Lv4_lw1:
    v4_z8; v4_q1c .Lr345_lane_nt_and_weq
    v4_q2w zmm24,0; v4_q2w zmm25,128; v4_q2w zmm26,256; v4_q2w zmm27,384
    v4_q2w zmm28,512; v4_q2w zmm29,640; v4_q2w zmm30,768; v4_q1w zmm31,896; jmp .Lr345_a_pair2_fini

.p2align 4
.Lv4_o01: lea r10,[r12+1536]; lea r11,[r13+1536]; call .Lv4_c0; jmp .Lv4_c1
.p2align 4
.Lv4_o2:  lea r10,[r12+1536]; lea r11,[r13+1536]; jmp .Lv4_c2
.p2align 4
.Lv4_o3:  lea r10,[r12+1536]; lea r11,[r13+1536]; jmp .Lv4_c3
.p2align 4
.Lv4_o45: lea r10,[r12+1536]; lea r11,[r13+1536]; call .Lv4_c4; jmp .Lv4_c5
.p2align 4
.Lv4_o6:  lea r10,[r12+1536]; lea r11,[r13+1536]; jmp .Lv4_c6
.p2align 4
.Lv4_o7:  lea r10,[r12+1536]; lea r11,[r13+1536]; jmp .Lv4_c7
.p2align 4
.Lv4_w1i: lea r10,[r12+2112]; lea r11,[r14+r14+3]; jmp .Lr345_lane_nt_and_weq
.p2align 4
.Lv4_w1a: lea r10,[r12+2112]; r345_wmul zmm24,0; r345_wmul zmm25,128; r345_wmul zmm26,256; ret
.p2align 4
.Lv4_w1b: lea r10,[r12+2112]; r345_wmul zmm27,384; r345_wmul zmm28,512; ret
.p2align 4
.Lv4_w0i: lea r10,[r12+2048]; lea r11,[r14+r14+2]; jmp .Lr345_lane_nt_and_weq
.macro v4_w2 lbl, bo, r0, o0, r1, o1
.p2align 4
\lbl:
    lea r10,[r12+\bo]; r345_wmul \r0,\o0; r345_wmul \r1,\o1; ret
.endm
.macro v4_w1 lbl, bo, r0, o0
.p2align 4
\lbl:
    lea r10,[r12+\bo]; r345_wmul \r0,\o0; ret
.endm
v4_w2 .Lv4_w10,2112,zmm24,0,zmm25,128; v4_w2 .Lv4_w12,2112,zmm26,256,zmm27,384; v4_w2 .Lv4_w14,2112,zmm28,512,zmm29,640
v4_w1 .Lv4_w16,2112,zmm30,768; v4_w1 .Lv4_w17,2112,zmm31,896
v4_w2 .Lv4_w00,2048,zmm16,0,zmm17,128; v4_w2 .Lv4_w02,2048,zmm18,256,zmm19,384; v4_w2 .Lv4_w04,2048,zmm20,512,zmm21,640
v4_w1 .Lv4_w06,2048,zmm22,768; v4_w1 .Lv4_w07,2048,zmm23,896
.macro v4_tr lbl, off
.p2align 4
\lbl:
    mov rax,[rbx]; add rax,\off; mov ecx,1; jmp .Lr345_tr_safe
.endm
v4_tr .Lv4_t1,128; v4_tr .Lv4_t2,256; v4_tr .Lv4_t3,384; v4_tr .Lv4_t5,640; v4_tr .Lv4_t6,768
v4_tr .Lv4_t7,896; v4_tr .Lv4_t9,1152; v4_tr .Lv4_tc,1536; v4_tr .Lv4_td,1664
.macro v4_ht lbl, a, b, c
\lbl:
    .long \a - \lbl, \b - \lbl, \c - \lbl
.endm
.p2align 2
v4_ht .Lv4_ho0,.Lv4_o01,.Lv4_o2,.Lv4_o3; v4_ht .Lv4_ho1,.Lv4_o45,.Lv4_o6,.Lv4_o7
v4_ht .Lv4_hb2,.Lv4_w1i,.Lv4_w1a,.Lv4_w1b
v4_ht .Lv4_h1a,.Lv4_w1i,.Lv4_w10,.Lv4_w12; v4_ht .Lv4_h1b,.Lv4_w14,.Lv4_w16,.Lv4_w17
v4_ht .Lv4_h0a,.Lv4_w0i,.Lv4_w00,.Lv4_w02; v4_ht .Lv4_h0b,.Lv4_w04,.Lv4_w06,.Lv4_w07
v4_ht .Lv4_hp1,.Lv4_t1,.Lv4_t2,.Lv4_t3; v4_ht .Lv4_hp3,.Lv4_t5,.Lv4_t6,.Lv4_t7; v4_ht .Lv4_hp2,.Lv4_t9,.Lv4_tc,.Lv4_td
.macro v4_cb pi, ht, d
    mov edx,\pi; lea rax,[rip + \ht + 1]; call .Lr345v2_fold_b_pair_hook; r345_store_z8_11 \d
.endm

.p2align 6
.globl flock_r345_octa_loop_v4
.hidden flock_r345_octa_loop_v4
.type flock_r345_octa_loop_v4,@function
flock_r345_octa_loop_v4:
    push rbx; push rbp; push r12; push r13; push r14; push r15; sub rsp,24
    mov rbx,rdi; mov [rsp],rsi; mov [rsp+8],rdx; mov qword ptr [rsp+16],0
    test rdx,rdx; jz .Lv4_ret
.p2align 4
.Lv4_top:
    mov rax,[rsp]; vmovdqu64 zmm0,[rax]; vmovdqu64 zmm1,[rax+128]; vshufi64x2 zmm0,zmm0,zmm1,0x88
    vmovdqa64 [rbx+128],zmm0; add rax,256; mov [rsp],rax
    mov r12,[rbx]; mov r13,[rbx+8]; xor r14d,r14d; mov r15,[rbx+64]; mov rbp,[rbx+72]
    // p = 0
    mov rdi,r15; mov rsi,[rbx+32]; lea r8,[r15+2048]; xor r9d,r9d; lea r10,[r12+64]; mov r11d,1; call .Lv4_p0a1
    lea rdi,[r15+1024]; mov rsi,[rbx+32]; lea r8,[r15+3072]; lea r9,[r12+256]; mov r10,r12; xor r11d,r11d; call .Lv4_p0a2
    r345v2_call_a 2048,4096,512,1024,0,.Lv4_acc_ev; r345v2_call_a 3072,5120,768,1024,3456,.Lv4_acc7
    v4_cb 0,.Lv4_ho0,1280; v4_cb 1,.Lv4_ho1,1536; v4_cb 2,.Lv4_hb2,1792
    // p = 1
    add r12,2048; add r15,4096; mov r14d,1
    mov rdi,r15; mov rsi,[rbx+32]; lea r8,[r15+2048]; mov r9,r12; mov r10,r12; mov r11d,2; call .Lv4_p1a1
    r345v2_call_a 1024,3072,256,1024,0,.Lv4_acc_ev; r345v2_call_a 2048,4096,512,1024,3456,.Lv4_acc7; r345v2_call_a 3072,5120,768,1536,1536,.Lv4_acc8
    v4_cb 3,.Lv4_h1a,1024; v4_cb 4,.Lv4_h1b,1280; v4_cb 5,.Lv4_h0a,1536; v4_cb 6,.Lv4_h0b,1792
    // p = 2
    add r12,2048; add r15,4096; mov r14d,2
    r345v2_call_a 0,2048,0,1024,0,.Lv4_acc_ev; r345v2_call_a 1024,3072,256,1024,3456,.Lv4_acc7; r345v2_call_a 2048,4096,512,1536,1536,.Lv4_acc8
    lea rdi,[r15+3072]; mov rsi,[rbx+32]; lea r8,[r15+5120]; lea r9,[r12+768]; lea r10,[r12+2112]; mov r11d,7; call .Lv4_lw1
    v4_cb 7,.Lv4_h0a,1024; v4_cb 8,.Lv4_h0b,1280; r345v2_call_b_null 9,1536; r345v2_call_b_null 10,1792
    // p = 3
    add r12,2048; add r15,4096; mov r14d,3
    r345v2_call_a 0,2048,0,1024,0,.Lv4_acc_ev; r345v2_call_a 1024,3072,256,1024,3456,.Lv4_acc7; r345v2_call_a 2048,3136,512,1536,1536,.Lv4_acc8
    r345v2_pf4 4160; lea rdi,[r15+3072]; mov rsi,[rbx+32]; call flock_gfni_c8_octa_g0_register_result
    vmovdqa64 [r12+768],zmm8; vmovdqa64 [r12+832],zmm9; vpxord zmm0,zmm0,zmm0; vmovdqa64 [r12+896],zmm0; vmovdqa64 [r12+960],zmm0
    mov rax,[rbx]; mov rsi,[rbx+48]
    vbroadcasti32x4 zmm1,xmmword ptr [rsi]; vmovdqa64 [rax+1024],zmm1; vmovdqa64 [rax+1088],zmm1
    vbroadcasti32x4 zmm2,xmmword ptr [rsi+16]; vmovdqa64 [rax+1152],zmm2; vmovdqa64 [rax+1216],zmm2
    vbroadcasti32x4 zmm3,xmmword ptr [rsi+32]; vmovdqa64 [rax+7936],zmm3; vmovdqa64 [rax+8000],zmm3
    vbroadcasti32x4 zmm4,xmmword ptr [rsi+48]; vmovdqa64 [rax+8064],zmm4; vmovdqa64 [rax+8128],zmm4
    mov ecx,1; call .Lr345_tr_safe
    v4_cb 11,.Lv4_hp1,1024; r345v2_pf4 4416; mov rax,[rbx]; add rax,512; mov ecx,1; call .Lr345_tr_safe
    v4_cb 13,.Lv4_hp3,1536; r345v2_pf4 4672; mov rax,[rbx]; add rax,1024; mov ecx,1; call .Lr345_tr_safe
    v4_cb 12,.Lv4_hp2,1280; r345v2_pf4 4928
    add qword ptr [rbx+64],15424; add qword ptr [rbx+72],10880; add qword ptr [rbx+96],448
    mov rax,[rbx+104]; inc rax; cmp rax,4; jne .Lv4_j
    xor eax,eax; mov [rbx+104],rax; add qword ptr [rbx+80],1984; mov qword ptr [rbx+88],0; jmp .Lv4_nx
.Lv4_j: mov [rbx+104],rax; add qword ptr [rbx+88],448
.Lv4_nx: mov qword ptr [rsp+16],1; dec qword ptr [rsp+8]; jnz .Lv4_top
    mov rax,[rbx]; add rax,1280; mov ecx,2; call .Lr345_tr_safe
    mov rax,[rbx]; add rax,1792; mov ecx,2; call .Lr345_tr_safe
.Lv4_ret: add rsp,24; pop r15; pop r14; pop r13; pop r12; pop rbp; pop rbx; ret
.size flock_r345_octa_loop_v4, .-flock_r345_octa_loop_v4
.purgem v4_mid_nt; .purgem v4_z8; .purgem v4_q1c; .purgem v4_q2c; .purgem v4_q1w; .purgem v4_q2w
.purgem v4_w2; .purgem v4_w1; .purgem v4_tr; .purgem v4_ht; .purgem v4_cb

.purgem r345_wmul
.purgem r345_store_z8_11
.purgem r345v2_call_a
.purgem r345v2_call_b
.purgem r345v2_call_b_null
.purgem r345v2_pf4

.purgem r345_a_pair2_step
.purgem r345_ghash_mul_split
.purgem r345_mul_acc2

.section .rodata
.p2align 6
.Lr345_c8_out_lo:
    .byte 0, 8, 16, 24, 32, 40, 48, 56, 64, 72, 80, 88, 96, 104, 112, 120, 1, 9, 17, 25, 33, 41, 49, 57, 65, 73, 81, 89, 97, 105, 113, 121, 2, 10, 18, 26, 34, 42, 50, 58, 66, 74, 82, 90, 98, 106, 114, 122, 3, 11, 19, 27, 35, 43, 51, 59, 67, 75, 83, 91, 99, 107, 115, 123
.p2align 6
.Lr345_c8_out_hi:
    .byte 4, 12, 20, 28, 36, 44, 52, 60, 68, 76, 84, 92, 100, 108, 116, 124, 5, 13, 21, 29, 37, 45, 53, 61, 69, 77, 85, 93, 101, 109, 117, 125, 6, 14, 22, 30, 38, 46, 54, 62, 70, 78, 86, 94, 102, 110, 118, 126, 7, 15, 23, 31, 39, 47, 55, 63, 71, 79, 87, 95, 103, 111, 119, 127
.p2align 4
.Lr345_ghash_poly:
    .quad 0x87, 0

.p2align 6
.Lr345_b_pair_meta:
    // [win0_off, win1_off, pf_off, kappa_off] for pi = 0..13 (w0 = 2, 4, ..., 28)
    .long     0,   328,  1528,    0
    .long   728,  1128,  2328,  256
    .long  1528,  1928,  3104,  512
    .long  2328,  2712,  3880,  768
    .long  3104,  3488,  4672, 1024
    .long  3880,  4272,  5472, 1280
    .long  4672,  5072,  6272, 1536
    .long  5472,  5872,  7072, 1792
    .long  6272,  6672,  7872, 2048
    .long  7072,  7472,  8672, 2304
    .long  7872,  8272,  9472, 2560
    .long  8672,  9072, 10272, 2816
    .long  9472,  9872, 10880, 3072
    .long 10272, 10664, 11608, 3328
.text
