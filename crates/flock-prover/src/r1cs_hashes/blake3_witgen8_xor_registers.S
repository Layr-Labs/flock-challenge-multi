// Rank-22 dense + partial2..7 projection kernels (incumbent + Golden Cove zero-P0-steal _rs, zmm21 preserved).
.text
.macro xb d,m
 vpbroadcastq zmm\d,\m
.endm
.macro xl d,m
 vmovdqu64 zmm\d,\m
.endm
.macro xs m,s
 vmovdqa64 \m,zmm\s
.endm
.macro xd d,s,o
 vgf2p8affineqb zmm\d,zmm\s,[rdx+\o],0
.endm
.macro xc d,s,o
 vgf2p8affineqb zmm\d,zmm\s,[rcx+\o],0
.endm
.macro xa d,s,t
 vgf2p8affineqb zmm\d,zmm\s,zmm\t,0
.endm
.macro xam d,s,m
 vgf2p8affineqb zmm\d,zmm\s,\m,0
.endm
.macro xt d,a,b
 vpternlogq zmm\d,zmm\a,zmm\b,0x96
.endm
.macro xtm d,a,m
 vpternlogq zmm\d,zmm\a,\m,0x96
.endm
.macro xx d,a,b
 vpxorq zmm\d,zmm\a,zmm\b
.endm
.macro xm d,a,b
 vgf2p8mulb zmm\d,zmm\a,zmm\b
.endm
.p2align 6
.globl flock_family19_mixedp20_first
.hidden flock_family19_mixedp20_first
.type flock_family19_mixedp20_first,@function
flock_family19_mixedp20_first:
xb 0,[rdi+0x38];xl 1,[rdx+0x580];xb 2,[rdi+0x18];xb 3,[rdi]
xa 0,0,1;xd 4,2,0x640;xd 5,3,0x480;xt 5,0,4
xb 6,[rdi+0x28];xb 7,[rdi+0x20];xa 8,7,1;xt 7,2,6
xa 1,6,1;xb 9,[rdi+0x30];xd 10,2,0x540;xt 2,3,9
xd 2,2,0x5c0;xb 11,[rdi+0x10];xd 12,11,0x700;xb 13,[rdi+0x8]
xt 11,3,13;xt 6,9,11;xd 6,6,0x440;xd 9,9,0x780
xx 14,13,7;xd 15,14,0x400;xt 15,6,5;xd 16,13,0x600
xt 16,9,15;xd 11,11,0x7c0;xd 17,7,0x600;xt 2,17,15
xd 18,3,0x840;xt 18,12,16;xt 3,13,7;xd 7,7,0x800
xt 16,11,7;xd 3,3,0x4c0;xt 3,11,2;xd 19,14,0x6c0
xt 12,19,2;xd 13,13,0x680;xd 20,14,0x500;xt 7,20,10
xt 19,18,7;xt 20,8,16;xd 0,14,0x740;xt 8,0,18
xd 14,14,0x480;xt 16,10,13;xt 13,14,12;xt 10,1,12
xt 1,7,3;xl 4,[rcx+0x580];xb 6,[rsi+0x38];xb 5,[rsi]
xa 6,6,4;xc 9,5,0x480;xb 17,[rsi+0x18];xc 15,17,0x640
xt 9,6,15;xb 11,[rsi+0x20];xa 2,11,4;xb 0,[rsi+0x28]
xa 4,0,4;xt 11,17,0;xb 18,[rsi+0x10];xb 14,[rsi+0x8]
xc 12,18,0x700;xt 18,5,14;xb 7,[rsi+0x30];xt 0,7,18
xc 18,18,0x7c0;xc 0,0,0x440;xx 6,14,11;xc 15,6,0x400
xt 15,0,9;xc 0,7,0x780;xt 7,5,17;xc 7,7,0x5c0
xc 9,14,0x600;xt 9,0,15;xc 0,11,0x600;xt 7,0,15
xc 0,11,0x800;xt 11,5,14;xc 11,11,0x4c0;xt 11,18,7
xm 26,3,11;xc 5,5,0x840;xt 18,0,9;xt 5,12,9
xc 15,6,0x6c0;xt 12,15,7;xc 14,14,0x680;xc 17,17,0x540
xc 3,6,0x480;xt 3,14,12;xm 30,13,3;xt 12,17,4
xm 24,10,12;xt 14,17,18;xm 31,16,14;xc 9,6,0x500
xt 18,9,2;xt 9,17,0;xm 25,20,18;xt 4,9,11
xm 28,1,4;xt 15,5,9;xm 27,19,15;xc 6,6,0x740
xt 2,6,5;xm 29,8,2
ret
.size flock_family19_mixedp20_first,.-flock_family19_mixedp20_first
.macro f19_leg_body
xl 0,[rdx+0x580];xb 1,[rdi+0x38];xb 2,[rdi];xa 1,1,0
xd 3,2,0x480;xb 4,[rdi+0x18];xd 5,4,0x640;xt 3,1,5
xb 6,[rdi+0x20];xb 7,[rdi+0x28];xa 8,6,0;xt 6,4,7
xb 9,[rdi+0x10];xa 0,7,0;xd 10,9,0x700;xb 11,[rdi+0x8]
xt 9,2,11;xb 12,[rdi+0x30];xt 7,12,9;xd 7,7,0x440
xx 13,11,6;xd 14,13,0x400;xt 14,7,3;xd 9,9,0x7c0
xd 15,12,0x780;xt 12,2,4;xd 12,12,0x5c0;xd 4,4,0x540
xd 16,11,0x600;xt 16,15,14;xd 17,6,0x600;xt 12,17,14
xd 18,6,0x800;xt 6,2,11;xd 11,11,0x680;xd 6,6,0x4c0
xd 2,2,0x840;xt 6,9,12;xt 9,18,16;xt 2,10,16
xd 19,13,0x6c0;xt 10,19,12;xd 20,13,0x500;xt 18,20,4
xt 20,8,9;xt 19,2,18;xd 1,13,0x740;xt 8,1,2
xt 9,4,11;xd 13,13,0x480;xt 11,13,10;xt 4,0,10
xt 0,18,6;xl 5,[rcx+0x580];xb 7,[rsi+0x38];xa 7,7,5
xb 3,[rsi];xb 15,[rsi+0x18];xc 17,15,0x640;xc 14,3,0x480
xt 14,7,17;xb 16,[rsi+0x20];xa 12,16,5;xb 1,[rsi+0x10]
xb 2,[rsi+0x28];xa 5,2,5;xt 16,15,2;xb 13,[rsi+0x8]
xc 10,1,0x700;xt 1,3,13;xb 18,[rsi+0x30];xt 2,18,1
xc 1,1,0x7c0;xc 2,2,0x440;xx 7,13,16;xc 17,7,0x400
xt 17,2,14;xc 2,18,0x780;xt 18,3,15;xc 14,13,0x600
xt 14,2,17;xc 18,18,0x5c0;xc 2,16,0x600;xt 18,2,17
xc 2,16,0x800;xt 16,3,13;xc 16,16,0x4c0;xt 16,1,18
xm 6,6,16;xt 1,2,14;xc 3,3,0x840;xt 3,10,14
xc 13,13,0x680;xc 17,7,0x6c0;xt 10,17,18;xc 14,7,0x480
xt 14,13,10;xm 11,11,14;xc 15,15,0x540;xt 10,15,5
xm 4,4,10;xt 13,15,1;xm 9,9,13;xc 18,7,0x500
xt 15,18,2;xt 5,15,16;xm 0,0,5;xt 18,12,1
xm 20,20,18;xt 17,3,15;xm 19,19,17;xc 7,7,0x740
xt 12,7,3;xm 8,8,12
.endm
.p2align 6
.globl flock_family19_mixedp20_next
.hidden flock_family19_mixedp20_next
.type flock_family19_mixedp20_next,@function
flock_family19_mixedp20_next:
f19_leg_body
xx 30,30,11;xx 25,25,20;xx 24,24,4;xx 27,27,19
xx 29,29,8;xx 31,31,9;xx 26,26,6;xx 28,28,0
ret
.size flock_family19_mixedp20_next,.-flock_family19_mixedp20_next
.p2align 6
.globl flock_family19_mixedp20_store
.hidden flock_family19_mixedp20_store
.type flock_family19_mixedp20_store,@function
flock_family19_mixedp20_store:
f19_leg_body
xs [r10],4;xs [r10+0x40],20;xs [r10+0x80],6;xs [r10+0xc0],19
xs [r10+0x100],0;xs [r10+0x140],8;xs [r10+0x180],11;xs [r10+0x1c0],9
ret
.size flock_family19_mixedp20_store,.-flock_family19_mixedp20_store
.p2align 6
.globl flock_family19_mixedp20_tern
.hidden flock_family19_mixedp20_tern
.type flock_family19_mixedp20_tern,@function
flock_family19_mixedp20_tern:
f19_leg_body
xtm 24,4,[r10];xtm 25,20,[r10+0x40];xtm 26,6,[r10+0x80];xtm 27,19,[r10+0xc0]
xtm 28,0,[r10+0x100];xtm 29,8,[r10+0x140];xtm 30,11,[r10+0x180];xtm 31,9,[r10+0x1c0]
ret
.size flock_family19_mixedp20_tern,.-flock_family19_mixedp20_tern
.purgem f19_leg_body
.macro f19_fin m, a, r, o
.if \m == 0
.elseif \m == 1
vpxorq \a,\a,\r
.elseif \m == 2
vmovdqa64 [r10+\o],\r
.else
vpternlogq \a,\r,[r10+\o],0x96
.endif
.endm
.macro f19_xm m, acc, dst, a, b
.if \m == 0
xm \acc,\a,\b
.else
xm \dst,\a,\b
.endif
.endm
.macro f19_rs_body m
xb 0,[rdi+0x38];xb 1,[rdi];xb 2,[rdi+0x18];xb 6,[rdi+0x10]
xd 0,0,0x580;xb 5,[rdi+0x28];xd 7,1,0x480;xb 8,[rdi+0x8]
xb 3,[rdi+0x20];xd 4,2,0x640;xd 12,2,0x540;xb 9,[rdi+0x30]
xd 10,9,0x780;xd 11,8,0x600;xt 7,0,4;xd 0,6,0x700
xt 6,1,8;xd 4,6,0x7c0;xt 6,9,5;xt 9,1,2
xd 9,9,0x5c0;xd 6,6,0x440;xt 2,3,5;xd 13,2,0x600
xx 14,8,2;xd 15,14,0x400;xd 17,14,0x500;xd 16,14,0x6c0
xd 3,3,0x580;xt 15,6,7;xd 6,2,0x800;xt 11,10,15
xd 7,1,0x840;xt 2,1,8;xd 1,2,0x4c0;xt 9,13,15
xb 10,[rsi];xb 2,[rsi+0x38];xb 15,[rsi+0x20];xc 2,2,0x580
xd 8,8,0x680;xb 13,[rsi+0x18];xd 5,5,0x580;xt 7,0,11
xd 18,14,0x740;xt 1,4,9;xt 11,6,4;xt 0,16,9
xd 4,14,0x480;xc 14,13,0x640;xb 9,[rsi+0x10];xt 6,17,12
xt 17,3,11;xt 18,3,7;xt 16,7,6;xt 11,12,8
xb 3,[rsi+0x28];xc 7,15,0x580;xc 19,10,0x480;xt 4,8,0
xt 12,5,0;xc 8,3,0x580;xt 5,6,1;xb 0,[rsi+0x8]
xb 6,[rsi+0x30];xt 19,2,14;xc 14,6,0x780;xc 2,0,0x600
xt 15,13,3;xc 20,9,0x700;xt 9,10,0;xt 3,6,9
xc 3,3,0x440;xc 22,9,0x7c0;xx 9,0,15;xt 6,10,13
xc 23,9,0x400;xt 23,3,19;xc 6,6,0x5c0;xc 3,15,0x600
xc 13,13,0x540;xt 2,14,23;xc 14,15,0x800;xt 15,10,0
xc 15,15,0x4c0;xc 10,10,0x840;xt 6,3,23;xc 3,9,0x6c0
xc 0,0,0x680;xt 15,22,6;f19_xm \m,26,1,1,15;xt 22,14,2
xt 10,20,2
f19_fin \m,zmm26,zmm1,0x80
xc 2,9,0x480;xt 20,3,6;xt 2,0,20;xc 1,9,0x500
f19_xm \m,30,2,4,2;xc 6,9,0x740;xt 14,1,13;xt 0,13,22
f19_fin \m,zmm30,zmm2,0x180
f19_xm \m,31,0,11,0;xt 1,7,22;f19_xm \m,25,1,17,1;xt 3,10,14
f19_fin \m,zmm31,zmm0,0x1c0
f19_fin \m,zmm25,zmm1,0x40
f19_xm \m,27,0,16,3;xt 20,13,8;xt 14,8,15;f19_xm \m,28,1,5,14
f19_fin \m,zmm27,zmm0,0xc0
f19_xm \m,24,0,12,20;xt 7,6,10
f19_fin \m,zmm28,zmm1,0x100
f19_xm \m,29,1,18,7
f19_fin \m,zmm24,zmm0,0x0
f19_fin \m,zmm29,zmm1,0x140
.endm
.p2align 6
.globl flock_family19_mixedp20_first_rs
.hidden flock_family19_mixedp20_first_rs
.type flock_family19_mixedp20_first_rs,@function
flock_family19_mixedp20_first_rs:
f19_rs_body 0
ret
.size flock_family19_mixedp20_first_rs,.-flock_family19_mixedp20_first_rs
.p2align 6
.globl flock_family19_mixedp20_next_rs
.hidden flock_family19_mixedp20_next_rs
.type flock_family19_mixedp20_next_rs,@function
flock_family19_mixedp20_next_rs:
f19_rs_body 1
ret
.size flock_family19_mixedp20_next_rs,.-flock_family19_mixedp20_next_rs
.p2align 6
.globl flock_family19_mixedp20_store_rs
.hidden flock_family19_mixedp20_store_rs
.type flock_family19_mixedp20_store_rs,@function
flock_family19_mixedp20_store_rs:
f19_rs_body 2
ret
.size flock_family19_mixedp20_store_rs,.-flock_family19_mixedp20_store_rs
.p2align 6
.globl flock_family19_mixedp20_tern_rs
.hidden flock_family19_mixedp20_tern_rs
.type flock_family19_mixedp20_tern_rs,@function
flock_family19_mixedp20_tern_rs:
f19_rs_body 3
ret
.size flock_family19_mixedp20_tern_rs,.-flock_family19_mixedp20_tern_rs
.purgem f19_rs_body
.purgem f19_fin
.purgem f19_xm
.macro p_a_leg
xl 0,[rdx+0x580];xb 1,[rdi+0x38];xb 2,[rdi];xa 1,1,0
xd 3,2,0x480;xb 4,[rdi+0x18];xd 5,4,0x640;xt 3,1,5
xb 6,[rdi+0x20];xb 7,[rdi+0x28];xa 8,6,0;xt 6,4,7
xb 9,[rdi+0x10];xa 0,7,0;xd 10,9,0x700;xb 11,[rdi+0x8]
xt 9,2,11;xb 12,[rdi+0x30];xt 7,12,9;xd 7,7,0x440
xx 13,11,6;xd 14,13,0x400;xt 14,7,3;xd 9,9,0x7c0
xd 15,12,0x780;xt 12,2,4;xd 12,12,0x5c0;xd 4,4,0x540
xd 16,11,0x600;xt 16,15,14;xd 17,6,0x600;xt 12,17,14
xd 18,6,0x800;xt 6,2,11;xd 11,11,0x680;xd 6,6,0x4c0
xd 2,2,0x840;xt 6,9,12;xt 9,18,16;xt 2,10,16
xd 19,13,0x6c0;xt 10,19,12;xd 20,13,0x500;xt 18,20,4
xt 20,8,9;xt 19,2,18;xd 1,13,0x740;xt 8,1,2
xt 9,4,11;xd 13,13,0x480;xt 11,13,10;xt 4,0,10
xt 0,18,6
.endm
.p2align 6
.globl flock_partial_gpr_free2_first
.hidden flock_partial_gpr_free2_first
.type flock_partial_gpr_free2_first,@function
flock_partial_gpr_free2_first:
xx 24,24,24;xx 25,25,25;xx 26,26,26;xx 27,27,27;xx 28,28,28;xx 29,29,29;xx 30,30,30;xx 31,31,31
.p2align 6
.globl flock_partial_gpr_free2_next
.hidden flock_partial_gpr_free2_next
.type flock_partial_gpr_free2_next,@function
flock_partial_gpr_free2_next:
p_a_leg
xb 1,[rsi+0x10];xb 2,[rsi+0x8];xc 3,2,0x740;xb 5,[rsi+0x30]
xc 7,5,0x580;xc 10,1,0xc0;xb 12,[rsi];vgf2p8affineqb zmm13,zmm12,[rcx+0x5c0],1
xc 14,12,0x280;xb 15,[rsi+0x38];xam 16,15,[rcx];xb 17,[rsi+0x18]
xt 15,17,5;xc 15,15,0x80;xc 18,17,0x100;xt 13,18,16
xt 10,15,13;xc 16,1,0x600;xt 1,2,17;xc 2,2,0x500
xt 5,12,1;xc 1,1,0x340;xt 14,3,1;xc 5,5,0x6c0
xc 17,17,0x80;xt 17,13,14;xt 14,7,10;xm 19,19,14
xx 27,27,19;xb 14,[rsi+0x20];xc 18,14,0x700;xt 2,5,18
xt 10,16,2;xm 20,20,10;xx 25,25,20;xc 14,14,0x2c0
xc 10,12,0x680;xt 5,16,10;xt 10,7,18;xc 12,12,0x640
xt 3,13,10;xm 9,9,3;xx 31,31,9;xb 3,[rsi+0x28]
xc 9,3,0x300;xc 3,3,0x540;xt 12,3,13;xt 14,15,12
xt 7,16,12;xm 11,11,7;xx 30,30,11;xt 3,2,17
xm 0,0,3;xx 28,28,0;xt 1,10,14;xm 6,6,1
xx 26,26,6;xt 14,9,5;xm 4,4,14;xx 24,24,4
xt 9,5,17;xm 8,8,9;xx 29,29,8
ret
.size flock_partial_gpr_free2_next,.-flock_partial_gpr_free2_next
.size flock_partial_gpr_free2_first,.-flock_partial_gpr_free2_first
.p2align 6
.globl flock_partial_gpr_free3_first
.hidden flock_partial_gpr_free3_first
.type flock_partial_gpr_free3_first,@function
flock_partial_gpr_free3_first:
xx 24,24,24;xx 25,25,25;xx 26,26,26;xx 27,27,27;xx 28,28,28;xx 29,29,29;xx 30,30,30;xx 31,31,31
.p2align 6
.globl flock_partial_gpr_free3_next
.hidden flock_partial_gpr_free3_next
.type flock_partial_gpr_free3_next,@function
flock_partial_gpr_free3_next:
p_a_leg
xb 1,[rsi+0x18];xc 2,1,0x40;xc 1,1,0x280;xb 3,[rsi]
xb 5,[rsi+0x28];xc 7,5,0x840;xx 5,3,5;xc 5,5,0x300
xc 10,3,0x140;xb 12,[rsi+0x20];xb 13,[rsi+0x10];xc 14,13,0x7c0
xb 15,[rsi+0x8];xc 16,15,0x80;vgf2p8affineqb zmm15,zmm15,[rcx],1;xt 15,10,14
xb 10,[rsi+0x38];xc 10,10,0x8c0;xx 14,3,12;xc 12,12,0x780
xt 12,2,15;xm 11,11,12;xx 30,30,11;xx 11,13,14
xc 11,11,0x80;xc 14,14,0x880;xt 2,14,15;xt 10,16,2
xc 13,13,0x340;xam 14,3,[rcx];xc 15,3,0x900;xt 15,13,11
xt 11,7,10;xm 4,4,11;xx 24,24,4;xc 4,3,0x180
xt 7,1,4;xt 10,5,7;xm 6,6,10;xx 26,26,6
xc 3,3,0x800;xt 3,13,2;xm 9,9,3;xx 31,31,9
xt 2,7,15;xm 8,8,2;xx 29,29,8;xx 7,12,7
xm 0,0,7;xx 28,28,0;xb 0,[rsi+0x30];xc 0,0,0x2c0
xx 0,0,16;xt 12,15,0;xt 5,14,12;xm 20,20,5
xx 25,25,20;xt 1,4,12;xm 19,19,1;xx 27,27,19
ret
.size flock_partial_gpr_free3_next,.-flock_partial_gpr_free3_next
.size flock_partial_gpr_free3_first,.-flock_partial_gpr_free3_first
.p2align 6
.globl flock_partial_gpr_free4_first
.hidden flock_partial_gpr_free4_first
.type flock_partial_gpr_free4_first,@function
flock_partial_gpr_free4_first:
xx 24,24,24;xx 25,25,25;xx 26,26,26;xx 27,27,27;xx 28,28,28;xx 29,29,29;xx 30,30,30;xx 31,31,31
.p2align 6
.globl flock_partial_gpr_free4_next
.hidden flock_partial_gpr_free4_next
.type flock_partial_gpr_free4_next,@function
flock_partial_gpr_free4_next:
p_a_leg
xb 1,[rsi+0x28];xb 2,[rsi+0x38];xc 3,2,0x140;xb 5,[rsi+0x8]
xc 7,5,0x380;xc 5,5,0x980;xc 10,1,0x40;xc 1,1,0x200
xb 12,[rsi];vgf2p8affineqb zmm13,zmm12,[rcx],1;xt 13,10,3;xt 5,7,13
xm 9,9,5;xx 31,31,9;xc 12,12,0x200;vgf2p8affineqb zmm3,zmm2,[rcx+0x1c0],1
xb 9,[rsi+0x20];xc 10,9,0x240;xt 3,12,10;xam 9,9,[rcx]
xt 7,1,3;xm 20,20,7;xx 25,25,20;xb 10,[rsi+0x30]
xc 12,10,0x3c0;xx 12,12,3;xm 6,6,12;xx 26,26,6
xc 10,10,0x180;xt 10,9,13;xm 8,8,10;xx 29,29,8
xc 3,2,0x940;xt 9,3,5;xm 0,0,9;xx 28,28,0
xc 2,2,0xc0;xt 1,2,12;xm 4,4,1;xx 24,24,4
xb 0,[rsi+0x18];xam 0,0,[rcx];xt 0,3,10;xm 11,11,0
xx 30,30,11;xb 0,[rsi+0x10];xc 0,0,0x200;xt 0,2,7
xm 19,19,0;xx 27,27,19
ret
.size flock_partial_gpr_free4_next,.-flock_partial_gpr_free4_next
.size flock_partial_gpr_free4_first,.-flock_partial_gpr_free4_first
.p2align 6
.globl flock_partial_gpr_free5_first
.hidden flock_partial_gpr_free5_first
.type flock_partial_gpr_free5_first,@function
flock_partial_gpr_free5_first:
xx 24,24,24;xx 25,25,25;xx 26,26,26;xx 27,27,27;xx 28,28,28;xx 29,29,29;xx 30,30,30;xx 31,31,31
.p2align 6
.globl flock_partial_gpr_free5_next
.hidden flock_partial_gpr_free5_next
.type flock_partial_gpr_free5_next,@function
flock_partial_gpr_free5_next:
p_a_leg
xb 1,[rsi+0x28];xb 2,[rsi+0x10];xc 3,2,0xa80;xc 2,2,0xa40
xc 5,1,0x400;xb 7,[rsi];vgf2p8affineqb zmm7,zmm7,[rcx+0x9c0],1;xx 7,7,5
xt 3,2,7;xm 8,8,3;xx 29,29,8;xc 5,1,0x180
xb 8,[rsi+0x20];xam 10,8,[rcx];xt 3,10,5;xm 9,9,3
xx 31,31,9;vgf2p8affineqb zmm8,zmm8,[rcx+0x3c0],1;xb 3,[rsi+0x18];xc 9,3,0x40
xt 9,10,7;xm 0,0,9;xx 28,28,0;xc 3,3,0xc0
xb 0,[rsi+0x8];xam 7,0,[rcx];xt 7,5,9;xm 11,11,7
xx 30,30,11;vgf2p8affineqb zmm0,zmm0,[rcx+0x380],1;xc 5,1,0x1c0;xc 7,1,0xa00
xt 7,8,2;xm 6,6,7;xx 26,26,6;xt 2,0,5
xm 4,4,2;xx 24,24,4;xt 8,5,3;xm 20,20,8
xx 25,25,20;xc 1,1,0x440;xt 0,3,1;xm 19,19,0
xx 27,27,19
ret
.size flock_partial_gpr_free5_next,.-flock_partial_gpr_free5_next
.size flock_partial_gpr_free5_first,.-flock_partial_gpr_free5_first
.p2align 6
.globl flock_partial_gpr_free6_first
.hidden flock_partial_gpr_free6_first
.type flock_partial_gpr_free6_first,@function
flock_partial_gpr_free6_first:
xx 24,24,24;xx 25,25,25;xx 26,26,26;xx 27,27,27;xx 28,28,28;xx 29,29,29;xx 30,30,30;xx 31,31,31
.p2align 6
.globl flock_partial_gpr_free6_next
.hidden flock_partial_gpr_free6_next
.type flock_partial_gpr_free6_next,@function
flock_partial_gpr_free6_next:
p_a_leg
xb 1,[rsi+0x30];xc 2,1,0x100;xb 3,[rsi+0x38];xx 3,1,3
vgf2p8affineqb zmm5,zmm3,[rcx+0x4c0],1;xc 7,3,0x100;xt 7,2,5;xm 8,8,7
xx 29,29,8;xx 2,2,5;xm 0,0,2;xx 28,28,0
xc 0,1,0x240;xc 2,3,0xb00;xt 0,2,5;xm 19,19,0
xx 27,27,19;xc 2,3,0xac0;vgf2p8affineqb zmm5,zmm1,[rcx+0x480],1;xc 7,3,0x240
xt 5,2,7;xm 20,20,5;xx 25,25,20;xx 0,7,0
xm 6,6,0;xx 26,26,6;vgf2p8affineqb zmm1,zmm1,[rcx+0x40],1;xc 0,3,0x40
xc 2,3,0xb40;xt 7,1,2;xm 9,9,7;xx 31,31,9
xx 0,0,7;xm 11,11,0;xx 30,30,11;xc 3,3,0x480
xx 3,3,5;xm 4,4,3;xx 24,24,4
ret
.size flock_partial_gpr_free6_next,.-flock_partial_gpr_free6_next
.size flock_partial_gpr_free6_first,.-flock_partial_gpr_free6_first
.p2align 6
.globl flock_partial_gpr_free7_first
.hidden flock_partial_gpr_free7_first
.type flock_partial_gpr_free7_first,@function
flock_partial_gpr_free7_first:
xx 24,24,24;xx 25,25,25;xx 26,26,26;xx 27,27,27;xx 28,28,28;xx 29,29,29;xx 30,30,30;xx 31,31,31
.p2align 6
.globl flock_partial_gpr_free7_next
.hidden flock_partial_gpr_free7_next
.type flock_partial_gpr_free7_next,@function
flock_partial_gpr_free7_next:
p_a_leg
xb 1,[rsi+0x38];vgf2p8affineqb zmm2,zmm1,[rcx+0x1c0],1;xm 4,4,2;xx 24,24,4
vgf2p8affineqb zmm2,zmm1,[rcx+0x440],1;xm 20,20,2;xx 25,25,20;vgf2p8affineqb zmm2,zmm1,[rcx+0xb80],1
xm 6,6,2;xx 26,26,6;vgf2p8affineqb zmm2,zmm1,[rcx+0xbc0],1;xm 19,19,2
xx 27,27,19;vgf2p8affineqb zmm2,zmm1,[rcx+0x4c0],1;xm 0,0,2;xx 28,28,0
vgf2p8affineqb zmm0,zmm1,[rcx+0x400],1;xm 8,8,0;xx 29,29,8;vgf2p8affineqb zmm0,zmm1,[rcx+0x140],1
xm 11,11,0;xx 30,30,11;vgf2p8affineqb zmm1,zmm1,[rcx+0xc00],1;xm 9,9,1
xx 31,31,9
ret
.size flock_partial_gpr_free7_next,.-flock_partial_gpr_free7_next
.size flock_partial_gpr_free7_first,.-flock_partial_gpr_free7_first
.purgem p_a_leg
.p2align 6
.globl flock_partial_gpr_free2_first_rs
.hidden flock_partial_gpr_free2_first_rs
.type flock_partial_gpr_free2_first_rs,@function
flock_partial_gpr_free2_first_rs:
xx 24,24,24;xx 25,25,25;xx 26,26,26;xx 27,27,27;xx 28,28,28;xx 29,29,29;xx 30,30,30;xx 31,31,31
.p2align 6
.globl flock_partial_gpr_free2_next_rs
.hidden flock_partial_gpr_free2_next_rs
.type flock_partial_gpr_free2_next_rs,@function
flock_partial_gpr_free2_next_rs:
xb 0,[rdi+0x38];xb 1,[rdi];xd 0,0,0x580;xb 2,[rdi+0x18]
xb 3,[rdi+0x20];xd 4,1,0x480;xb 5,[rdi+0x28];xb 6,[rdi+0x10]
xd 7,2,0x640;xb 8,[rdi+0x8];xb 9,[rdi+0x30];xd 10,9,0x780
xd 11,8,0x600;xd 12,6,0x700;xt 6,1,8;xd 13,6,0x7c0
xt 6,9,5;xd 6,6,0x440;xt 9,1,2;xd 9,9,0x5c0
xt 4,0,7;xd 0,2,0x540;xt 2,3,5;xd 7,2,0x600
xx 14,8,2;xd 15,14,0x400;xd 16,2,0x800;xt 2,1,8
xd 2,2,0x4c0;xd 1,1,0x840;xt 15,6,4;xd 4,14,0x6c0
xt 11,10,15;xd 6,14,0x500;xt 9,7,15;xd 3,3,0x580
xt 2,13,9;xd 5,5,0x580;xt 13,16,11;xd 7,8,0x680
xt 9,4,12;xd 8,14,0x740;xt 16,6,0;xd 10,14,0x480
xt 6,3,13;xb 14,[rsi+0x10];xb 15,[rsi+0x8];xc 17,15,0x740
xt 1,12,11;xb 11,[rsi+0x30];xb 12,[rsi];xc 18,11,0x580
xt 3,8,1;xc 8,14,0xc0;xt 4,1,16;xb 1,[rsi+0x38]
vgf2p8affineqb zmm19,zmm12,[rcx+0x5c0],1;xt 13,0,7;xb 20,[rsi+0x18];xt 7,10,9
xam 10,1,[rcx];xt 0,5,9;xc 9,12,0x280;xt 5,16,2
xc 16,14,0x600;xt 1,20,11;xc 1,1,0x80;xt 14,15,20
xc 15,15,0x500;xt 11,12,14;xc 14,14,0x340;xc 11,11,0x6c0
xc 22,20,0x100;xc 20,20,0x80;xt 9,17,14;xt 19,22,10
xb 10,[rsi+0x20];xt 8,1,19;xt 20,19,9;xt 9,18,8
xm 4,4,9;xc 9,10,0x700;xx 27,27,4;xb 4,[rsi+0x28]
xc 10,10,0x2c0;xt 15,11,9;xt 8,16,15;xm 6,6,8
xc 8,12,0x680;xx 25,25,6;xc 6,12,0x640;xc 12,4,0x300
xc 4,4,0x540;xt 11,16,8;xt 8,18,9;xt 17,19,8
xm 9,13,17;xt 6,4,19;xt 10,1,6;xt 4,15,20
xm 1,5,4;xt 20,11,12;xm 3,3,20;xt 14,8,10
xm 2,2,14;xt 18,16,6;xm 4,7,18;xt 10,12,11
xm 0,0,10;xx 31,31,9;xx 30,30,4;xx 28,28,1
xx 26,26,2;xx 24,24,0;xx 29,29,3
ret
.size flock_partial_gpr_free2_next_rs,.-flock_partial_gpr_free2_next_rs
.size flock_partial_gpr_free2_first_rs,.-flock_partial_gpr_free2_first_rs
.p2align 6
.globl flock_partial_gpr_free3_first_rs
.hidden flock_partial_gpr_free3_first_rs
.type flock_partial_gpr_free3_first_rs,@function
flock_partial_gpr_free3_first_rs:
xx 24,24,24;xx 25,25,25;xx 26,26,26;xx 27,27,27;xx 28,28,28;xx 29,29,29;xx 30,30,30;xx 31,31,31
.p2align 6
.globl flock_partial_gpr_free3_next_rs
.hidden flock_partial_gpr_free3_next_rs
.type flock_partial_gpr_free3_next_rs,@function
flock_partial_gpr_free3_next_rs:
xb 0,[rdi+0x38];xb 1,[rdi];xd 0,0,0x580;xb 2,[rdi+0x18]
xb 3,[rdi+0x20];xd 4,1,0x480;xb 5,[rdi+0x28];xb 6,[rdi+0x10]
xd 7,2,0x640;xb 8,[rdi+0x8];xb 9,[rdi+0x30];xd 10,9,0x780
xd 11,8,0x600;xd 12,6,0x700;xt 6,1,8;xd 13,6,0x7c0
xt 6,9,5;xd 6,6,0x440;xt 9,1,2;xd 9,9,0x5c0
xt 4,0,7;xd 0,2,0x540;xt 2,3,5;xd 7,2,0x600
xx 14,8,2;xd 15,14,0x400;xd 3,3,0x580;xd 5,5,0x580
xd 16,2,0x800;xt 15,6,4;xd 4,1,0x840;xt 11,10,15
xd 6,14,0x6c0;xt 9,7,15;xd 7,14,0x500;xt 2,1,8
xd 1,2,0x4c0;xt 4,12,11;xd 2,8,0x680;xt 11,16,13
xd 8,14,0x740;xt 12,6,9;xd 10,14,0x480;xt 16,7,0
xb 14,[rsi+0x18];xb 15,[rsi];xc 17,15,0x140;xt 1,13,9
xb 9,[rsi+0x28];xb 13,[rsi+0x20];xc 18,14,0x40;xt 7,3,11
xb 19,[rsi+0x10];xb 20,[rsi+0x8];xc 14,14,0x280;xt 3,8,4
xb 8,[rsi+0x38];xc 8,8,0x8c0;xt 6,4,16;xc 4,9,0x840
xt 11,0,2;xt 2,10,12;xc 10,19,0x7c0;xt 0,5,12
xc 12,20,0x80;xt 5,16,1;vgf2p8affineqb zmm16,zmm20,[rcx],1;xx 9,15,9
xc 9,9,0x300;xx 20,15,13;xc 13,13,0x780;xt 16,17,10
xc 10,20,0x880;xx 17,19,20;xc 17,17,0x80;xt 13,18,16
xm 2,2,13;xc 19,19,0x340;xt 18,10,16;xc 10,15,0x900
xx 30,30,2;xb 2,[rsi+0x30];xc 2,2,0x2c0;xt 8,12,18
xc 16,15,0x180;xam 20,15,[rcx];xt 10,19,17;xc 15,15,0x800
xx 2,2,12;xt 17,4,8;xm 0,0,17;xt 4,14,16
xt 15,19,18;xm 11,11,15;xx 24,24,0;xx 31,31,11
xt 2,10,13;xt 20,9,2;xm 0,7,20;xt 8,9,4
xm 1,1,8;xx 7,13,4;xm 5,5,7;xt 18,4,10
xm 3,3,18;xt 14,16,2;xm 2,6,14;xx 26,26,1
xx 29,29,3;xx 28,28,5;xx 25,25,0;xx 27,27,2
ret
.size flock_partial_gpr_free3_next_rs,.-flock_partial_gpr_free3_next_rs
.size flock_partial_gpr_free3_first_rs,.-flock_partial_gpr_free3_first_rs
.p2align 6
.globl flock_partial_gpr_free4_first_rs
.hidden flock_partial_gpr_free4_first_rs
.type flock_partial_gpr_free4_first_rs,@function
flock_partial_gpr_free4_first_rs:
xx 24,24,24;xx 25,25,25;xx 26,26,26;xx 27,27,27;xx 28,28,28;xx 29,29,29;xx 30,30,30;xx 31,31,31
.p2align 6
.globl flock_partial_gpr_free4_next_rs
.hidden flock_partial_gpr_free4_next_rs
.type flock_partial_gpr_free4_next_rs,@function
flock_partial_gpr_free4_next_rs:
xb 0,[rdi+0x38];xb 1,[rdi];xd 0,0,0x580;xb 2,[rdi+0x18]
xb 3,[rdi+0x20];xd 4,1,0x480;xb 5,[rdi+0x28];xb 6,[rdi+0x10]
xd 7,2,0x640;xb 8,[rdi+0x8];xb 9,[rdi+0x30];xd 10,9,0x780
xd 11,8,0x600;xd 12,6,0x700;xt 6,1,8;xd 13,6,0x7c0
xt 6,9,5;xd 6,6,0x440;xt 9,1,2;xd 9,9,0x5c0
xt 4,0,7;xd 0,2,0x540;xt 2,3,5;xd 7,2,0x600
xx 14,8,2;xd 15,14,0x400;xd 3,3,0x580;xd 5,5,0x580
xd 16,2,0x800;xt 15,6,4;xd 4,1,0x840;xt 11,10,15
xd 6,14,0x6c0;xt 9,7,15;xd 7,14,0x500;xt 2,1,8
xd 1,2,0x4c0;xt 4,12,11;xd 2,8,0x680;xt 11,16,13
xd 8,14,0x740;xt 12,6,9;xd 10,14,0x480;xt 16,7,0
xb 14,[rsi+0x28];xb 15,[rsi+0x38];xc 17,15,0x140;xt 1,13,9
xb 9,[rsi+0x8];xb 13,[rsi];xc 18,14,0x40;xt 7,3,11
xb 19,[rsi+0x20];xc 14,14,0x200;xt 3,8,4;vgf2p8affineqb zmm8,zmm13,[rcx],1
xt 6,4,16;xc 4,13,0x200;xt 11,0,2;vgf2p8affineqb zmm13,zmm15,[rcx+0x1c0],1
xt 2,10,12;xc 10,19,0x240;xt 8,18,17;xam 17,19,[rcx]
xt 0,5,12;xb 12,[rsi+0x30];xc 18,9,0x380;xt 5,16,1
xc 9,9,0x980;xt 13,4,10;xc 4,12,0x3c0;xc 10,12,0x180
xc 12,15,0x940;xt 9,18,8;xm 11,11,9;xt 18,14,13
xm 7,7,18;xt 10,17,8;xm 3,3,10;xt 17,12,9
xm 5,5,17;xx 4,4,13;xb 8,[rsi+0x18];xb 9,[rsi+0x10]
xm 1,1,4;xx 31,31,11;xc 11,15,0xc0;xx 25,25,7
xam 7,8,[rcx];xx 26,26,1;xc 1,9,0x200;xx 29,29,3
xt 14,11,4;xm 0,0,14;xt 7,12,10;xm 2,2,7
xt 1,11,18;xm 1,6,1;xx 28,28,5;xx 24,24,0
xx 30,30,2;xx 27,27,1
ret
.size flock_partial_gpr_free4_next_rs,.-flock_partial_gpr_free4_next_rs
.size flock_partial_gpr_free4_first_rs,.-flock_partial_gpr_free4_first_rs
.p2align 6
.globl flock_partial_gpr_free5_first_rs
.hidden flock_partial_gpr_free5_first_rs
.type flock_partial_gpr_free5_first_rs,@function
flock_partial_gpr_free5_first_rs:
xx 24,24,24;xx 25,25,25;xx 26,26,26;xx 27,27,27;xx 28,28,28;xx 29,29,29;xx 30,30,30;xx 31,31,31
.p2align 6
.globl flock_partial_gpr_free5_next_rs
.hidden flock_partial_gpr_free5_next_rs
.type flock_partial_gpr_free5_next_rs,@function
flock_partial_gpr_free5_next_rs:
xb 0,[rdi+0x38];xb 1,[rdi];xd 2,1,0x480;xb 3,[rdi+0x18]
xb 4,[rdi+0x20];xd 5,3,0x640;xb 6,[rdi+0x28];xb 7,[rdi+0x10]
xd 0,0,0x580;xb 8,[rdi+0x8];xb 9,[rdi+0x30];xd 10,8,0x600
xd 11,9,0x780;xd 12,7,0x700;xt 7,1,8;xd 13,3,0x540
xt 2,0,5;xd 0,1,0x840;xd 5,7,0x7c0;xt 7,9,6
xd 7,7,0x440;xt 9,1,3;xd 9,9,0x5c0;xt 3,4,6
xd 14,3,0x600;xx 15,8,3;xd 16,15,0x400;xt 1,3,8
xd 17,15,0x6c0;xd 18,15,0x500;xd 3,3,0x800;xt 16,7,2
xd 1,1,0x4c0;xt 10,11,16;xd 2,4,0x580;xt 0,12,10
xb 4,[rsi+0x28];xb 7,[rsi+0x10];xc 11,4,0x400;xt 10,3,5
xb 19,[rsi];xd 6,6,0x580;xt 9,14,16;xb 14,[rsi+0x20]
xb 16,[rsi+0x18];xd 8,8,0x680;xt 1,5,9;xb 5,[rsi+0x8]
vgf2p8affineqb zmm19,zmm19,[rcx+0x9c0],1;xt 12,17,9;xc 9,16,0x40;xt 3,18,13
xc 16,16,0xc0;xt 18,2,10;xd 20,15,0x740;xx 11,19,11
xd 15,15,0x480;xt 17,0,3;xc 19,7,0xa80;xt 10,13,8
xc 7,7,0xa40;xt 2,20,0;xam 0,14,[rcx];xt 8,15,12
xc 15,4,0x180;xt 13,6,12;vgf2p8affineqb zmm12,zmm14,[rcx+0x3c0],1;xt 19,7,11
xc 14,4,0x1c0;xt 9,0,11;xc 11,4,0xa00;xt 6,3,1
vgf2p8affineqb zmm3,zmm5,[rcx+0x380],1;xt 0,19,15;xm 2,2,19;xam 5,5,[rcx]
xt 11,12,7;xc 4,4,0x440;xt 7,3,14;xm 7,13,7
xt 12,14,16;xm 6,6,9;xt 5,15,9;xm 9,18,12
xt 3,16,4;xm 3,17,3;xx 28,28,6;xm 0,10,0
xx 25,25,9;xm 1,1,11;xx 24,24,7;xm 4,8,5
xx 29,29,2;xx 31,31,0;xx 30,30,4;xx 26,26,1
xx 27,27,3
ret
.size flock_partial_gpr_free5_next_rs,.-flock_partial_gpr_free5_next_rs
.size flock_partial_gpr_free5_first_rs,.-flock_partial_gpr_free5_first_rs
.p2align 6
.globl flock_partial_gpr_free6_first_rs
.hidden flock_partial_gpr_free6_first_rs
.type flock_partial_gpr_free6_first_rs,@function
flock_partial_gpr_free6_first_rs:
xx 24,24,24;xx 25,25,25;xx 26,26,26;xx 27,27,27;xx 28,28,28;xx 29,29,29;xx 30,30,30;xx 31,31,31
.p2align 6
.globl flock_partial_gpr_free6_next_rs
.hidden flock_partial_gpr_free6_next_rs
.type flock_partial_gpr_free6_next_rs,@function
flock_partial_gpr_free6_next_rs:
xb 0,[rdi+0x38];xb 1,[rdi];xd 0,0,0x580;xb 2,[rdi+0x18]
xb 3,[rdi+0x20];xd 4,1,0x480;xb 5,[rdi+0x28];xb 6,[rdi+0x10]
xd 7,2,0x640;xb 8,[rdi+0x8];xb 9,[rdi+0x30];xd 10,9,0x780
xd 11,8,0x600;xd 12,6,0x700;xt 6,1,8;xd 13,6,0x7c0
xt 6,9,5;xd 6,6,0x440;xt 9,1,2;xd 9,9,0x5c0
xt 4,0,7;xd 0,2,0x540;xt 2,3,5;xd 7,2,0x600
xx 14,8,2;xd 15,14,0x400;xd 16,2,0x800;xt 2,1,8
xd 2,2,0x4c0;xd 1,1,0x840;xt 15,6,4;xd 4,14,0x6c0
xt 11,10,15;xd 6,14,0x500;xt 9,7,15;xd 3,3,0x580
xt 2,13,9;xd 5,5,0x580;xt 13,16,11;xd 7,8,0x680
xt 9,4,12;xd 8,14,0x740;xt 16,6,0;xd 10,14,0x480
xt 6,3,13;xb 14,[rsi+0x30];xb 15,[rsi+0x38];xc 17,14,0x240
xt 13,0,7;vgf2p8affineqb zmm18,zmm14,[rcx+0x480],1;xt 0,5,9;vgf2p8affineqb zmm19,zmm14,[rcx+0x40],1
xt 1,12,11;xc 11,14,0x100;xt 4,1,16;xx 12,14,15
vgf2p8affineqb zmm14,zmm12,[rcx+0x4c0],1;xt 3,8,1;xc 1,12,0xb00;xt 7,10,9
xc 8,12,0xac0;xt 5,16,2;xc 9,12,0x240;xx 10,11,14
xc 15,12,0xb40;xt 17,1,14;xc 1,12,0x100;xc 16,12,0x40
xt 18,8,9;xc 8,12,0x480;xx 12,9,17;xm 5,5,10
xt 9,19,15;xm 4,4,17;xt 1,11,14;xm 1,3,1
xx 3,16,9;xm 6,6,18;xx 8,8,18;xm 2,2,12
xx 29,29,1;xm 1,13,9;xx 28,28,5;xm 3,7,3
xx 27,27,4;xm 0,0,8;xx 25,25,6;xx 26,26,2
xx 31,31,1;xx 30,30,3;xx 24,24,0
ret
.size flock_partial_gpr_free6_next_rs,.-flock_partial_gpr_free6_next_rs
.size flock_partial_gpr_free6_first_rs,.-flock_partial_gpr_free6_first_rs
.p2align 6
.globl flock_partial_gpr_free7_first_rs
.hidden flock_partial_gpr_free7_first_rs
.type flock_partial_gpr_free7_first_rs,@function
flock_partial_gpr_free7_first_rs:
xx 24,24,24;xx 25,25,25;xx 26,26,26;xx 27,27,27;xx 28,28,28;xx 29,29,29;xx 30,30,30;xx 31,31,31
.p2align 6
.globl flock_partial_gpr_free7_next_rs
.hidden flock_partial_gpr_free7_next_rs
.type flock_partial_gpr_free7_next_rs,@function
flock_partial_gpr_free7_next_rs:
xb 0,[rdi+0x38];xb 1,[rdi];xd 0,0,0x580;xb 2,[rdi+0x18]
xb 3,[rdi+0x20];xd 4,1,0x480;xb 5,[rdi+0x28];xb 6,[rdi+0x10]
xd 7,2,0x640;xb 8,[rdi+0x8];xb 9,[rdi+0x30];xd 10,9,0x780
xd 11,8,0x600;xd 12,6,0x700;xt 6,1,8;xd 13,6,0x7c0
xt 6,9,5;xd 6,6,0x440;xt 9,1,2;xd 9,9,0x5c0
xt 4,0,7;xd 0,2,0x540;xt 2,3,5;xd 7,2,0x600
xx 14,8,2;xd 15,14,0x400;xd 16,2,0x800;xt 2,1,8
xd 2,2,0x4c0;xd 1,1,0x840;xt 15,6,4;xd 4,14,0x6c0
xt 11,10,15;xd 6,14,0x500;xt 9,7,15;xd 3,3,0x580
xt 2,13,9;xd 5,5,0x580;xt 13,16,11;xd 7,8,0x680
xt 9,4,12;xd 8,14,0x740;xt 16,6,0;xd 10,14,0x480
xt 6,3,13;xb 14,[rsi+0x38];vgf2p8affineqb zmm15,zmm14,[rcx+0x1c0],1;xt 13,0,7
vgf2p8affineqb zmm17,zmm14,[rcx+0x440],1;xt 0,5,9;vgf2p8affineqb zmm18,zmm14,[rcx+0xb80],1;xt 5,16,2
vgf2p8affineqb zmm19,zmm14,[rcx+0xbc0],1;xt 1,12,11;vgf2p8affineqb zmm11,zmm14,[rcx+0x4c0],1;xt 4,1,16
vgf2p8affineqb zmm12,zmm14,[rcx+0x400],1;xt 3,8,1;vgf2p8affineqb zmm1,zmm14,[rcx+0x140],1;xt 7,10,9
vgf2p8affineqb zmm8,zmm14,[rcx+0xc00],1;xm 0,0,15;xm 6,6,17;xx 24,24,0
xm 0,2,18;xx 25,25,6;xm 2,4,19;xx 26,26,0
xm 0,5,11;xx 27,27,2;xm 2,3,12;xx 28,28,0
xm 0,7,1;xx 29,29,2;xm 1,13,8;xx 30,30,0
xx 31,31,1
ret
.size flock_partial_gpr_free7_next_rs,.-flock_partial_gpr_free7_next_rs
.size flock_partial_gpr_free7_first_rs,.-flock_partial_gpr_free7_first_rs
.section .note.GNU-stack,"",@progbits
.purgem xb
.purgem xl
.purgem xs
.purgem xd
.purgem xc
.purgem xa
.purgem xam
.purgem xt
.purgem xtm
.purgem xx
.purgem xm
