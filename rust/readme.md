# ecloop in Rust

A port of ecloop's `add` and `mul` search to Rust, to compare its speed with the C build and to see what SIMD in Rust can do today. A demo, not for release.

## Build

```sh
cd rust
make build    # cargo build --release for this CPU (-C target-cpu=native)
make test     # unit tests and the same searches as `make test` of the C build
make nightly  # RIPEMD-160 on std::simd instead of std::arch (nightly toolchain)
```

The binary takes the same options and finds the same keys as the C one:

```sh
./target/release/ecloop add -f ../data/btc-puzzles-hash -r 8000:ffffff
cat ../data/btc-bw-priv | ./target/release/ecloop mul -f ../data/btc-bw-hash -a cu
```

Ported: `add` and `mul` with `-f`, `-o`, `-t`, `-a`, `-r`, `-q`, `-endo`; hash lists and `.blf` filters (same file format). Not ported: `rnd` (`-d`, `-seed`), `blf-gen`, `blf-check`, `bench`, pause with `p`.

The algorithms are the C ones: 4×64-bit field arithmetic, one inversion per 2048 points, the endomorphism, a 16-bit window table for `mul`, SHA-256 on the CPU's SHA instructions, RIPEMD-160 on 16 messages at once, bloom filter lookups with prefetch.

## SIMD in Rust (December 2026)

`std::simd` is still nightly only. With it, `lanes.rs` is one portable type, and RIPEMD-160 compiles to the same code as the C vector extension (`make nightly`).

Stable Rust has the `std::arch` intrinsics: NEON and SHA on ARM; AVX2, SHA-NI and, since Rust 1.89, AVX-512 on x86. `lanes.rs` wraps them per CPU in a 16-lane type with operators (4 NEON, 2 AVX2 or 1 AVX-512 register). This is as fast as C: 360 ns per 16 RIPEMD-160 hashes on Apple M5, C 361 ns.

Plain `[u32; 16]` arrays with the same operators are not vectorized by LLVM: the code stays scalar, 1440 ns per 16 hashes, 4x slower. So without `std::simd`, stable Rust needs the intrinsics.

Traps found on the way, all in code that looks fine:

- `[v; 4]` of registers is a loop; LLVM then runs them one by one: RIPEMD-160 3.4x slower
- SHA-256 rounds over `m[i % 4]` are not unrolled: 1.7x slower; rotate the array by value
- `borrowing_sub` gives no `sbcs` chain on ARM: an LLVM gap, see below
- `carrying_mul_add` per limb keeps a carry per product; products first, then one add chain
- Branchless `r >= P` after each multiplication: slower than C's almost-never-taken branch
- Each message hashed right after it is written: hashes run serially on Zen 4, 1.45x slower

`borrowing_sub` is the one trap left. rustc emits it as `sub` + `icmp ult` and leaves it to LLVM to form `usub.with.overflow` again ([builder.rs](https://github.com/rust-lang/rust/blob/0218e9210aef8e5f816a6397874368bd4b8d4dae/compiler/rustc_codegen_llvm/src/builder.rs#L635-L640)). LLVM does this on x86, where it gives `sbb`, but not on AArch64: its [`shouldFormOverflowOp`](https://github.com/llvm/llvm-project/blob/c866781d60846f16835412ea2a3b715b3fa92454/llvm/lib/Target/AArch64/AArch64ISelLowering.h#L333-L338) allows only `uaddo`. So each limb gets `subs` + `cset` instead of one `subs`/`sbcs` chain, and a field subtraction takes 2.6 ns against 1.5 ns in C on M5. With the overflow intrinsic put back by hand, `llc` gives the chain. The LLVM change was tried in [llvm#162907](https://github.com/llvm/llvm-project/pull/162907) and closed over regressions elsewhere. An `asm!` block with `subs`/`sbcs` in `sub4` brings `add` on M5 to C's speed (11.0 against 10.3 Mkeys/s, C 11.1); it is not in the code.

## Speed

Mkeys/s, C (`make build`) against Rust (`make build`), mean of two interleaved 10 s runs. `add` and `-endo` search 2^63..2^64 of `data/btc-puzzles-hash`, `mul` reads keys from stdin with `-a cu`.

| CPU, C compiler | mode | C 1t | Rust 1t | C 4t | Rust 4t |
| --- | --- | --: | --: | --: | --: |
| Apple M5, clang 21 | add | 11.1 | 10.2 | 34.1 | 31.1 |
| | add -endo | 17.8 | 16.5 | 50.4 | 46.9 |
| | mul | 0.68 | 0.73 | 2.10 | 2.33 |
| Apple M2, clang 21 | add | 8.23 | 7.61 | 29.6 | 27.3 |
| | add -endo | 14.4 | 13.3 | 48.6 | 44.8 |
| | mul | 0.51 | 0.53 | 1.90 | 1.98 |
| AMD Ryzen 9 7945HX (WSL), clang 18 | add | 12.9 | 12.5 | 50.4 | 48.5 |
| | add -endo | 23.3 | 21.2 | 86.5 | 78.2 |
| | mul | 0.58 | 0.62 | 2.23 | 2.42 |
| Intel N100, gcc 15 | add | 3.89 | 4.43 | 10.2 | 11.4 |
| | add -endo | 7.14 | 6.88 | 14.5 | 14.0 |
| | mul | 0.19 | 0.26 | 0.46 | 0.63 |

Rust 1.99-1.100, built for the CPU (`znver4` with AVX-512 on the Ryzen). Rust is 7-9% slower than C in `add` and `-endo` on the Apple CPUs, 3-10% on the Ryzen, 4% in `-endo` on the N100 and faster in `add` there, and faster in `mul` everywhere (not looked into). On ARM part of the gap is the subtraction without `sbcs`. On the Ryzen, C runs at one of two speeds from run to run (`add` 12.9 or 10.1 Mkeys/s, `-endo` 23.3 or 17.9); the table has the faster one.

A static musl build of the Rust port (the easy way to cross-compile) reached only 44 Mkeys/s in `add` at 16 threads on the Ryzen, against 122 with glibc (both AVX2). The group inversion allocates a 32 KB buffer per 2048 keys, as C does; with the buffer reused per thread, the musl build reached 122 too.
