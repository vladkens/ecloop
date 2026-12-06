.PHONY: test build clean
.PHONY: nightly

build:
	cargo build --release

# the same searches as `make test` of the C build
test: build
	cargo test --release
	@: > /tmp/ecloop_rs_add.txt; : > /tmp/ecloop_rs_endo.txt; : > /tmp/ecloop_rs_mul.txt
	target/release/ecloop add -f ../data/btc-puzzles-hash -r 8000:ffffff -q -o /tmp/ecloop_rs_add.txt
	target/release/ecloop add -f ../data/btc-puzzles-hash -r 8000:ffffff -q -o /tmp/ecloop_rs_endo.txt -endo
	cat ../data/btc-bw-priv | target/release/ecloop mul -f ../data/btc-bw-hash -a cu -q -o /tmp/ecloop_rs_mul.txt
	@test $$(wc -l < /tmp/ecloop_rs_add.txt) -eq 9 || (echo "add: expected 9 keys" && exit 1)
	@test $$(wc -l < /tmp/ecloop_rs_endo.txt) -eq 9 || (echo "add -endo: expected 9 keys" && exit 1)
	@test $$(wc -l < /tmp/ecloop_rs_mul.txt) -eq 1080 || (echo "mul: expected 1080 keys" && exit 1)
	@echo "found keys: ok"

clean:
	cargo clean

# RIPEMD-160 lanes on std::simd
nightly:
	cargo +nightly build --release --features nightly
