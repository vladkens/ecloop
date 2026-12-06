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
