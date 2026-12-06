## v0.6.1 – 2026-12-06

### Fixes

- Fixed `mul` missing all matches among up to 2048 neighboring keys when the input has a key equal to 0, such as `0` or a line without hex digits (#29)

**Full Changelog**: https://github.com/vladkens/ecloop/compare/v0.6.0...v0.6.1

---

## v0.6.0 – 2026-12-06

Mostly a speed release: on Apple M2, `add` and `rnd` run about 1.3x faster than in v0.5.0, `-endo` about 1.5x and `mul` about 2x. How much depends on the CPU and compiler.

### Features

- Added `make test` to check a build: arithmetic tests and searches that must find known keys (#18)

### Fixes

- Fixed a crash with `-seed`; a seed now gives other ranges than in older builds (#18)
- Fixed random mode with `-d` and `-r`: missed keys at window ends, a hang on narrow ranges and broken `-d X:64` (#18)
- Fixed field arithmetic edge cases that gave wrong results for rare inputs (#18)
- Fixed the build on Linux arm64 and other non-x86 systems (#18)
- Fixed `mul` showing a lower speed than real and checking stale slots past the end of the input (#24)

### Improvements

- Improved `add`, `rnd` and `-endo` speed on Apple Silicon, other ARM and AVX-512 CPUs (#19)
- Improved speed of all search commands, most of all in builds with gcc older than 14 on x86 (#23)
- Improved `mul` speed about 2x (#24)
- Improved speed about 2x on Linux arm64 CPUs with SHA-256 instructions (#25)
- Improved speed with bloom filters bigger than the CPU cache (#26)

**Full Changelog**: https://github.com/vladkens/ecloop/compare/v0.5.0...v0.6.0

---

## v0.5.0 – 2025-06-03

### Features

- Added the `-endo` flag to also check the five endomorphism keys of every point

### Fixes

- Fixed a crash in the `mul` command
- Fixed the terminal not being restored after exit

### Improvements

- Improved `add` and `rnd` speed by about 10%

**Full Changelog**: https://github.com/vladkens/ecloop/compare/v0.4.1...v0.5.0

---

## v0.4.1 – 2025-05-14

### Features

- Added `make 71`-style shortcuts to search Bitcoin puzzles in random mode

### Improvements

- Improved search speed with a list of hashes by checking an in-memory bloom filter first

**Full Changelog**: https://github.com/vladkens/ecloop/compare/v0.4.0...v0.4.1

---

## v0.4.0 – 2025-05-12

### Features

- Added pause and resume with the `p` and `r` keys
- Added the `blf-check` command to look up hashes in a bloom filter
- Added `CC=` to choose the compiler for `make` commands

### Fixes

- Fixed random mode ranges going out of the given bounds
- Fixed mixed-up colors in random mode output

### Improvements

- Improved hashing speed with SIMD RIPEMD-160 (AVX2 and NEON)

**Full Changelog**: https://github.com/vladkens/ecloop/compare/v0.3.0...v0.4.0

---

## v0.3.0 – 2025-04-26

### Features

- Added the `add` command to search a range with batch point addition
- Added the `mul` command to check private keys from stdin, or raw words hashed with SHA-256 (`-raw`)
- Added the `rnd` command to search random bit ranges (`-d offset:size`)
- Added bloom filters as a filter source and the `blf-gen` command to create them
- Added search of compressed and uncompressed addresses (`-a c`, `-a u`, `-a cu`)
- Added the default thread count from the number of CPU cores
- Added builds with GCC in addition to Clang

**Full Changelog**: https://github.com/vladkens/ecloop/commits/v0.3.0
