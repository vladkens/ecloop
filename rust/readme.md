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
- `borrowing_sub` gives no `sbcs` chain on ARM (`carrying_add` gives `adcs`): not fixed
- `carrying_mul_add` per limb keeps a carry per product; products first, then one add chain
- Branchless `r >= P` after each multiplication: slower than C's almost-never-taken branch

## Speed

Mkeys/s, C (`make build`) against Rust (`make build`), mean of two interleaved 10 s runs. `add` and `-endo` search 2^63..2^64 of `data/btc-puzzles-hash`, `mul` reads keys from stdin with `-a cu`.

| CPU, C compiler | mode | C 1t | Rust 1t | C 4t | Rust 4t |
| --- | --- | --: | --: | --: | --: |
| Apple M5, clang 21 | add | 11.2 | 10.2 | 34.3 | 30.9 |
| | add -endo | 18.0 | 16.6 | 50.2 | 46.8 |
| | mul | 0.68 | 0.74 | 2.09 | 2.33 |
| Apple M2, clang 21 | add | 8.27 | 7.63 | 29.6 | 27.3 |
| | add -endo | 14.4 | 13.2 | 48.8 | 44.3 |
| | mul | 0.51 | 0.53 | 1.91 | 1.98 |
| Intel N100, gcc 15 | add | 4.02 | 4.24 | 10.2 | 11.0 |
| | add -endo | 7.14 | 6.41 | 14.5 | 13.2 |
| | mul | 0.19 | 0.26 | 0.46 | 0.64 |

Rust 1.99-1.100. Rust is 7-10% slower in `add` on ARM and in `-endo` everywhere, and faster in `mul` everywhere. On ARM part of it is probably the subtraction without `sbcs` (2.7 ns against 1.5 ns in C on M5); the rest was not looked into. The AVX-512 path compiles but was not run.
