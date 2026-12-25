// SPDX-License-Identifier: GPL-3.0-only
//! `memcpy` and `memmove` for the static musl build of the agent (AGT-34).
//!
//! The routines of musl copy with `rep movsq`, which has a start cost of its
//! own on every call. A frame has about 1,460 bytes, so the agent paid that
//! cost for each one, and `memcpy` took 24.5% of its samples with 16 flows.
//! This crate copies with 16 byte loads and stores, which every x86_64
//! processor has, so it needs no detection at run time.
//!
//! On `x86_64-unknown-linux-musl` the crate defines the symbols `memcpy` and
//! `memmove`, and the linker takes them in place of those of musl. A binary
//! gets them with `use fps_mem as _;`. On every other target the crate defines
//! only `fps_memmove`, which its tests call. Nothing else in a binary changes.
//!
//! Both symbols are one routine, which is right for overlapping buffers too.
#![warn(missing_docs)]

/// Says whether the crate replaces `memcpy` and `memmove` in this build.
pub const REPLACES_LIBC: bool = cfg!(all(target_arch = "x86_64", target_env = "musl"));

/// Length from which a forward copy uses `rep movsq`.
#[cfg(target_arch = "x86_64")]
const STRING_FROM: usize = 256;

// memmove(rdi = destination, rsi = source, rdx = length), returns rdi in rax.
//
// Up to 128 bytes, every load comes before the first store, so an overlap does
// no harm. Above that, the first or last bytes that the aligned loop does not
// reach are loaded before the loop and stored after it, and the loop runs away
// from the overlap: forward unless the destination starts inside the source.
#[cfg(target_arch = "x86_64")]
std::arch::global_asm!(
    ".pushsection .text.fps_memmove,\"ax\",@progbits",
    ".p2align 6",
    ".globl fps_memmove",
    ".type fps_memmove,@function",
    "fps_memmove:",
    "mov rax, rdi",
    "cmp rdx, 16",
    "jb 20f",
    "cmp rdx, 32",
    "ja 2f",
    "movups xmm0, [rsi]",
    "movups xmm1, [rsi + rdx - 16]",
    "movups [rdi], xmm0",
    "movups [rdi + rdx - 16], xmm1",
    "ret",
    "2:",
    "cmp rdx, 64",
    "ja 3f",
    "movups xmm0, [rsi]",
    "movups xmm1, [rsi + 16]",
    "movups xmm2, [rsi + rdx - 32]",
    "movups xmm3, [rsi + rdx - 16]",
    "movups [rdi], xmm0",
    "movups [rdi + 16], xmm1",
    "movups [rdi + rdx - 32], xmm2",
    "movups [rdi + rdx - 16], xmm3",
    "ret",
    "3:",
    "movups xmm4, [rsi + rdx - 64]",
    "movups xmm5, [rsi + rdx - 48]",
    "movups xmm6, [rsi + rdx - 32]",
    "movups xmm7, [rsi + rdx - 16]",
    "cmp rdx, 128",
    "ja 4f",
    "movups xmm0, [rsi]",
    "movups xmm1, [rsi + 16]",
    "movups xmm2, [rsi + 32]",
    "movups xmm3, [rsi + 48]",
    "movups [rdi], xmm0",
    "movups [rdi + 16], xmm1",
    "movups [rdi + 32], xmm2",
    "movups [rdi + 48], xmm3",
    "movups [rdi + rdx - 64], xmm4",
    "movups [rdi + rdx - 48], xmm5",
    "movups [rdi + rdx - 32], xmm6",
    "movups [rdi + rdx - 16], xmm7",
    "ret",
    // More than 128 bytes. r8 = destination - source.
    "4:",
    "mov r8, rdi",
    "sub r8, rsi",
    "cmp r8, rdx",
    "jb 10f",
    // Forward. xmm4 to xmm7 hold the last 64 bytes, xmm8 the first 16.
    "movups xmm8, [rsi]",
    "lea r9, [rdi + rdx]",
    "mov rcx, rdi",
    "and rcx, -16",
    "add rcx, 16",
    "add rsi, rcx",
    "sub rsi, rdi",
    "cmp rdx, {string}",
    "jae 6f",
    "lea r10, [r9 - 64]",
    ".p2align 5",
    "5:",
    "movups xmm0, [rsi]",
    "movups xmm1, [rsi + 16]",
    "movups xmm2, [rsi + 32]",
    "movups xmm3, [rsi + 48]",
    "add rsi, 64",
    "movaps [rcx], xmm0",
    "movaps [rcx + 16], xmm1",
    "movaps [rcx + 32], xmm2",
    "movaps [rcx + 48], xmm3",
    "add rcx, 64",
    "cmp rcx, r10",
    "jb 5b",
    "7:",
    "movups [rax], xmm8",
    "movups [r9 - 64], xmm4",
    "movups [r9 - 48], xmm5",
    "movups [r9 - 32], xmm6",
    "movups [r9 - 16], xmm7",
    "ret",
    // Long and forward: the string instruction from the aligned address on.
    "6:",
    "mov rdi, rcx",
    "mov rcx, r9",
    "sub rcx, rdi",
    "shr rcx, 3",
    "rep movsq",
    "jmp 7b",
    // Backward. xmm7 holds the last 16 bytes, xmm4 to xmm6 and xmm8 the first 64.
    "10:",
    "test r8, r8",
    "je 12f",
    "movups xmm4, [rsi]",
    "movups xmm5, [rsi + 16]",
    "movups xmm6, [rsi + 32]",
    "movups xmm8, [rsi + 48]",
    "lea r9, [rdi + rdx]",
    "lea rcx, [r9 - 1]",
    "and rcx, -16",
    "mov rsi, rcx",
    "sub rsi, r8",
    "lea r10, [rdi + 64]",
    ".p2align 5",
    "11:",
    "movups xmm0, [rsi - 16]",
    "movups xmm1, [rsi - 32]",
    "movups xmm2, [rsi - 48]",
    "movups xmm3, [rsi - 64]",
    "sub rsi, 64",
    "movaps [rcx - 16], xmm0",
    "movaps [rcx - 32], xmm1",
    "movaps [rcx - 48], xmm2",
    "movaps [rcx - 64], xmm3",
    "sub rcx, 64",
    "cmp rcx, r10",
    "ja 11b",
    "movups [r9 - 16], xmm7",
    "movups [rax], xmm4",
    "movups [rax + 16], xmm5",
    "movups [rax + 32], xmm6",
    "movups [rax + 48], xmm8",
    "12:",
    "ret",
    // Less than 16 bytes.
    "20:",
    "cmp edx, 8",
    "jb 21f",
    "mov r8, [rsi]",
    "mov r9, [rsi + rdx - 8]",
    "mov [rdi], r8",
    "mov [rdi + rdx - 8], r9",
    "ret",
    "21:",
    "cmp edx, 4",
    "jb 22f",
    "mov r8d, [rsi]",
    "mov r9d, [rsi + rdx - 4]",
    "mov [rdi], r8d",
    "mov [rdi + rdx - 4], r9d",
    "ret",
    "22:",
    "test edx, edx",
    "je 23f",
    "movzx r8d, byte ptr [rsi]",
    "movzx r9d, byte ptr [rsi + rdx - 1]",
    "mov ecx, edx",
    "shr ecx, 1",
    "movzx r10d, byte ptr [rsi + rcx]",
    "mov [rdi], r8b",
    "mov [rdi + rcx], r10b",
    "mov [rdi + rdx - 1], r9b",
    "23:",
    "ret",
    ".size fps_memmove, . - fps_memmove",
    ".popsection",
    string = const STRING_FROM,
);

#[cfg(all(target_arch = "x86_64", target_env = "musl"))]
std::arch::global_asm!(
    ".globl memcpy",
    ".type memcpy,@function",
    ".set memcpy, fps_memmove",
    ".globl memmove",
    ".type memmove,@function",
    ".set memmove, fps_memmove",
);
