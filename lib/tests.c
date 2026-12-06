// Copyright (c) vladkens
// https://github.com/vladkens/ecloop
// Licensed under the MIT License.

#pragma once

#include "addr.c"
#include "bench.c"
#include "ecc.c"
#include "utils.c"

static int _tests_failed = 0;

static void check(bool ok, const char *label) {
  static const char *last_label = NULL; // print repeated failures in loops once
  if (ok) return;
  if (label != last_label) fprintf(stderr, "[!] failed: %s\n", label);
  last_label = label;
  _tests_failed += 1;
}

static void check_fe(const fe got, const char *want_hex, const char *label) {
  fe want;
  fe_from_hex(want, want_hex);
  if (fe_cmp(got, want) == 0) return;
  check(false, label);
  fe_print("  got ", got);
  fe_print("  want", want);
}

static void check_pe(const pe *got, const char *x, const char *y, const char *label) {
  pe p;
  pe_clone(&p, got);
  ec_jacobi_rdc(&p, &p);
  check_fe(p.x, x, label);
  check_fe(p.y, y, label);
}

static void check_h160(const h160_t got, const char *want_hex, const char *label) {
  char hex[41];
  snprintf(hex, sizeof(hex), "%08x%08x%08x%08x%08x", got[0], got[1], got[2], got[3], got[4]);
  check(strcmp(hex, want_hex) == 0, label);
}

static void fe_rand_p(fe r) { // random field element below P
  do {
    fe_prand(r);
  } while (fe_cmp(r, FE_P) >= 0);
}

void test_modp() {
  fe pm1, one, r;
  fe_set64(one, 1);
  fe_modp_neg(pm1, one);
  check_fe(pm1, "fffffffffffffffffffffffffffffffffffffffffffffffffffffffefffffc2e", "modp: neg(1)");

  fe_modp_add(r, pm1, one);
  check_fe(r, "0", "modp: (P-1) + 1");
  fe_modp_add(r, pm1, pm1);
  check_fe(r, "fffffffffffffffffffffffffffffffffffffffffffffffffffffffefffffc2d",
           "modp: (P-1) + (P-1)");
  fe_modp_sub(r, FE_ZERO, one);
  check_fe(r, "fffffffffffffffffffffffffffffffffffffffffffffffffffffffefffffc2e", "modp: 0 - 1");
  fe_modp_mul(r, pm1, pm1);
  check_fe(r, "1", "modp: (P-1) * (P-1)");
  fe_modp_sqr(r, pm1);
  check_fe(r, "1", "modp: (P-1)^2");

  fe_set64(r, 2);
  fe_modp_inv(r, r);
  check_fe(r, "7fffffffffffffffffffffffffffffffffffffffffffffffffffffff7ffffe18", "modp: inv(2)");

  // product where the last 2^256 overflow of the reduction happens
  fe a, b;
  fe_from_hex(a, "8000000000000000000000000000000000000000000000000000000000000001");
  fe_from_hex(b, "b96bcc56e8c18fa3e3c7b03feb58fb8efab5fc373a0c78cd024e08002f97674a");
  fe_modp_mul(r, a, b);
  check_fe(r, "5cb5e8efd238b4ed", "modp: mul with final carry");

  fe c, t1, t2;
  for (int i = 0; i < 1000; ++i) {
    fe_rand_p(a);
    fe_rand_p(b);
    fe_rand_p(c);

    fe_modp_sqr(t1, a);
    fe_modp_mul(t2, a, a);
    check(fe_cmp(t1, t2) == 0, "modp: sqr(a) == a * a");

    fe_modp_add(t1, a, b);
    fe_modp_sub(t1, t1, b);
    check(fe_cmp(t1, a) == 0, "modp: (a + b) - b == a");

    fe_modp_add(t1, b, c);
    fe_modp_mul(t1, a, t1);
    fe_modp_mul(t2, a, b);
    fe_modp_mul(r, a, c);
    fe_modp_add(t2, t2, r);
    check(fe_cmp(t1, t2) == 0, "modp: a * (b + c) == a * b + a * c");

    _fe_modp_inv_addchn(t1, a);
    fe_modp_mul(t2, t1, a);
    check(fe_cmp(t2, one) == 0, "modp: a * inv(a) == 1");

    if (i < 100) {
      _fe_modp_inv_binpow(t2, a);
      check(fe_cmp(t1, t2) == 0, "modp: inv_binpow(a) == inv_addchn(a)");
    }
  }

  fe xs[64], ys[64];
  for (int i = 0; i < 64; ++i) fe_rand_p(xs[i]);
  memcpy(ys, xs, sizeof(xs));
  fe_modp_grpinv(ys, 64);
  for (int i = 0; i < 64; ++i) {
    fe_modp_mul(r, xs[i], ys[i]);
    check(fe_cmp(r, one) == 0, "modp: grpinv");
  }
}

void test_modn() {
  fe nm1, one, r, k;
  fe_set64(one, 1);
  fe_modn_neg(nm1, one);
  check_fe(nm1, "fffffffffffffffffffffffffffffffebaaedce6af48a03bbfd25e8cd0364140", "modn: neg(1)");

  fe_modn_add(r, nm1, one);
  check_fe(r, "0", "modn: (N-1) + 1");
  fe_modn_sub(r, FE_ZERO, one);
  check(fe_cmp(r, nm1) == 0, "modn: 0 - 1");
  fe_modn_mul(r, nm1, nm1);
  check_fe(r, "1", "modn: (N-1) * (N-1)");

  fe_from_hex(k, "1b71625d22d37eb74a22eee0cdf1856d2ea65e14d4864aaed07e77b9ee8e212d");
  fe_modn_mul(r, k, k);
  check_fe(r, "ba370d72a5bc4e2b7505f1b8971c74fe918ff12b7f52a30e061b445e21096cf2", "modn: k * k");
  fe_modn_mul(r, k, nm1);
  check_fe(r, "e48e9da2dd2c8148b5dd111f320e7a918c087ed1dac2558cef53e6d2e1a82014",
           "modn: k * (N-1)");
}

void test_ec() {
  const char *gx = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
  const char *gy = "483ada7726a3c4655da4fbfc0e1108a8fd17b448a68554199c47d08ffb10d4b8";
  const char *kx = "71358471ba5b89b0f540b109ce232a4a2c4ea158b19c0aa6589e4c4098bacd78";
  const char *ky = "6adcddd7a784c609af6f2c93ca1a82a6d73e246cc2b3e8a1660be3c42b04029a";

  pe p, q;
  fe k, t;
  fe_set64(k, 1);
  ec_jacobi_mul(&p, &G1, k);
  check_pe(&p, gx, gy, "ec: G * 1");

  fe_set64(k, 2);
  ec_jacobi_mul(&p, &G1, k);
  ec_jacobi_rdc(&p, &p);
  check(memcmp(&p, &G2, sizeof(pe)) == 0, "ec: G * 2");

  fe_from_hex(k, "1b71625d22d37eb74a22eee0cdf1856d2ea65e14d4864aaed07e77b9ee8e212d");
  ec_jacobi_mul(&p, &G1, k);
  check_pe(&p, kx, ky, "ec: G * k (jacobi)");
  ec_gtable_mul(&p, k);
  check_pe(&p, kx, ky, "ec: G * k (gtable)");
  check(ec_verify(&p), "ec: G * k on curve");

  fe_modn_neg(k, (fe){1, 0, 0, 0});
  ec_jacobi_mul(&p, &G1, k);
  const char *ny = "b7c52588d95c3b9aa25b0403f1eef75702e84bb7597aabe663b82f6f04ef2777";
  check_pe(&p, gx, ny, "ec: G * (N-1)");

  // endomorphism: G * alpha == (beta * Gx, Gy), G * alpha^2 == (beta^2 * Gx, Gy)
  ec_jacobi_mulrdc(&p, &G1, A1);
  fe_modp_mul(t, G1.x, B1);
  check(fe_cmp(p.x, t) == 0 && fe_cmp(p.y, G1.y) == 0, "ec: endomorphism (alpha, beta)");
  ec_jacobi_mulrdc(&p, &G1, A2);
  fe_modp_mul(t, G1.x, B2);
  check(fe_cmp(p.x, t) == 0 && fe_cmp(p.y, G1.y) == 0, "ec: endomorphism (alpha^2, beta^2)");

  // affine and jacobian addition agree
  ec_affine_add(&p, &G2, &G1);
  ec_jacobi_addrdc(&q, &G2, &G1);
  check(fe_cmp(p.x, q.x) == 0 && fe_cmp(p.y, q.y) == 0, "ec: affine add == jacobi add");
}

void test_addr() {
  // well-known hash160 of private key 1
  h160_t h;
  addr33(h, &G1);
  check_h160(h, "751e76e8199196d454941c45d1b3a323f1433bd6", "addr: addr33(G)");
  addr65(h, &G1);
  check_h160(h, "91b24bf9f5288532960ac687abb035127b1d28a5", "addr: addr65(G)");

  // simd batches agree with single hashes
  pe ps[HASH_BATCH_SIZE];
  h160_t hs33[HASH_BATCH_SIZE], hs65[HASH_BATCH_SIZE];
  pe_clone(&ps[0], &G2); // 2G, 3G, ... (jacobi add can not double)
  for (size_t i = 1; i < HASH_BATCH_SIZE; ++i) ec_jacobi_addrdc(&ps[i], &ps[i - 1], &G1);

  addr33_batch(hs33, ps, HASH_BATCH_SIZE);
  addr65_batch(hs65, ps, HASH_BATCH_SIZE);
  for (size_t i = 0; i < HASH_BATCH_SIZE; ++i) {
    addr33(h, &ps[i]);
    check(memcmp(h, hs33[i], sizeof(h)) == 0, "addr: addr33_batch == addr33");
    addr65(h, &ps[i]);
    check(memcmp(h, hs65[i], sizeof(h)) == 0, "addr: addr65_batch == addr65");
  }
}

void test_rand() {
  u64 acc = 0;
  for (int i = 0; i < 1000; ++i) acc |= _prand64();
  check(acc == ~0ULL, "rand: prand64 sets all bits");

  fe r, any = {0};
  for (int i = 0; i < 1000; ++i) {
    fe_prand(r);
    for (int j = 0; j < 4; ++j) any[j] |= r[j];
  }
  check(any[0] == ~0ULL && any[1] == ~0ULL && any[2] == ~0ULL && any[3] == ~0ULL,
        "rand: fe_prand sets all bits");

  u64 s1, s2;
  prand_seed(encode_seed("ecloop"));
  s1 = _prand64();
  prand_seed(encode_seed("ecloop"));
  s2 = _prand64();
  check(s1 == s2, "rand: same seed, same sequence");

  // random window keeps low bits and stays in range
  fe a, b, rs, re, step, d;
  fe_from_hex(a, "790000000090d8337f");
  fe_from_hex(b, "7bffffffff90d8337f");
  fe_set64(step, 1);
  fe_shiftl(step, 32);
  for (int i = 0; i < 1000; ++i) {
    fe_rand_window(rs, re, a, b, 32, 34, false);
    check(fe_cmp(rs, a) >= 0 && fe_cmp(re, b) <= 0, "rand: window in range");
    check((u32)rs[0] == (u32)re[0], "rand: window ends share low bits");
    fe_modn_sub(d, re, rs);
    check((u32)d[0] == 0, "rand: window walks with 2^offs step");
  }

  fe_rand_window(rs, re, a, b, 0, 72, false);
  check(fe_cmp(rs, a) == 0 && fe_cmp(re, b) == 0, "rand: full window");
}

void run_tests() {
  prand_seed(42);
  ec_gtable_init();

  test_modp();
  test_modn();
  test_ec();
  test_addr();
  test_rand();
  mult_verify(); // exits on mismatch

  if (_tests_failed) {
    fprintf(stderr, "%d checks failed\n", _tests_failed);
    exit(1);
  }

  printf("all tests passed\n");
}
