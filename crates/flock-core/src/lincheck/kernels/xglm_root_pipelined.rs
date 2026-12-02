#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni"
))]
#[target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni")]
#[inline(never)]
pub(crate) unsafe fn gfni_fold_word_tiles4_pipelined(
    source: *const u8,
    mats: *const u64,
    planes: *mut u8,
    tile_stride: usize,
    count: usize,
    seed_zero: bool,
    permutation: *const u8,
    prefetch_next_block: bool,
) {
    debug_assert!((1..=4).contains(&count));
    debug_assert!(tile_stride >= 512);
    unsafe {
        core::arch::asm!(
            "vmovdqu64 zmm20, [r10]",
            "mov r10, r11",
            "mov rax, 0x8040201008040201",
            "vpbroadcastq zmm21, rax",
            "lea r11, [rdx + 1024]",
            "test r10, r10",
            "cmovz r11, rdx",
            "test r9, r9",
            "jz 2f",
            "vpxord zmm0, zmm0, zmm0",
            "vpxord zmm1, zmm1, zmm1",
            "vpxord zmm2, zmm2, zmm2",
            "vpxord zmm3, zmm3, zmm3",
            "vpxord zmm4, zmm4, zmm4",
            "vpxord zmm5, zmm5, zmm5",
            "vpxord zmm6, zmm6, zmm6",
            "vpxord zmm7, zmm7, zmm7",
            "vpxord zmm8, zmm8, zmm8",
            "vpxord zmm9, zmm9, zmm9",
            "vpxord zmm10, zmm10, zmm10",
            "vpxord zmm11, zmm11, zmm11",
            "vpxord zmm12, zmm12, zmm12",
            "vpxord zmm13, zmm13, zmm13",
            "vpxord zmm14, zmm14, zmm14",
            "vpxord zmm15, zmm15, zmm15",
            "jmp 3f",
            "2:",
            "vmovdqu64 zmm0, [rdx + 0]",
            "vmovdqu64 zmm1, [rdx + 64]",
            "vmovdqu64 zmm2, [rdx + 128]",
            "vmovdqu64 zmm3, [rdx + 192]",
            "vmovdqu64 zmm4, [rdx + 256]",
            "vmovdqu64 zmm5, [rdx + 320]",
            "vmovdqu64 zmm6, [rdx + 384]",
            "vmovdqu64 zmm7, [rdx + 448]",
            "vmovdqu64 zmm8, [rdx + 512]",
            "vmovdqu64 zmm9, [rdx + 576]",
            "vmovdqu64 zmm10, [rdx + 640]",
            "vmovdqu64 zmm11, [rdx + 704]",
            "vmovdqu64 zmm12, [rdx + 768]",
            "vmovdqu64 zmm13, [rdx + 832]",
            "vmovdqu64 zmm14, [rdx + 896]",
            "vmovdqu64 zmm15, [rdx + 960]",
            "3:",
            "lea rax, [rdi + 512]",
            "test r10, r10",
            "cmovz rax, rdi",
            "vpermb zmm16, zmm20, [rdi]",
            "vpermb zmm17, zmm20, [rdi + 64]",
            "vgf2p8affineqb zmm16, zmm21, zmm16, 0",
            "vgf2p8affineqb zmm17, zmm21, zmm17, 0",
            "vgf2p8affineqb zmm18, zmm16, [rsi]{{1to8}}, 0",
            "vgf2p8affineqb zmm19, zmm17, [rsi + 128]{{1to8}}, 0",
            "vgf2p8affineqb zmm22, zmm16, [rsi + 8]{{1to8}}, 0",
            "vgf2p8affineqb zmm23, zmm17, [rsi + 136]{{1to8}}, 0",
            "vgf2p8affineqb zmm24, zmm16, [rsi + 16]{{1to8}}, 0",
            "vgf2p8affineqb zmm25, zmm17, [rsi + 144]{{1to8}}, 0",
            "vgf2p8affineqb zmm26, zmm16, [rsi + 24]{{1to8}}, 0",
            "vgf2p8affineqb zmm27, zmm17, [rsi + 152]{{1to8}}, 0",
            "vpternlogq zmm0, zmm18, zmm19, 0x96",
            "vpternlogq zmm1, zmm22, zmm23, 0x96",
            "vpternlogq zmm2, zmm24, zmm25, 0x96",
            "vpternlogq zmm3, zmm26, zmm27, 0x96",
            "prefetcht0 [rax + 0]",
            "vgf2p8affineqb zmm18, zmm16, [rsi + 32]{{1to8}}, 0",
            "vgf2p8affineqb zmm19, zmm17, [rsi + 160]{{1to8}}, 0",
            "vgf2p8affineqb zmm22, zmm16, [rsi + 40]{{1to8}}, 0",
            "vgf2p8affineqb zmm23, zmm17, [rsi + 168]{{1to8}}, 0",
            "vgf2p8affineqb zmm24, zmm16, [rsi + 48]{{1to8}}, 0",
            "vgf2p8affineqb zmm25, zmm17, [rsi + 176]{{1to8}}, 0",
            "vgf2p8affineqb zmm26, zmm16, [rsi + 56]{{1to8}}, 0",
            "vgf2p8affineqb zmm27, zmm17, [rsi + 184]{{1to8}}, 0",
            "vpternlogq zmm4, zmm18, zmm19, 0x96",
            "vpternlogq zmm5, zmm22, zmm23, 0x96",
            "vpternlogq zmm6, zmm24, zmm25, 0x96",
            "vpternlogq zmm7, zmm26, zmm27, 0x96",
            "prefetcht0 [rax + 64]",
            "vgf2p8affineqb zmm18, zmm16, [rsi + 64]{{1to8}}, 0",
            "vgf2p8affineqb zmm19, zmm17, [rsi + 192]{{1to8}}, 0",
            "vgf2p8affineqb zmm22, zmm16, [rsi + 72]{{1to8}}, 0",
            "vgf2p8affineqb zmm23, zmm17, [rsi + 200]{{1to8}}, 0",
            "vgf2p8affineqb zmm24, zmm16, [rsi + 80]{{1to8}}, 0",
            "vgf2p8affineqb zmm25, zmm17, [rsi + 208]{{1to8}}, 0",
            "vgf2p8affineqb zmm26, zmm16, [rsi + 88]{{1to8}}, 0",
            "vgf2p8affineqb zmm27, zmm17, [rsi + 216]{{1to8}}, 0",
            "vpternlogq zmm8, zmm18, zmm19, 0x96",
            "vpternlogq zmm9, zmm22, zmm23, 0x96",
            "vpternlogq zmm10, zmm24, zmm25, 0x96",
            "vpternlogq zmm11, zmm26, zmm27, 0x96",
            "prefetcht0 [r11 + 0]",
            "vgf2p8affineqb zmm18, zmm16, [rsi + 96]{{1to8}}, 0",
            "vgf2p8affineqb zmm19, zmm17, [rsi + 224]{{1to8}}, 0",
            "vgf2p8affineqb zmm22, zmm16, [rsi + 104]{{1to8}}, 0",
            "vgf2p8affineqb zmm23, zmm17, [rsi + 232]{{1to8}}, 0",
            "vgf2p8affineqb zmm24, zmm16, [rsi + 112]{{1to8}}, 0",
            "vgf2p8affineqb zmm25, zmm17, [rsi + 240]{{1to8}}, 0",
            "vgf2p8affineqb zmm26, zmm16, [rsi + 120]{{1to8}}, 0",
            "vgf2p8affineqb zmm27, zmm17, [rsi + 248]{{1to8}}, 0",
            "vpternlogq zmm12, zmm18, zmm19, 0x96",
            "vpternlogq zmm13, zmm22, zmm23, 0x96",
            "vpternlogq zmm14, zmm24, zmm25, 0x96",
            "vpternlogq zmm15, zmm26, zmm27, 0x96",
            "vpermb zmm16, zmm20, [rdi + 128]",
            "vpermb zmm17, zmm20, [rdi + 192]",
            "vgf2p8affineqb zmm16, zmm21, zmm16, 0",
            "vgf2p8affineqb zmm17, zmm21, zmm17, 0",
            "vgf2p8affineqb zmm18, zmm16, [rsi + 256]{{1to8}}, 0",
            "vgf2p8affineqb zmm19, zmm17, [rsi + 384]{{1to8}}, 0",
            "vgf2p8affineqb zmm22, zmm16, [rsi + 264]{{1to8}}, 0",
            "vgf2p8affineqb zmm23, zmm17, [rsi + 392]{{1to8}}, 0",
            "vgf2p8affineqb zmm24, zmm16, [rsi + 272]{{1to8}}, 0",
            "vgf2p8affineqb zmm25, zmm17, [rsi + 400]{{1to8}}, 0",
            "vgf2p8affineqb zmm26, zmm16, [rsi + 280]{{1to8}}, 0",
            "vgf2p8affineqb zmm27, zmm17, [rsi + 408]{{1to8}}, 0",
            "vpternlogq zmm0, zmm18, zmm19, 0x96",
            "vpternlogq zmm1, zmm22, zmm23, 0x96",
            "vpternlogq zmm2, zmm24, zmm25, 0x96",
            "vpternlogq zmm3, zmm26, zmm27, 0x96",
            "prefetcht0 [rax + 128]",
            "vgf2p8affineqb zmm18, zmm16, [rsi + 288]{{1to8}}, 0",
            "vgf2p8affineqb zmm19, zmm17, [rsi + 416]{{1to8}}, 0",
            "vgf2p8affineqb zmm22, zmm16, [rsi + 296]{{1to8}}, 0",
            "vgf2p8affineqb zmm23, zmm17, [rsi + 424]{{1to8}}, 0",
            "vgf2p8affineqb zmm24, zmm16, [rsi + 304]{{1to8}}, 0",
            "vgf2p8affineqb zmm25, zmm17, [rsi + 432]{{1to8}}, 0",
            "vgf2p8affineqb zmm26, zmm16, [rsi + 312]{{1to8}}, 0",
            "vgf2p8affineqb zmm27, zmm17, [rsi + 440]{{1to8}}, 0",
            "vpternlogq zmm4, zmm18, zmm19, 0x96",
            "vpternlogq zmm5, zmm22, zmm23, 0x96",
            "vpternlogq zmm6, zmm24, zmm25, 0x96",
            "vpternlogq zmm7, zmm26, zmm27, 0x96",
            "prefetcht0 [rax + 192]",
            "vgf2p8affineqb zmm18, zmm16, [rsi + 320]{{1to8}}, 0",
            "vgf2p8affineqb zmm19, zmm17, [rsi + 448]{{1to8}}, 0",
            "vgf2p8affineqb zmm22, zmm16, [rsi + 328]{{1to8}}, 0",
            "vgf2p8affineqb zmm23, zmm17, [rsi + 456]{{1to8}}, 0",
            "vgf2p8affineqb zmm24, zmm16, [rsi + 336]{{1to8}}, 0",
            "vgf2p8affineqb zmm25, zmm17, [rsi + 464]{{1to8}}, 0",
            "vgf2p8affineqb zmm26, zmm16, [rsi + 344]{{1to8}}, 0",
            "vgf2p8affineqb zmm27, zmm17, [rsi + 472]{{1to8}}, 0",
            "vpternlogq zmm8, zmm18, zmm19, 0x96",
            "vpternlogq zmm9, zmm22, zmm23, 0x96",
            "vpternlogq zmm10, zmm24, zmm25, 0x96",
            "vpternlogq zmm11, zmm26, zmm27, 0x96",
            "prefetcht0 [r11 + 64]",
            "vgf2p8affineqb zmm18, zmm16, [rsi + 352]{{1to8}}, 0",
            "vgf2p8affineqb zmm19, zmm17, [rsi + 480]{{1to8}}, 0",
            "vgf2p8affineqb zmm22, zmm16, [rsi + 360]{{1to8}}, 0",
            "vgf2p8affineqb zmm23, zmm17, [rsi + 488]{{1to8}}, 0",
            "vgf2p8affineqb zmm24, zmm16, [rsi + 368]{{1to8}}, 0",
            "vgf2p8affineqb zmm25, zmm17, [rsi + 496]{{1to8}}, 0",
            "vgf2p8affineqb zmm26, zmm16, [rsi + 376]{{1to8}}, 0",
            "vgf2p8affineqb zmm27, zmm17, [rsi + 504]{{1to8}}, 0",
            "vpternlogq zmm12, zmm18, zmm19, 0x96",
            "vpternlogq zmm13, zmm22, zmm23, 0x96",
            "vpternlogq zmm14, zmm24, zmm25, 0x96",
            "vpternlogq zmm15, zmm26, zmm27, 0x96",
            "vpermb zmm16, zmm20, [rdi + 256]",
            "vpermb zmm17, zmm20, [rdi + 320]",
            "vgf2p8affineqb zmm16, zmm21, zmm16, 0",
            "vgf2p8affineqb zmm17, zmm21, zmm17, 0",
            "vgf2p8affineqb zmm18, zmm16, [rsi + 512]{{1to8}}, 0",
            "vgf2p8affineqb zmm19, zmm17, [rsi + 640]{{1to8}}, 0",
            "vgf2p8affineqb zmm22, zmm16, [rsi + 520]{{1to8}}, 0",
            "vgf2p8affineqb zmm23, zmm17, [rsi + 648]{{1to8}}, 0",
            "vgf2p8affineqb zmm24, zmm16, [rsi + 528]{{1to8}}, 0",
            "vgf2p8affineqb zmm25, zmm17, [rsi + 656]{{1to8}}, 0",
            "vgf2p8affineqb zmm26, zmm16, [rsi + 536]{{1to8}}, 0",
            "vgf2p8affineqb zmm27, zmm17, [rsi + 664]{{1to8}}, 0",
            "vpternlogq zmm0, zmm18, zmm19, 0x96",
            "vpternlogq zmm1, zmm22, zmm23, 0x96",
            "vpternlogq zmm2, zmm24, zmm25, 0x96",
            "vpternlogq zmm3, zmm26, zmm27, 0x96",
            "prefetcht0 [rax + 256]",
            "vgf2p8affineqb zmm18, zmm16, [rsi + 544]{{1to8}}, 0",
            "vgf2p8affineqb zmm19, zmm17, [rsi + 672]{{1to8}}, 0",
            "vgf2p8affineqb zmm22, zmm16, [rsi + 552]{{1to8}}, 0",
            "vgf2p8affineqb zmm23, zmm17, [rsi + 680]{{1to8}}, 0",
            "vgf2p8affineqb zmm24, zmm16, [rsi + 560]{{1to8}}, 0",
            "vgf2p8affineqb zmm25, zmm17, [rsi + 688]{{1to8}}, 0",
            "vgf2p8affineqb zmm26, zmm16, [rsi + 568]{{1to8}}, 0",
            "vgf2p8affineqb zmm27, zmm17, [rsi + 696]{{1to8}}, 0",
            "vpternlogq zmm4, zmm18, zmm19, 0x96",
            "vpternlogq zmm5, zmm22, zmm23, 0x96",
            "vpternlogq zmm6, zmm24, zmm25, 0x96",
            "vpternlogq zmm7, zmm26, zmm27, 0x96",
            "prefetcht0 [rax + 320]",
            "vgf2p8affineqb zmm18, zmm16, [rsi + 576]{{1to8}}, 0",
            "vgf2p8affineqb zmm19, zmm17, [rsi + 704]{{1to8}}, 0",
            "vgf2p8affineqb zmm22, zmm16, [rsi + 584]{{1to8}}, 0",
            "vgf2p8affineqb zmm23, zmm17, [rsi + 712]{{1to8}}, 0",
            "vgf2p8affineqb zmm24, zmm16, [rsi + 592]{{1to8}}, 0",
            "vgf2p8affineqb zmm25, zmm17, [rsi + 720]{{1to8}}, 0",
            "vgf2p8affineqb zmm26, zmm16, [rsi + 600]{{1to8}}, 0",
            "vgf2p8affineqb zmm27, zmm17, [rsi + 728]{{1to8}}, 0",
            "vpternlogq zmm8, zmm18, zmm19, 0x96",
            "vpternlogq zmm9, zmm22, zmm23, 0x96",
            "vpternlogq zmm10, zmm24, zmm25, 0x96",
            "vpternlogq zmm11, zmm26, zmm27, 0x96",
            "prefetcht0 [r11 + 128]",
            "vgf2p8affineqb zmm18, zmm16, [rsi + 608]{{1to8}}, 0",
            "vgf2p8affineqb zmm19, zmm17, [rsi + 736]{{1to8}}, 0",
            "vgf2p8affineqb zmm22, zmm16, [rsi + 616]{{1to8}}, 0",
            "vgf2p8affineqb zmm23, zmm17, [rsi + 744]{{1to8}}, 0",
            "vgf2p8affineqb zmm24, zmm16, [rsi + 624]{{1to8}}, 0",
            "vgf2p8affineqb zmm25, zmm17, [rsi + 752]{{1to8}}, 0",
            "vgf2p8affineqb zmm26, zmm16, [rsi + 632]{{1to8}}, 0",
            "vgf2p8affineqb zmm27, zmm17, [rsi + 760]{{1to8}}, 0",
            "vpternlogq zmm12, zmm18, zmm19, 0x96",
            "vpternlogq zmm13, zmm22, zmm23, 0x96",
            "vpternlogq zmm14, zmm24, zmm25, 0x96",
            "vpternlogq zmm15, zmm26, zmm27, 0x96",
            "vpermb zmm16, zmm20, [rdi + 384]",
            "vpermb zmm17, zmm20, [rdi + 448]",
            "vgf2p8affineqb zmm16, zmm21, zmm16, 0",
            "vgf2p8affineqb zmm17, zmm21, zmm17, 0",
            "vgf2p8affineqb zmm18, zmm16, [rsi + 768]{{1to8}}, 0",
            "vgf2p8affineqb zmm19, zmm17, [rsi + 896]{{1to8}}, 0",
            "vgf2p8affineqb zmm22, zmm16, [rsi + 776]{{1to8}}, 0",
            "vgf2p8affineqb zmm23, zmm17, [rsi + 904]{{1to8}}, 0",
            "vgf2p8affineqb zmm24, zmm16, [rsi + 784]{{1to8}}, 0",
            "vgf2p8affineqb zmm25, zmm17, [rsi + 912]{{1to8}}, 0",
            "vgf2p8affineqb zmm26, zmm16, [rsi + 792]{{1to8}}, 0",
            "vgf2p8affineqb zmm27, zmm17, [rsi + 920]{{1to8}}, 0",
            "vpternlogq zmm0, zmm18, zmm19, 0x96",
            "vpternlogq zmm1, zmm22, zmm23, 0x96",
            "vpternlogq zmm2, zmm24, zmm25, 0x96",
            "vpternlogq zmm3, zmm26, zmm27, 0x96",
            "prefetcht0 [rax + 384]",
            "vgf2p8affineqb zmm18, zmm16, [rsi + 800]{{1to8}}, 0",
            "vgf2p8affineqb zmm19, zmm17, [rsi + 928]{{1to8}}, 0",
            "vgf2p8affineqb zmm22, zmm16, [rsi + 808]{{1to8}}, 0",
            "vgf2p8affineqb zmm23, zmm17, [rsi + 936]{{1to8}}, 0",
            "vgf2p8affineqb zmm24, zmm16, [rsi + 816]{{1to8}}, 0",
            "vgf2p8affineqb zmm25, zmm17, [rsi + 944]{{1to8}}, 0",
            "vgf2p8affineqb zmm26, zmm16, [rsi + 824]{{1to8}}, 0",
            "vgf2p8affineqb zmm27, zmm17, [rsi + 952]{{1to8}}, 0",
            "vpternlogq zmm4, zmm18, zmm19, 0x96",
            "vpternlogq zmm5, zmm22, zmm23, 0x96",
            "vpternlogq zmm6, zmm24, zmm25, 0x96",
            "vpternlogq zmm7, zmm26, zmm27, 0x96",
            "prefetcht0 [rax + 448]",
            "vgf2p8affineqb zmm18, zmm16, [rsi + 832]{{1to8}}, 0",
            "vgf2p8affineqb zmm19, zmm17, [rsi + 960]{{1to8}}, 0",
            "vgf2p8affineqb zmm22, zmm16, [rsi + 840]{{1to8}}, 0",
            "vgf2p8affineqb zmm23, zmm17, [rsi + 968]{{1to8}}, 0",
            "vgf2p8affineqb zmm24, zmm16, [rsi + 848]{{1to8}}, 0",
            "vgf2p8affineqb zmm25, zmm17, [rsi + 976]{{1to8}}, 0",
            "vgf2p8affineqb zmm26, zmm16, [rsi + 856]{{1to8}}, 0",
            "vgf2p8affineqb zmm27, zmm17, [rsi + 984]{{1to8}}, 0",
            "vpternlogq zmm8, zmm18, zmm19, 0x96",
            "vpternlogq zmm9, zmm22, zmm23, 0x96",
            "vpternlogq zmm10, zmm24, zmm25, 0x96",
            "vpternlogq zmm11, zmm26, zmm27, 0x96",
            "prefetcht0 [r11 + 192]",
            "vgf2p8affineqb zmm18, zmm16, [rsi + 864]{{1to8}}, 0",
            "vgf2p8affineqb zmm19, zmm17, [rsi + 992]{{1to8}}, 0",
            "vgf2p8affineqb zmm22, zmm16, [rsi + 872]{{1to8}}, 0",
            "vgf2p8affineqb zmm23, zmm17, [rsi + 1000]{{1to8}}, 0",
            "vgf2p8affineqb zmm24, zmm16, [rsi + 880]{{1to8}}, 0",
            "vgf2p8affineqb zmm25, zmm17, [rsi + 1008]{{1to8}}, 0",
            "vgf2p8affineqb zmm26, zmm16, [rsi + 888]{{1to8}}, 0",
            "vgf2p8affineqb zmm27, zmm17, [rsi + 1016]{{1to8}}, 0",
            "vpternlogq zmm12, zmm18, zmm19, 0x96",
            "vpternlogq zmm13, zmm22, zmm23, 0x96",
            "vpternlogq zmm14, zmm24, zmm25, 0x96",
            "vpternlogq zmm15, zmm26, zmm27, 0x96",
            "dec r8",
            "jz 5f",
            "add rdi, rcx",
            "add rsi, 1024",
            "add r11, 256",
            "jmp 3b",
            "5:",
            "vmovdqu64 [rdx + 0], zmm0",
            "vmovdqu64 [rdx + 64], zmm1",
            "vmovdqu64 [rdx + 128], zmm2",
            "vmovdqu64 [rdx + 192], zmm3",
            "vmovdqu64 [rdx + 256], zmm4",
            "vmovdqu64 [rdx + 320], zmm5",
            "vmovdqu64 [rdx + 384], zmm6",
            "vmovdqu64 [rdx + 448], zmm7",
            "vmovdqu64 [rdx + 512], zmm8",
            "vmovdqu64 [rdx + 576], zmm9",
            "vmovdqu64 [rdx + 640], zmm10",
            "vmovdqu64 [rdx + 704], zmm11",
            "vmovdqu64 [rdx + 768], zmm12",
            "vmovdqu64 [rdx + 832], zmm13",
            "vmovdqu64 [rdx + 896], zmm14",
            "vmovdqu64 [rdx + 960], zmm15",
            inout("rdi") source => _,
            inout("rsi") mats => _,
            in("rdx") planes,
            in("rcx") tile_stride,
            inout("r8") count => _,
            in("r9") usize::from(seed_zero),
            inout("r10") permutation => _,
            inout("r11") usize::from(prefetch_next_block) => _,
            out("rax") _,
            out("zmm0") _,
            out("zmm1") _,
            out("zmm2") _,
            out("zmm3") _,
            out("zmm4") _,
            out("zmm5") _,
            out("zmm6") _,
            out("zmm7") _,
            out("zmm8") _,
            out("zmm9") _,
            out("zmm10") _,
            out("zmm11") _,
            out("zmm12") _,
            out("zmm13") _,
            out("zmm14") _,
            out("zmm15") _,
            out("zmm16") _,
            out("zmm17") _,
            out("zmm18") _,
            out("zmm19") _,
            out("zmm20") _,
            out("zmm21") _,
            out("zmm22") _,
            out("zmm23") _,
            out("zmm24") _,
            out("zmm25") _,
            out("zmm26") _,
            out("zmm27") _,
            options(nostack),
        );
    }
}

/// All-181-block shift-free fused root fold kernel:
/// - Loops `block = 0..181` inside a single `#[inline(never)]` call (eliminates 181× call/prologue overhead)
/// - Reads pre-permuted, pre-transposed pair-major `[slot][pair: 0..4][block: 0..181][128 B]` tiles
///   directly via `vmovdqu64` (eliminating all 8 `vpermb` and 8 transpose `vgf2p8affineqb` per tile!).
/// - Slice O25a (`LC_GFNI_HYBRID`) + O25a-split: on AVX512-VBMI2 (Sapphire Rapids),
///   when `use_hybrid` is true (default for `lin`, opt-in via
///   `FLOCK_LC_GFNI_HYBRID_R1=1` for `r1: C`, disabled for `lin` via
///   `FLOCK_NO_LC_GFNI_HYBRID_LIN=1` or globally via `FLOCK_NO_LC_GFNI_HYBRID=1`),
///   offloads 2 of 16 output bytes (`zmm14`, `zmm15`) from Port-0 `vgf2p8affineqb`
///   to Port-5 `vpermb` using 6+6+4 bit decomposition and 6 KiB L1D-resident LUTs
///   built in ~128 cycles via `vgf2p8affineqb` on `[0..63]` (32 -> 28 P0 cycles/pair,
///   28 P0 vs 27 P5 = 98.2% dual-port utilization, -12.5% cycles).
///   When `use_hybrid` is false (default for `r1: C`), calls the pure-GFNI kernel
///   directly with ZERO 6 KiB stack LUT allocation or `HYBRID_LUT_IDX` touch so
///   concurrent `r1: AB` SMT siblings keep their full L1D footprint.
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni"
))]
#[inline(always)]
pub(crate) unsafe fn gfni_fold_word_tiles4_all_blocks_sf(
    source: *const u8,
    mats: *const u64,
    planes: *mut u8,
    count: usize,
    seed_zero: bool,
    use_hybrid: bool,
) {
    #[cfg(target_feature = "avx512vbmi2")]
    if use_hybrid {
        unsafe {
            gfni_fold_word_tiles4_all_blocks_sf_hybrid(source, mats, planes, count, seed_zero);
        }
        return;
    }
    #[cfg(not(target_feature = "avx512vbmi2"))]
    let _ = use_hybrid;
    unsafe {
        gfni_fold_word_tiles4_all_blocks_sf_pure(source, mats, planes, count, seed_zero);
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "avx512vbmi2",
    target_feature = "gfni"
))]
#[repr(C, align(64))]
struct HybridLutIdx {
    lo6: [u8; 64],
    hi16: [u8; 64],
    hi17: [u8; 64],
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "avx512vbmi2",
    target_feature = "gfni"
))]
static HYBRID_LUT_IDX: HybridLutIdx = HybridLutIdx {
    lo6: {
        let mut a = [0u8; 64];
        let mut i = 0;
        while i < 64 {
            a[i] = i as u8;
            i += 1;
        }
        a
    },
    hi16: {
        let mut a = [0u8; 64];
        let mut i = 0;
        while i < 64 {
            a[i] = ((i & 3) << 6) as u8;
            i += 1;
        }
        a
    },
    hi17: {
        let mut a = [0u8; 64];
        let mut i = 0;
        while i < 64 {
            a[i] = (((i >> 2) & 3) << 6) as u8;
            i += 1;
        }
        a
    },
};

/// Slice O32a (`FLOCK_NO_O32A_SF_HYBRID_MSHIFT=1`): replace the 2 Port-0
/// `vpshrdd` bit-extractors per pair in `sf_hybrid` with 2 Port-5-only
/// `vpmultishiftqb` (`avx512vbmi`) instructions, eliminating 8 Port-0 uops/tile
/// (`120.0 -> 112.0` SPR cycles/tile, `-6.67%`, P0=112.03/P5=107.98, 0 leaks,
/// 0 spills, identical 6 KiB `k=2` L1D footprint).
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "avx512vbmi2",
    target_feature = "gfni"
))]
#[inline(always)]
fn o32a_sf_hybrid_mshift_enabled() -> bool {
    use core::sync::atomic::{AtomicU8, Ordering};
    static STATE: AtomicU8 = AtomicU8::new(0);
    #[cold]
    #[inline(never)]
    fn init() -> bool {
        let on = std::env::var_os("FLOCK_NO_O32A_SF_HYBRID_MSHIFT").is_none();
        STATE.store(if on { 2 } else { 1 }, Ordering::Relaxed);
        on
    }
    match STATE.load(Ordering::Relaxed) {
        2 => true,
        1 => false,
        _ => init(),
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "avx512vbmi2",
    target_feature = "gfni"
))]
#[inline(always)]
unsafe fn sf_hybrid_build_luts(mats: *const u64, luts_ptr: *mut u8, count: usize) {
    use core::arch::x86_64::*;
    unsafe {
        let idx_lo6 = _mm512_load_si512(core::ptr::addr_of!(HYBRID_LUT_IDX.lo6).cast());
        let idx_hi16 = _mm512_load_si512(core::ptr::addr_of!(HYBRID_LUT_IDX.hi16).cast());
        let idx_hi17 = _mm512_load_si512(core::ptr::addr_of!(HYBRID_LUT_IDX.hi17).cast());
        let total_pairs = count * 4;
        for p in 0..total_pairs {
            let mp = mats.add(p * 32);
            let m14_0 = _mm512_set1_epi64(*mp.add(14) as i64);
            let m14_1 = _mm512_set1_epi64(*mp.add(30) as i64);
            let m15_0 = _mm512_set1_epi64(*mp.add(15) as i64);
            let m15_1 = _mm512_set1_epi64(*mp.add(31) as i64);
            let lp = luts_ptr.add(p * 384).cast::<__m512i>();
            _mm512_store_si512(lp.add(0), _mm512_gf2p8affine_epi64_epi8::<0>(idx_lo6, m14_0));
            _mm512_store_si512(lp.add(1), _mm512_gf2p8affine_epi64_epi8::<0>(idx_lo6, m14_1));
            _mm512_store_si512(
                lp.add(2),
                _mm512_xor_si512(
                    _mm512_gf2p8affine_epi64_epi8::<0>(idx_hi16, m14_0),
                    _mm512_gf2p8affine_epi64_epi8::<0>(idx_hi17, m14_1),
                ),
            );
            _mm512_store_si512(lp.add(3), _mm512_gf2p8affine_epi64_epi8::<0>(idx_lo6, m15_0));
            _mm512_store_si512(lp.add(4), _mm512_gf2p8affine_epi64_epi8::<0>(idx_lo6, m15_1));
            _mm512_store_si512(
                lp.add(5),
                _mm512_xor_si512(
                    _mm512_gf2p8affine_epi64_epi8::<0>(idx_hi16, m15_0),
                    _mm512_gf2p8affine_epi64_epi8::<0>(idx_hi17, m15_1),
                ),
            );
        }
    }
}

macro_rules! sf_hybrid_pair_mshift {
    ($src0:literal, $src1:literal, $pf0:literal, $pf1:literal, $r11:literal,
     $m0:literal, $m1:literal, $m2:literal, $m3:literal, $m4:literal, $m5:literal, $m6:literal,
     $m7:literal, $m8:literal, $m9:literal, $m10:literal, $m11:literal, $m12:literal, $m13:literal,
     $n0:literal, $n1:literal, $n2:literal, $n3:literal, $n4:literal, $n5:literal, $n6:literal,
     $n7:literal, $n8:literal, $n9:literal, $n10:literal, $n11:literal, $n12:literal, $n13:literal,
     $l0:literal, $l1:literal, $l2:literal, $l3:literal, $l4:literal, $l5:literal) => {
        concat!(
            "vmovdqu64 zmm16, ", $src0, "\n",
            "vmovdqu64 zmm17, ", $src1, "\n",
            "vgf2p8affineqb zmm18, zmm16, [rsi + ", $m0, "]{{1to8}}, 0\n",
            "vpmultishiftqb zmm20, zmm31, zmm16\n",
            "vgf2p8affineqb zmm19, zmm17, [rsi + ", $n0, "]{{1to8}}, 0\n",
            "vpmultishiftqb zmm21, zmm30, zmm17\n",
            "vgf2p8affineqb zmm22, zmm16, [rsi + ", $m1, "]{{1to8}}, 0\n",
            "vgf2p8affineqb zmm23, zmm17, [rsi + ", $n1, "]{{1to8}}, 0\n",
            "vgf2p8affineqb zmm24, zmm16, [rsi + ", $m2, "]{{1to8}}, 0\n",
            "vgf2p8affineqb zmm25, zmm17, [rsi + ", $n2, "]{{1to8}}, 0\n",
            "vpternlogd zmm20, zmm21, zmm28, 0xE4\n",
            "vgf2p8affineqb zmm26, zmm16, [rsi + ", $m3, "]{{1to8}}, 0\n",
            "vgf2p8affineqb zmm27, zmm17, [rsi + ", $n3, "]{{1to8}}, 0\n",
            "vpternlogq zmm0, zmm18, zmm19, 0x96\n",
            "vpternlogq zmm1, zmm22, zmm23, 0x96\n",
            "vpternlogq zmm2, zmm24, zmm25, 0x96\n",
            "vpternlogq zmm3, zmm26, zmm27, 0x96\n",
            "prefetcht0 ", $pf0, "\n",
            "vgf2p8affineqb zmm18, zmm16, [rsi + ", $m4, "]{{1to8}}, 0\n",
            "vpermb zmm21, zmm16, [r10 + ", $l0, "]\n",
            "vgf2p8affineqb zmm19, zmm17, [rsi + ", $n4, "]{{1to8}}, 0\n",
            "vpermb zmm29, zmm17, [r10 + ", $l1, "]\n",
            "vgf2p8affineqb zmm22, zmm16, [rsi + ", $m5, "]{{1to8}}, 0\n",
            "vpermb zmm26, zmm20, [r10 + ", $l2, "]\n",
            "vgf2p8affineqb zmm23, zmm17, [rsi + ", $n5, "]{{1to8}}, 0\n",
            "vgf2p8affineqb zmm24, zmm16, [rsi + ", $m6, "]{{1to8}}, 0\n",
            "vgf2p8affineqb zmm25, zmm17, [rsi + ", $n6, "]{{1to8}}, 0\n",
            "vpternlogq zmm4, zmm18, zmm19, 0x96\n",
            "vpternlogq zmm5, zmm22, zmm23, 0x96\n",
            "vpternlogq zmm21, zmm29, zmm26, 0x96\n",
            "vgf2p8affineqb zmm26, zmm16, [rsi + ", $m7, "]{{1to8}}, 0\n",
            "vgf2p8affineqb zmm27, zmm17, [rsi + ", $n7, "]{{1to8}}, 0\n",
            "vpternlogq zmm6, zmm24, zmm25, 0x96\n",
            "vpxorq zmm14, zmm14, zmm21\n",
            "vpternlogq zmm7, zmm26, zmm27, 0x96\n",
            "prefetcht0 ", $pf1, "\n",
            "vgf2p8affineqb zmm18, zmm16, [rsi + ", $m8, "]{{1to8}}, 0\n",
            "vpermb zmm21, zmm16, [r10 + ", $l3, "]\n",
            "vgf2p8affineqb zmm19, zmm17, [rsi + ", $n8, "]{{1to8}}, 0\n",
            "vpermb zmm29, zmm17, [r10 + ", $l4, "]\n",
            "vgf2p8affineqb zmm22, zmm16, [rsi + ", $m9, "]{{1to8}}, 0\n",
            "vpermb zmm26, zmm20, [r10 + ", $l5, "]\n",
            "vgf2p8affineqb zmm23, zmm17, [rsi + ", $n9, "]{{1to8}}, 0\n",
            "vgf2p8affineqb zmm24, zmm16, [rsi + ", $m10, "]{{1to8}}, 0\n",
            "vgf2p8affineqb zmm25, zmm17, [rsi + ", $n10, "]{{1to8}}, 0\n",
            "vpternlogq zmm8, zmm18, zmm19, 0x96\n",
            "vpternlogq zmm9, zmm22, zmm23, 0x96\n",
            "vpternlogq zmm21, zmm29, zmm26, 0x96\n",
            "vgf2p8affineqb zmm26, zmm16, [rsi + ", $m11, "]{{1to8}}, 0\n",
            "vgf2p8affineqb zmm27, zmm17, [rsi + ", $n11, "]{{1to8}}, 0\n",
            "vpternlogq zmm10, zmm24, zmm25, 0x96\n",
            "vpxorq zmm15, zmm15, zmm21\n",
            "vpternlogq zmm11, zmm26, zmm27, 0x96\n",
            "prefetcht0 ", $r11, "\n",
            "vgf2p8affineqb zmm18, zmm16, [rsi + ", $m12, "]{{1to8}}, 0\n",
            "vgf2p8affineqb zmm19, zmm17, [rsi + ", $n12, "]{{1to8}}, 0\n",
            "vgf2p8affineqb zmm22, zmm16, [rsi + ", $m13, "]{{1to8}}, 0\n",
            "vgf2p8affineqb zmm23, zmm17, [rsi + ", $n13, "]{{1to8}}, 0\n",
            "vpternlogq zmm12, zmm18, zmm19, 0x96\n",
            "vpternlogq zmm13, zmm22, zmm23, 0x96\n",
        )
    };
}

macro_rules! sf_hybrid_pair_legacy {
    ($src0:literal, $src1:literal, $pf0:literal, $pf1:literal, $r11:literal,
     $m0:literal, $m1:literal, $m2:literal, $m3:literal, $m4:literal, $m5:literal, $m6:literal,
     $m7:literal, $m8:literal, $m9:literal, $m10:literal, $m11:literal, $m12:literal, $m13:literal,
     $n0:literal, $n1:literal, $n2:literal, $n3:literal, $n4:literal, $n5:literal, $n6:literal,
     $n7:literal, $n8:literal, $n9:literal, $n10:literal, $n11:literal, $n12:literal, $n13:literal,
     $l0:literal, $l1:literal, $l2:literal, $l3:literal, $l4:literal, $l5:literal) => {
        concat!(
            "vmovdqu64 zmm16, ", $src0, "\n",
            "vmovdqu64 zmm17, ", $src1, "\n",
            "vpshrdd zmm20, zmm16, zmm16, 6\n",
            "vpshrdd zmm21, zmm17, zmm17, 4\n",
            "vgf2p8affineqb zmm18, zmm16, [rsi + ", $m0, "]{{1to8}}, 0\n",
            "vgf2p8affineqb zmm19, zmm17, [rsi + ", $n0, "]{{1to8}}, 0\n",
            "vgf2p8affineqb zmm22, zmm16, [rsi + ", $m1, "]{{1to8}}, 0\n",
            "vgf2p8affineqb zmm23, zmm17, [rsi + ", $n1, "]{{1to8}}, 0\n",
            "vpternlogd zmm20, zmm21, zmm28, 0xE4\n",
            "vgf2p8affineqb zmm24, zmm16, [rsi + ", $m2, "]{{1to8}}, 0\n",
            "vgf2p8affineqb zmm25, zmm17, [rsi + ", $n2, "]{{1to8}}, 0\n",
            "vgf2p8affineqb zmm26, zmm16, [rsi + ", $m3, "]{{1to8}}, 0\n",
            "vgf2p8affineqb zmm27, zmm17, [rsi + ", $n3, "]{{1to8}}, 0\n",
            "vpternlogq zmm0, zmm18, zmm19, 0x96\n",
            "vpternlogq zmm1, zmm22, zmm23, 0x96\n",
            "vpternlogq zmm2, zmm24, zmm25, 0x96\n",
            "vpternlogq zmm3, zmm26, zmm27, 0x96\n",
            "prefetcht0 ", $pf0, "\n",
            "vpermb zmm21, zmm16, [r10 + ", $l0, "]\n",
            "vgf2p8affineqb zmm18, zmm16, [rsi + ", $m4, "]{{1to8}}, 0\n",
            "vgf2p8affineqb zmm19, zmm17, [rsi + ", $n4, "]{{1to8}}, 0\n",
            "vpermb zmm29, zmm17, [r10 + ", $l1, "]\n",
            "vgf2p8affineqb zmm22, zmm16, [rsi + ", $m5, "]{{1to8}}, 0\n",
            "vgf2p8affineqb zmm23, zmm17, [rsi + ", $n5, "]{{1to8}}, 0\n",
            "vpermb zmm30, zmm20, [r10 + ", $l2, "]\n",
            "vgf2p8affineqb zmm24, zmm16, [rsi + ", $m6, "]{{1to8}}, 0\n",
            "vgf2p8affineqb zmm25, zmm17, [rsi + ", $n6, "]{{1to8}}, 0\n",
            "vgf2p8affineqb zmm26, zmm16, [rsi + ", $m7, "]{{1to8}}, 0\n",
            "vgf2p8affineqb zmm27, zmm17, [rsi + ", $n7, "]{{1to8}}, 0\n",
            "vpternlogq zmm4, zmm18, zmm19, 0x96\n",
            "vpternlogq zmm5, zmm22, zmm23, 0x96\n",
            "vpternlogq zmm6, zmm24, zmm25, 0x96\n",
            "vpternlogq zmm7, zmm26, zmm27, 0x96\n",
            "vpternlogq zmm21, zmm29, zmm30, 0x96\n",
            "vpxorq zmm14, zmm14, zmm21\n",
            "prefetcht0 ", $pf1, "\n",
            "vpermb zmm21, zmm16, [r10 + ", $l3, "]\n",
            "vgf2p8affineqb zmm18, zmm16, [rsi + ", $m8, "]{{1to8}}, 0\n",
            "vgf2p8affineqb zmm19, zmm17, [rsi + ", $n8, "]{{1to8}}, 0\n",
            "vpermb zmm29, zmm17, [r10 + ", $l4, "]\n",
            "vgf2p8affineqb zmm22, zmm16, [rsi + ", $m9, "]{{1to8}}, 0\n",
            "vgf2p8affineqb zmm23, zmm17, [rsi + ", $n9, "]{{1to8}}, 0\n",
            "vpermb zmm30, zmm20, [r10 + ", $l5, "]\n",
            "vgf2p8affineqb zmm24, zmm16, [rsi + ", $m10, "]{{1to8}}, 0\n",
            "vgf2p8affineqb zmm25, zmm17, [rsi + ", $n10, "]{{1to8}}, 0\n",
            "vgf2p8affineqb zmm26, zmm16, [rsi + ", $m11, "]{{1to8}}, 0\n",
            "vgf2p8affineqb zmm27, zmm17, [rsi + ", $n11, "]{{1to8}}, 0\n",
            "vpternlogq zmm8, zmm18, zmm19, 0x96\n",
            "vpternlogq zmm9, zmm22, zmm23, 0x96\n",
            "vpternlogq zmm10, zmm24, zmm25, 0x96\n",
            "vpternlogq zmm11, zmm26, zmm27, 0x96\n",
            "vpternlogq zmm21, zmm29, zmm30, 0x96\n",
            "vpxorq zmm15, zmm15, zmm21\n",
            "prefetcht0 ", $r11, "\n",
            "vgf2p8affineqb zmm18, zmm16, [rsi + ", $m12, "]{{1to8}}, 0\n",
            "vgf2p8affineqb zmm19, zmm17, [rsi + ", $n12, "]{{1to8}}, 0\n",
            "vgf2p8affineqb zmm22, zmm16, [rsi + ", $m13, "]{{1to8}}, 0\n",
            "vgf2p8affineqb zmm23, zmm17, [rsi + ", $n13, "]{{1to8}}, 0\n",
            "vpternlogq zmm12, zmm18, zmm19, 0x96\n",
            "vpternlogq zmm13, zmm22, zmm23, 0x96\n",
        )
    };
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "avx512vbmi2",
    target_feature = "gfni"
))]
#[target_feature(enable = "avx512f,avx512bw,avx512vbmi,avx512vbmi2,gfni")]
#[inline(never)]
unsafe fn gfni_fold_word_tiles4_all_blocks_sf_hybrid(
    source: *const u8,
    mats: *const u64,
    planes: *mut u8,
    count: usize,
    seed_zero: bool,
) {
    if !o32a_sf_hybrid_mshift_enabled() {
        unsafe {
            gfni_fold_word_tiles4_all_blocks_sf_hybrid_legacy(source, mats, planes, count, seed_zero);
        }
        return;
    }
    unsafe {
        gfni_fold_word_tiles4_all_blocks_sf_hybrid_mshift(source, mats, planes, count, seed_zero);
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "avx512vbmi2",
    target_feature = "gfni"
))]
#[target_feature(enable = "avx512f,avx512bw,avx512vbmi,avx512vbmi2,gfni")]
#[inline(never)]
unsafe fn gfni_fold_word_tiles4_all_blocks_sf_hybrid_mshift(
    source: *const u8,
    mats: *const u64,
    planes: *mut u8,
    count: usize,
    seed_zero: bool,
) {
    use core::arch::x86_64::*;
    debug_assert!((1..=4).contains(&count));
    const BLOCKS: usize = crate::lincheck::SHIFT_FREE_BLOCKS; // 181
    const PAIR_STRIDE: usize = BLOCKS * 128; // 23168
    const TILE_STRIDE: usize = BLOCKS * 512; // 92672

    #[repr(C, align(64))]
    struct LutBuf([core::mem::MaybeUninit<u8>; 4 * 4 * 6 * 64]);
    let mut luts = LutBuf([core::mem::MaybeUninit::uninit(); 4 * 4 * 6 * 64]);
    let luts_ptr = luts.0.as_mut_ptr().cast::<u8>();

    unsafe {
        sf_hybrid_build_luts(mats, luts_ptr, count);
        let mask03 = _mm512_set1_epi8(0x03);
        let ctrl4 = _mm512_set1_epi64(0x3c34_2c24_1c14_0c04u64 as i64);
        let ctrl6 = _mm512_set1_epi64(0x3e36_2e26_1e16_0e06u64 as i64);
        core::arch::asm!(
            "6:",
            "mov rdi, {block_src}",
            "mov rsi, {mats_base}",
            "mov r10, {luts_base}",
            "mov r8, {count_orig}",
            "lea r11, [rdx + 1024]",
            "cmp {block_rem}, 1",
            "cmove r11, rdx",
            "test r9, r9",
            "jz 2f",
            "vpxord zmm0, zmm0, zmm0",
            "vpxord zmm1, zmm1, zmm1",
            "vpxord zmm2, zmm2, zmm2",
            "vpxord zmm3, zmm3, zmm3",
            "vpxord zmm4, zmm4, zmm4",
            "vpxord zmm5, zmm5, zmm5",
            "vpxord zmm6, zmm6, zmm6",
            "vpxord zmm7, zmm7, zmm7",
            "vpxord zmm8, zmm8, zmm8",
            "vpxord zmm9, zmm9, zmm9",
            "vpxord zmm10, zmm10, zmm10",
            "vpxord zmm11, zmm11, zmm11",
            "vpxord zmm12, zmm12, zmm12",
            "vpxord zmm13, zmm13, zmm13",
            "vpxord zmm14, zmm14, zmm14",
            "vpxord zmm15, zmm15, zmm15",
            "jmp 3f",
            "2:",
            "vmovdqu64 zmm0, [rdx + 0]",
            "vmovdqu64 zmm1, [rdx + 64]",
            "vmovdqu64 zmm2, [rdx + 128]",
            "vmovdqu64 zmm3, [rdx + 192]",
            "vmovdqu64 zmm4, [rdx + 256]",
            "vmovdqu64 zmm5, [rdx + 320]",
            "vmovdqu64 zmm6, [rdx + 384]",
            "vmovdqu64 zmm7, [rdx + 448]",
            "vmovdqu64 zmm8, [rdx + 512]",
            "vmovdqu64 zmm9, [rdx + 576]",
            "vmovdqu64 zmm10, [rdx + 640]",
            "vmovdqu64 zmm11, [rdx + 704]",
            "vmovdqu64 zmm12, [rdx + 768]",
            "vmovdqu64 zmm13, [rdx + 832]",
            "vmovdqu64 zmm14, [rdx + 896]",
            "vmovdqu64 zmm15, [rdx + 960]",
            "3:",
            sf_hybrid_pair_mshift!(
                "[rdi + 0]", "[rdi + 64]", "[rdi + 128]", "[rdi + 192]", "[r11 + 0]",
                0, 8, 16, 24, 32, 40, 48, 56, 64, 72, 80, 88, 96, 104,
                128, 136, 144, 152, 160, 168, 176, 184, 192, 200, 208, 216, 224, 232,
                0, 64, 128, 192, 256, 320
            ),
            sf_hybrid_pair_mshift!(
                "[rdi + {ps}]", "[rdi + {ps} + 64]", "[rdi + {ps} + 128]", "[rdi + {ps} + 192]", "[r11 + 64]",
                256, 264, 272, 280, 288, 296, 304, 312, 320, 328, 336, 344, 352, 360,
                384, 392, 400, 408, 416, 424, 432, 440, 448, 456, 464, 472, 480, 488,
                384, 448, 512, 576, 640, 704
            ),
            sf_hybrid_pair_mshift!(
                "[rdi + {ps2}]", "[rdi + {ps2} + 64]", "[rdi + {ps2} + 128]", "[rdi + {ps2} + 192]", "[r11 + 128]",
                512, 520, 528, 536, 544, 552, 560, 568, 576, 584, 592, 600, 608, 616,
                640, 648, 656, 664, 672, 680, 688, 696, 704, 712, 720, 728, 736, 744,
                768, 832, 896, 960, 1024, 1088
            ),
            sf_hybrid_pair_mshift!(
                "[rdi + {ps3}]", "[rdi + {ps3} + 64]", "[rdi + {ps3} + 128]", "[rdi + {ps3} + 192]", "[r11 + 192]",
                768, 776, 784, 792, 800, 808, 816, 824, 832, 840, 848, 856, 864, 872,
                896, 904, 912, 920, 928, 936, 944, 952, 960, 968, 976, 984, 992, 1000,
                1152, 1216, 1280, 1344, 1408, 1472
            ),
            "dec r8",
            "jz 5f",
            "add rdi, {ts}",
            "add rsi, 1024",
            "add r10, 1536",
            "add r11, 256",
            "jmp 3b",
            "5:",
            "vmovdqu64 [rdx + 0], zmm0",
            "vmovdqu64 [rdx + 64], zmm1",
            "vmovdqu64 [rdx + 128], zmm2",
            "vmovdqu64 [rdx + 192], zmm3",
            "vmovdqu64 [rdx + 256], zmm4",
            "vmovdqu64 [rdx + 320], zmm5",
            "vmovdqu64 [rdx + 384], zmm6",
            "vmovdqu64 [rdx + 448], zmm7",
            "vmovdqu64 [rdx + 512], zmm8",
            "vmovdqu64 [rdx + 576], zmm9",
            "vmovdqu64 [rdx + 640], zmm10",
            "vmovdqu64 [rdx + 704], zmm11",
            "vmovdqu64 [rdx + 768], zmm12",
            "vmovdqu64 [rdx + 832], zmm13",
            "vmovdqu64 [rdx + 896], zmm14",
            "vmovdqu64 [rdx + 960], zmm15",
            "add {block_src}, 128",
            "add rdx, 1024",
            "dec {block_rem}",
            "jnz 6b",
            ps = const PAIR_STRIDE,
            ps2 = const 2 * PAIR_STRIDE,
            ps3 = const 3 * PAIR_STRIDE,
            ts = const TILE_STRIDE,
            block_src = inout(reg) source => _,
            mats_base = in(reg) mats,
            luts_base = in(reg) luts_ptr,
            count_orig = in(reg) count,
            block_rem = inout(reg) BLOCKS => _,
            inout("rdx") planes => _,
            in("r9") usize::from(seed_zero),
            out("rdi") _,
            out("rsi") _,
            out("r8") _,
            out("r10") _,
            out("r11") _,
            out("zmm0") _,
            out("zmm1") _,
            out("zmm2") _,
            out("zmm3") _,
            out("zmm4") _,
            out("zmm5") _,
            out("zmm6") _,
            out("zmm7") _,
            out("zmm8") _,
            out("zmm9") _,
            out("zmm10") _,
            out("zmm11") _,
            out("zmm12") _,
            out("zmm13") _,
            out("zmm14") _,
            out("zmm15") _,
            out("zmm16") _,
            out("zmm17") _,
            out("zmm18") _,
            out("zmm19") _,
            out("zmm20") _,
            out("zmm21") _,
            out("zmm22") _,
            out("zmm23") _,
            out("zmm24") _,
            out("zmm25") _,
            out("zmm26") _,
            out("zmm27") _,
            in("zmm28") mask03,
            out("zmm29") _,
            in("zmm30") ctrl4,
            in("zmm31") ctrl6,
            options(nostack),
        );
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "avx512vbmi2",
    target_feature = "gfni"
))]
#[target_feature(enable = "avx512f,avx512bw,avx512vbmi,avx512vbmi2,gfni")]
#[cold]
#[inline(never)]
unsafe fn gfni_fold_word_tiles4_all_blocks_sf_hybrid_legacy(
    source: *const u8,
    mats: *const u64,
    planes: *mut u8,
    count: usize,
    seed_zero: bool,
) {
    use core::arch::x86_64::*;
    debug_assert!((1..=4).contains(&count));
    const BLOCKS: usize = crate::lincheck::SHIFT_FREE_BLOCKS; // 181
    const PAIR_STRIDE: usize = BLOCKS * 128; // 23168
    const TILE_STRIDE: usize = BLOCKS * 512; // 92672

    #[repr(C, align(64))]
    struct LutBuf([core::mem::MaybeUninit<u8>; 4 * 4 * 6 * 64]);
    let mut luts = LutBuf([core::mem::MaybeUninit::uninit(); 4 * 4 * 6 * 64]);
    let luts_ptr = luts.0.as_mut_ptr().cast::<u8>();

    unsafe {
        sf_hybrid_build_luts(mats, luts_ptr, count);
        let mask03 = _mm512_set1_epi8(0x03);
        core::arch::asm!(
            "6:",
            "mov rdi, {block_src}",
            "mov rsi, {mats_base}",
            "mov r10, {luts_base}",
            "mov r8, {count_orig}",
            "lea r11, [rdx + 1024]",
            "cmp {block_rem}, 1",
            "cmove r11, rdx",
            "test r9, r9",
            "jz 2f",
            "vpxord zmm0, zmm0, zmm0",
            "vpxord zmm1, zmm1, zmm1",
            "vpxord zmm2, zmm2, zmm2",
            "vpxord zmm3, zmm3, zmm3",
            "vpxord zmm4, zmm4, zmm4",
            "vpxord zmm5, zmm5, zmm5",
            "vpxord zmm6, zmm6, zmm6",
            "vpxord zmm7, zmm7, zmm7",
            "vpxord zmm8, zmm8, zmm8",
            "vpxord zmm9, zmm9, zmm9",
            "vpxord zmm10, zmm10, zmm10",
            "vpxord zmm11, zmm11, zmm11",
            "vpxord zmm12, zmm12, zmm12",
            "vpxord zmm13, zmm13, zmm13",
            "vpxord zmm14, zmm14, zmm14",
            "vpxord zmm15, zmm15, zmm15",
            "jmp 3f",
            "2:",
            "vmovdqu64 zmm0, [rdx + 0]",
            "vmovdqu64 zmm1, [rdx + 64]",
            "vmovdqu64 zmm2, [rdx + 128]",
            "vmovdqu64 zmm3, [rdx + 192]",
            "vmovdqu64 zmm4, [rdx + 256]",
            "vmovdqu64 zmm5, [rdx + 320]",
            "vmovdqu64 zmm6, [rdx + 384]",
            "vmovdqu64 zmm7, [rdx + 448]",
            "vmovdqu64 zmm8, [rdx + 512]",
            "vmovdqu64 zmm9, [rdx + 576]",
            "vmovdqu64 zmm10, [rdx + 640]",
            "vmovdqu64 zmm11, [rdx + 704]",
            "vmovdqu64 zmm12, [rdx + 768]",
            "vmovdqu64 zmm13, [rdx + 832]",
            "vmovdqu64 zmm14, [rdx + 896]",
            "vmovdqu64 zmm15, [rdx + 960]",
            "3:",
            sf_hybrid_pair_legacy!(
                "[rdi + 0]", "[rdi + 64]", "[rdi + 128]", "[rdi + 192]", "[r11 + 0]",
                0, 8, 16, 24, 32, 40, 48, 56, 64, 72, 80, 88, 96, 104,
                128, 136, 144, 152, 160, 168, 176, 184, 192, 200, 208, 216, 224, 232,
                0, 64, 128, 192, 256, 320
            ),
            sf_hybrid_pair_legacy!(
                "[rdi + {ps}]", "[rdi + {ps} + 64]", "[rdi + {ps} + 128]", "[rdi + {ps} + 192]", "[r11 + 64]",
                256, 264, 272, 280, 288, 296, 304, 312, 320, 328, 336, 344, 352, 360,
                384, 392, 400, 408, 416, 424, 432, 440, 448, 456, 464, 472, 480, 488,
                384, 448, 512, 576, 640, 704
            ),
            sf_hybrid_pair_legacy!(
                "[rdi + {ps2}]", "[rdi + {ps2} + 64]", "[rdi + {ps2} + 128]", "[rdi + {ps2} + 192]", "[r11 + 128]",
                512, 520, 528, 536, 544, 552, 560, 568, 576, 584, 592, 600, 608, 616,
                640, 648, 656, 664, 672, 680, 688, 696, 704, 712, 720, 728, 736, 744,
                768, 832, 896, 960, 1024, 1088
            ),
            sf_hybrid_pair_legacy!(
                "[rdi + {ps3}]", "[rdi + {ps3} + 64]", "[rdi + {ps3} + 128]", "[rdi + {ps3} + 192]", "[r11 + 192]",
                768, 776, 784, 792, 800, 808, 816, 824, 832, 840, 848, 856, 864, 872,
                896, 904, 912, 920, 928, 936, 944, 952, 960, 968, 976, 984, 992, 1000,
                1152, 1216, 1280, 1344, 1408, 1472
            ),
            "dec r8",
            "jz 5f",
            "add rdi, {ts}",
            "add rsi, 1024",
            "add r10, 1536",
            "add r11, 256",
            "jmp 3b",
            "5:",
            "vmovdqu64 [rdx + 0], zmm0",
            "vmovdqu64 [rdx + 64], zmm1",
            "vmovdqu64 [rdx + 128], zmm2",
            "vmovdqu64 [rdx + 192], zmm3",
            "vmovdqu64 [rdx + 256], zmm4",
            "vmovdqu64 [rdx + 320], zmm5",
            "vmovdqu64 [rdx + 384], zmm6",
            "vmovdqu64 [rdx + 448], zmm7",
            "vmovdqu64 [rdx + 512], zmm8",
            "vmovdqu64 [rdx + 576], zmm9",
            "vmovdqu64 [rdx + 640], zmm10",
            "vmovdqu64 [rdx + 704], zmm11",
            "vmovdqu64 [rdx + 768], zmm12",
            "vmovdqu64 [rdx + 832], zmm13",
            "vmovdqu64 [rdx + 896], zmm14",
            "vmovdqu64 [rdx + 960], zmm15",
            "add {block_src}, 128",
            "add rdx, 1024",
            "dec {block_rem}",
            "jnz 6b",
            ps = const PAIR_STRIDE,
            ps2 = const 2 * PAIR_STRIDE,
            ps3 = const 3 * PAIR_STRIDE,
            ts = const TILE_STRIDE,
            block_src = inout(reg) source => _,
            mats_base = in(reg) mats,
            luts_base = in(reg) luts_ptr,
            count_orig = in(reg) count,
            block_rem = inout(reg) BLOCKS => _,
            inout("rdx") planes => _,
            in("r9") usize::from(seed_zero),
            out("rdi") _,
            out("rsi") _,
            out("r8") _,
            out("r10") _,
            out("r11") _,
            out("zmm0") _,
            out("zmm1") _,
            out("zmm2") _,
            out("zmm3") _,
            out("zmm4") _,
            out("zmm5") _,
            out("zmm6") _,
            out("zmm7") _,
            out("zmm8") _,
            out("zmm9") _,
            out("zmm10") _,
            out("zmm11") _,
            out("zmm12") _,
            out("zmm13") _,
            out("zmm14") _,
            out("zmm15") _,
            out("zmm16") _,
            out("zmm17") _,
            out("zmm18") _,
            out("zmm19") _,
            out("zmm20") _,
            out("zmm21") _,
            out("zmm22") _,
            out("zmm23") _,
            out("zmm24") _,
            out("zmm25") _,
            out("zmm26") _,
            out("zmm27") _,
            in("zmm28") mask03,
            out("zmm29") _,
            out("zmm30") _,
            options(nostack),
        );
    }
}

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "gfni"
))]
#[target_feature(enable = "avx512f,avx512bw,avx512vbmi,gfni")]
#[inline(never)]
unsafe fn gfni_fold_word_tiles4_all_blocks_sf_pure(
    source: *const u8,
    mats: *const u64,
    planes: *mut u8,
    count: usize,
    seed_zero: bool,
) {
    debug_assert!((1..=4).contains(&count));
    const BLOCKS: usize = crate::lincheck::SHIFT_FREE_BLOCKS; // 181
    const PAIR_STRIDE: usize = BLOCKS * 128; // 23168
    const TILE_STRIDE: usize = BLOCKS * 512; // 92672
    unsafe {
        core::arch::asm!(
            "6:", // outer loop over block = 0..181
            "mov rdi, {block_src}",
            "mov rsi, {mats_base}",
            "mov r8, {count_orig}",
            "lea r11, [rdx + 1024]",
            "cmp {block_rem}, 1",
            "cmove r11, rdx",
            "test r9, r9",
            "jz 2f",
            "vpxord zmm0, zmm0, zmm0",
            "vpxord zmm1, zmm1, zmm1",
            "vpxord zmm2, zmm2, zmm2",
            "vpxord zmm3, zmm3, zmm3",
            "vpxord zmm4, zmm4, zmm4",
            "vpxord zmm5, zmm5, zmm5",
            "vpxord zmm6, zmm6, zmm6",
            "vpxord zmm7, zmm7, zmm7",
            "vpxord zmm8, zmm8, zmm8",
            "vpxord zmm9, zmm9, zmm9",
            "vpxord zmm10, zmm10, zmm10",
            "vpxord zmm11, zmm11, zmm11",
            "vpxord zmm12, zmm12, zmm12",
            "vpxord zmm13, zmm13, zmm13",
            "vpxord zmm14, zmm14, zmm14",
            "vpxord zmm15, zmm15, zmm15",
            "jmp 3f",
            "2:",
            "vmovdqu64 zmm0, [rdx + 0]",
            "vmovdqu64 zmm1, [rdx + 64]",
            "vmovdqu64 zmm2, [rdx + 128]",
            "vmovdqu64 zmm3, [rdx + 192]",
            "vmovdqu64 zmm4, [rdx + 256]",
            "vmovdqu64 zmm5, [rdx + 320]",
            "vmovdqu64 zmm6, [rdx + 384]",
            "vmovdqu64 zmm7, [rdx + 448]",
            "vmovdqu64 zmm8, [rdx + 512]",
            "vmovdqu64 zmm9, [rdx + 576]",
            "vmovdqu64 zmm10, [rdx + 640]",
            "vmovdqu64 zmm11, [rdx + 704]",
            "vmovdqu64 zmm12, [rdx + 768]",
            "vmovdqu64 zmm13, [rdx + 832]",
            "vmovdqu64 zmm14, [rdx + 896]",
            "vmovdqu64 zmm15, [rdx + 960]",
            "3:", // inner loop over slot = 0..count
            // Pair 0 (offset 0)
            "vmovdqu64 zmm16, [rdi + 0]",
            "vmovdqu64 zmm17, [rdi + 64]",
            "vgf2p8affineqb zmm18, zmm16, [rsi]{{1to8}}, 0",
            "vgf2p8affineqb zmm19, zmm17, [rsi + 128]{{1to8}}, 0",
            "vgf2p8affineqb zmm22, zmm16, [rsi + 8]{{1to8}}, 0",
            "vgf2p8affineqb zmm23, zmm17, [rsi + 136]{{1to8}}, 0",
            "vgf2p8affineqb zmm24, zmm16, [rsi + 16]{{1to8}}, 0",
            "vgf2p8affineqb zmm25, zmm17, [rsi + 144]{{1to8}}, 0",
            "vgf2p8affineqb zmm26, zmm16, [rsi + 24]{{1to8}}, 0",
            "vgf2p8affineqb zmm27, zmm17, [rsi + 152]{{1to8}}, 0",
            "vpternlogq zmm0, zmm18, zmm19, 0x96",
            "vpternlogq zmm1, zmm22, zmm23, 0x96",
            "vpternlogq zmm2, zmm24, zmm25, 0x96",
            "vpternlogq zmm3, zmm26, zmm27, 0x96",
            "prefetcht0 [rdi + 128]",
            "vgf2p8affineqb zmm18, zmm16, [rsi + 32]{{1to8}}, 0",
            "vgf2p8affineqb zmm19, zmm17, [rsi + 160]{{1to8}}, 0",
            "vgf2p8affineqb zmm22, zmm16, [rsi + 40]{{1to8}}, 0",
            "vgf2p8affineqb zmm23, zmm17, [rsi + 168]{{1to8}}, 0",
            "vgf2p8affineqb zmm24, zmm16, [rsi + 48]{{1to8}}, 0",
            "vgf2p8affineqb zmm25, zmm17, [rsi + 176]{{1to8}}, 0",
            "vgf2p8affineqb zmm26, zmm16, [rsi + 56]{{1to8}}, 0",
            "vgf2p8affineqb zmm27, zmm17, [rsi + 184]{{1to8}}, 0",
            "vpternlogq zmm4, zmm18, zmm19, 0x96",
            "vpternlogq zmm5, zmm22, zmm23, 0x96",
            "vpternlogq zmm6, zmm24, zmm25, 0x96",
            "vpternlogq zmm7, zmm26, zmm27, 0x96",
            "prefetcht0 [rdi + 192]",
            "vgf2p8affineqb zmm18, zmm16, [rsi + 64]{{1to8}}, 0",
            "vgf2p8affineqb zmm19, zmm17, [rsi + 192]{{1to8}}, 0",
            "vgf2p8affineqb zmm22, zmm16, [rsi + 72]{{1to8}}, 0",
            "vgf2p8affineqb zmm23, zmm17, [rsi + 200]{{1to8}}, 0",
            "vgf2p8affineqb zmm24, zmm16, [rsi + 80]{{1to8}}, 0",
            "vgf2p8affineqb zmm25, zmm17, [rsi + 208]{{1to8}}, 0",
            "vgf2p8affineqb zmm26, zmm16, [rsi + 88]{{1to8}}, 0",
            "vgf2p8affineqb zmm27, zmm17, [rsi + 216]{{1to8}}, 0",
            "vpternlogq zmm8, zmm18, zmm19, 0x96",
            "vpternlogq zmm9, zmm22, zmm23, 0x96",
            "vpternlogq zmm10, zmm24, zmm25, 0x96",
            "vpternlogq zmm11, zmm26, zmm27, 0x96",
            "prefetcht0 [r11 + 0]",
            "vgf2p8affineqb zmm18, zmm16, [rsi + 96]{{1to8}}, 0",
            "vgf2p8affineqb zmm19, zmm17, [rsi + 224]{{1to8}}, 0",
            "vgf2p8affineqb zmm22, zmm16, [rsi + 104]{{1to8}}, 0",
            "vgf2p8affineqb zmm23, zmm17, [rsi + 232]{{1to8}}, 0",
            "vgf2p8affineqb zmm24, zmm16, [rsi + 112]{{1to8}}, 0",
            "vgf2p8affineqb zmm25, zmm17, [rsi + 240]{{1to8}}, 0",
            "vgf2p8affineqb zmm26, zmm16, [rsi + 120]{{1to8}}, 0",
            "vgf2p8affineqb zmm27, zmm17, [rsi + 248]{{1to8}}, 0",
            "vpternlogq zmm12, zmm18, zmm19, 0x96",
            "vpternlogq zmm13, zmm22, zmm23, 0x96",
            "vpternlogq zmm14, zmm24, zmm25, 0x96",
            "vpternlogq zmm15, zmm26, zmm27, 0x96",
            // Pair 1 (offset PAIR_STRIDE)
            "vmovdqu64 zmm16, [rdi + {ps}]",
            "vmovdqu64 zmm17, [rdi + {ps} + 64]",
            "vgf2p8affineqb zmm18, zmm16, [rsi + 256]{{1to8}}, 0",
            "vgf2p8affineqb zmm19, zmm17, [rsi + 384]{{1to8}}, 0",
            "vgf2p8affineqb zmm22, zmm16, [rsi + 264]{{1to8}}, 0",
            "vgf2p8affineqb zmm23, zmm17, [rsi + 392]{{1to8}}, 0",
            "vgf2p8affineqb zmm24, zmm16, [rsi + 272]{{1to8}}, 0",
            "vgf2p8affineqb zmm25, zmm17, [rsi + 400]{{1to8}}, 0",
            "vgf2p8affineqb zmm26, zmm16, [rsi + 280]{{1to8}}, 0",
            "vgf2p8affineqb zmm27, zmm17, [rsi + 408]{{1to8}}, 0",
            "vpternlogq zmm0, zmm18, zmm19, 0x96",
            "vpternlogq zmm1, zmm22, zmm23, 0x96",
            "vpternlogq zmm2, zmm24, zmm25, 0x96",
            "vpternlogq zmm3, zmm26, zmm27, 0x96",
            "prefetcht0 [rdi + {ps} + 128]",
            "vgf2p8affineqb zmm18, zmm16, [rsi + 288]{{1to8}}, 0",
            "vgf2p8affineqb zmm19, zmm17, [rsi + 416]{{1to8}}, 0",
            "vgf2p8affineqb zmm22, zmm16, [rsi + 296]{{1to8}}, 0",
            "vgf2p8affineqb zmm23, zmm17, [rsi + 424]{{1to8}}, 0",
            "vgf2p8affineqb zmm24, zmm16, [rsi + 304]{{1to8}}, 0",
            "vgf2p8affineqb zmm25, zmm17, [rsi + 432]{{1to8}}, 0",
            "vgf2p8affineqb zmm26, zmm16, [rsi + 312]{{1to8}}, 0",
            "vgf2p8affineqb zmm27, zmm17, [rsi + 440]{{1to8}}, 0",
            "vpternlogq zmm4, zmm18, zmm19, 0x96",
            "vpternlogq zmm5, zmm22, zmm23, 0x96",
            "vpternlogq zmm6, zmm24, zmm25, 0x96",
            "vpternlogq zmm7, zmm26, zmm27, 0x96",
            "prefetcht0 [rdi + {ps} + 192]",
            "vgf2p8affineqb zmm18, zmm16, [rsi + 320]{{1to8}}, 0",
            "vgf2p8affineqb zmm19, zmm17, [rsi + 448]{{1to8}}, 0",
            "vgf2p8affineqb zmm22, zmm16, [rsi + 328]{{1to8}}, 0",
            "vgf2p8affineqb zmm23, zmm17, [rsi + 456]{{1to8}}, 0",
            "vgf2p8affineqb zmm24, zmm16, [rsi + 336]{{1to8}}, 0",
            "vgf2p8affineqb zmm25, zmm17, [rsi + 464]{{1to8}}, 0",
            "vgf2p8affineqb zmm26, zmm16, [rsi + 344]{{1to8}}, 0",
            "vgf2p8affineqb zmm27, zmm17, [rsi + 472]{{1to8}}, 0",
            "vpternlogq zmm8, zmm18, zmm19, 0x96",
            "vpternlogq zmm9, zmm22, zmm23, 0x96",
            "vpternlogq zmm10, zmm24, zmm25, 0x96",
            "vpternlogq zmm11, zmm26, zmm27, 0x96",
            "prefetcht0 [r11 + 64]",
            "vgf2p8affineqb zmm18, zmm16, [rsi + 352]{{1to8}}, 0",
            "vgf2p8affineqb zmm19, zmm17, [rsi + 480]{{1to8}}, 0",
            "vgf2p8affineqb zmm22, zmm16, [rsi + 360]{{1to8}}, 0",
            "vgf2p8affineqb zmm23, zmm17, [rsi + 488]{{1to8}}, 0",
            "vgf2p8affineqb zmm24, zmm16, [rsi + 368]{{1to8}}, 0",
            "vgf2p8affineqb zmm25, zmm17, [rsi + 496]{{1to8}}, 0",
            "vgf2p8affineqb zmm26, zmm16, [rsi + 376]{{1to8}}, 0",
            "vgf2p8affineqb zmm27, zmm17, [rsi + 504]{{1to8}}, 0",
            "vpternlogq zmm12, zmm18, zmm19, 0x96",
            "vpternlogq zmm13, zmm22, zmm23, 0x96",
            "vpternlogq zmm14, zmm24, zmm25, 0x96",
            "vpternlogq zmm15, zmm26, zmm27, 0x96",
            // Pair 2 (offset 2 * PAIR_STRIDE)
            "vmovdqu64 zmm16, [rdi + {ps2}]",
            "vmovdqu64 zmm17, [rdi + {ps2} + 64]",
            "vgf2p8affineqb zmm18, zmm16, [rsi + 512]{{1to8}}, 0",
            "vgf2p8affineqb zmm19, zmm17, [rsi + 640]{{1to8}}, 0",
            "vgf2p8affineqb zmm22, zmm16, [rsi + 520]{{1to8}}, 0",
            "vgf2p8affineqb zmm23, zmm17, [rsi + 648]{{1to8}}, 0",
            "vgf2p8affineqb zmm24, zmm16, [rsi + 528]{{1to8}}, 0",
            "vgf2p8affineqb zmm25, zmm17, [rsi + 656]{{1to8}}, 0",
            "vgf2p8affineqb zmm26, zmm16, [rsi + 536]{{1to8}}, 0",
            "vgf2p8affineqb zmm27, zmm17, [rsi + 664]{{1to8}}, 0",
            "vpternlogq zmm0, zmm18, zmm19, 0x96",
            "vpternlogq zmm1, zmm22, zmm23, 0x96",
            "vpternlogq zmm2, zmm24, zmm25, 0x96",
            "vpternlogq zmm3, zmm26, zmm27, 0x96",
            "prefetcht0 [rdi + {ps2} + 128]",
            "vgf2p8affineqb zmm18, zmm16, [rsi + 544]{{1to8}}, 0",
            "vgf2p8affineqb zmm19, zmm17, [rsi + 672]{{1to8}}, 0",
            "vgf2p8affineqb zmm22, zmm16, [rsi + 552]{{1to8}}, 0",
            "vgf2p8affineqb zmm23, zmm17, [rsi + 680]{{1to8}}, 0",
            "vgf2p8affineqb zmm24, zmm16, [rsi + 560]{{1to8}}, 0",
            "vgf2p8affineqb zmm25, zmm17, [rsi + 688]{{1to8}}, 0",
            "vgf2p8affineqb zmm26, zmm16, [rsi + 568]{{1to8}}, 0",
            "vgf2p8affineqb zmm27, zmm17, [rsi + 696]{{1to8}}, 0",
            "vpternlogq zmm4, zmm18, zmm19, 0x96",
            "vpternlogq zmm5, zmm22, zmm23, 0x96",
            "vpternlogq zmm6, zmm24, zmm25, 0x96",
            "vpternlogq zmm7, zmm26, zmm27, 0x96",
            "prefetcht0 [rdi + {ps2} + 192]",
            "vgf2p8affineqb zmm18, zmm16, [rsi + 576]{{1to8}}, 0",
            "vgf2p8affineqb zmm19, zmm17, [rsi + 704]{{1to8}}, 0",
            "vgf2p8affineqb zmm22, zmm16, [rsi + 584]{{1to8}}, 0",
            "vgf2p8affineqb zmm23, zmm17, [rsi + 712]{{1to8}}, 0",
            "vgf2p8affineqb zmm24, zmm16, [rsi + 592]{{1to8}}, 0",
            "vgf2p8affineqb zmm25, zmm17, [rsi + 720]{{1to8}}, 0",
            "vgf2p8affineqb zmm26, zmm16, [rsi + 600]{{1to8}}, 0",
            "vgf2p8affineqb zmm27, zmm17, [rsi + 728]{{1to8}}, 0",
            "vpternlogq zmm8, zmm18, zmm19, 0x96",
            "vpternlogq zmm9, zmm22, zmm23, 0x96",
            "vpternlogq zmm10, zmm24, zmm25, 0x96",
            "vpternlogq zmm11, zmm26, zmm27, 0x96",
            "prefetcht0 [r11 + 128]",
            "vgf2p8affineqb zmm18, zmm16, [rsi + 608]{{1to8}}, 0",
            "vgf2p8affineqb zmm19, zmm17, [rsi + 736]{{1to8}}, 0",
            "vgf2p8affineqb zmm22, zmm16, [rsi + 616]{{1to8}}, 0",
            "vgf2p8affineqb zmm23, zmm17, [rsi + 744]{{1to8}}, 0",
            "vgf2p8affineqb zmm24, zmm16, [rsi + 624]{{1to8}}, 0",
            "vgf2p8affineqb zmm25, zmm17, [rsi + 752]{{1to8}}, 0",
            "vgf2p8affineqb zmm26, zmm16, [rsi + 632]{{1to8}}, 0",
            "vgf2p8affineqb zmm27, zmm17, [rsi + 760]{{1to8}}, 0",
            "vpternlogq zmm12, zmm18, zmm19, 0x96",
            "vpternlogq zmm13, zmm22, zmm23, 0x96",
            "vpternlogq zmm14, zmm24, zmm25, 0x96",
            "vpternlogq zmm15, zmm26, zmm27, 0x96",
            // Pair 3 (offset 3 * PAIR_STRIDE)
            "vmovdqu64 zmm16, [rdi + {ps3}]",
            "vmovdqu64 zmm17, [rdi + {ps3} + 64]",
            "vgf2p8affineqb zmm18, zmm16, [rsi + 768]{{1to8}}, 0",
            "vgf2p8affineqb zmm19, zmm17, [rsi + 896]{{1to8}}, 0",
            "vgf2p8affineqb zmm22, zmm16, [rsi + 776]{{1to8}}, 0",
            "vgf2p8affineqb zmm23, zmm17, [rsi + 904]{{1to8}}, 0",
            "vgf2p8affineqb zmm24, zmm16, [rsi + 784]{{1to8}}, 0",
            "vgf2p8affineqb zmm25, zmm17, [rsi + 912]{{1to8}}, 0",
            "vgf2p8affineqb zmm26, zmm16, [rsi + 792]{{1to8}}, 0",
            "vgf2p8affineqb zmm27, zmm17, [rsi + 920]{{1to8}}, 0",
            "vpternlogq zmm0, zmm18, zmm19, 0x96",
            "vpternlogq zmm1, zmm22, zmm23, 0x96",
            "vpternlogq zmm2, zmm24, zmm25, 0x96",
            "vpternlogq zmm3, zmm26, zmm27, 0x96",
            "prefetcht0 [rdi + {ps3} + 128]",
            "vgf2p8affineqb zmm18, zmm16, [rsi + 800]{{1to8}}, 0",
            "vgf2p8affineqb zmm19, zmm17, [rsi + 928]{{1to8}}, 0",
            "vgf2p8affineqb zmm22, zmm16, [rsi + 808]{{1to8}}, 0",
            "vgf2p8affineqb zmm23, zmm17, [rsi + 936]{{1to8}}, 0",
            "vgf2p8affineqb zmm24, zmm16, [rsi + 816]{{1to8}}, 0",
            "vgf2p8affineqb zmm25, zmm17, [rsi + 944]{{1to8}}, 0",
            "vgf2p8affineqb zmm26, zmm16, [rsi + 824]{{1to8}}, 0",
            "vgf2p8affineqb zmm27, zmm17, [rsi + 952]{{1to8}}, 0",
            "vpternlogq zmm4, zmm18, zmm19, 0x96",
            "vpternlogq zmm5, zmm22, zmm23, 0x96",
            "vpternlogq zmm6, zmm24, zmm25, 0x96",
            "vpternlogq zmm7, zmm26, zmm27, 0x96",
            "prefetcht0 [rdi + {ps3} + 192]",
            "vgf2p8affineqb zmm18, zmm16, [rsi + 832]{{1to8}}, 0",
            "vgf2p8affineqb zmm19, zmm17, [rsi + 960]{{1to8}}, 0",
            "vgf2p8affineqb zmm22, zmm16, [rsi + 840]{{1to8}}, 0",
            "vgf2p8affineqb zmm23, zmm17, [rsi + 968]{{1to8}}, 0",
            "vgf2p8affineqb zmm24, zmm16, [rsi + 848]{{1to8}}, 0",
            "vgf2p8affineqb zmm25, zmm17, [rsi + 976]{{1to8}}, 0",
            "vgf2p8affineqb zmm26, zmm16, [rsi + 856]{{1to8}}, 0",
            "vgf2p8affineqb zmm27, zmm17, [rsi + 984]{{1to8}}, 0",
            "vpternlogq zmm8, zmm18, zmm19, 0x96",
            "vpternlogq zmm9, zmm22, zmm23, 0x96",
            "vpternlogq zmm10, zmm24, zmm25, 0x96",
            "vpternlogq zmm11, zmm26, zmm27, 0x96",
            "prefetcht0 [r11 + 192]",
            "vgf2p8affineqb zmm18, zmm16, [rsi + 864]{{1to8}}, 0",
            "vgf2p8affineqb zmm19, zmm17, [rsi + 992]{{1to8}}, 0",
            "vgf2p8affineqb zmm22, zmm16, [rsi + 872]{{1to8}}, 0",
            "vgf2p8affineqb zmm23, zmm17, [rsi + 1000]{{1to8}}, 0",
            "vgf2p8affineqb zmm24, zmm16, [rsi + 880]{{1to8}}, 0",
            "vgf2p8affineqb zmm25, zmm17, [rsi + 1008]{{1to8}}, 0",
            "vgf2p8affineqb zmm26, zmm16, [rsi + 888]{{1to8}}, 0",
            "vgf2p8affineqb zmm27, zmm17, [rsi + 1016]{{1to8}}, 0",
            "vpternlogq zmm12, zmm18, zmm19, 0x96",
            "vpternlogq zmm13, zmm22, zmm23, 0x96",
            "vpternlogq zmm14, zmm24, zmm25, 0x96",
            "vpternlogq zmm15, zmm26, zmm27, 0x96",
            "dec r8",
            "jz 5f",
            "add rdi, {ts}",
            "add rsi, 1024",
            "add r11, 256",
            "jmp 3b",
            "5:",
            "vmovdqu64 [rdx + 0], zmm0",
            "vmovdqu64 [rdx + 64], zmm1",
            "vmovdqu64 [rdx + 128], zmm2",
            "vmovdqu64 [rdx + 192], zmm3",
            "vmovdqu64 [rdx + 256], zmm4",
            "vmovdqu64 [rdx + 320], zmm5",
            "vmovdqu64 [rdx + 384], zmm6",
            "vmovdqu64 [rdx + 448], zmm7",
            "vmovdqu64 [rdx + 512], zmm8",
            "vmovdqu64 [rdx + 576], zmm9",
            "vmovdqu64 [rdx + 640], zmm10",
            "vmovdqu64 [rdx + 704], zmm11",
            "vmovdqu64 [rdx + 768], zmm12",
            "vmovdqu64 [rdx + 832], zmm13",
            "vmovdqu64 [rdx + 896], zmm14",
            "vmovdqu64 [rdx + 960], zmm15",
            "add {block_src}, 128",
            "add rdx, 1024",
            "dec {block_rem}",
            "jnz 6b",
            ps = const PAIR_STRIDE,
            ps2 = const 2 * PAIR_STRIDE,
            ps3 = const 3 * PAIR_STRIDE,
            ts = const TILE_STRIDE,
            block_src = inout(reg) source => _,
            mats_base = in(reg) mats,
            count_orig = in(reg) count,
            block_rem = inout(reg) BLOCKS => _,
            inout("rdx") planes => _,
            in("r9") usize::from(seed_zero),
            out("rdi") _,
            out("rsi") _,
            out("r8") _,
            out("r11") _,
            out("zmm0") _,
            out("zmm1") _,
            out("zmm2") _,
            out("zmm3") _,
            out("zmm4") _,
            out("zmm5") _,
            out("zmm6") _,
            out("zmm7") _,
            out("zmm8") _,
            out("zmm9") _,
            out("zmm10") _,
            out("zmm11") _,
            out("zmm12") _,
            out("zmm13") _,
            out("zmm14") _,
            out("zmm15") _,
            out("zmm16") _,
            out("zmm17") _,
            out("zmm18") _,
            out("zmm19") _,
            out("zmm22") _,
            out("zmm23") _,
            out("zmm24") _,
            out("zmm25") _,
            out("zmm26") _,
            out("zmm27") _,
            options(nostack),
        );
    }
}

#[cfg(all(
    test,
    target_arch = "x86_64",
    target_feature = "avx512f",
    target_feature = "avx512bw",
    target_feature = "avx512vbmi",
    target_feature = "avx512vbmi2",
    target_feature = "gfni"
))]
mod hybrid_tests {
    use super::*;

    #[test]
    fn sf_hybrid_matches_pure_all_counts() {
        const BLOCKS: usize = crate::lincheck::SHIFT_FREE_BLOCKS;
        let mut s = 0x1234_5678_9abc_def0u64;
        let mut next_u64 = || {
            s = s.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = s;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^ (z >> 31)
        };
        let mut source = vec![0u8; 4 * BLOCKS * 512];
        for chunk in source.chunks_exact_mut(8) {
            chunk.copy_from_slice(&next_u64().to_le_bytes());
        }
        let mut mats = vec![0u64; 4 * 128];
        for m in &mut mats {
            *m = next_u64();
        }
        let mut init_planes = vec![0u8; BLOCKS * 1024];
        for chunk in init_planes.chunks_exact_mut(8) {
            chunk.copy_from_slice(&next_u64().to_le_bytes());
        }

        for count in 1..=4usize {
            for seed_zero in [true, false] {
                let mut pure_planes = init_planes.clone();
                let mut hybrid_planes = init_planes.clone();
                let mut hybrid_mshift = init_planes.clone();
                let mut hybrid_legacy = init_planes.clone();
                let mut dispatch_pure = init_planes.clone();
                let mut dispatch_hybrid = init_planes.clone();
                unsafe {
                    gfni_fold_word_tiles4_all_blocks_sf_pure(
                        source.as_ptr(),
                        mats.as_ptr(),
                        pure_planes.as_mut_ptr(),
                        count,
                        seed_zero,
                    );
                    gfni_fold_word_tiles4_all_blocks_sf_hybrid(
                        source.as_ptr(),
                        mats.as_ptr(),
                        hybrid_planes.as_mut_ptr(),
                        count,
                        seed_zero,
                    );
                    gfni_fold_word_tiles4_all_blocks_sf_hybrid_mshift(
                        source.as_ptr(),
                        mats.as_ptr(),
                        hybrid_mshift.as_mut_ptr(),
                        count,
                        seed_zero,
                    );
                    gfni_fold_word_tiles4_all_blocks_sf_hybrid_legacy(
                        source.as_ptr(),
                        mats.as_ptr(),
                        hybrid_legacy.as_mut_ptr(),
                        count,
                        seed_zero,
                    );
                    gfni_fold_word_tiles4_all_blocks_sf(
                        source.as_ptr(),
                        mats.as_ptr(),
                        dispatch_pure.as_mut_ptr(),
                        count,
                        seed_zero,
                        false,
                    );
                    gfni_fold_word_tiles4_all_blocks_sf(
                        source.as_ptr(),
                        mats.as_ptr(),
                        dispatch_hybrid.as_mut_ptr(),
                        count,
                        seed_zero,
                        true,
                    );
                }
                assert_eq!(
                    hybrid_planes, pure_planes,
                    "hybrid vs pure mismatch for count={count} seed_zero={seed_zero}"
                );
                assert_eq!(
                    hybrid_mshift, pure_planes,
                    "O32a hybrid_mshift vs pure mismatch for count={count} seed_zero={seed_zero}"
                );
                assert_eq!(
                    hybrid_legacy, pure_planes,
                    "hybrid_legacy vs pure mismatch for count={count} seed_zero={seed_zero}"
                );
                assert_eq!(
                    dispatch_pure, pure_planes,
                    "dispatch(false) vs pure mismatch for count={count} seed_zero={seed_zero}"
                );
                assert_eq!(
                    dispatch_hybrid, pure_planes,
                    "dispatch(true) vs pure mismatch for count={count} seed_zero={seed_zero}"
                );
            }
        }
    }
}
