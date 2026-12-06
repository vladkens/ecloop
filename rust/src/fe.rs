// 256-bit numbers as 4x64-bit limbs, lowest first: arithmetic mod P (field) and mod N (order)
use std::cmp::Ordering;

pub type Fe = [u64; 4];

pub const P: Fe = [0xfffffffefffffc2f, u64::MAX, u64::MAX, u64::MAX];
pub const N: Fe = [0xbfd25e8cd0364141, 0xbaaedce6af48a03b, 0xfffffffffffffffe, u64::MAX];
const R: u64 = 0x1000003d1; // 2^256 mod P

pub fn cmp(a: &Fe, b: &Fe) -> Ordering {
  a.iter().rev().cmp(b.iter().rev())
}

pub fn hex(a: &Fe) -> String {
  format!("{:016x}{:016x}{:016x}{:016x}", a[3], a[2], a[1], a[0])
}

// hex string of any length, mod N; other chars are skipped
pub fn from_hex(s: &str) -> Fe {
  let mut r = [0; 4];
  let digits = s.bytes().rev().filter_map(|c| (c as char).to_digit(16));
  for (i, v) in digits.take(64).enumerate() {
    r[i / 16] |= (v as u64) << (i % 16 * 4);
  }

  if cmp(&r, &N).is_ge() { sub4(&r, &N).0 } else { r }
}

#[inline(always)]
fn add4(a: &Fe, b: &Fe) -> (Fe, bool) {
  let mut r = [0; 4];
  let mut c = false;
  for i in 0..4 {
    (r[i], c) = a[i].carrying_add(b[i], c);
  }

  (r, c)
}

#[inline(always)]
fn sub4(a: &Fe, b: &Fe) -> (Fe, bool) {
  let mut r = [0; 4];
  let mut c = false;
  for i in 0..4 {
    (r[i], c) = a[i].borrowing_sub(b[i], c);
  }

  (r, c)
}

// MARK: mod P

#[inline(always)]
pub fn add(a: &Fe, b: &Fe) -> Fe {
  // r - P = r + 2^256 - P carries out exactly when r >= P; select with a mask, not a branch
  let (r, c) = add4(a, b);
  let (t, tc) = add4(&r, &[R, 0, 0, 0]);
  let m = 0u64.wrapping_sub((c | tc) as u64);
  std::array::from_fn(|i| (t[i] & m) | (r[i] & !m))
}

#[inline(always)]
pub fn sub(a: &Fe, b: &Fe) -> Fe {
  let (r, c) = sub4(a, b);
  let m = 0u64.wrapping_sub(c as u64);
  add4(&r, &P.map(|x| x & m)).0
}

#[inline(always)]
pub fn neg(a: &Fe) -> Fe {
  sub4(&P, a).0
}

// a * b of one limb: all products first, then one carry chain over their high halves
#[inline(always)]
fn mul_limb(a: &Fe, b: u64) -> [u64; 5] {
  let p = a.map(|x| x.carrying_mul(b, 0));
  let mut r = [p[0].0, 0, 0, 0, 0];
  let mut c = false;
  for j in 1..4 {
    (r[j], c) = p[j].0.carrying_add(p[j - 1].1, c);
  }

  r[4] = p[3].1 + c as u64;
  r
}

#[inline(always)]
pub fn mul(a: &Fe, b: &Fe) -> Fe {
  let mut w = [0u64; 8];
  for i in 0..4 {
    let t = mul_limb(a, b[i]);
    let mut c = false;
    for j in 0..5 {
      (w[i + j], c) = w[i + j].carrying_add(t[j], c); // no carry out: a * b[..=i] fits i + 5 limbs
    }
  }

  reduce(&w)
}

// a dedicated square (10 multiplications, not 16) is not faster here
#[inline(always)]
pub fn sqr(a: &Fe) -> Fe {
  mul(a, a)
}

// 512 -> 256 bits with 2^256 = R (mod P)
#[inline(always)]
fn reduce(w: &[u64; 8]) -> Fe {
  let t = mul_limb(&[w[4], w[5], w[6], w[7]], R);
  let mut r = [0; 4];
  let mut c = false;
  for i in 0..4 {
    (r[i], c) = w[i].carrying_add(t[i], c);
  }

  let (lo, hi) = (t[4] + c as u64).carrying_mul(R, 0);
  let mut k = false;
  (r[0], k) = r[0].carrying_add(lo, k);
  (r[1], k) = r[1].carrying_add(hi, k);
  (r[2], k) = r[2].carrying_add(0, k);
  (r[3], k) = r[3].carrying_add(0, k);
  if k {
    r = add4(&r, &[R, 0, 0, 0]).0; // rare: r is small here
  }

  // r >= P only if r[3] = 2^64 - 1: a branch almost never taken beats a branchless compare
  if r[3] == u64::MAX && cmp(&r, &P).is_ge() { sub4(&r, &P).0 } else { r }
}

fn sqr_n(a: &Fe, n: usize) -> Fe {
  (0..n).fold(*a, |r, _| sqr(&r))
}

// a^(P-2): https://briansmith.org/ecc-inversion-addition-chains-01#secp256k1_field_inversion
pub fn inv(a: &Fe) -> Fe {
  let x2 = mul(&sqr(a), a);
  let x3 = mul(&sqr(&x2), a);
  let x6 = mul(&sqr_n(&x3, 3), &x3);
  let x9 = mul(&sqr_n(&x6, 3), &x3);
  let x11 = mul(&sqr_n(&x9, 2), &x2);
  let x22 = mul(&sqr_n(&x11, 11), &x11);
  let x44 = mul(&sqr_n(&x22, 22), &x22);
  let x88 = mul(&sqr_n(&x44, 44), &x44);
  let x176 = mul(&sqr_n(&x88, 88), &x88);
  let x220 = mul(&sqr_n(&x176, 44), &x44);
  let x223 = mul(&sqr_n(&x220, 3), &x3);
  let t = mul(&sqr_n(&x223, 23), &x22);
  let t = mul(&sqr_n(&t, 5), a);
  let t = mul(&sqr_n(&t, 3), &x2);
  mul(&sqr_n(&t, 2), a)
}

// inverts every element with one inversion (Montgomery's trick)
pub fn grpinv(xs: &mut [Fe]) {
  if xs.is_empty() {
    return;
  }

  let mut acc = Vec::with_capacity(xs.len());
  acc.push(xs[0]);
  for i in 1..xs.len() {
    acc.push(mul(&acc[i - 1], &xs[i]));
  }

  let mut t = inv(&acc[xs.len() - 1]);
  for i in (1..xs.len()).rev() {
    let r = mul(&t, &acc[i - 1]);
    t = mul(&xs[i], &t);
    xs[i] = r;
  }

  xs[0] = t;
}

// MARK: mod N, off the hot path

pub fn n_add(a: &Fe, b: &Fe) -> Fe {
  let (r, c) = add4(a, b);
  if c || cmp(&r, &N).is_ge() { sub4(&r, &N).0 } else { r }
}

pub fn n_sub(a: &Fe, b: &Fe) -> Fe {
  let (r, c) = sub4(a, b);
  if c { add4(&r, &N).0 } else { r }
}

pub fn n_neg(a: &Fe) -> Fe {
  sub4(&N, a).0
}

// double-and-add
pub fn n_mul(a: &Fe, b: &Fe) -> Fe {
  (0..256).rev().fold([0; 4], |r, i| {
    let r = n_add(&r, &r);
    if b[i / 64] >> (i % 64) & 1 == 1 { n_add(&r, a) } else { r }
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn field() {
    let a = from_hex("b96bcc3f4fc04f3a07cf6e1c2cf3b2c09a74b11a8cd6ac0bc61cfb1e86bc674a");
    let b = from_hex("8000000000000000000000000000000000000000000000000000000000000001");
    assert_eq!(mul(&a, &inv(&a)), [1, 0, 0, 0]);
    assert_eq!(mul(&mul(&a, &b), &inv(&b)), a);
    assert_eq!(add(&sub(&P, &[1, 0, 0, 0]), &[1, 0, 0, 0]), [0; 4]);
    assert_eq!(sub(&a, &b), add(&a, &neg(&b)));
    assert_eq!(n_mul(&a, &[2, 0, 0, 0]), n_add(&a, &a));
    assert_eq!(n_sub(&n_add(&a, &b), &b), a);
  }
}
