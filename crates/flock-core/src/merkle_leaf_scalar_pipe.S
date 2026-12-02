// Original scalar-staged pipelined AVX-512 1024-byte BLAKE3 leaf plane hasher.
// Stages next block into 1 KiB L1 stack planes via idle scalar load/store ports
// during rounds 1-5, lets store buffer drain during round 6, and reloads dead
// zmm16..31 during round 7 (0 Port-5 vector shuffles per block).
.text
.p2align 6
.global flock_blake3_planes_leaf_1024_pipe
.hidden flock_blake3_planes_leaf_1024_pipe
.type flock_blake3_planes_leaf_1024_pipe, @function
flock_blake3_planes_leaf_1024_pipe:
        push    r15
        push    r14
        push    r13
        push    r12
        push    rbx
        push    rbp
        mov     rbp, rsp
        sub     rsp, 1152
        and     rsp, -64
        cmp     rsi, 16
        jb      .Lpipe_ret
        mov     qword ptr [rsp+1032], rcx
        movzx   r12d, byte ptr [rbp+0x38]
        movzx   r14d, byte ptr [rbp+0x40]
        or      r14d, r12d
        movzx   r13d, byte ptr [rbp+0x48]
        or      r13d, r12d
        mov     rbx, qword ptr [rbp+0x50]
        mov     r10, rdi
        xor     r11d, r11d
.Lpipe_init_lane:
        mov     eax, dword ptr [r10+0]
        mov     ecx, dword ptr [r10+4]
        mov     r8d, dword ptr [r10+8]
        mov     r9d, dword ptr [r10+12]
        mov     dword ptr [rsp+r11+0], eax
        mov     dword ptr [rsp+r11+64], ecx
        mov     dword ptr [rsp+r11+128], r8d
        mov     dword ptr [rsp+r11+192], r9d
        mov     eax, dword ptr [r10+16]
        mov     ecx, dword ptr [r10+20]
        mov     r8d, dword ptr [r10+24]
        mov     r9d, dword ptr [r10+28]
        mov     dword ptr [rsp+r11+256], eax
        mov     dword ptr [rsp+r11+320], ecx
        mov     dword ptr [rsp+r11+384], r8d
        mov     dword ptr [rsp+r11+448], r9d
        mov     eax, dword ptr [r10+32]
        mov     ecx, dword ptr [r10+36]
        mov     r8d, dword ptr [r10+40]
        mov     r9d, dword ptr [r10+44]
        mov     dword ptr [rsp+r11+512], eax
        mov     dword ptr [rsp+r11+576], ecx
        mov     dword ptr [rsp+r11+640], r8d
        mov     dword ptr [rsp+r11+704], r9d
        mov     eax, dword ptr [r10+48]
        mov     ecx, dword ptr [r10+52]
        mov     r8d, dword ptr [r10+56]
        mov     r9d, dword ptr [r10+60]
        mov     dword ptr [rsp+r11+768], eax
        mov     dword ptr [rsp+r11+832], ecx
        mov     dword ptr [rsp+r11+896], r8d
        mov     dword ptr [rsp+r11+960], r9d
        add     r10, 1024
        add     r11, 4
        cmp     r11, 64
        jb      .Lpipe_init_lane
        vmovdqa32 zmm16, zmmword ptr [rsp+0]
        vmovdqa32 zmm17, zmmword ptr [rsp+64]
        vmovdqa32 zmm18, zmmword ptr [rsp+128]
        vmovdqa32 zmm19, zmmword ptr [rsp+192]
        vmovdqa32 zmm20, zmmword ptr [rsp+256]
        vmovdqa32 zmm21, zmmword ptr [rsp+320]
        vmovdqa32 zmm22, zmmword ptr [rsp+384]
        vmovdqa32 zmm23, zmmword ptr [rsp+448]
        vmovdqa32 zmm24, zmmword ptr [rsp+512]
        vmovdqa32 zmm25, zmmword ptr [rsp+576]
        vmovdqa32 zmm26, zmmword ptr [rsp+640]
        vmovdqa32 zmm27, zmmword ptr [rsp+704]
        vmovdqa32 zmm28, zmmword ptr [rsp+768]
        vmovdqa32 zmm29, zmmword ptr [rsp+832]
        vmovdqa32 zmm30, zmmword ptr [rsp+896]
        vmovdqa32 zmm31, zmmword ptr [rsp+960]
.p2align 5
.Lpipe_grp_loop:
        mov     rax, qword ptr [rsp+1032]
        vpbroadcastd zmm0, dword ptr [rax+0]
        vpbroadcastd zmm1, dword ptr [rax+4]
        vpbroadcastd zmm2, dword ptr [rax+8]
        vpbroadcastd zmm3, dword ptr [rax+12]
        vpbroadcastd zmm4, dword ptr [rax+16]
        vpbroadcastd zmm5, dword ptr [rax+20]
        vpbroadcastd zmm6, dword ptr [rax+24]
        vpbroadcastd zmm7, dword ptr [rax+28]
        mov     dword ptr [rsp+1024], r14d
        mov     edx, 64
        lea     r10, [rdi+64]
.p2align 5
.Lpipe_blk_loop:
        vpaddd  zmm0, zmm0, zmm16
        vpaddd  zmm1, zmm1, zmm18
        vpaddd  zmm2, zmm2, zmm20
        vpaddd  zmm3, zmm3, zmm22
        vpaddd  zmm0, zmm0, zmm4
        vpaddd  zmm1, zmm1, zmm5
        vpaddd  zmm2, zmm2, zmm6
        prefetcht0 [r10+64]
        vpaddd  zmm3, zmm3, zmm7
        vpxord  zmm14, zmm2, dword ptr [.Lpipe_BLAKE3_BLOCK_LEN+rip]{{1to16}}
        vpxord  zmm15, zmm3, dword ptr [rsp+1024]{{1to16}}
        vprord  zmm12, zmm0, 16
        vprord  zmm13, zmm1, 16
        vprord  zmm14, zmm14, 16
        vprord  zmm15, zmm15, 16
        mov     eax, dword ptr [r10+0]
        mov     ecx, dword ptr [r10+4]
        mov     r8d, dword ptr [r10+8]
        mov     r9d, dword ptr [r10+12]
        mov     dword ptr [rsp+0], eax
        mov     dword ptr [rsp+64], ecx
        mov     dword ptr [rsp+128], r8d
        mov     dword ptr [rsp+192], r9d
        vpaddd  zmm8, zmm12, dword ptr [.Lpipe_BLAKE3_IV_0+rip]{{1to16}}
        vpaddd  zmm9, zmm13, dword ptr [.Lpipe_BLAKE3_IV_1+rip]{{1to16}}
        vpaddd  zmm10, zmm14, dword ptr [.Lpipe_BLAKE3_IV_2+rip]{{1to16}}
        vpaddd  zmm11, zmm15, dword ptr [.Lpipe_BLAKE3_IV_3+rip]{{1to16}}
        vpxord  zmm4, zmm4, zmm8
        vpxord  zmm5, zmm5, zmm9
        vpxord  zmm6, zmm6, zmm10
        mov     eax, dword ptr [r10+16]
        mov     ecx, dword ptr [r10+20]
        mov     r8d, dword ptr [r10+24]
        mov     r9d, dword ptr [r10+28]
        mov     dword ptr [rsp+256], eax
        mov     dword ptr [rsp+320], ecx
        mov     dword ptr [rsp+384], r8d
        mov     dword ptr [rsp+448], r9d
        vpxord  zmm7, zmm7, zmm11
        vprord  zmm4, zmm4, 12
        vprord  zmm5, zmm5, 12
        vprord  zmm6, zmm6, 12
        vprord  zmm7, zmm7, 12
        vpaddd  zmm0, zmm0, zmm17
        vpaddd  zmm1, zmm1, zmm19
        mov     eax, dword ptr [r10+32]
        mov     ecx, dword ptr [r10+36]
        mov     r8d, dword ptr [r10+40]
        mov     r9d, dword ptr [r10+44]
        mov     dword ptr [rsp+512], eax
        mov     dword ptr [rsp+576], ecx
        mov     dword ptr [rsp+640], r8d
        mov     dword ptr [rsp+704], r9d
        vpaddd  zmm2, zmm2, zmm21
        vpaddd  zmm3, zmm3, zmm23
        vpaddd  zmm0, zmm0, zmm4
        vpaddd  zmm1, zmm1, zmm5
        vpaddd  zmm2, zmm2, zmm6
        vpaddd  zmm3, zmm3, zmm7
        vpxord  zmm12, zmm12, zmm0
        mov     eax, dword ptr [r10+48]
        mov     ecx, dword ptr [r10+52]
        mov     r8d, dword ptr [r10+56]
        mov     r9d, dword ptr [r10+60]
        mov     dword ptr [rsp+768], eax
        mov     dword ptr [rsp+832], ecx
        mov     dword ptr [rsp+896], r8d
        mov     dword ptr [rsp+960], r9d
        vpxord  zmm13, zmm13, zmm1
        vpxord  zmm14, zmm14, zmm2
        vpxord  zmm15, zmm15, zmm3
        vprord  zmm12, zmm12, 8
        vprord  zmm13, zmm13, 8
        vprord  zmm14, zmm14, 8
        vprord  zmm15, zmm15, 8
        prefetcht0 [r10+1088]
        vpaddd  zmm8, zmm8, zmm12
        vpaddd  zmm9, zmm9, zmm13
        vpaddd  zmm10, zmm10, zmm14
        vpaddd  zmm11, zmm11, zmm15
        vpxord  zmm4, zmm4, zmm8
        vpxord  zmm5, zmm5, zmm9
        vpxord  zmm6, zmm6, zmm10
        mov     eax, dword ptr [r10+1024]
        mov     ecx, dword ptr [r10+1028]
        mov     r8d, dword ptr [r10+1032]
        mov     r9d, dword ptr [r10+1036]
        mov     dword ptr [rsp+4], eax
        mov     dword ptr [rsp+68], ecx
        mov     dword ptr [rsp+132], r8d
        mov     dword ptr [rsp+196], r9d
        vpxord  zmm7, zmm7, zmm11
        vprord  zmm4, zmm4, 7
        vprord  zmm5, zmm5, 7
        vprord  zmm6, zmm6, 7
        vprord  zmm7, zmm7, 7
        vpaddd  zmm0, zmm0, zmm24
        vpaddd  zmm1, zmm1, zmm26
        mov     eax, dword ptr [r10+1040]
        mov     ecx, dword ptr [r10+1044]
        mov     r8d, dword ptr [r10+1048]
        mov     r9d, dword ptr [r10+1052]
        mov     dword ptr [rsp+260], eax
        mov     dword ptr [rsp+324], ecx
        mov     dword ptr [rsp+388], r8d
        mov     dword ptr [rsp+452], r9d
        vpaddd  zmm2, zmm2, zmm28
        vpaddd  zmm3, zmm3, zmm30
        vpaddd  zmm0, zmm0, zmm5
        vpaddd  zmm1, zmm1, zmm6
        vpaddd  zmm2, zmm2, zmm7
        vpaddd  zmm3, zmm3, zmm4
        vpxord  zmm15, zmm15, zmm0
        mov     eax, dword ptr [r10+1056]
        mov     ecx, dword ptr [r10+1060]
        mov     r8d, dword ptr [r10+1064]
        mov     r9d, dword ptr [r10+1068]
        mov     dword ptr [rsp+516], eax
        mov     dword ptr [rsp+580], ecx
        mov     dword ptr [rsp+644], r8d
        mov     dword ptr [rsp+708], r9d
        vpxord  zmm12, zmm12, zmm1
        vpxord  zmm13, zmm13, zmm2
        vpxord  zmm14, zmm14, zmm3
        vprord  zmm15, zmm15, 16
        vprord  zmm12, zmm12, 16
        vprord  zmm13, zmm13, 16
        vprord  zmm14, zmm14, 16
        mov     eax, dword ptr [r10+1072]
        mov     ecx, dword ptr [r10+1076]
        mov     r8d, dword ptr [r10+1080]
        mov     r9d, dword ptr [r10+1084]
        mov     dword ptr [rsp+772], eax
        mov     dword ptr [rsp+836], ecx
        mov     dword ptr [rsp+900], r8d
        mov     dword ptr [rsp+964], r9d
        vpaddd  zmm10, zmm10, zmm15
        vpaddd  zmm11, zmm11, zmm12
        vpaddd  zmm8, zmm8, zmm13
        vpaddd  zmm9, zmm9, zmm14
        vpxord  zmm5, zmm5, zmm10
        vpxord  zmm6, zmm6, zmm11
        vpxord  zmm7, zmm7, zmm8
        prefetcht0 [r10+2112]
        vpxord  zmm4, zmm4, zmm9
        vprord  zmm5, zmm5, 12
        vprord  zmm6, zmm6, 12
        vprord  zmm7, zmm7, 12
        vprord  zmm4, zmm4, 12
        vpaddd  zmm0, zmm0, zmm25
        vpaddd  zmm1, zmm1, zmm27
        mov     eax, dword ptr [r10+2048]
        mov     ecx, dword ptr [r10+2052]
        mov     r8d, dword ptr [r10+2056]
        mov     r9d, dword ptr [r10+2060]
        mov     dword ptr [rsp+8], eax
        mov     dword ptr [rsp+72], ecx
        mov     dword ptr [rsp+136], r8d
        mov     dword ptr [rsp+200], r9d
        vpaddd  zmm2, zmm2, zmm29
        vpaddd  zmm3, zmm3, zmm31
        vpaddd  zmm0, zmm0, zmm5
        vpaddd  zmm1, zmm1, zmm6
        vpaddd  zmm2, zmm2, zmm7
        vpaddd  zmm3, zmm3, zmm4
        vpxord  zmm15, zmm15, zmm0
        mov     eax, dword ptr [r10+2064]
        mov     ecx, dword ptr [r10+2068]
        mov     r8d, dword ptr [r10+2072]
        mov     r9d, dword ptr [r10+2076]
        mov     dword ptr [rsp+264], eax
        mov     dword ptr [rsp+328], ecx
        mov     dword ptr [rsp+392], r8d
        mov     dword ptr [rsp+456], r9d
        vpxord  zmm12, zmm12, zmm1
        vpxord  zmm13, zmm13, zmm2
        vpxord  zmm14, zmm14, zmm3
        vprord  zmm15, zmm15, 8
        vprord  zmm12, zmm12, 8
        vprord  zmm13, zmm13, 8
        vprord  zmm14, zmm14, 8
        mov     eax, dword ptr [r10+2080]
        mov     ecx, dword ptr [r10+2084]
        mov     r8d, dword ptr [r10+2088]
        mov     r9d, dword ptr [r10+2092]
        mov     dword ptr [rsp+520], eax
        mov     dword ptr [rsp+584], ecx
        mov     dword ptr [rsp+648], r8d
        mov     dword ptr [rsp+712], r9d
        vpaddd  zmm10, zmm10, zmm15
        vpaddd  zmm11, zmm11, zmm12
        vpaddd  zmm8, zmm8, zmm13
        vpaddd  zmm9, zmm9, zmm14
        vpxord  zmm5, zmm5, zmm10
        vpxord  zmm6, zmm6, zmm11
        vpxord  zmm7, zmm7, zmm8
        mov     eax, dword ptr [r10+2096]
        mov     ecx, dword ptr [r10+2100]
        mov     r8d, dword ptr [r10+2104]
        mov     r9d, dword ptr [r10+2108]
        mov     dword ptr [rsp+776], eax
        mov     dword ptr [rsp+840], ecx
        mov     dword ptr [rsp+904], r8d
        mov     dword ptr [rsp+968], r9d
        vpxord  zmm4, zmm4, zmm9
        vprord  zmm5, zmm5, 7
        vprord  zmm6, zmm6, 7
        vprord  zmm7, zmm7, 7
        vprord  zmm4, zmm4, 7
        vpaddd  zmm0, zmm0, zmm18
        vpaddd  zmm1, zmm1, zmm19
        prefetcht0 [r10+3136]
        vpaddd  zmm2, zmm2, zmm23
        vpaddd  zmm3, zmm3, zmm20
        vpaddd  zmm0, zmm0, zmm4
        vpaddd  zmm1, zmm1, zmm5
        vpaddd  zmm2, zmm2, zmm6
        vpaddd  zmm3, zmm3, zmm7
        vpxord  zmm12, zmm12, zmm0
        mov     eax, dword ptr [r10+3072]
        mov     ecx, dword ptr [r10+3076]
        mov     r8d, dword ptr [r10+3080]
        mov     r9d, dword ptr [r10+3084]
        mov     dword ptr [rsp+12], eax
        mov     dword ptr [rsp+76], ecx
        mov     dword ptr [rsp+140], r8d
        mov     dword ptr [rsp+204], r9d
        vpxord  zmm13, zmm13, zmm1
        vpxord  zmm14, zmm14, zmm2
        vpxord  zmm15, zmm15, zmm3
        vprord  zmm12, zmm12, 16
        vprord  zmm13, zmm13, 16
        vprord  zmm14, zmm14, 16
        vprord  zmm15, zmm15, 16
        mov     eax, dword ptr [r10+3088]
        mov     ecx, dword ptr [r10+3092]
        mov     r8d, dword ptr [r10+3096]
        mov     r9d, dword ptr [r10+3100]
        mov     dword ptr [rsp+268], eax
        mov     dword ptr [rsp+332], ecx
        mov     dword ptr [rsp+396], r8d
        mov     dword ptr [rsp+460], r9d
        vpaddd  zmm8, zmm8, zmm12
        vpaddd  zmm9, zmm9, zmm13
        vpaddd  zmm10, zmm10, zmm14
        vpaddd  zmm11, zmm11, zmm15
        vpxord  zmm4, zmm4, zmm8
        vpxord  zmm5, zmm5, zmm9
        vpxord  zmm6, zmm6, zmm10
        mov     eax, dword ptr [r10+3104]
        mov     ecx, dword ptr [r10+3108]
        mov     r8d, dword ptr [r10+3112]
        mov     r9d, dword ptr [r10+3116]
        mov     dword ptr [rsp+524], eax
        mov     dword ptr [rsp+588], ecx
        mov     dword ptr [rsp+652], r8d
        mov     dword ptr [rsp+716], r9d
        vpxord  zmm7, zmm7, zmm11
        vprord  zmm4, zmm4, 12
        vprord  zmm5, zmm5, 12
        vprord  zmm6, zmm6, 12
        vprord  zmm7, zmm7, 12
        vpaddd  zmm0, zmm0, zmm22
        vpaddd  zmm1, zmm1, zmm26
        mov     eax, dword ptr [r10+3120]
        mov     ecx, dword ptr [r10+3124]
        mov     r8d, dword ptr [r10+3128]
        mov     r9d, dword ptr [r10+3132]
        mov     dword ptr [rsp+780], eax
        mov     dword ptr [rsp+844], ecx
        mov     dword ptr [rsp+908], r8d
        mov     dword ptr [rsp+972], r9d
        vpaddd  zmm2, zmm2, zmm16
        vpaddd  zmm3, zmm3, zmm29
        vpaddd  zmm0, zmm0, zmm4
        vpaddd  zmm1, zmm1, zmm5
        vpaddd  zmm2, zmm2, zmm6
        vpaddd  zmm3, zmm3, zmm7
        vpxord  zmm12, zmm12, zmm0
        prefetcht0 [r10+4160]
        vpxord  zmm13, zmm13, zmm1
        vpxord  zmm14, zmm14, zmm2
        vpxord  zmm15, zmm15, zmm3
        vprord  zmm12, zmm12, 8
        vprord  zmm13, zmm13, 8
        vprord  zmm14, zmm14, 8
        vprord  zmm15, zmm15, 8
        mov     eax, dword ptr [r10+4096]
        mov     ecx, dword ptr [r10+4100]
        mov     r8d, dword ptr [r10+4104]
        mov     r9d, dword ptr [r10+4108]
        mov     dword ptr [rsp+16], eax
        mov     dword ptr [rsp+80], ecx
        mov     dword ptr [rsp+144], r8d
        mov     dword ptr [rsp+208], r9d
        vpaddd  zmm8, zmm8, zmm12
        vpaddd  zmm9, zmm9, zmm13
        vpaddd  zmm10, zmm10, zmm14
        vpaddd  zmm11, zmm11, zmm15
        vpxord  zmm4, zmm4, zmm8
        vpxord  zmm5, zmm5, zmm9
        vpxord  zmm6, zmm6, zmm10
        mov     eax, dword ptr [r10+4112]
        mov     ecx, dword ptr [r10+4116]
        mov     r8d, dword ptr [r10+4120]
        mov     r9d, dword ptr [r10+4124]
        mov     dword ptr [rsp+272], eax
        mov     dword ptr [rsp+336], ecx
        mov     dword ptr [rsp+400], r8d
        mov     dword ptr [rsp+464], r9d
        vpxord  zmm7, zmm7, zmm11
        vprord  zmm4, zmm4, 7
        vprord  zmm5, zmm5, 7
        vprord  zmm6, zmm6, 7
        vprord  zmm7, zmm7, 7
        vpaddd  zmm0, zmm0, zmm17
        vpaddd  zmm1, zmm1, zmm28
        mov     eax, dword ptr [r10+4128]
        mov     ecx, dword ptr [r10+4132]
        mov     r8d, dword ptr [r10+4136]
        mov     r9d, dword ptr [r10+4140]
        mov     dword ptr [rsp+528], eax
        mov     dword ptr [rsp+592], ecx
        mov     dword ptr [rsp+656], r8d
        mov     dword ptr [rsp+720], r9d
        vpaddd  zmm2, zmm2, zmm25
        vpaddd  zmm3, zmm3, zmm31
        vpaddd  zmm0, zmm0, zmm5
        vpaddd  zmm1, zmm1, zmm6
        vpaddd  zmm2, zmm2, zmm7
        vpaddd  zmm3, zmm3, zmm4
        vpxord  zmm15, zmm15, zmm0
        mov     eax, dword ptr [r10+4144]
        mov     ecx, dword ptr [r10+4148]
        mov     r8d, dword ptr [r10+4152]
        mov     r9d, dword ptr [r10+4156]
        mov     dword ptr [rsp+784], eax
        mov     dword ptr [rsp+848], ecx
        mov     dword ptr [rsp+912], r8d
        mov     dword ptr [rsp+976], r9d
        vpxord  zmm12, zmm12, zmm1
        vpxord  zmm13, zmm13, zmm2
        vpxord  zmm14, zmm14, zmm3
        vprord  zmm15, zmm15, 16
        vprord  zmm12, zmm12, 16
        vprord  zmm13, zmm13, 16
        vprord  zmm14, zmm14, 16
        prefetcht0 [r10+5184]
        vpaddd  zmm10, zmm10, zmm15
        vpaddd  zmm11, zmm11, zmm12
        vpaddd  zmm8, zmm8, zmm13
        vpaddd  zmm9, zmm9, zmm14
        vpxord  zmm5, zmm5, zmm10
        vpxord  zmm6, zmm6, zmm11
        vpxord  zmm7, zmm7, zmm8
        mov     eax, dword ptr [r10+5120]
        mov     ecx, dword ptr [r10+5124]
        mov     r8d, dword ptr [r10+5128]
        mov     r9d, dword ptr [r10+5132]
        mov     dword ptr [rsp+20], eax
        mov     dword ptr [rsp+84], ecx
        mov     dword ptr [rsp+148], r8d
        mov     dword ptr [rsp+212], r9d
        vpxord  zmm4, zmm4, zmm9
        vprord  zmm5, zmm5, 12
        vprord  zmm6, zmm6, 12
        vprord  zmm7, zmm7, 12
        vprord  zmm4, zmm4, 12
        vpaddd  zmm0, zmm0, zmm27
        vpaddd  zmm1, zmm1, zmm21
        mov     eax, dword ptr [r10+5136]
        mov     ecx, dword ptr [r10+5140]
        mov     r8d, dword ptr [r10+5144]
        mov     r9d, dword ptr [r10+5148]
        mov     dword ptr [rsp+276], eax
        mov     dword ptr [rsp+340], ecx
        mov     dword ptr [rsp+404], r8d
        mov     dword ptr [rsp+468], r9d
        vpaddd  zmm2, zmm2, zmm30
        vpaddd  zmm3, zmm3, zmm24
        vpaddd  zmm0, zmm0, zmm5
        vpaddd  zmm1, zmm1, zmm6
        vpaddd  zmm2, zmm2, zmm7
        vpaddd  zmm3, zmm3, zmm4
        vpxord  zmm15, zmm15, zmm0
        mov     eax, dword ptr [r10+5152]
        mov     ecx, dword ptr [r10+5156]
        mov     r8d, dword ptr [r10+5160]
        mov     r9d, dword ptr [r10+5164]
        mov     dword ptr [rsp+532], eax
        mov     dword ptr [rsp+596], ecx
        mov     dword ptr [rsp+660], r8d
        mov     dword ptr [rsp+724], r9d
        vpxord  zmm12, zmm12, zmm1
        vpxord  zmm13, zmm13, zmm2
        vpxord  zmm14, zmm14, zmm3
        vprord  zmm15, zmm15, 8
        vprord  zmm12, zmm12, 8
        vprord  zmm13, zmm13, 8
        vprord  zmm14, zmm14, 8
        mov     eax, dword ptr [r10+5168]
        mov     ecx, dword ptr [r10+5172]
        mov     r8d, dword ptr [r10+5176]
        mov     r9d, dword ptr [r10+5180]
        mov     dword ptr [rsp+788], eax
        mov     dword ptr [rsp+852], ecx
        mov     dword ptr [rsp+916], r8d
        mov     dword ptr [rsp+980], r9d
        vpaddd  zmm10, zmm10, zmm15
        vpaddd  zmm11, zmm11, zmm12
        vpaddd  zmm8, zmm8, zmm13
        vpaddd  zmm9, zmm9, zmm14
        vpxord  zmm5, zmm5, zmm10
        vpxord  zmm6, zmm6, zmm11
        vpxord  zmm7, zmm7, zmm8
        prefetcht0 [r10+6208]
        vpxord  zmm4, zmm4, zmm9
        vprord  zmm5, zmm5, 7
        vprord  zmm6, zmm6, 7
        vprord  zmm7, zmm7, 7
        vprord  zmm4, zmm4, 7
        vpaddd  zmm0, zmm0, zmm19
        vpaddd  zmm1, zmm1, zmm26
        mov     eax, dword ptr [r10+6144]
        mov     ecx, dword ptr [r10+6148]
        mov     r8d, dword ptr [r10+6152]
        mov     r9d, dword ptr [r10+6156]
        mov     dword ptr [rsp+24], eax
        mov     dword ptr [rsp+88], ecx
        mov     dword ptr [rsp+152], r8d
        mov     dword ptr [rsp+216], r9d
        vpaddd  zmm2, zmm2, zmm29
        vpaddd  zmm3, zmm3, zmm23
        vpaddd  zmm0, zmm0, zmm4
        vpaddd  zmm1, zmm1, zmm5
        vpaddd  zmm2, zmm2, zmm6
        vpaddd  zmm3, zmm3, zmm7
        vpxord  zmm12, zmm12, zmm0
        mov     eax, dword ptr [r10+6160]
        mov     ecx, dword ptr [r10+6164]
        mov     r8d, dword ptr [r10+6168]
        mov     r9d, dword ptr [r10+6172]
        mov     dword ptr [rsp+280], eax
        mov     dword ptr [rsp+344], ecx
        mov     dword ptr [rsp+408], r8d
        mov     dword ptr [rsp+472], r9d
        vpxord  zmm13, zmm13, zmm1
        vpxord  zmm14, zmm14, zmm2
        vpxord  zmm15, zmm15, zmm3
        vprord  zmm12, zmm12, 16
        vprord  zmm13, zmm13, 16
        vprord  zmm14, zmm14, 16
        vprord  zmm15, zmm15, 16
        mov     eax, dword ptr [r10+6176]
        mov     ecx, dword ptr [r10+6180]
        mov     r8d, dword ptr [r10+6184]
        mov     r9d, dword ptr [r10+6188]
        mov     dword ptr [rsp+536], eax
        mov     dword ptr [rsp+600], ecx
        mov     dword ptr [rsp+664], r8d
        mov     dword ptr [rsp+728], r9d
        vpaddd  zmm8, zmm8, zmm12
        vpaddd  zmm9, zmm9, zmm13
        vpaddd  zmm10, zmm10, zmm14
        vpaddd  zmm11, zmm11, zmm15
        vpxord  zmm4, zmm4, zmm8
        vpxord  zmm5, zmm5, zmm9
        vpxord  zmm6, zmm6, zmm10
        mov     eax, dword ptr [r10+6192]
        mov     ecx, dword ptr [r10+6196]
        mov     r8d, dword ptr [r10+6200]
        mov     r9d, dword ptr [r10+6204]
        mov     dword ptr [rsp+792], eax
        mov     dword ptr [rsp+856], ecx
        mov     dword ptr [rsp+920], r8d
        mov     dword ptr [rsp+984], r9d
        vpxord  zmm7, zmm7, zmm11
        vprord  zmm4, zmm4, 12
        vprord  zmm5, zmm5, 12
        vprord  zmm6, zmm6, 12
        vprord  zmm7, zmm7, 12
        vpaddd  zmm0, zmm0, zmm20
        vpaddd  zmm1, zmm1, zmm28
        prefetcht0 [r10+7232]
        vpaddd  zmm2, zmm2, zmm18
        vpaddd  zmm3, zmm3, zmm30
        vpaddd  zmm0, zmm0, zmm4
        vpaddd  zmm1, zmm1, zmm5
        vpaddd  zmm2, zmm2, zmm6
        vpaddd  zmm3, zmm3, zmm7
        vpxord  zmm12, zmm12, zmm0
        mov     eax, dword ptr [r10+7168]
        mov     ecx, dword ptr [r10+7172]
        mov     r8d, dword ptr [r10+7176]
        mov     r9d, dword ptr [r10+7180]
        mov     dword ptr [rsp+28], eax
        mov     dword ptr [rsp+92], ecx
        mov     dword ptr [rsp+156], r8d
        mov     dword ptr [rsp+220], r9d
        vpxord  zmm13, zmm13, zmm1
        vpxord  zmm14, zmm14, zmm2
        vpxord  zmm15, zmm15, zmm3
        vprord  zmm12, zmm12, 8
        vprord  zmm13, zmm13, 8
        vprord  zmm14, zmm14, 8
        vprord  zmm15, zmm15, 8
        mov     eax, dword ptr [r10+7184]
        mov     ecx, dword ptr [r10+7188]
        mov     r8d, dword ptr [r10+7192]
        mov     r9d, dword ptr [r10+7196]
        mov     dword ptr [rsp+284], eax
        mov     dword ptr [rsp+348], ecx
        mov     dword ptr [rsp+412], r8d
        mov     dword ptr [rsp+476], r9d
        vpaddd  zmm8, zmm8, zmm12
        vpaddd  zmm9, zmm9, zmm13
        vpaddd  zmm10, zmm10, zmm14
        vpaddd  zmm11, zmm11, zmm15
        vpxord  zmm4, zmm4, zmm8
        vpxord  zmm5, zmm5, zmm9
        vpxord  zmm6, zmm6, zmm10
        mov     eax, dword ptr [r10+7200]
        mov     ecx, dword ptr [r10+7204]
        mov     r8d, dword ptr [r10+7208]
        mov     r9d, dword ptr [r10+7212]
        mov     dword ptr [rsp+540], eax
        mov     dword ptr [rsp+604], ecx
        mov     dword ptr [rsp+668], r8d
        mov     dword ptr [rsp+732], r9d
        vpxord  zmm7, zmm7, zmm11
        vprord  zmm4, zmm4, 7
        vprord  zmm5, zmm5, 7
        vprord  zmm6, zmm6, 7
        vprord  zmm7, zmm7, 7
        vpaddd  zmm0, zmm0, zmm22
        mov     eax, dword ptr [r10+7216]
        mov     ecx, dword ptr [r10+7220]
        mov     r8d, dword ptr [r10+7224]
        mov     r9d, dword ptr [r10+7228]
        mov     dword ptr [rsp+796], eax
        mov     dword ptr [rsp+860], ecx
        mov     dword ptr [rsp+924], r8d
        mov     dword ptr [rsp+988], r9d
        vpaddd  zmm1, zmm1, zmm25
        vpaddd  zmm2, zmm2, zmm27
        vpaddd  zmm3, zmm3, zmm24
        vpaddd  zmm0, zmm0, zmm5
        vpaddd  zmm1, zmm1, zmm6
        vpaddd  zmm2, zmm2, zmm7
        vpaddd  zmm3, zmm3, zmm4
        prefetcht0 [r10+8256]
        vpxord  zmm15, zmm15, zmm0
        vpxord  zmm12, zmm12, zmm1
        vpxord  zmm13, zmm13, zmm2
        vpxord  zmm14, zmm14, zmm3
        vprord  zmm15, zmm15, 16
        vprord  zmm12, zmm12, 16
        vprord  zmm13, zmm13, 16
        mov     eax, dword ptr [r10+8192]
        mov     ecx, dword ptr [r10+8196]
        mov     r8d, dword ptr [r10+8200]
        mov     r9d, dword ptr [r10+8204]
        mov     dword ptr [rsp+32], eax
        mov     dword ptr [rsp+96], ecx
        mov     dword ptr [rsp+160], r8d
        mov     dword ptr [rsp+224], r9d
        vprord  zmm14, zmm14, 16
        vpaddd  zmm10, zmm10, zmm15
        vpaddd  zmm11, zmm11, zmm12
        vpaddd  zmm8, zmm8, zmm13
        vpaddd  zmm9, zmm9, zmm14
        vpxord  zmm5, zmm5, zmm10
        vpxord  zmm6, zmm6, zmm11
        mov     eax, dword ptr [r10+8208]
        mov     ecx, dword ptr [r10+8212]
        mov     r8d, dword ptr [r10+8216]
        mov     r9d, dword ptr [r10+8220]
        mov     dword ptr [rsp+288], eax
        mov     dword ptr [rsp+352], ecx
        mov     dword ptr [rsp+416], r8d
        mov     dword ptr [rsp+480], r9d
        vpxord  zmm7, zmm7, zmm8
        vpxord  zmm4, zmm4, zmm9
        vprord  zmm5, zmm5, 12
        vprord  zmm6, zmm6, 12
        vprord  zmm7, zmm7, 12
        vprord  zmm4, zmm4, 12
        vpaddd  zmm0, zmm0, zmm21
        mov     eax, dword ptr [r10+8224]
        mov     ecx, dword ptr [r10+8228]
        mov     r8d, dword ptr [r10+8232]
        mov     r9d, dword ptr [r10+8236]
        mov     dword ptr [rsp+544], eax
        mov     dword ptr [rsp+608], ecx
        mov     dword ptr [rsp+672], r8d
        mov     dword ptr [rsp+736], r9d
        vpaddd  zmm1, zmm1, zmm16
        vpaddd  zmm2, zmm2, zmm31
        vpaddd  zmm3, zmm3, zmm17
        vpaddd  zmm0, zmm0, zmm5
        vpaddd  zmm1, zmm1, zmm6
        vpaddd  zmm2, zmm2, zmm7
        vpaddd  zmm3, zmm3, zmm4
        mov     eax, dword ptr [r10+8240]
        mov     ecx, dword ptr [r10+8244]
        mov     r8d, dword ptr [r10+8248]
        mov     r9d, dword ptr [r10+8252]
        mov     dword ptr [rsp+800], eax
        mov     dword ptr [rsp+864], ecx
        mov     dword ptr [rsp+928], r8d
        mov     dword ptr [rsp+992], r9d
        vpxord  zmm15, zmm15, zmm0
        vpxord  zmm12, zmm12, zmm1
        vpxord  zmm13, zmm13, zmm2
        vpxord  zmm14, zmm14, zmm3
        vprord  zmm15, zmm15, 8
        vprord  zmm12, zmm12, 8
        vprord  zmm13, zmm13, 8
        prefetcht0 [r10+9280]
        vprord  zmm14, zmm14, 8
        vpaddd  zmm10, zmm10, zmm15
        vpaddd  zmm11, zmm11, zmm12
        vpaddd  zmm8, zmm8, zmm13
        vpaddd  zmm9, zmm9, zmm14
        vpxord  zmm5, zmm5, zmm10
        vpxord  zmm6, zmm6, zmm11
        mov     eax, dword ptr [r10+9216]
        mov     ecx, dword ptr [r10+9220]
        mov     r8d, dword ptr [r10+9224]
        mov     r9d, dword ptr [r10+9228]
        mov     dword ptr [rsp+36], eax
        mov     dword ptr [rsp+100], ecx
        mov     dword ptr [rsp+164], r8d
        mov     dword ptr [rsp+228], r9d
        vpxord  zmm7, zmm7, zmm8
        vpxord  zmm4, zmm4, zmm9
        vprord  zmm5, zmm5, 7
        vprord  zmm6, zmm6, 7
        vprord  zmm7, zmm7, 7
        vprord  zmm4, zmm4, 7
        vpaddd  zmm0, zmm0, zmm26
        mov     eax, dword ptr [r10+9232]
        mov     ecx, dword ptr [r10+9236]
        mov     r8d, dword ptr [r10+9240]
        mov     r9d, dword ptr [r10+9244]
        mov     dword ptr [rsp+292], eax
        mov     dword ptr [rsp+356], ecx
        mov     dword ptr [rsp+420], r8d
        mov     dword ptr [rsp+484], r9d
        vpaddd  zmm1, zmm1, zmm28
        vpaddd  zmm2, zmm2, zmm30
        vpaddd  zmm3, zmm3, zmm29
        vpaddd  zmm0, zmm0, zmm4
        vpaddd  zmm1, zmm1, zmm5
        vpaddd  zmm2, zmm2, zmm6
        vpaddd  zmm3, zmm3, zmm7
        mov     eax, dword ptr [r10+9248]
        mov     ecx, dword ptr [r10+9252]
        mov     r8d, dword ptr [r10+9256]
        mov     r9d, dword ptr [r10+9260]
        mov     dword ptr [rsp+548], eax
        mov     dword ptr [rsp+612], ecx
        mov     dword ptr [rsp+676], r8d
        mov     dword ptr [rsp+740], r9d
        vpxord  zmm12, zmm12, zmm0
        vpxord  zmm13, zmm13, zmm1
        vpxord  zmm14, zmm14, zmm2
        vpxord  zmm15, zmm15, zmm3
        vprord  zmm12, zmm12, 16
        vprord  zmm13, zmm13, 16
        vprord  zmm14, zmm14, 16
        mov     eax, dword ptr [r10+9264]
        mov     ecx, dword ptr [r10+9268]
        mov     r8d, dword ptr [r10+9272]
        mov     r9d, dword ptr [r10+9276]
        mov     dword ptr [rsp+804], eax
        mov     dword ptr [rsp+868], ecx
        mov     dword ptr [rsp+932], r8d
        mov     dword ptr [rsp+996], r9d
        vprord  zmm15, zmm15, 16
        vpaddd  zmm8, zmm8, zmm12
        vpaddd  zmm9, zmm9, zmm13
        vpaddd  zmm10, zmm10, zmm14
        vpaddd  zmm11, zmm11, zmm15
        vpxord  zmm4, zmm4, zmm8
        vpxord  zmm5, zmm5, zmm9
        prefetcht0 [r10+10304]
        vpxord  zmm6, zmm6, zmm10
        vpxord  zmm7, zmm7, zmm11
        vprord  zmm4, zmm4, 12
        vprord  zmm5, zmm5, 12
        vprord  zmm6, zmm6, 12
        vprord  zmm7, zmm7, 12
        vpaddd  zmm0, zmm0, zmm23
        mov     eax, dword ptr [r10+10240]
        mov     ecx, dword ptr [r10+10244]
        mov     r8d, dword ptr [r10+10248]
        mov     r9d, dword ptr [r10+10252]
        mov     dword ptr [rsp+40], eax
        mov     dword ptr [rsp+104], ecx
        mov     dword ptr [rsp+168], r8d
        mov     dword ptr [rsp+232], r9d
        vpaddd  zmm1, zmm1, zmm25
        vpaddd  zmm2, zmm2, zmm19
        vpaddd  zmm3, zmm3, zmm31
        vpaddd  zmm0, zmm0, zmm4
        vpaddd  zmm1, zmm1, zmm5
        vpaddd  zmm2, zmm2, zmm6
        vpaddd  zmm3, zmm3, zmm7
        mov     eax, dword ptr [r10+10256]
        mov     ecx, dword ptr [r10+10260]
        mov     r8d, dword ptr [r10+10264]
        mov     r9d, dword ptr [r10+10268]
        mov     dword ptr [rsp+296], eax
        mov     dword ptr [rsp+360], ecx
        mov     dword ptr [rsp+424], r8d
        mov     dword ptr [rsp+488], r9d
        vpxord  zmm12, zmm12, zmm0
        vpxord  zmm13, zmm13, zmm1
        vpxord  zmm14, zmm14, zmm2
        vpxord  zmm15, zmm15, zmm3
        vprord  zmm12, zmm12, 8
        vprord  zmm13, zmm13, 8
        vprord  zmm14, zmm14, 8
        mov     eax, dword ptr [r10+10272]
        mov     ecx, dword ptr [r10+10276]
        mov     r8d, dword ptr [r10+10280]
        mov     r9d, dword ptr [r10+10284]
        mov     dword ptr [rsp+552], eax
        mov     dword ptr [rsp+616], ecx
        mov     dword ptr [rsp+680], r8d
        mov     dword ptr [rsp+744], r9d
        vprord  zmm15, zmm15, 8
        vpaddd  zmm8, zmm8, zmm12
        vpaddd  zmm9, zmm9, zmm13
        vpaddd  zmm10, zmm10, zmm14
        vpaddd  zmm11, zmm11, zmm15
        vpxord  zmm4, zmm4, zmm8
        vpxord  zmm5, zmm5, zmm9
        mov     eax, dword ptr [r10+10288]
        mov     ecx, dword ptr [r10+10292]
        mov     r8d, dword ptr [r10+10296]
        mov     r9d, dword ptr [r10+10300]
        mov     dword ptr [rsp+808], eax
        mov     dword ptr [rsp+872], ecx
        mov     dword ptr [rsp+936], r8d
        mov     dword ptr [rsp+1000], r9d
        vpxord  zmm6, zmm6, zmm10
        vpxord  zmm7, zmm7, zmm11
        vprord  zmm4, zmm4, 7
        vprord  zmm5, zmm5, 7
        vprord  zmm6, zmm6, 7
        vprord  zmm7, zmm7, 7
        vpaddd  zmm0, zmm0, zmm20
        prefetcht0 [r10+11328]
        vpaddd  zmm1, zmm1, zmm27
        vpaddd  zmm2, zmm2, zmm21
        vpaddd  zmm3, zmm3, zmm17
        vpaddd  zmm0, zmm0, zmm5
        vpaddd  zmm1, zmm1, zmm6
        vpaddd  zmm2, zmm2, zmm7
        vpaddd  zmm3, zmm3, zmm4
        mov     eax, dword ptr [r10+11264]
        mov     ecx, dword ptr [r10+11268]
        mov     r8d, dword ptr [r10+11272]
        mov     r9d, dword ptr [r10+11276]
        mov     dword ptr [rsp+44], eax
        mov     dword ptr [rsp+108], ecx
        mov     dword ptr [rsp+172], r8d
        mov     dword ptr [rsp+236], r9d
        vpxord  zmm15, zmm15, zmm0
        vpxord  zmm12, zmm12, zmm1
        vpxord  zmm13, zmm13, zmm2
        vpxord  zmm14, zmm14, zmm3
        vprord  zmm15, zmm15, 16
        vprord  zmm12, zmm12, 16
        vprord  zmm13, zmm13, 16
        mov     eax, dword ptr [r10+11280]
        mov     ecx, dword ptr [r10+11284]
        mov     r8d, dword ptr [r10+11288]
        mov     r9d, dword ptr [r10+11292]
        mov     dword ptr [rsp+300], eax
        mov     dword ptr [rsp+364], ecx
        mov     dword ptr [rsp+428], r8d
        mov     dword ptr [rsp+492], r9d
        vprord  zmm14, zmm14, 16
        vpaddd  zmm10, zmm10, zmm15
        vpaddd  zmm11, zmm11, zmm12
        vpaddd  zmm8, zmm8, zmm13
        vpaddd  zmm9, zmm9, zmm14
        vpxord  zmm5, zmm5, zmm10
        vpxord  zmm6, zmm6, zmm11
        mov     eax, dword ptr [r10+11296]
        mov     ecx, dword ptr [r10+11300]
        mov     r8d, dword ptr [r10+11304]
        mov     r9d, dword ptr [r10+11308]
        mov     dword ptr [rsp+556], eax
        mov     dword ptr [rsp+620], ecx
        mov     dword ptr [rsp+684], r8d
        mov     dword ptr [rsp+748], r9d
        vpxord  zmm7, zmm7, zmm8
        vpxord  zmm4, zmm4, zmm9
        vprord  zmm5, zmm5, 12
        vprord  zmm6, zmm6, 12
        vprord  zmm7, zmm7, 12
        vprord  zmm4, zmm4, 12
        vpaddd  zmm0, zmm0, zmm16
        mov     eax, dword ptr [r10+11312]
        mov     ecx, dword ptr [r10+11316]
        mov     r8d, dword ptr [r10+11320]
        mov     r9d, dword ptr [r10+11324]
        mov     dword ptr [rsp+812], eax
        mov     dword ptr [rsp+876], ecx
        mov     dword ptr [rsp+940], r8d
        mov     dword ptr [rsp+1004], r9d
        vpaddd  zmm1, zmm1, zmm18
        vpaddd  zmm2, zmm2, zmm24
        vpaddd  zmm3, zmm3, zmm22
        vpaddd  zmm0, zmm0, zmm5
        vpaddd  zmm1, zmm1, zmm6
        vpaddd  zmm2, zmm2, zmm7
        vpaddd  zmm3, zmm3, zmm4
        prefetcht0 [r10+12352]
        vpxord  zmm15, zmm15, zmm0
        vpxord  zmm12, zmm12, zmm1
        vpxord  zmm13, zmm13, zmm2
        vpxord  zmm14, zmm14, zmm3
        vprord  zmm15, zmm15, 8
        vprord  zmm12, zmm12, 8
        vprord  zmm13, zmm13, 8
        mov     eax, dword ptr [r10+12288]
        mov     ecx, dword ptr [r10+12292]
        mov     r8d, dword ptr [r10+12296]
        mov     r9d, dword ptr [r10+12300]
        mov     dword ptr [rsp+48], eax
        mov     dword ptr [rsp+112], ecx
        mov     dword ptr [rsp+176], r8d
        mov     dword ptr [rsp+240], r9d
        vprord  zmm14, zmm14, 8
        vpaddd  zmm10, zmm10, zmm15
        vpaddd  zmm11, zmm11, zmm12
        vpaddd  zmm8, zmm8, zmm13
        vpaddd  zmm9, zmm9, zmm14
        vpxord  zmm5, zmm5, zmm10
        vpxord  zmm6, zmm6, zmm11
        mov     eax, dword ptr [r10+12304]
        mov     ecx, dword ptr [r10+12308]
        mov     r8d, dword ptr [r10+12312]
        mov     r9d, dword ptr [r10+12316]
        mov     dword ptr [rsp+304], eax
        mov     dword ptr [rsp+368], ecx
        mov     dword ptr [rsp+432], r8d
        mov     dword ptr [rsp+496], r9d
        vpxord  zmm7, zmm7, zmm8
        vpxord  zmm4, zmm4, zmm9
        vprord  zmm5, zmm5, 7
        vprord  zmm6, zmm6, 7
        vprord  zmm7, zmm7, 7
        vprord  zmm4, zmm4, 7
        vpaddd  zmm0, zmm0, zmm28
        mov     eax, dword ptr [r10+12320]
        mov     ecx, dword ptr [r10+12324]
        mov     r8d, dword ptr [r10+12328]
        mov     r9d, dword ptr [r10+12332]
        mov     dword ptr [rsp+560], eax
        mov     dword ptr [rsp+624], ecx
        mov     dword ptr [rsp+688], r8d
        mov     dword ptr [rsp+752], r9d
        vpaddd  zmm1, zmm1, zmm25
        vpaddd  zmm2, zmm2, zmm31
        vpaddd  zmm3, zmm3, zmm30
        vpaddd  zmm0, zmm0, zmm4
        vpaddd  zmm1, zmm1, zmm5
        vpaddd  zmm2, zmm2, zmm6
        vpaddd  zmm3, zmm3, zmm7
        mov     eax, dword ptr [r10+12336]
        mov     ecx, dword ptr [r10+12340]
        mov     r8d, dword ptr [r10+12344]
        mov     r9d, dword ptr [r10+12348]
        mov     dword ptr [rsp+816], eax
        mov     dword ptr [rsp+880], ecx
        mov     dword ptr [rsp+944], r8d
        mov     dword ptr [rsp+1008], r9d
        vpxord  zmm12, zmm12, zmm0
        vpxord  zmm13, zmm13, zmm1
        vpxord  zmm14, zmm14, zmm2
        vpxord  zmm15, zmm15, zmm3
        vprord  zmm12, zmm12, 16
        vprord  zmm13, zmm13, 16
        vprord  zmm14, zmm14, 16
        prefetcht0 [r10+13376]
        vprord  zmm15, zmm15, 16
        vpaddd  zmm8, zmm8, zmm12
        vpaddd  zmm9, zmm9, zmm13
        vpaddd  zmm10, zmm10, zmm14
        vpaddd  zmm11, zmm11, zmm15
        vpxord  zmm4, zmm4, zmm8
        vpxord  zmm5, zmm5, zmm9
        mov     eax, dword ptr [r10+13312]
        mov     ecx, dword ptr [r10+13316]
        mov     r8d, dword ptr [r10+13320]
        mov     r9d, dword ptr [r10+13324]
        mov     dword ptr [rsp+52], eax
        mov     dword ptr [rsp+116], ecx
        mov     dword ptr [rsp+180], r8d
        mov     dword ptr [rsp+244], r9d
        vpxord  zmm6, zmm6, zmm10
        vpxord  zmm7, zmm7, zmm11
        vprord  zmm4, zmm4, 12
        vprord  zmm5, zmm5, 12
        vprord  zmm6, zmm6, 12
        vprord  zmm7, zmm7, 12
        vpaddd  zmm0, zmm0, zmm29
        mov     eax, dword ptr [r10+13328]
        mov     ecx, dword ptr [r10+13332]
        mov     r8d, dword ptr [r10+13336]
        mov     r9d, dword ptr [r10+13340]
        mov     dword ptr [rsp+308], eax
        mov     dword ptr [rsp+372], ecx
        mov     dword ptr [rsp+436], r8d
        mov     dword ptr [rsp+500], r9d
        vpaddd  zmm1, zmm1, zmm27
        vpaddd  zmm2, zmm2, zmm26
        vpaddd  zmm3, zmm3, zmm24
        vpaddd  zmm0, zmm0, zmm4
        vpaddd  zmm1, zmm1, zmm5
        vpaddd  zmm2, zmm2, zmm6
        vpaddd  zmm3, zmm3, zmm7
        mov     eax, dword ptr [r10+13344]
        mov     ecx, dword ptr [r10+13348]
        mov     r8d, dword ptr [r10+13352]
        mov     r9d, dword ptr [r10+13356]
        mov     dword ptr [rsp+564], eax
        mov     dword ptr [rsp+628], ecx
        mov     dword ptr [rsp+692], r8d
        mov     dword ptr [rsp+756], r9d
        vpxord  zmm12, zmm12, zmm0
        vpxord  zmm13, zmm13, zmm1
        vpxord  zmm14, zmm14, zmm2
        vpxord  zmm15, zmm15, zmm3
        vprord  zmm12, zmm12, 8
        vprord  zmm13, zmm13, 8
        vprord  zmm14, zmm14, 8
        mov     eax, dword ptr [r10+13360]
        mov     ecx, dword ptr [r10+13364]
        mov     r8d, dword ptr [r10+13368]
        mov     r9d, dword ptr [r10+13372]
        mov     dword ptr [rsp+820], eax
        mov     dword ptr [rsp+884], ecx
        mov     dword ptr [rsp+948], r8d
        mov     dword ptr [rsp+1012], r9d
        vprord  zmm15, zmm15, 8
        vpaddd  zmm8, zmm8, zmm12
        vpaddd  zmm9, zmm9, zmm13
        vpaddd  zmm10, zmm10, zmm14
        vpaddd  zmm11, zmm11, zmm15
        vpxord  zmm4, zmm4, zmm8
        vpxord  zmm5, zmm5, zmm9
        prefetcht0 [r10+14400]
        vpxord  zmm6, zmm6, zmm10
        vpxord  zmm7, zmm7, zmm11
        vprord  zmm4, zmm4, 7
        vprord  zmm5, zmm5, 7
        vprord  zmm6, zmm6, 7
        vprord  zmm7, zmm7, 7
        vpaddd  zmm0, zmm0, zmm23
        mov     eax, dword ptr [r10+14336]
        mov     ecx, dword ptr [r10+14340]
        mov     r8d, dword ptr [r10+14344]
        mov     r9d, dword ptr [r10+14348]
        mov     dword ptr [rsp+56], eax
        mov     dword ptr [rsp+120], ecx
        mov     dword ptr [rsp+184], r8d
        mov     dword ptr [rsp+248], r9d
        vpaddd  zmm1, zmm1, zmm21
        vpaddd  zmm2, zmm2, zmm16
        vpaddd  zmm3, zmm3, zmm22
        vpaddd  zmm0, zmm0, zmm5
        vpaddd  zmm1, zmm1, zmm6
        vpaddd  zmm2, zmm2, zmm7
        vpaddd  zmm3, zmm3, zmm4
        mov     eax, dword ptr [r10+14352]
        mov     ecx, dword ptr [r10+14356]
        mov     r8d, dword ptr [r10+14360]
        mov     r9d, dword ptr [r10+14364]
        mov     dword ptr [rsp+312], eax
        mov     dword ptr [rsp+376], ecx
        mov     dword ptr [rsp+440], r8d
        mov     dword ptr [rsp+504], r9d
        vpxord  zmm15, zmm15, zmm0
        vpxord  zmm12, zmm12, zmm1
        vpxord  zmm13, zmm13, zmm2
        vpxord  zmm14, zmm14, zmm3
        vprord  zmm15, zmm15, 16
        vprord  zmm12, zmm12, 16
        vprord  zmm13, zmm13, 16
        mov     eax, dword ptr [r10+14368]
        mov     ecx, dword ptr [r10+14372]
        mov     r8d, dword ptr [r10+14376]
        mov     r9d, dword ptr [r10+14380]
        mov     dword ptr [rsp+568], eax
        mov     dword ptr [rsp+632], ecx
        mov     dword ptr [rsp+696], r8d
        mov     dword ptr [rsp+760], r9d
        vprord  zmm14, zmm14, 16
        vpaddd  zmm10, zmm10, zmm15
        vpaddd  zmm11, zmm11, zmm12
        vpaddd  zmm8, zmm8, zmm13
        vpaddd  zmm9, zmm9, zmm14
        vpxord  zmm5, zmm5, zmm10
        vpxord  zmm6, zmm6, zmm11
        mov     eax, dword ptr [r10+14384]
        mov     ecx, dword ptr [r10+14388]
        mov     r8d, dword ptr [r10+14392]
        mov     r9d, dword ptr [r10+14396]
        mov     dword ptr [rsp+824], eax
        mov     dword ptr [rsp+888], ecx
        mov     dword ptr [rsp+952], r8d
        mov     dword ptr [rsp+1016], r9d
        vpxord  zmm7, zmm7, zmm8
        vpxord  zmm4, zmm4, zmm9
        vprord  zmm5, zmm5, 12
        vprord  zmm6, zmm6, 12
        vprord  zmm7, zmm7, 12
        vprord  zmm4, zmm4, 12
        vpaddd  zmm0, zmm0, zmm18
        prefetcht0 [r10+15424]
        vpaddd  zmm1, zmm1, zmm19
        vpaddd  zmm2, zmm2, zmm17
        vpaddd  zmm3, zmm3, zmm20
        vpaddd  zmm0, zmm0, zmm5
        vpaddd  zmm1, zmm1, zmm6
        vpaddd  zmm2, zmm2, zmm7
        vpaddd  zmm3, zmm3, zmm4
        mov     eax, dword ptr [r10+15360]
        mov     ecx, dword ptr [r10+15364]
        mov     r8d, dword ptr [r10+15368]
        mov     r9d, dword ptr [r10+15372]
        mov     dword ptr [rsp+60], eax
        mov     dword ptr [rsp+124], ecx
        mov     dword ptr [rsp+188], r8d
        mov     dword ptr [rsp+252], r9d
        vpxord  zmm15, zmm15, zmm0
        vpxord  zmm12, zmm12, zmm1
        vpxord  zmm13, zmm13, zmm2
        vpxord  zmm14, zmm14, zmm3
        vprord  zmm15, zmm15, 8
        vprord  zmm12, zmm12, 8
        vprord  zmm13, zmm13, 8
        mov     eax, dword ptr [r10+15376]
        mov     ecx, dword ptr [r10+15380]
        mov     r8d, dword ptr [r10+15384]
        mov     r9d, dword ptr [r10+15388]
        mov     dword ptr [rsp+316], eax
        mov     dword ptr [rsp+380], ecx
        mov     dword ptr [rsp+444], r8d
        mov     dword ptr [rsp+508], r9d
        vprord  zmm14, zmm14, 8
        vpaddd  zmm10, zmm10, zmm15
        vpaddd  zmm11, zmm11, zmm12
        vpaddd  zmm8, zmm8, zmm13
        vpaddd  zmm9, zmm9, zmm14
        vpxord  zmm5, zmm5, zmm10
        vpxord  zmm6, zmm6, zmm11
        mov     eax, dword ptr [r10+15392]
        mov     ecx, dword ptr [r10+15396]
        mov     r8d, dword ptr [r10+15400]
        mov     r9d, dword ptr [r10+15404]
        mov     dword ptr [rsp+572], eax
        mov     dword ptr [rsp+636], ecx
        mov     dword ptr [rsp+700], r8d
        mov     dword ptr [rsp+764], r9d
        vpxord  zmm7, zmm7, zmm8
        vpxord  zmm4, zmm4, zmm9
        vprord  zmm5, zmm5, 7
        vprord  zmm6, zmm6, 7
        vprord  zmm7, zmm7, 7
        vprord  zmm4, zmm4, 7
        mov     eax, dword ptr [r10+15408]
        mov     ecx, dword ptr [r10+15412]
        mov     r8d, dword ptr [r10+15416]
        mov     r9d, dword ptr [r10+15420]
        mov     dword ptr [rsp+828], eax
        mov     dword ptr [rsp+892], ecx
        mov     dword ptr [rsp+956], r8d
        mov     dword ptr [rsp+1020], r9d
        vpaddd  zmm0, zmm0, zmm25
        vpaddd  zmm1, zmm1, zmm27
        vpaddd  zmm2, zmm2, zmm24
        vpaddd  zmm3, zmm3, zmm31
        vpaddd  zmm0, zmm0, zmm4
        vpaddd  zmm1, zmm1, zmm5
        vpaddd  zmm2, zmm2, zmm6
        vpaddd  zmm3, zmm3, zmm7
        vpxord  zmm12, zmm12, zmm0
        vpxord  zmm13, zmm13, zmm1
        vpxord  zmm14, zmm14, zmm2
        vpxord  zmm15, zmm15, zmm3
        vprord  zmm12, zmm12, 16
        vprord  zmm13, zmm13, 16
        vprord  zmm14, zmm14, 16
        vprord  zmm15, zmm15, 16
        vpaddd  zmm8, zmm8, zmm12
        vpaddd  zmm9, zmm9, zmm13
        vpaddd  zmm10, zmm10, zmm14
        vpaddd  zmm11, zmm11, zmm15
        vpxord  zmm4, zmm4, zmm8
        vpxord  zmm5, zmm5, zmm9
        vpxord  zmm6, zmm6, zmm10
        vpxord  zmm7, zmm7, zmm11
        vprord  zmm4, zmm4, 12
        vprord  zmm5, zmm5, 12
        vprord  zmm6, zmm6, 12
        vprord  zmm7, zmm7, 12
        vpaddd  zmm0, zmm0, zmm30
        vpaddd  zmm1, zmm1, zmm21
        vpaddd  zmm2, zmm2, zmm28
        vpaddd  zmm3, zmm3, zmm17
        vpaddd  zmm0, zmm0, zmm4
        vpaddd  zmm1, zmm1, zmm5
        vpaddd  zmm2, zmm2, zmm6
        vpaddd  zmm3, zmm3, zmm7
        vpxord  zmm12, zmm12, zmm0
        vpxord  zmm13, zmm13, zmm1
        vpxord  zmm14, zmm14, zmm2
        vpxord  zmm15, zmm15, zmm3
        vprord  zmm12, zmm12, 8
        vprord  zmm13, zmm13, 8
        vprord  zmm14, zmm14, 8
        vprord  zmm15, zmm15, 8
        vpaddd  zmm8, zmm8, zmm12
        vpaddd  zmm9, zmm9, zmm13
        vpaddd  zmm10, zmm10, zmm14
        vpaddd  zmm11, zmm11, zmm15
        vpxord  zmm4, zmm4, zmm8
        vpxord  zmm5, zmm5, zmm9
        vpxord  zmm6, zmm6, zmm10
        vpxord  zmm7, zmm7, zmm11
        vprord  zmm4, zmm4, 7
        vprord  zmm5, zmm5, 7
        vprord  zmm6, zmm6, 7
        vprord  zmm7, zmm7, 7
        vpaddd  zmm0, zmm0, zmm29
        vpaddd  zmm1, zmm1, zmm16
        vpaddd  zmm2, zmm2, zmm18
        vpaddd  zmm3, zmm3, zmm20
        vpaddd  zmm0, zmm0, zmm5
        vpaddd  zmm1, zmm1, zmm6
        vpaddd  zmm2, zmm2, zmm7
        vpaddd  zmm3, zmm3, zmm4
        vpxord  zmm15, zmm15, zmm0
        vpxord  zmm12, zmm12, zmm1
        vpxord  zmm13, zmm13, zmm2
        vpxord  zmm14, zmm14, zmm3
        vprord  zmm15, zmm15, 16
        vprord  zmm12, zmm12, 16
        vprord  zmm13, zmm13, 16
        vprord  zmm14, zmm14, 16
        vpaddd  zmm10, zmm10, zmm15
        vpaddd  zmm11, zmm11, zmm12
        vpaddd  zmm8, zmm8, zmm13
        vpaddd  zmm9, zmm9, zmm14
        vpxord  zmm5, zmm5, zmm10
        vpxord  zmm6, zmm6, zmm11
        vpxord  zmm7, zmm7, zmm8
        vpxord  zmm4, zmm4, zmm9
        vprord  zmm5, zmm5, 12
        vprord  zmm6, zmm6, 12
        vprord  zmm7, zmm7, 12
        vprord  zmm4, zmm4, 12
        vpaddd  zmm0, zmm0, zmm19
        vpaddd  zmm1, zmm1, zmm26
        vpaddd  zmm2, zmm2, zmm22
        vpaddd  zmm3, zmm3, zmm23
        vpaddd  zmm0, zmm0, zmm5
        vpaddd  zmm1, zmm1, zmm6
        vpaddd  zmm2, zmm2, zmm7
        vpaddd  zmm3, zmm3, zmm4
        vpxord  zmm15, zmm15, zmm0
        vpxord  zmm12, zmm12, zmm1
        vpxord  zmm13, zmm13, zmm2
        vpxord  zmm14, zmm14, zmm3
        vprord  zmm15, zmm15, 8
        vprord  zmm12, zmm12, 8
        vprord  zmm13, zmm13, 8
        vprord  zmm14, zmm14, 8
        vpaddd  zmm10, zmm10, zmm15
        vpaddd  zmm11, zmm11, zmm12
        vpaddd  zmm8, zmm8, zmm13
        vpaddd  zmm9, zmm9, zmm14
        vpxord  zmm5, zmm5, zmm10
        vpxord  zmm6, zmm6, zmm11
        vpxord  zmm7, zmm7, zmm8
        vpxord  zmm4, zmm4, zmm9
        vprord  zmm5, zmm5, 7
        vprord  zmm6, zmm6, 7
        vprord  zmm7, zmm7, 7
        vprord  zmm4, zmm4, 7
        vpaddd  zmm0, zmm0, zmm27
        vpaddd  zmm1, zmm1, zmm21
        vpaddd  zmm2, zmm2, zmm17
        vpaddd  zmm3, zmm3, zmm24
        vmovdqa32 zmm27, zmmword ptr [rsp+704]
        vmovdqa32 zmm21, zmmword ptr [rsp+320]
        vmovdqa32 zmm17, zmmword ptr [rsp+64]
        vmovdqa32 zmm24, zmmword ptr [rsp+512]
        vpaddd  zmm0, zmm0, zmm4
        vpaddd  zmm1, zmm1, zmm5
        vpaddd  zmm2, zmm2, zmm6
        vpaddd  zmm3, zmm3, zmm7
        vpxord  zmm12, zmm12, zmm0
        vpxord  zmm13, zmm13, zmm1
        vpxord  zmm14, zmm14, zmm2
        vpxord  zmm15, zmm15, zmm3
        vprord  zmm12, zmm12, 16
        vprord  zmm13, zmm13, 16
        vprord  zmm14, zmm14, 16
        vprord  zmm15, zmm15, 16
        vpaddd  zmm8, zmm8, zmm12
        vpaddd  zmm9, zmm9, zmm13
        vpaddd  zmm10, zmm10, zmm14
        vpaddd  zmm11, zmm11, zmm15
        vpxord  zmm4, zmm4, zmm8
        vpxord  zmm5, zmm5, zmm9
        vpxord  zmm6, zmm6, zmm10
        vpxord  zmm7, zmm7, zmm11
        vprord  zmm4, zmm4, 12
        vprord  zmm5, zmm5, 12
        vprord  zmm6, zmm6, 12
        vprord  zmm7, zmm7, 12
        vpaddd  zmm0, zmm0, zmm31
        vpaddd  zmm1, zmm1, zmm16
        vpaddd  zmm2, zmm2, zmm25
        vpaddd  zmm3, zmm3, zmm22
        vmovdqa32 zmm31, zmmword ptr [rsp+960]
        vmovdqa32 zmm16, zmmword ptr [rsp+0]
        vmovdqa32 zmm25, zmmword ptr [rsp+576]
        vmovdqa32 zmm22, zmmword ptr [rsp+384]
        vpaddd  zmm0, zmm0, zmm4
        vpaddd  zmm1, zmm1, zmm5
        vpaddd  zmm2, zmm2, zmm6
        vpaddd  zmm3, zmm3, zmm7
        vpxord  zmm12, zmm12, zmm0
        vpxord  zmm13, zmm13, zmm1
        vpxord  zmm14, zmm14, zmm2
        vpxord  zmm15, zmm15, zmm3
        vprord  zmm12, zmm12, 8
        vprord  zmm13, zmm13, 8
        vprord  zmm14, zmm14, 8
        vprord  zmm15, zmm15, 8
        vpaddd  zmm8, zmm8, zmm12
        vpaddd  zmm9, zmm9, zmm13
        vpaddd  zmm10, zmm10, zmm14
        vpaddd  zmm11, zmm11, zmm15
        vpxord  zmm4, zmm4, zmm8
        vpxord  zmm5, zmm5, zmm9
        vpxord  zmm6, zmm6, zmm10
        vpxord  zmm7, zmm7, zmm11
        vprord  zmm4, zmm4, 7
        vprord  zmm5, zmm5, 7
        vprord  zmm6, zmm6, 7
        vprord  zmm7, zmm7, 7
        vpaddd  zmm0, zmm0, zmm30
        vpaddd  zmm1, zmm1, zmm18
        vpaddd  zmm2, zmm2, zmm19
        vpaddd  zmm3, zmm3, zmm23
        vmovdqa32 zmm30, zmmword ptr [rsp+896]
        vmovdqa32 zmm18, zmmword ptr [rsp+128]
        vmovdqa32 zmm19, zmmword ptr [rsp+192]
        vmovdqa32 zmm23, zmmword ptr [rsp+448]
        vpaddd  zmm0, zmm0, zmm5
        vpaddd  zmm1, zmm1, zmm6
        vpaddd  zmm2, zmm2, zmm7
        vpaddd  zmm3, zmm3, zmm4
        vpxord  zmm15, zmm15, zmm0
        vpxord  zmm12, zmm12, zmm1
        vpxord  zmm13, zmm13, zmm2
        vpxord  zmm14, zmm14, zmm3
        vprord  zmm15, zmm15, 16
        vprord  zmm12, zmm12, 16
        vprord  zmm13, zmm13, 16
        vprord  zmm14, zmm14, 16
        vpaddd  zmm10, zmm10, zmm15
        vpaddd  zmm11, zmm11, zmm12
        vpaddd  zmm8, zmm8, zmm13
        vpaddd  zmm9, zmm9, zmm14
        vpxord  zmm5, zmm5, zmm10
        vpxord  zmm6, zmm6, zmm11
        vpxord  zmm7, zmm7, zmm8
        vpxord  zmm4, zmm4, zmm9
        vprord  zmm5, zmm5, 12
        vprord  zmm6, zmm6, 12
        vprord  zmm7, zmm7, 12
        vprord  zmm4, zmm4, 12
        vpaddd  zmm0, zmm0, zmm26
        vpaddd  zmm1, zmm1, zmm28
        vpaddd  zmm2, zmm2, zmm20
        vpaddd  zmm3, zmm3, zmm29
        vmovdqa32 zmm26, zmmword ptr [rsp+640]
        vmovdqa32 zmm28, zmmword ptr [rsp+768]
        vmovdqa32 zmm20, zmmword ptr [rsp+256]
        vmovdqa32 zmm29, zmmword ptr [rsp+832]
        vpaddd  zmm0, zmm0, zmm5
        vpaddd  zmm1, zmm1, zmm6
        vpaddd  zmm2, zmm2, zmm7
        vpaddd  zmm3, zmm3, zmm4
        vpxord  zmm15, zmm15, zmm0
        vpxord  zmm12, zmm12, zmm1
        vpxord  zmm13, zmm13, zmm2
        vpxord  zmm14, zmm14, zmm3
        vprord  zmm15, zmm15, 8
        vprord  zmm12, zmm12, 8
        vprord  zmm13, zmm13, 8
        vprord  zmm14, zmm14, 8
        vpaddd  zmm10, zmm10, zmm15
        vpaddd  zmm11, zmm11, zmm12
        vpaddd  zmm8, zmm8, zmm13
        vpaddd  zmm9, zmm9, zmm14
        vpxord  zmm5, zmm5, zmm10
        vpxord  zmm6, zmm6, zmm11
        vpxord  zmm7, zmm7, zmm8
        vpxord  zmm4, zmm4, zmm9
        vprord  zmm5, zmm5, 7
        vprord  zmm6, zmm6, 7
        vprord  zmm7, zmm7, 7
        vprord  zmm4, zmm4, 7
        vpxord  zmm0, zmm0, zmm8
        vpxord  zmm1, zmm1, zmm9
        vpxord  zmm2, zmm2, zmm10
        vpxord  zmm3, zmm3, zmm11
        vpxord  zmm4, zmm4, zmm12
        vpxord  zmm5, zmm5, zmm13
        vpxord  zmm6, zmm6, zmm14
        vpxord  zmm7, zmm7, zmm15
        cmp     rdx, 1024
        je      .Lpipe_grp_store_next
        add     rdx, 64
        cmp     rdx, 1024
        je      .Lpipe_prep_blk15
        mov     dword ptr [rsp+1024], r12d
        lea     r10, [rdi+rdx]
        jmp     .Lpipe_blk_loop
.p2align 5
.Lpipe_prep_blk15:
        mov     dword ptr [rsp+1024], r13d
        cmp     rsi, 16
        je      .Lpipe_last_block
        lea     r10, [rdi+16384]
        jmp     .Lpipe_blk_loop
.p2align 5
.Lpipe_grp_store_next:
        vmovdqu32 zmmword ptr [rbx+0], zmm0
        vmovdqu32 zmmword ptr [rbx+64], zmm1
        vmovdqu32 zmmword ptr [rbx+128], zmm2
        vmovdqu32 zmmword ptr [rbx+192], zmm3
        vmovdqu32 zmmword ptr [rbx+256], zmm4
        vmovdqu32 zmmword ptr [rbx+320], zmm5
        vmovdqu32 zmmword ptr [rbx+384], zmm6
        vmovdqu32 zmmword ptr [rbx+448], zmm7
        add     rdi, 16384
        add     rbx, 512
        sub     rsi, 16
        jmp     .Lpipe_grp_loop
.p2align 5
.Lpipe_last_block:
        vpaddd  zmm0, zmm0, zmm16
        vpaddd  zmm1, zmm1, zmm18
        vpaddd  zmm2, zmm2, zmm20
        vpaddd  zmm3, zmm3, zmm22
        vpaddd  zmm0, zmm0, zmm4
        vpaddd  zmm1, zmm1, zmm5
        vpaddd  zmm2, zmm2, zmm6
        vpaddd  zmm3, zmm3, zmm7
        vpxord  zmm14, zmm2, dword ptr [.Lpipe_BLAKE3_BLOCK_LEN+rip]{{1to16}}
        vpxord  zmm15, zmm3, dword ptr [rsp+1024]{{1to16}}
        vprord  zmm12, zmm0, 16
        vprord  zmm13, zmm1, 16
        vprord  zmm14, zmm14, 16
        vprord  zmm15, zmm15, 16
        vpaddd  zmm8, zmm12, dword ptr [.Lpipe_BLAKE3_IV_0+rip]{{1to16}}
        vpaddd  zmm9, zmm13, dword ptr [.Lpipe_BLAKE3_IV_1+rip]{{1to16}}
        vpaddd  zmm10, zmm14, dword ptr [.Lpipe_BLAKE3_IV_2+rip]{{1to16}}
        vpaddd  zmm11, zmm15, dword ptr [.Lpipe_BLAKE3_IV_3+rip]{{1to16}}
        vpxord  zmm4, zmm4, zmm8
        vpxord  zmm5, zmm5, zmm9
        vpxord  zmm6, zmm6, zmm10
        vpxord  zmm7, zmm7, zmm11
        vprord  zmm4, zmm4, 12
        vprord  zmm5, zmm5, 12
        vprord  zmm6, zmm6, 12
        vprord  zmm7, zmm7, 12
        vpaddd  zmm0, zmm0, zmm17
        vpaddd  zmm1, zmm1, zmm19
        vpaddd  zmm2, zmm2, zmm21
        vpaddd  zmm3, zmm3, zmm23
        vpaddd  zmm0, zmm0, zmm4
        vpaddd  zmm1, zmm1, zmm5
        vpaddd  zmm2, zmm2, zmm6
        vpaddd  zmm3, zmm3, zmm7
        vpxord  zmm12, zmm12, zmm0
        vpxord  zmm13, zmm13, zmm1
        vpxord  zmm14, zmm14, zmm2
        vpxord  zmm15, zmm15, zmm3
        vprord  zmm12, zmm12, 8
        vprord  zmm13, zmm13, 8
        vprord  zmm14, zmm14, 8
        vprord  zmm15, zmm15, 8
        vpaddd  zmm8, zmm8, zmm12
        vpaddd  zmm9, zmm9, zmm13
        vpaddd  zmm10, zmm10, zmm14
        vpaddd  zmm11, zmm11, zmm15
        vpxord  zmm4, zmm4, zmm8
        vpxord  zmm5, zmm5, zmm9
        vpxord  zmm6, zmm6, zmm10
        vpxord  zmm7, zmm7, zmm11
        vprord  zmm4, zmm4, 7
        vprord  zmm5, zmm5, 7
        vprord  zmm6, zmm6, 7
        vprord  zmm7, zmm7, 7
        vpaddd  zmm0, zmm0, zmm24
        vpaddd  zmm1, zmm1, zmm26
        vpaddd  zmm2, zmm2, zmm28
        vpaddd  zmm3, zmm3, zmm30
        vpaddd  zmm0, zmm0, zmm5
        vpaddd  zmm1, zmm1, zmm6
        vpaddd  zmm2, zmm2, zmm7
        vpaddd  zmm3, zmm3, zmm4
        vpxord  zmm15, zmm15, zmm0
        vpxord  zmm12, zmm12, zmm1
        vpxord  zmm13, zmm13, zmm2
        vpxord  zmm14, zmm14, zmm3
        vprord  zmm15, zmm15, 16
        vprord  zmm12, zmm12, 16
        vprord  zmm13, zmm13, 16
        vprord  zmm14, zmm14, 16
        vpaddd  zmm10, zmm10, zmm15
        vpaddd  zmm11, zmm11, zmm12
        vpaddd  zmm8, zmm8, zmm13
        vpaddd  zmm9, zmm9, zmm14
        vpxord  zmm5, zmm5, zmm10
        vpxord  zmm6, zmm6, zmm11
        vpxord  zmm7, zmm7, zmm8
        vpxord  zmm4, zmm4, zmm9
        vprord  zmm5, zmm5, 12
        vprord  zmm6, zmm6, 12
        vprord  zmm7, zmm7, 12
        vprord  zmm4, zmm4, 12
        vpaddd  zmm0, zmm0, zmm25
        vpaddd  zmm1, zmm1, zmm27
        vpaddd  zmm2, zmm2, zmm29
        vpaddd  zmm3, zmm3, zmm31
        vpaddd  zmm0, zmm0, zmm5
        vpaddd  zmm1, zmm1, zmm6
        vpaddd  zmm2, zmm2, zmm7
        vpaddd  zmm3, zmm3, zmm4
        vpxord  zmm15, zmm15, zmm0
        vpxord  zmm12, zmm12, zmm1
        vpxord  zmm13, zmm13, zmm2
        vpxord  zmm14, zmm14, zmm3
        vprord  zmm15, zmm15, 8
        vprord  zmm12, zmm12, 8
        vprord  zmm13, zmm13, 8
        vprord  zmm14, zmm14, 8
        vpaddd  zmm10, zmm10, zmm15
        vpaddd  zmm11, zmm11, zmm12
        vpaddd  zmm8, zmm8, zmm13
        vpaddd  zmm9, zmm9, zmm14
        vpxord  zmm5, zmm5, zmm10
        vpxord  zmm6, zmm6, zmm11
        vpxord  zmm7, zmm7, zmm8
        vpxord  zmm4, zmm4, zmm9
        vprord  zmm5, zmm5, 7
        vprord  zmm6, zmm6, 7
        vprord  zmm7, zmm7, 7
        vprord  zmm4, zmm4, 7
        vpaddd  zmm0, zmm0, zmm18
        vpaddd  zmm1, zmm1, zmm19
        vpaddd  zmm2, zmm2, zmm23
        vpaddd  zmm3, zmm3, zmm20
        vpaddd  zmm0, zmm0, zmm4
        vpaddd  zmm1, zmm1, zmm5
        vpaddd  zmm2, zmm2, zmm6
        vpaddd  zmm3, zmm3, zmm7
        vpxord  zmm12, zmm12, zmm0
        vpxord  zmm13, zmm13, zmm1
        vpxord  zmm14, zmm14, zmm2
        vpxord  zmm15, zmm15, zmm3
        vprord  zmm12, zmm12, 16
        vprord  zmm13, zmm13, 16
        vprord  zmm14, zmm14, 16
        vprord  zmm15, zmm15, 16
        vpaddd  zmm8, zmm8, zmm12
        vpaddd  zmm9, zmm9, zmm13
        vpaddd  zmm10, zmm10, zmm14
        vpaddd  zmm11, zmm11, zmm15
        vpxord  zmm4, zmm4, zmm8
        vpxord  zmm5, zmm5, zmm9
        vpxord  zmm6, zmm6, zmm10
        vpxord  zmm7, zmm7, zmm11
        vprord  zmm4, zmm4, 12
        vprord  zmm5, zmm5, 12
        vprord  zmm6, zmm6, 12
        vprord  zmm7, zmm7, 12
        vpaddd  zmm0, zmm0, zmm22
        vpaddd  zmm1, zmm1, zmm26
        vpaddd  zmm2, zmm2, zmm16
        vpaddd  zmm3, zmm3, zmm29
        vpaddd  zmm0, zmm0, zmm4
        vpaddd  zmm1, zmm1, zmm5
        vpaddd  zmm2, zmm2, zmm6
        vpaddd  zmm3, zmm3, zmm7
        vpxord  zmm12, zmm12, zmm0
        vpxord  zmm13, zmm13, zmm1
        vpxord  zmm14, zmm14, zmm2
        vpxord  zmm15, zmm15, zmm3
        vprord  zmm12, zmm12, 8
        vprord  zmm13, zmm13, 8
        vprord  zmm14, zmm14, 8
        vprord  zmm15, zmm15, 8
        vpaddd  zmm8, zmm8, zmm12
        vpaddd  zmm9, zmm9, zmm13
        vpaddd  zmm10, zmm10, zmm14
        vpaddd  zmm11, zmm11, zmm15
        vpxord  zmm4, zmm4, zmm8
        vpxord  zmm5, zmm5, zmm9
        vpxord  zmm6, zmm6, zmm10
        vpxord  zmm7, zmm7, zmm11
        vprord  zmm4, zmm4, 7
        vprord  zmm5, zmm5, 7
        vprord  zmm6, zmm6, 7
        vprord  zmm7, zmm7, 7
        vpaddd  zmm0, zmm0, zmm17
        vpaddd  zmm1, zmm1, zmm28
        vpaddd  zmm2, zmm2, zmm25
        vpaddd  zmm3, zmm3, zmm31
        vpaddd  zmm0, zmm0, zmm5
        vpaddd  zmm1, zmm1, zmm6
        vpaddd  zmm2, zmm2, zmm7
        vpaddd  zmm3, zmm3, zmm4
        vpxord  zmm15, zmm15, zmm0
        vpxord  zmm12, zmm12, zmm1
        vpxord  zmm13, zmm13, zmm2
        vpxord  zmm14, zmm14, zmm3
        vprord  zmm15, zmm15, 16
        vprord  zmm12, zmm12, 16
        vprord  zmm13, zmm13, 16
        vprord  zmm14, zmm14, 16
        vpaddd  zmm10, zmm10, zmm15
        vpaddd  zmm11, zmm11, zmm12
        vpaddd  zmm8, zmm8, zmm13
        vpaddd  zmm9, zmm9, zmm14
        vpxord  zmm5, zmm5, zmm10
        vpxord  zmm6, zmm6, zmm11
        vpxord  zmm7, zmm7, zmm8
        vpxord  zmm4, zmm4, zmm9
        vprord  zmm5, zmm5, 12
        vprord  zmm6, zmm6, 12
        vprord  zmm7, zmm7, 12
        vprord  zmm4, zmm4, 12
        vpaddd  zmm0, zmm0, zmm27
        vpaddd  zmm1, zmm1, zmm21
        vpaddd  zmm2, zmm2, zmm30
        vpaddd  zmm3, zmm3, zmm24
        vpaddd  zmm0, zmm0, zmm5
        vpaddd  zmm1, zmm1, zmm6
        vpaddd  zmm2, zmm2, zmm7
        vpaddd  zmm3, zmm3, zmm4
        vpxord  zmm15, zmm15, zmm0
        vpxord  zmm12, zmm12, zmm1
        vpxord  zmm13, zmm13, zmm2
        vpxord  zmm14, zmm14, zmm3
        vprord  zmm15, zmm15, 8
        vprord  zmm12, zmm12, 8
        vprord  zmm13, zmm13, 8
        vprord  zmm14, zmm14, 8
        vpaddd  zmm10, zmm10, zmm15
        vpaddd  zmm11, zmm11, zmm12
        vpaddd  zmm8, zmm8, zmm13
        vpaddd  zmm9, zmm9, zmm14
        vpxord  zmm5, zmm5, zmm10
        vpxord  zmm6, zmm6, zmm11
        vpxord  zmm7, zmm7, zmm8
        vpxord  zmm4, zmm4, zmm9
        vprord  zmm5, zmm5, 7
        vprord  zmm6, zmm6, 7
        vprord  zmm7, zmm7, 7
        vprord  zmm4, zmm4, 7
        vpaddd  zmm0, zmm0, zmm19
        vpaddd  zmm1, zmm1, zmm26
        vpaddd  zmm2, zmm2, zmm29
        vpaddd  zmm3, zmm3, zmm23
        vpaddd  zmm0, zmm0, zmm4
        vpaddd  zmm1, zmm1, zmm5
        vpaddd  zmm2, zmm2, zmm6
        vpaddd  zmm3, zmm3, zmm7
        vpxord  zmm12, zmm12, zmm0
        vpxord  zmm13, zmm13, zmm1
        vpxord  zmm14, zmm14, zmm2
        vpxord  zmm15, zmm15, zmm3
        vprord  zmm12, zmm12, 16
        vprord  zmm13, zmm13, 16
        vprord  zmm14, zmm14, 16
        vprord  zmm15, zmm15, 16
        vpaddd  zmm8, zmm8, zmm12
        vpaddd  zmm9, zmm9, zmm13
        vpaddd  zmm10, zmm10, zmm14
        vpaddd  zmm11, zmm11, zmm15
        vpxord  zmm4, zmm4, zmm8
        vpxord  zmm5, zmm5, zmm9
        vpxord  zmm6, zmm6, zmm10
        vpxord  zmm7, zmm7, zmm11
        vprord  zmm4, zmm4, 12
        vprord  zmm5, zmm5, 12
        vprord  zmm6, zmm6, 12
        vprord  zmm7, zmm7, 12
        vpaddd  zmm0, zmm0, zmm20
        vpaddd  zmm1, zmm1, zmm28
        vpaddd  zmm2, zmm2, zmm18
        vpaddd  zmm3, zmm3, zmm30
        vpaddd  zmm0, zmm0, zmm4
        vpaddd  zmm1, zmm1, zmm5
        vpaddd  zmm2, zmm2, zmm6
        vpaddd  zmm3, zmm3, zmm7
        vpxord  zmm12, zmm12, zmm0
        vpxord  zmm13, zmm13, zmm1
        vpxord  zmm14, zmm14, zmm2
        vpxord  zmm15, zmm15, zmm3
        vprord  zmm12, zmm12, 8
        vprord  zmm13, zmm13, 8
        vprord  zmm14, zmm14, 8
        vprord  zmm15, zmm15, 8
        vpaddd  zmm8, zmm8, zmm12
        vpaddd  zmm9, zmm9, zmm13
        vpaddd  zmm10, zmm10, zmm14
        vpaddd  zmm11, zmm11, zmm15
        vpxord  zmm4, zmm4, zmm8
        vpxord  zmm5, zmm5, zmm9
        vpxord  zmm6, zmm6, zmm10
        vpxord  zmm7, zmm7, zmm11
        vprord  zmm4, zmm4, 7
        vprord  zmm5, zmm5, 7
        vprord  zmm6, zmm6, 7
        vprord  zmm7, zmm7, 7
        vpaddd  zmm0, zmm0, zmm22
        vpaddd  zmm1, zmm1, zmm25
        vpaddd  zmm2, zmm2, zmm27
        vpaddd  zmm3, zmm3, zmm24
        vpaddd  zmm0, zmm0, zmm5
        vpaddd  zmm1, zmm1, zmm6
        vpaddd  zmm2, zmm2, zmm7
        vpaddd  zmm3, zmm3, zmm4
        vpxord  zmm15, zmm15, zmm0
        vpxord  zmm12, zmm12, zmm1
        vpxord  zmm13, zmm13, zmm2
        vpxord  zmm14, zmm14, zmm3
        vprord  zmm15, zmm15, 16
        vprord  zmm12, zmm12, 16
        vprord  zmm13, zmm13, 16
        vprord  zmm14, zmm14, 16
        vpaddd  zmm10, zmm10, zmm15
        vpaddd  zmm11, zmm11, zmm12
        vpaddd  zmm8, zmm8, zmm13
        vpaddd  zmm9, zmm9, zmm14
        vpxord  zmm5, zmm5, zmm10
        vpxord  zmm6, zmm6, zmm11
        vpxord  zmm7, zmm7, zmm8
        vpxord  zmm4, zmm4, zmm9
        vprord  zmm5, zmm5, 12
        vprord  zmm6, zmm6, 12
        vprord  zmm7, zmm7, 12
        vprord  zmm4, zmm4, 12
        vpaddd  zmm0, zmm0, zmm21
        vpaddd  zmm1, zmm1, zmm16
        vpaddd  zmm2, zmm2, zmm31
        vpaddd  zmm3, zmm3, zmm17
        vpaddd  zmm0, zmm0, zmm5
        vpaddd  zmm1, zmm1, zmm6
        vpaddd  zmm2, zmm2, zmm7
        vpaddd  zmm3, zmm3, zmm4
        vpxord  zmm15, zmm15, zmm0
        vpxord  zmm12, zmm12, zmm1
        vpxord  zmm13, zmm13, zmm2
        vpxord  zmm14, zmm14, zmm3
        vprord  zmm15, zmm15, 8
        vprord  zmm12, zmm12, 8
        vprord  zmm13, zmm13, 8
        vprord  zmm14, zmm14, 8
        vpaddd  zmm10, zmm10, zmm15
        vpaddd  zmm11, zmm11, zmm12
        vpaddd  zmm8, zmm8, zmm13
        vpaddd  zmm9, zmm9, zmm14
        vpxord  zmm5, zmm5, zmm10
        vpxord  zmm6, zmm6, zmm11
        vpxord  zmm7, zmm7, zmm8
        vpxord  zmm4, zmm4, zmm9
        vprord  zmm5, zmm5, 7
        vprord  zmm6, zmm6, 7
        vprord  zmm7, zmm7, 7
        vprord  zmm4, zmm4, 7
        vpaddd  zmm0, zmm0, zmm26
        vpaddd  zmm1, zmm1, zmm28
        vpaddd  zmm2, zmm2, zmm30
        vpaddd  zmm3, zmm3, zmm29
        vpaddd  zmm0, zmm0, zmm4
        vpaddd  zmm1, zmm1, zmm5
        vpaddd  zmm2, zmm2, zmm6
        vpaddd  zmm3, zmm3, zmm7
        vpxord  zmm12, zmm12, zmm0
        vpxord  zmm13, zmm13, zmm1
        vpxord  zmm14, zmm14, zmm2
        vpxord  zmm15, zmm15, zmm3
        vprord  zmm12, zmm12, 16
        vprord  zmm13, zmm13, 16
        vprord  zmm14, zmm14, 16
        vprord  zmm15, zmm15, 16
        vpaddd  zmm8, zmm8, zmm12
        vpaddd  zmm9, zmm9, zmm13
        vpaddd  zmm10, zmm10, zmm14
        vpaddd  zmm11, zmm11, zmm15
        vpxord  zmm4, zmm4, zmm8
        vpxord  zmm5, zmm5, zmm9
        vpxord  zmm6, zmm6, zmm10
        vpxord  zmm7, zmm7, zmm11
        vprord  zmm4, zmm4, 12
        vprord  zmm5, zmm5, 12
        vprord  zmm6, zmm6, 12
        vprord  zmm7, zmm7, 12
        vpaddd  zmm0, zmm0, zmm23
        vpaddd  zmm1, zmm1, zmm25
        vpaddd  zmm2, zmm2, zmm19
        vpaddd  zmm3, zmm3, zmm31
        vpaddd  zmm0, zmm0, zmm4
        vpaddd  zmm1, zmm1, zmm5
        vpaddd  zmm2, zmm2, zmm6
        vpaddd  zmm3, zmm3, zmm7
        vpxord  zmm12, zmm12, zmm0
        vpxord  zmm13, zmm13, zmm1
        vpxord  zmm14, zmm14, zmm2
        vpxord  zmm15, zmm15, zmm3
        vprord  zmm12, zmm12, 8
        vprord  zmm13, zmm13, 8
        vprord  zmm14, zmm14, 8
        vprord  zmm15, zmm15, 8
        vpaddd  zmm8, zmm8, zmm12
        vpaddd  zmm9, zmm9, zmm13
        vpaddd  zmm10, zmm10, zmm14
        vpaddd  zmm11, zmm11, zmm15
        vpxord  zmm4, zmm4, zmm8
        vpxord  zmm5, zmm5, zmm9
        vpxord  zmm6, zmm6, zmm10
        vpxord  zmm7, zmm7, zmm11
        vprord  zmm4, zmm4, 7
        vprord  zmm5, zmm5, 7
        vprord  zmm6, zmm6, 7
        vprord  zmm7, zmm7, 7
        vpaddd  zmm0, zmm0, zmm20
        vpaddd  zmm1, zmm1, zmm27
        vpaddd  zmm2, zmm2, zmm21
        vpaddd  zmm3, zmm3, zmm17
        vpaddd  zmm0, zmm0, zmm5
        vpaddd  zmm1, zmm1, zmm6
        vpaddd  zmm2, zmm2, zmm7
        vpaddd  zmm3, zmm3, zmm4
        vpxord  zmm15, zmm15, zmm0
        vpxord  zmm12, zmm12, zmm1
        vpxord  zmm13, zmm13, zmm2
        vpxord  zmm14, zmm14, zmm3
        vprord  zmm15, zmm15, 16
        vprord  zmm12, zmm12, 16
        vprord  zmm13, zmm13, 16
        vprord  zmm14, zmm14, 16
        vpaddd  zmm10, zmm10, zmm15
        vpaddd  zmm11, zmm11, zmm12
        vpaddd  zmm8, zmm8, zmm13
        vpaddd  zmm9, zmm9, zmm14
        vpxord  zmm5, zmm5, zmm10
        vpxord  zmm6, zmm6, zmm11
        vpxord  zmm7, zmm7, zmm8
        vpxord  zmm4, zmm4, zmm9
        vprord  zmm5, zmm5, 12
        vprord  zmm6, zmm6, 12
        vprord  zmm7, zmm7, 12
        vprord  zmm4, zmm4, 12
        vpaddd  zmm0, zmm0, zmm16
        vpaddd  zmm1, zmm1, zmm18
        vpaddd  zmm2, zmm2, zmm24
        vpaddd  zmm3, zmm3, zmm22
        vpaddd  zmm0, zmm0, zmm5
        vpaddd  zmm1, zmm1, zmm6
        vpaddd  zmm2, zmm2, zmm7
        vpaddd  zmm3, zmm3, zmm4
        vpxord  zmm15, zmm15, zmm0
        vpxord  zmm12, zmm12, zmm1
        vpxord  zmm13, zmm13, zmm2
        vpxord  zmm14, zmm14, zmm3
        vprord  zmm15, zmm15, 8
        vprord  zmm12, zmm12, 8
        vprord  zmm13, zmm13, 8
        vprord  zmm14, zmm14, 8
        vpaddd  zmm10, zmm10, zmm15
        vpaddd  zmm11, zmm11, zmm12
        vpaddd  zmm8, zmm8, zmm13
        vpaddd  zmm9, zmm9, zmm14
        vpxord  zmm5, zmm5, zmm10
        vpxord  zmm6, zmm6, zmm11
        vpxord  zmm7, zmm7, zmm8
        vpxord  zmm4, zmm4, zmm9
        vprord  zmm5, zmm5, 7
        vprord  zmm6, zmm6, 7
        vprord  zmm7, zmm7, 7
        vprord  zmm4, zmm4, 7
        vpaddd  zmm0, zmm0, zmm28
        vpaddd  zmm1, zmm1, zmm25
        vpaddd  zmm2, zmm2, zmm31
        vpaddd  zmm3, zmm3, zmm30
        vpaddd  zmm0, zmm0, zmm4
        vpaddd  zmm1, zmm1, zmm5
        vpaddd  zmm2, zmm2, zmm6
        vpaddd  zmm3, zmm3, zmm7
        vpxord  zmm12, zmm12, zmm0
        vpxord  zmm13, zmm13, zmm1
        vpxord  zmm14, zmm14, zmm2
        vpxord  zmm15, zmm15, zmm3
        vprord  zmm12, zmm12, 16
        vprord  zmm13, zmm13, 16
        vprord  zmm14, zmm14, 16
        vprord  zmm15, zmm15, 16
        vpaddd  zmm8, zmm8, zmm12
        vpaddd  zmm9, zmm9, zmm13
        vpaddd  zmm10, zmm10, zmm14
        vpaddd  zmm11, zmm11, zmm15
        vpxord  zmm4, zmm4, zmm8
        vpxord  zmm5, zmm5, zmm9
        vpxord  zmm6, zmm6, zmm10
        vpxord  zmm7, zmm7, zmm11
        vprord  zmm4, zmm4, 12
        vprord  zmm5, zmm5, 12
        vprord  zmm6, zmm6, 12
        vprord  zmm7, zmm7, 12
        vpaddd  zmm0, zmm0, zmm29
        vpaddd  zmm1, zmm1, zmm27
        vpaddd  zmm2, zmm2, zmm26
        vpaddd  zmm3, zmm3, zmm24
        vpaddd  zmm0, zmm0, zmm4
        vpaddd  zmm1, zmm1, zmm5
        vpaddd  zmm2, zmm2, zmm6
        vpaddd  zmm3, zmm3, zmm7
        vpxord  zmm12, zmm12, zmm0
        vpxord  zmm13, zmm13, zmm1
        vpxord  zmm14, zmm14, zmm2
        vpxord  zmm15, zmm15, zmm3
        vprord  zmm12, zmm12, 8
        vprord  zmm13, zmm13, 8
        vprord  zmm14, zmm14, 8
        vprord  zmm15, zmm15, 8
        vpaddd  zmm8, zmm8, zmm12
        vpaddd  zmm9, zmm9, zmm13
        vpaddd  zmm10, zmm10, zmm14
        vpaddd  zmm11, zmm11, zmm15
        vpxord  zmm4, zmm4, zmm8
        vpxord  zmm5, zmm5, zmm9
        vpxord  zmm6, zmm6, zmm10
        vpxord  zmm7, zmm7, zmm11
        vprord  zmm4, zmm4, 7
        vprord  zmm5, zmm5, 7
        vprord  zmm6, zmm6, 7
        vprord  zmm7, zmm7, 7
        vpaddd  zmm0, zmm0, zmm23
        vpaddd  zmm1, zmm1, zmm21
        vpaddd  zmm2, zmm2, zmm16
        vpaddd  zmm3, zmm3, zmm22
        vpaddd  zmm0, zmm0, zmm5
        vpaddd  zmm1, zmm1, zmm6
        vpaddd  zmm2, zmm2, zmm7
        vpaddd  zmm3, zmm3, zmm4
        vpxord  zmm15, zmm15, zmm0
        vpxord  zmm12, zmm12, zmm1
        vpxord  zmm13, zmm13, zmm2
        vpxord  zmm14, zmm14, zmm3
        vprord  zmm15, zmm15, 16
        vprord  zmm12, zmm12, 16
        vprord  zmm13, zmm13, 16
        vprord  zmm14, zmm14, 16
        vpaddd  zmm10, zmm10, zmm15
        vpaddd  zmm11, zmm11, zmm12
        vpaddd  zmm8, zmm8, zmm13
        vpaddd  zmm9, zmm9, zmm14
        vpxord  zmm5, zmm5, zmm10
        vpxord  zmm6, zmm6, zmm11
        vpxord  zmm7, zmm7, zmm8
        vpxord  zmm4, zmm4, zmm9
        vprord  zmm5, zmm5, 12
        vprord  zmm6, zmm6, 12
        vprord  zmm7, zmm7, 12
        vprord  zmm4, zmm4, 12
        vpaddd  zmm0, zmm0, zmm18
        vpaddd  zmm1, zmm1, zmm19
        vpaddd  zmm2, zmm2, zmm17
        vpaddd  zmm3, zmm3, zmm20
        vpaddd  zmm0, zmm0, zmm5
        vpaddd  zmm1, zmm1, zmm6
        vpaddd  zmm2, zmm2, zmm7
        vpaddd  zmm3, zmm3, zmm4
        vpxord  zmm15, zmm15, zmm0
        vpxord  zmm12, zmm12, zmm1
        vpxord  zmm13, zmm13, zmm2
        vpxord  zmm14, zmm14, zmm3
        vprord  zmm15, zmm15, 8
        vprord  zmm12, zmm12, 8
        vprord  zmm13, zmm13, 8
        vprord  zmm14, zmm14, 8
        vpaddd  zmm10, zmm10, zmm15
        vpaddd  zmm11, zmm11, zmm12
        vpaddd  zmm8, zmm8, zmm13
        vpaddd  zmm9, zmm9, zmm14
        vpxord  zmm5, zmm5, zmm10
        vpxord  zmm6, zmm6, zmm11
        vpxord  zmm7, zmm7, zmm8
        vpxord  zmm4, zmm4, zmm9
        vprord  zmm5, zmm5, 7
        vprord  zmm6, zmm6, 7
        vprord  zmm7, zmm7, 7
        vprord  zmm4, zmm4, 7
        vpaddd  zmm0, zmm0, zmm25
        vpaddd  zmm1, zmm1, zmm27
        vpaddd  zmm2, zmm2, zmm24
        vpaddd  zmm3, zmm3, zmm31
        vpaddd  zmm0, zmm0, zmm4
        vpaddd  zmm1, zmm1, zmm5
        vpaddd  zmm2, zmm2, zmm6
        vpaddd  zmm3, zmm3, zmm7
        vpxord  zmm12, zmm12, zmm0
        vpxord  zmm13, zmm13, zmm1
        vpxord  zmm14, zmm14, zmm2
        vpxord  zmm15, zmm15, zmm3
        vprord  zmm12, zmm12, 16
        vprord  zmm13, zmm13, 16
        vprord  zmm14, zmm14, 16
        vprord  zmm15, zmm15, 16
        vpaddd  zmm8, zmm8, zmm12
        vpaddd  zmm9, zmm9, zmm13
        vpaddd  zmm10, zmm10, zmm14
        vpaddd  zmm11, zmm11, zmm15
        vpxord  zmm4, zmm4, zmm8
        vpxord  zmm5, zmm5, zmm9
        vpxord  zmm6, zmm6, zmm10
        vpxord  zmm7, zmm7, zmm11
        vprord  zmm4, zmm4, 12
        vprord  zmm5, zmm5, 12
        vprord  zmm6, zmm6, 12
        vprord  zmm7, zmm7, 12
        vpaddd  zmm0, zmm0, zmm30
        vpaddd  zmm1, zmm1, zmm21
        vpaddd  zmm2, zmm2, zmm28
        vpaddd  zmm3, zmm3, zmm17
        vpaddd  zmm0, zmm0, zmm4
        vpaddd  zmm1, zmm1, zmm5
        vpaddd  zmm2, zmm2, zmm6
        vpaddd  zmm3, zmm3, zmm7
        vpxord  zmm12, zmm12, zmm0
        vpxord  zmm13, zmm13, zmm1
        vpxord  zmm14, zmm14, zmm2
        vpxord  zmm15, zmm15, zmm3
        vprord  zmm12, zmm12, 8
        vprord  zmm13, zmm13, 8
        vprord  zmm14, zmm14, 8
        vprord  zmm15, zmm15, 8
        vpaddd  zmm8, zmm8, zmm12
        vpaddd  zmm9, zmm9, zmm13
        vpaddd  zmm10, zmm10, zmm14
        vpaddd  zmm11, zmm11, zmm15
        vpxord  zmm4, zmm4, zmm8
        vpxord  zmm5, zmm5, zmm9
        vpxord  zmm6, zmm6, zmm10
        vpxord  zmm7, zmm7, zmm11
        vprord  zmm4, zmm4, 7
        vprord  zmm5, zmm5, 7
        vprord  zmm6, zmm6, 7
        vprord  zmm7, zmm7, 7
        vpaddd  zmm0, zmm0, zmm29
        vpaddd  zmm1, zmm1, zmm16
        vpaddd  zmm2, zmm2, zmm18
        vpaddd  zmm3, zmm3, zmm20
        vpaddd  zmm0, zmm0, zmm5
        vpaddd  zmm1, zmm1, zmm6
        vpaddd  zmm2, zmm2, zmm7
        vpaddd  zmm3, zmm3, zmm4
        vpxord  zmm15, zmm15, zmm0
        vpxord  zmm12, zmm12, zmm1
        vpxord  zmm13, zmm13, zmm2
        vpxord  zmm14, zmm14, zmm3
        vprord  zmm15, zmm15, 16
        vprord  zmm12, zmm12, 16
        vprord  zmm13, zmm13, 16
        vprord  zmm14, zmm14, 16
        vpaddd  zmm10, zmm10, zmm15
        vpaddd  zmm11, zmm11, zmm12
        vpaddd  zmm8, zmm8, zmm13
        vpaddd  zmm9, zmm9, zmm14
        vpxord  zmm5, zmm5, zmm10
        vpxord  zmm6, zmm6, zmm11
        vpxord  zmm7, zmm7, zmm8
        vpxord  zmm4, zmm4, zmm9
        vprord  zmm5, zmm5, 12
        vprord  zmm6, zmm6, 12
        vprord  zmm7, zmm7, 12
        vprord  zmm4, zmm4, 12
        vpaddd  zmm0, zmm0, zmm19
        vpaddd  zmm1, zmm1, zmm26
        vpaddd  zmm2, zmm2, zmm22
        vpaddd  zmm3, zmm3, zmm23
        vpaddd  zmm0, zmm0, zmm5
        vpaddd  zmm1, zmm1, zmm6
        vpaddd  zmm2, zmm2, zmm7
        vpaddd  zmm3, zmm3, zmm4
        vpxord  zmm15, zmm15, zmm0
        vpxord  zmm12, zmm12, zmm1
        vpxord  zmm13, zmm13, zmm2
        vpxord  zmm14, zmm14, zmm3
        vprord  zmm15, zmm15, 8
        vprord  zmm12, zmm12, 8
        vprord  zmm13, zmm13, 8
        vprord  zmm14, zmm14, 8
        vpaddd  zmm10, zmm10, zmm15
        vpaddd  zmm11, zmm11, zmm12
        vpaddd  zmm8, zmm8, zmm13
        vpaddd  zmm9, zmm9, zmm14
        vpxord  zmm5, zmm5, zmm10
        vpxord  zmm6, zmm6, zmm11
        vpxord  zmm7, zmm7, zmm8
        vpxord  zmm4, zmm4, zmm9
        vprord  zmm5, zmm5, 7
        vprord  zmm6, zmm6, 7
        vprord  zmm7, zmm7, 7
        vprord  zmm4, zmm4, 7
        vpaddd  zmm0, zmm0, zmm27
        vpaddd  zmm1, zmm1, zmm21
        vpaddd  zmm2, zmm2, zmm17
        vpaddd  zmm3, zmm3, zmm24
        vpaddd  zmm0, zmm0, zmm4
        vpaddd  zmm1, zmm1, zmm5
        vpaddd  zmm2, zmm2, zmm6
        vpaddd  zmm3, zmm3, zmm7
        vpxord  zmm12, zmm12, zmm0
        vpxord  zmm13, zmm13, zmm1
        vpxord  zmm14, zmm14, zmm2
        vpxord  zmm15, zmm15, zmm3
        vprord  zmm12, zmm12, 16
        vprord  zmm13, zmm13, 16
        vprord  zmm14, zmm14, 16
        vprord  zmm15, zmm15, 16
        vpaddd  zmm8, zmm8, zmm12
        vpaddd  zmm9, zmm9, zmm13
        vpaddd  zmm10, zmm10, zmm14
        vpaddd  zmm11, zmm11, zmm15
        vpxord  zmm4, zmm4, zmm8
        vpxord  zmm5, zmm5, zmm9
        vpxord  zmm6, zmm6, zmm10
        vpxord  zmm7, zmm7, zmm11
        vprord  zmm4, zmm4, 12
        vprord  zmm5, zmm5, 12
        vprord  zmm6, zmm6, 12
        vprord  zmm7, zmm7, 12
        vpaddd  zmm0, zmm0, zmm31
        vpaddd  zmm1, zmm1, zmm16
        vpaddd  zmm2, zmm2, zmm25
        vpaddd  zmm3, zmm3, zmm22
        vpaddd  zmm0, zmm0, zmm4
        vpaddd  zmm1, zmm1, zmm5
        vpaddd  zmm2, zmm2, zmm6
        vpaddd  zmm3, zmm3, zmm7
        vpxord  zmm12, zmm12, zmm0
        vpxord  zmm13, zmm13, zmm1
        vpxord  zmm14, zmm14, zmm2
        vpxord  zmm15, zmm15, zmm3
        vprord  zmm12, zmm12, 8
        vprord  zmm13, zmm13, 8
        vprord  zmm14, zmm14, 8
        vprord  zmm15, zmm15, 8
        vpaddd  zmm8, zmm8, zmm12
        vpaddd  zmm9, zmm9, zmm13
        vpaddd  zmm10, zmm10, zmm14
        vpaddd  zmm11, zmm11, zmm15
        vpxord  zmm4, zmm4, zmm8
        vpxord  zmm5, zmm5, zmm9
        vpxord  zmm6, zmm6, zmm10
        vpxord  zmm7, zmm7, zmm11
        vprord  zmm4, zmm4, 7
        vprord  zmm5, zmm5, 7
        vprord  zmm6, zmm6, 7
        vprord  zmm7, zmm7, 7
        vpaddd  zmm0, zmm0, zmm30
        vpaddd  zmm1, zmm1, zmm18
        vpaddd  zmm2, zmm2, zmm19
        vpaddd  zmm3, zmm3, zmm23
        vpaddd  zmm0, zmm0, zmm5
        vpaddd  zmm1, zmm1, zmm6
        vpaddd  zmm2, zmm2, zmm7
        vpaddd  zmm3, zmm3, zmm4
        vpxord  zmm15, zmm15, zmm0
        vpxord  zmm12, zmm12, zmm1
        vpxord  zmm13, zmm13, zmm2
        vpxord  zmm14, zmm14, zmm3
        vprord  zmm15, zmm15, 16
        vprord  zmm12, zmm12, 16
        vprord  zmm13, zmm13, 16
        vprord  zmm14, zmm14, 16
        vpaddd  zmm10, zmm10, zmm15
        vpaddd  zmm11, zmm11, zmm12
        vpaddd  zmm8, zmm8, zmm13
        vpaddd  zmm9, zmm9, zmm14
        vpxord  zmm5, zmm5, zmm10
        vpxord  zmm6, zmm6, zmm11
        vpxord  zmm7, zmm7, zmm8
        vpxord  zmm4, zmm4, zmm9
        vprord  zmm5, zmm5, 12
        vprord  zmm6, zmm6, 12
        vprord  zmm7, zmm7, 12
        vprord  zmm4, zmm4, 12
        vpaddd  zmm0, zmm0, zmm26
        vpaddd  zmm1, zmm1, zmm28
        vpaddd  zmm2, zmm2, zmm20
        vpaddd  zmm3, zmm3, zmm29
        vpaddd  zmm0, zmm0, zmm5
        vpaddd  zmm1, zmm1, zmm6
        vpaddd  zmm2, zmm2, zmm7
        vpaddd  zmm3, zmm3, zmm4
        vpxord  zmm15, zmm15, zmm0
        vpxord  zmm12, zmm12, zmm1
        vpxord  zmm13, zmm13, zmm2
        vpxord  zmm14, zmm14, zmm3
        vprord  zmm15, zmm15, 8
        vprord  zmm12, zmm12, 8
        vprord  zmm13, zmm13, 8
        vprord  zmm14, zmm14, 8
        vpaddd  zmm10, zmm10, zmm15
        vpaddd  zmm11, zmm11, zmm12
        vpaddd  zmm8, zmm8, zmm13
        vpaddd  zmm9, zmm9, zmm14
        vpxord  zmm5, zmm5, zmm10
        vpxord  zmm6, zmm6, zmm11
        vpxord  zmm7, zmm7, zmm8
        vpxord  zmm4, zmm4, zmm9
        vprord  zmm5, zmm5, 7
        vprord  zmm6, zmm6, 7
        vprord  zmm7, zmm7, 7
        vprord  zmm4, zmm4, 7
        vpxord  zmm0, zmm0, zmm8
        vpxord  zmm1, zmm1, zmm9
        vpxord  zmm2, zmm2, zmm10
        vpxord  zmm3, zmm3, zmm11
        vpxord  zmm4, zmm4, zmm12
        vpxord  zmm5, zmm5, zmm13
        vpxord  zmm6, zmm6, zmm14
        vpxord  zmm7, zmm7, zmm15
        vmovdqu32 zmmword ptr [rbx+0], zmm0
        vmovdqu32 zmmword ptr [rbx+64], zmm1
        vmovdqu32 zmmword ptr [rbx+128], zmm2
        vmovdqu32 zmmword ptr [rbx+192], zmm3
        vmovdqu32 zmmword ptr [rbx+256], zmm4
        vmovdqu32 zmmword ptr [rbx+320], zmm5
        vmovdqu32 zmmword ptr [rbx+384], zmm6
        vmovdqu32 zmmword ptr [rbx+448], zmm7
.Lpipe_ret:
        vzeroupper
        mov     rsp, rbp
        pop     rbp
        pop     rbx
        pop     r12
        pop     r13
        pop     r14
        pop     r15
        ret
.size flock_blake3_planes_leaf_1024_pipe, .-flock_blake3_planes_leaf_1024_pipe
.section .rodata
.p2align 4
.Lpipe_BLAKE3_IV_0:      .long 0x6A09E667
.Lpipe_BLAKE3_IV_1:      .long 0xBB67AE85
.Lpipe_BLAKE3_IV_2:      .long 0x3C6EF372
.Lpipe_BLAKE3_IV_3:      .long 0xA54FF53A
.Lpipe_BLAKE3_BLOCK_LEN: .long 64
.section .note.GNU-stack,"",@progbits
