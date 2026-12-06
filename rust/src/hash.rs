// hash160 of public keys: SHA-256 with the CPU's SHA instructions, RIPEMD-160 on 16 lanes at once
use crate::ec::Pe;
use crate::fe::Fe;

pub type H160 = [u32; 5];
pub use crate::lanes::LANES;

pub fn hex(h: &H160) -> String {
  h.iter().map(|x| format!("{x:08x}")).collect()
}

// up to 16 affine points: compressed (02 / 03, x) keys
pub fn addr33(ps: &[Pe]) -> [H160; LANES] {
  let mut msg = [[0u8; 64]; LANES];
  for (m, p) in msg.iter_mut().zip(ps) {
    m[0] = 2 + (p.y[0] & 1) as u8;
    put_be(&mut m[1..33], &p.x);
    m[33] = 0x80;
    m[62..64].copy_from_slice(&[0x01, 0x08]); // 264 bits
  }

  hash160(&msg[..ps.len()])
}

// up to 16 affine points: uncompressed (04, x, y) keys
pub fn addr65(ps: &[Pe]) -> [H160; LANES] {
  let mut msg = [[0u8; 128]; LANES];
  for (m, p) in msg.iter_mut().zip(ps) {
    m[0] = 4;
    put_be(&mut m[1..33], &p.x);
    put_be(&mut m[33..65], &p.y);
    m[65] = 0x80;
    m[126..128].copy_from_slice(&[0x02, 0x08]); // 520 bits
  }

  hash160(&msg[..ps.len()])
}

// all messages before the first hash: each hash right after its message ran serially on Zen 4
fn hash160<const N: usize>(msg: &[[u8; N]]) -> [H160; LANES] {
  let mut x = [[0; 16]; LANES];
  for (x, m) in x.iter_mut().zip(msg) {
    rmd_block(x, &sha256(m));
  }

  rmd160(&x)
}

fn put_be(dst: &mut [u8], a: &Fe) {
  for i in 0..4 {
    dst[i * 8..i * 8 + 8].copy_from_slice(&a[3 - i].to_be_bytes());
  }
}

// RIPEMD-160 reads the SHA-256 digest as little-endian words, padded to one block
fn rmd_block(x: &mut [u32; 16], s: &[u32; 8]) {
  for i in 0..8 {
    x[i] = s[i].swap_bytes();
  }

  x[8] = 0x80;
  x[14] = 256;
}

// MARK: SHA-256

static K: [u32; 64] = [
  0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
  0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
  0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
  0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
  0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
  0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
  0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
  0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

const IV: [u32; 8] =
  [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];

// an already padded message
pub fn sha256(msg: &[u8]) -> [u32; 8] {
  let mut s = IV;
  for b in msg.chunks_exact(64) {
    compress(&mut s, b.try_into().unwrap());
  }

  s
}

// https://github.com/noloader/SHA-Intrinsics/blob/master/sha256-arm.c
#[cfg(all(target_arch = "aarch64", target_feature = "sha2"))]
fn compress(s: &mut [u32; 8], b: &[u8; 64]) {
  use std::arch::aarch64::*;

  unsafe {
    let (mut s0, mut s1) = (vld1q_u32(s.as_ptr()), vld1q_u32(s.as_ptr().add(4)));
    let (a0, b0) = (s0, s1);
    let mut m: [uint32x4_t; 4] =
      std::array::from_fn(|i| vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(b.as_ptr().add(16 * i)))));

    // m shifts by value (with m[i % 4] the loop stayed rolled, 1.7x slower); the last 4 go unused
    for k in K.chunks_exact(4) {
      let [m0, m1, m2, m3] = m;
      let t = vaddq_u32(m0, vld1q_u32(k.as_ptr()));
      let p = s0;
      s0 = vsha256hq_u32(s0, s1, t);
      s1 = vsha256h2q_u32(s1, p, t);
      m = [m1, m2, m3, vsha256su1q_u32(vsha256su0q_u32(m0, m1), m2, m3)];
    }

    vst1q_u32(s.as_mut_ptr(), vaddq_u32(s0, a0));
    vst1q_u32(s.as_mut_ptr().add(4), vaddq_u32(s1, b0));
  }
}

// https://github.com/noloader/SHA-Intrinsics/blob/master/sha256-x86.c
#[cfg(all(target_arch = "x86_64", target_feature = "sha", target_feature = "sse4.1"))]
fn compress(s: &mut [u32; 8], b: &[u8; 64]) {
  use std::arch::x86_64::*;

  unsafe {
    let mask = _mm_set_epi64x(0x0c0d0e0f08090a0b, 0x0405060700010203);
    let t = _mm_shuffle_epi32(_mm_loadu_si128(s.as_ptr().cast()), 0xb1); // CDAB
    let s1 = _mm_shuffle_epi32(_mm_loadu_si128(s.as_ptr().add(4).cast()), 0x1b); // EFGH
    let mut s0 = _mm_alignr_epi8(t, s1, 8); // ABEF
    let mut s1 = _mm_blend_epi16(s1, t, 0xf0); // CDGH
    let (a0, b0) = (s0, s1);
    let mut m: [__m128i; 4] = std::array::from_fn(|i| {
      _mm_shuffle_epi8(_mm_loadu_si128(b.as_ptr().add(16 * i).cast()), mask)
    });

    for k in K.chunks_exact(4) {
      let [m0, m1, m2, m3] = m;
      let k = _mm_add_epi32(m0, _mm_loadu_si128(k.as_ptr().cast()));
      s1 = _mm_sha256rnds2_epu32(s1, s0, k);
      s0 = _mm_sha256rnds2_epu32(s0, s1, _mm_shuffle_epi32(k, 0x0e));
      let w = _mm_add_epi32(_mm_sha256msg1_epu32(m0, m1), _mm_alignr_epi8(m3, m2, 4));
      m = [m1, m2, m3, _mm_sha256msg2_epu32(w, m3)];
    }

    let t = _mm_shuffle_epi32(_mm_add_epi32(s0, a0), 0x1b); // FEBA
    let s1 = _mm_shuffle_epi32(_mm_add_epi32(s1, b0), 0xb1); // DCHG
    _mm_storeu_si128(s.as_mut_ptr().cast(), _mm_blend_epi16(t, s1, 0xf0)); // DCBA
    _mm_storeu_si128(s.as_mut_ptr().add(4).cast(), _mm_alignr_epi8(s1, t, 8)); // HGFE
  }
}

#[cfg(not(any(
  all(target_arch = "aarch64", target_feature = "sha2"),
  all(target_arch = "x86_64", target_feature = "sha", target_feature = "sse4.1")
)))]
fn compress(s: &mut [u32; 8], b: &[u8; 64]) {
  let mut w = [0u32; 64];
  for i in 0..16 {
    w[i] = u32::from_be_bytes(b[i * 4..i * 4 + 4].try_into().unwrap());
  }

  for i in 16..64 {
    let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
    let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
    w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
  }

  let mut v = *s;
  for i in 0..64 {
    let [a, b, c, d, e, f, g, h] = v;
    let ch = (e & f) ^ (!e & g);
    let t1 = h
      .wrapping_add(e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25))
      .wrapping_add(ch)
      .wrapping_add(K[i])
      .wrapping_add(w[i]);
    let maj = (a & b) ^ (a & c) ^ (b & c);
    let t2 = (a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22)).wrapping_add(maj);
    v = [t1.wrapping_add(t2), a, b, c, d.wrapping_add(t1), e, f, g];
  }

  for i in 0..8 {
    s[i] = s[i].wrapping_add(v[i]);
  }
}

// MARK: RIPEMD-160
// https://homes.esat.kuleuven.be/~bosselae/ripemd160/pdf/AB-9601/AB-9601.pdf

use crate::lanes::{self, V, rotl, splat};

const NL: [usize; 80] = [
  0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 7, 4, 13, 1, 10, 6, 15, 3, 12, 0, 9, 5, 2,
  14, 11, 8, 3, 10, 14, 4, 9, 15, 8, 1, 2, 7, 0, 6, 13, 11, 5, 12, 1, 9, 11, 10, 0, 8, 12, 4, 13,
  3, 7, 15, 14, 5, 6, 2, 4, 0, 5, 9, 7, 12, 2, 10, 14, 1, 3, 8, 11, 6, 15, 13,
];

const NR: [usize; 80] = [
  5, 14, 7, 0, 9, 2, 11, 4, 13, 6, 15, 8, 1, 10, 3, 12, 6, 11, 3, 7, 0, 13, 5, 10, 14, 15, 8, 12,
  4, 9, 1, 2, 15, 5, 1, 3, 7, 14, 6, 9, 11, 8, 12, 2, 10, 0, 4, 13, 8, 6, 4, 1, 3, 11, 15, 0, 5,
  12, 2, 13, 9, 7, 10, 14, 12, 15, 10, 4, 1, 5, 8, 7, 6, 2, 13, 14, 0, 3, 9, 11,
];

const RL: [u32; 80] = [
  11, 14, 15, 12, 5, 8, 7, 9, 11, 13, 14, 15, 6, 7, 9, 8, 7, 6, 8, 13, 11, 9, 7, 15, 7, 12, 15, 9,
  11, 7, 13, 12, 11, 13, 6, 7, 14, 9, 13, 15, 14, 8, 13, 6, 5, 12, 7, 5, 11, 12, 14, 15, 14, 15, 9,
  8, 9, 14, 5, 6, 8, 6, 5, 12, 9, 15, 5, 11, 6, 8, 13, 12, 5, 12, 13, 14, 11, 8, 5, 6,
];

const RR: [u32; 80] = [
  8, 9, 9, 11, 13, 15, 15, 5, 7, 7, 8, 11, 14, 14, 12, 6, 9, 13, 15, 7, 12, 8, 9, 11, 7, 7, 12, 7,
  6, 15, 13, 11, 9, 7, 15, 11, 8, 6, 6, 14, 12, 13, 5, 14, 13, 13, 7, 5, 15, 5, 8, 11, 14, 14, 6,
  14, 6, 9, 12, 9, 12, 5, 15, 8, 8, 5, 12, 9, 12, 5, 14, 6, 8, 13, 6, 5, 15, 13, 11, 11,
];

const KL: [u32; 5] = [0, 0x5a827999, 0x6ed9eba1, 0x8f1bbcdc, 0xa953fd4e];
const KR: [u32; 5] = [0x50a28be6, 0x5c4dd124, 0x6d703ef3, 0x7a6d76e9, 0];
const H0: [u32; 5] = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0];

#[inline(always)]
fn f(j: usize, x: V, y: V, z: V) -> V {
  match j {
    0 => x ^ y ^ z,
    1 => (x & y) | (!x & z),
    2 => (x | !y) ^ z,
    3 => (x & z) | (y & !z),
    _ => x ^ (y | !z),
  }
}

// step I of both lines; a const I gives constant rotations and functions, as in unrolled C
#[inline(always)]
fn step<const I: usize>(l: &mut [V; 5], r: &mut [V; 5], w: &[V; 16]) {
  let j = I / 16;
  let [a, b, c, d, e] = *l;
  let t = rotl(a + f(j, b, c, d) + w[NL[I]] + splat(KL[j]), RL[I]) + e;
  *l = [e, t, b, rotl(c, 10), d];

  let [a, b, c, d, e] = *r;
  let t = rotl(a + f(4 - j, b, c, d) + w[NR[I]] + splat(KR[j]), RR[I]) + e;
  *r = [e, t, b, rotl(c, 10), d];
}

// a loop over the steps is not unrolled by the compiler, and its rotations stay variable
macro_rules! steps {
  ($l:ident, $r:ident, $w:ident, $($i:literal)*) => { $(step::<$i>(&mut $l, &mut $r, &$w);)* };
}

// 16 single-block messages of 16 words
fn rmd160(x: &[[u32; 16]; LANES]) -> [H160; LANES] {
  let w: [V; 16] = std::array::from_fn(|k| lanes::load(std::array::from_fn(|i| x[i][k])));
  let h = H0.map(splat);
  let (mut l, mut r) = (h, h);
  steps!(l, r, w, 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15);
  steps!(l, r, w, 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31);
  steps!(l, r, w, 32 33 34 35 36 37 38 39 40 41 42 43 44 45 46 47);
  steps!(l, r, w, 48 49 50 51 52 53 54 55 56 57 58 59 60 61 62 63);
  steps!(l, r, w, 64 65 66 67 68 69 70 71 72 73 74 75 76 77 78 79);

  let s = [
    h[1] + l[2] + r[3],
    h[2] + l[3] + r[4],
    h[3] + l[4] + r[0],
    h[4] + l[0] + r[1],
    h[0] + l[1] + r[2],
  ]
  .map(lanes::store);

  std::array::from_fn(|i| std::array::from_fn(|k| s[k][i].swap_bytes()))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn hashes() {
    // sha256("abc") and ripemd160(sha256("")) = hash160 of an empty message
    let mut msg = [0u8; 64];
    msg[..4].copy_from_slice(&[b'a', b'b', b'c', 0x80]);
    msg[63] = 24;
    assert_eq!(sha256(&msg)[0], 0xba7816bf);

    let mut x = [[0; 16]; LANES];
    let mut msg = [0u8; 64];
    msg[0] = 0x80;
    rmd_block(&mut x[3], &sha256(&msg));
    assert_eq!(hex(&rmd160(&x)[3]), "b472a266d0bd89c13706a4132ccfb16f7c3b9fcb");

    // the first puzzle key: 1BgGZ9tcN4rm9KBzDn7KprQz87SZ26SAMH
    let p = crate::ec::mul(&[1, 0, 0, 0]);
    assert_eq!(hex(&addr33(&[p])[0]), "751e76e8199196d454941c45d1b3a323f1433bd6");
  }
}
