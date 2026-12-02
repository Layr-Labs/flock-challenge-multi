// Hash sixteen 1 KiB leaves. While the vector ALUs compress one block,
// scalar loads and stores transpose the next block into 1 KiB of local scratch.
// The complete current message stays in zmm16..31 throughout its seven rounds.
.text
.macro dpc_put pos
    .if (\pos) < 256
        mov r9d, dword ptr [r8 + 1024*((\pos)%16) + 4*((\pos)/16)]
        mov dword ptr [rsp + 4*(\pos)], r9d
    .endif
.endm

.macro dpc_mix b0,b1,b2,b3,c0,c1,c2,c3,d0,d1,d2,d3,m0,m1,m2,m3,rd,rb,pos
    vpaddd zmm0, zmm0, zmm\m0
    vpaddd zmm1, zmm1, zmm\m1
    vpaddd zmm2, zmm2, zmm\m2
    dpc_put (10*\pos+0)
    vpaddd zmm3, zmm3, zmm\m3
    vpaddd zmm0, zmm0, zmm\b0
    vpaddd zmm1, zmm1, zmm\b1
    dpc_put (10*\pos+1)
    vpaddd zmm2, zmm2, zmm\b2
    vpaddd zmm3, zmm3, zmm\b3
    vpxord zmm\d0, zmm\d0, zmm0
    dpc_put (10*\pos+2)
    vpxord zmm\d1, zmm\d1, zmm1
    vpxord zmm\d2, zmm\d2, zmm2
    vpxord zmm\d3, zmm\d3, zmm3
    dpc_put (10*\pos+3)
    vprord zmm\d0, zmm\d0, \rd
    vprord zmm\d1, zmm\d1, \rd
    dpc_put (10*\pos+4)
    vprord zmm\d2, zmm\d2, \rd
    vprord zmm\d3, zmm\d3, \rd
    vpaddd zmm\c0, zmm\c0, zmm\d0
    dpc_put (10*\pos+5)
    vpaddd zmm\c1, zmm\c1, zmm\d1
    vpaddd zmm\c2, zmm\c2, zmm\d2
    vpaddd zmm\c3, zmm\c3, zmm\d3
    dpc_put (10*\pos+6)
    vpxord zmm\b0, zmm\b0, zmm\c0
    vpxord zmm\b1, zmm\b1, zmm\c1
    vpxord zmm\b2, zmm\b2, zmm\c2
    dpc_put (10*\pos+7)
    vpxord zmm\b3, zmm\b3, zmm\c3
    vprord zmm\b0, zmm\b0, \rb
    vprord zmm\b1, zmm\b1, \rb
    dpc_put (10*\pos+8)
    vprord zmm\b2, zmm\b2, \rb
    vprord zmm\b3, zmm\b3, \rb
    dpc_put (10*\pos+9)
.endm

.macro dpc_round x0,x1,x2,x3,x4,x5,x6,x7,x8,x9,x10,x11,x12,x13,x14,x15,round
    dpc_mix 4,5,6,7,8,9,10,11,12,13,14,15,\x0,\x2,\x4,\x6,16,12,(4*\round+0)
    dpc_mix 4,5,6,7,8,9,10,11,12,13,14,15,\x1,\x3,\x5,\x7,8,7,(4*\round+1)
    dpc_mix 5,6,7,4,10,11,8,9,15,12,13,14,\x8,\x10,\x12,\x14,16,12,(4*\round+2)
    dpc_mix 5,6,7,4,10,11,8,9,15,12,13,14,\x9,\x11,\x13,\x15,8,7,(4*\round+3)
.endm


.p2align 6
.global flock_leaf_scalar_pipe16
.hidden flock_leaf_scalar_pipe16
.type flock_leaf_scalar_pipe16,@function
flock_leaf_scalar_pipe16:
    push rbp
    mov rbp, rsp
    sub rsp, 1024
    and rsp, -64
    // Seed the pipeline with word planes for the very first block.
    mov r8, rdi
    mov r10, rsp
    mov r11d, 16
.Ldpc_seed_plane:
    .irp row,0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15
        mov r9d, [r8 + 1024*\row]
        mov [r10 + 4*\row], r9d
    .endr
    add r8, 4
    add r10, 64
    dec r11d
    jne .Ldpc_seed_plane
.Ldpc_group:
    .irp i,0,1,2,3,4,5,6,7
        vpbroadcastd zmm\i, dword ptr [rdx + 4*\i]
    .endr
    xor eax, eax
.Ldpc_block:
    .irp i,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31
        vmovdqa32 zmm\i, [rsp + 64*(\i-16)]
    .endr
    lea r8, [rdi+rax+64]
    cmp eax, 960
    jne .Ldpc_have_next
    // The final block of a group preloads the beginning of the next
    // group. For the last group, reread its first block within the slice.
    lea r8, [rdi+16384]
    cmp rsi, 16
    cmove r8, rdi
.Ldpc_have_next:
    .irp i,8,9,10,11
        vpbroadcastd zmm\i, dword ptr [rdx + 4*(\i-8)]
    .endr
    vpxord xmm12, xmm12, xmm12
    vpxord xmm13, xmm13, xmm13
    mov r10d, 64
    vpbroadcastd zmm14, r10d
    xor r10d, r10d
    test eax, eax
    sete r10b
    cmp eax, 960
    mov r11d, 2
    cmove r10d, r11d
    vpbroadcastd zmm15, r10d
    // Register numbers 16..31 denote message words 0..15.
    dpc_round 16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31,0
    dpc_round 18,22,19,26,23,16,20,29,17,27,28,21,25,30,31,24,1
    dpc_round 19,20,26,28,29,18,23,30,22,21,25,16,27,31,24,17,2
    dpc_round 26,23,28,25,30,19,29,31,20,16,27,18,21,24,17,22,3
    dpc_round 28,29,25,27,31,26,30,24,23,18,21,19,16,17,22,20,4
    dpc_round 25,30,27,21,24,28,31,17,29,19,16,26,18,22,20,23,5
    dpc_round 27,31,21,16,17,25,24,22,30,26,18,28,19,20,23,29,6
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
    jb .Ldpc_block
    .irp i,0,1,2,3,4,5,6,7
        vmovdqu32 [rcx+64*\i], zmm\i
    .endr
    add rdi, 16384
    add rcx, 512
    sub rsi, 16
    jne .Ldpc_group
    mov rsp, rbp
    pop rbp
    vzeroupper
    ret
.size flock_leaf_scalar_pipe16,.-flock_leaf_scalar_pipe16
.purgem dpc_mix
.purgem dpc_round
.purgem dpc_put

.macro dpe_put pos
    .if (\pos) < 256
        mov r9d, dword ptr [r8 + 2048*((\pos)%16) + 4*((\pos)/16)]
        mov dword ptr [rsp + 4*(\pos)], r9d
    .endif
.endm

.macro dpe_mix b0,b1,b2,b3,c0,c1,c2,c3,d0,d1,d2,d3,m0,m1,m2,m3,rd,rb,pos
    vpaddd zmm0, zmm0, zmm\m0
    vpaddd zmm1, zmm1, zmm\m1
    vpaddd zmm2, zmm2, zmm\m2
    dpe_put (10*\pos+0)
    vpaddd zmm3, zmm3, zmm\m3
    vpaddd zmm0, zmm0, zmm\b0
    vpaddd zmm1, zmm1, zmm\b1
    dpe_put (10*\pos+1)
    vpaddd zmm2, zmm2, zmm\b2
    vpaddd zmm3, zmm3, zmm\b3
    vpxord zmm\d0, zmm\d0, zmm0
    dpe_put (10*\pos+2)
    vpxord zmm\d1, zmm\d1, zmm1
    vpxord zmm\d2, zmm\d2, zmm2
    vpxord zmm\d3, zmm\d3, zmm3
    dpe_put (10*\pos+3)
    vprord zmm\d0, zmm\d0, \rd
    vprord zmm\d1, zmm\d1, \rd
    dpe_put (10*\pos+4)
    vprord zmm\d2, zmm\d2, \rd
    vprord zmm\d3, zmm\d3, \rd
    vpaddd zmm\c0, zmm\c0, zmm\d0
    dpe_put (10*\pos+5)
    vpaddd zmm\c1, zmm\c1, zmm\d1
    vpaddd zmm\c2, zmm\c2, zmm\d2
    vpaddd zmm\c3, zmm\c3, zmm\d3
    dpe_put (10*\pos+6)
    vpxord zmm\b0, zmm\b0, zmm\c0
    vpxord zmm\b1, zmm\b1, zmm\c1
    vpxord zmm\b2, zmm\b2, zmm\c2
    dpe_put (10*\pos+7)
    vpxord zmm\b3, zmm\b3, zmm\c3
    vprord zmm\b0, zmm\b0, \rb
    vprord zmm\b1, zmm\b1, \rb
    dpe_put (10*\pos+8)
    vprord zmm\b2, zmm\b2, \rb
    vprord zmm\b3, zmm\b3, \rb
    dpe_put (10*\pos+9)
.endm

.macro dpe_round x0,x1,x2,x3,x4,x5,x6,x7,x8,x9,x10,x11,x12,x13,x14,x15,round
    dpe_mix 4,5,6,7,8,9,10,11,12,13,14,15,\x0,\x2,\x4,\x6,16,12,(4*\round+0)
    dpe_mix 4,5,6,7,8,9,10,11,12,13,14,15,\x1,\x3,\x5,\x7,8,7,(4*\round+1)
    dpe_mix 5,6,7,4,10,11,8,9,15,12,13,14,\x8,\x10,\x12,\x14,16,12,(4*\round+2)
    dpe_mix 5,6,7,4,10,11,8,9,15,12,13,14,\x9,\x11,\x13,\x15,8,7,(4*\round+3)
.endm


.p2align 6
.global flock_leaf_scalar_pipe16_eo
.hidden flock_leaf_scalar_pipe16_eo
.type flock_leaf_scalar_pipe16_eo,@function
flock_leaf_scalar_pipe16_eo:
    push rbp
    mov rbp, rsp
    sub rsp, 1024
    and rsp, -64
    // Seed the pipeline with word planes for the very first block.
    mov r8, rdi
    mov r10, rsp
    mov r11d, 16
.Ldpe_seed_plane:
    .irp row,0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15
        mov r9d, [r8 + 2048*\row]
        mov [r10 + 4*\row], r9d
    .endr
    add r8, 4
    add r10, 64
    dec r11d
    jne .Ldpe_seed_plane
.Ldpe_group:
    .irp i,0,1,2,3,4,5,6,7
        vpbroadcastd zmm\i, dword ptr [rdx + 4*\i]
    .endr
    xor eax, eax
.Ldpe_block:
    .irp i,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31
        vmovdqa32 zmm\i, [rsp + 64*(\i-16)]
    .endr
    lea r8, [rdi+rax+64]
    cmp eax, 960
    jne .Ldpe_have_next
    // The final block of a group preloads the beginning of the next
    // group. For the last group, reread its first block within the slice.
    mov r8d, 1024
    mov r10d, 31744
    test sil, 16
    cmovne r8d, r10d
    add r8, rdi
    cmp rsi, 16
    cmove r8, rdi
.Ldpe_have_next:
    .irp i,8,9,10,11
        vpbroadcastd zmm\i, dword ptr [rdx + 4*(\i-8)]
    .endr
    vpxord xmm12, xmm12, xmm12
    vpxord xmm13, xmm13, xmm13
    vpbroadcastd zmm14, dword ptr [rip + .Ldpe_c64]
    xor r10d, r10d
    test eax, eax
    sete r10b
    cmp eax, 960
    mov r11d, 2
    cmove r10d, r11d
    lea r11, [rip + .Ldpe_flags]
    vpbroadcastd zmm15, dword ptr [r11 + 4*r10]
    // Register numbers 16..31 denote message words 0..15.
    dpe_round 16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31,0
    dpe_round 18,22,19,26,23,16,20,29,17,27,28,21,25,30,31,24,1
    dpe_round 19,20,26,28,29,18,23,30,22,21,25,16,27,31,24,17,2
    dpe_round 26,23,28,25,30,19,29,31,20,16,27,18,21,24,17,22,3
    dpe_round 28,29,25,27,31,26,30,24,23,18,21,19,16,17,22,20,4
    dpe_round 25,30,27,21,24,28,31,17,29,19,16,26,18,22,20,23,5
    dpe_round 27,31,21,16,17,25,24,22,30,26,18,28,19,20,23,29,6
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
    jb .Ldpe_block
    .irp i,0,1,2,3,4,5,6,7
        vmovdqu32 [rcx+64*\i], zmm\i
    .endr
    mov r8d, 1024
    mov r10d, 31744
    test sil, 16
    cmovne r8d, r10d
    add rdi, r8
    add rcx, 512
    sub rsi, 16
    jne .Ldpe_group
    mov rsp, rbp
    pop rbp
    vzeroupper
    ret
.size flock_leaf_scalar_pipe16_eo,.-flock_leaf_scalar_pipe16_eo

.section .rodata
.p2align 2
.Ldpe_c64: .long 64
.Ldpe_flags: .long 0, 1, 2
.text

.purgem dpe_mix
.purgem dpe_round
.purgem dpe_put
