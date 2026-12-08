// secp256k1 points in standard projective coordinates (x = X/Z, y = Y/Z)
// https://en.wikibooks.org/wiki/Cryptography/Prime_Curve/Standard_Projective_Coordinates
use crate::fe::{self, Fe};

#[derive(Clone, Copy, Default)]
pub struct Pe {
  pub x: Fe,
  pub y: Fe,
  pub z: Fe,
}

pub const G: Pe = Pe {
  x: [0x59f2815b16f81798, 0x029bfcdb2dce28d9, 0x55a06295ce870b07, 0x79be667ef9dcbbac],
  y: [0x9c47d08ffb10d4b8, 0xfd17b448a6855419, 0x5da4fbfc0e1108a8, 0x483ada7726a3c465],
  z: [1, 0, 0, 0],
};

// endomorphism: (x * B1, y) = k * A1 * G
pub const A1: Fe = [0xdf02967c1b23bd72, 0x122e22ea20816678, 0xa5261c028812645a, 0x5363ad4cc05c30e0];
pub const A2: Fe = [0xe0cfc810b51283ce, 0xa880b9fc8ec739c2, 0x5ad9e3fd77ed9ba4, 0xac9c52b33fa3cf1f];
pub const B1: Fe = [0xc1396c28719501ee, 0x9cf0497512f58995, 0x6e64479eac3434e9, 0x7ae96a2b657c0710];
pub const B2: Fe = [0x3ec693d68e6afa40, 0x630fb68aed0a766a, 0x919bb86153cbcb16, 0x851695d49a83f8ef];

pub fn dbl(p: &Pe) -> Pe {
  let t = fe::sqr(&p.x);
  let w = fe::add(&fe::add(&t, &t), &t); // W = 3 * X^2
  let s = fe::mul(&p.y, &p.z); // S = Y * Z
  let b = fe::mul(&fe::mul(&p.x, &p.y), &s); // B = X * Y * S
  let b4 = fe::add(&fe::add(&b, &b), &fe::add(&b, &b));
  let h = fe::sub(&fe::sqr(&w), &fe::add(&b4, &b4)); // H = W^2 - 8 * B
  let x = fe::mul(&h, &s);
  let yy = fe::mul(&fe::sqr(&p.y), &fe::sqr(&s));
  let yy = fe::add(&yy, &yy);
  let yy = fe::add(&yy, &yy);
  let z = fe::mul(&fe::sqr(&s), &s);
  let z = fe::add(&z, &z);
  let z = fe::add(&z, &z);

  // x = 2 * H * S, y = W * (4 * B - H) - 8 * Y^2 * S^2, z = 8 * S^3
  let y = fe::sub(&fe::mul(&w, &fe::sub(&b4, &h)), &fe::add(&yy, &yy));
  Pe { x: fe::add(&x, &x), y, z: fe::add(&z, &z) }
}

// p != q
pub fn add(p: &Pe, q: &Pe) -> Pe {
  let u2 = fe::mul(&p.y, &q.z);
  let v2 = fe::mul(&p.x, &q.z);
  let u = fe::sub(&fe::mul(&q.y, &p.z), &u2);
  let v = fe::sub(&fe::mul(&q.x, &p.z), &v2);
  let w = fe::mul(&p.z, &q.z);
  add_uvw(&u, &v, &w, &u2, &v2)
}

// p + q for q with z = 1: three multiplications less
#[inline(always)]
pub fn add_affine(p: &Pe, q: &Pa) -> Pe {
  let u = fe::sub(&fe::mul(&q.y, &p.z), &p.y);
  let v = fe::sub(&fe::mul(&q.x, &p.z), &p.x);
  add_uvw(&u, &v, &p.z, &p.y, &p.x)
}

#[inline(always)]
fn add_uvw(u: &Fe, v: &Fe, w: &Fe, u2: &Fe, v2: &Fe) -> Pe {
  let vs = fe::sqr(v);
  let vc = fe::mul(&vs, v);
  let vs = fe::mul(&vs, v2);
  let a = fe::sub(&fe::sub(&fe::mul(&fe::sqr(u), w), &vc), &fe::add(&vs, &vs));

  Pe {
    x: fe::mul(v, &a),
    y: fe::sub(&fe::mul(u, &fe::sub(&vs, &a)), &fe::mul(&vc, u2)),
    z: fe::mul(&vc, w),
  }
}

// affine p + q with dxinv = 1 / (q.x - p.x) from a group inversion
#[inline(always)]
pub fn add_dxinv(p: &Pe, q: &Pe, dxinv: &Fe) -> Pe {
  let s = fe::mul(&fe::sub(&q.y, &p.y), dxinv); // λ = (y2 - y1) / (x2 - x1)
  let x = fe::sub(&fe::sub(&fe::sqr(&s), &p.x), &q.x);
  let y = fe::sub(&fe::mul(&s, &fe::sub(&p.x, &x)), &p.y);
  Pe { x, y, z: [1, 0, 0, 0] }
}

pub fn affine(p: &Pe) -> Pe {
  let z = fe::inv(&p.z);
  Pe { x: fe::mul(&p.x, &z), y: fe::mul(&p.y, &z), z: [1, 0, 0, 0] }
}

// to affine with one inversion for all points
pub fn affine_all(ps: &mut [Pe]) {
  let mut zs: Vec<Fe> = ps.iter().map(|p| p.z).collect();
  fe::grpinv(&mut zs);
  for (p, z) in ps.iter_mut().zip(zs) {
    *p = Pe { x: fe::mul(&p.x, &z), y: fe::mul(&p.y, &z), z: [1, 0, 0, 0] };
  }
}

// G * k in affine coordinates, double-and-add
pub fn mul(k: &Fe) -> Pe {
  let mut r: Option<Pe> = None;
  let mut t = G;
  for i in 0..256 {
    if k[i / 64] >> (i % 64) & 1 == 1 {
      r = Some(r.map_or(t, |r| add(&r, &t)));
    }

    t = dbl(&t);
  }

  affine(&r.expect("k is not zero"))
}

// MARK: GTable

// affine point: 64 bytes, one cache line
#[derive(Clone, Copy, Default)]
#[repr(C, align(64))]
pub struct Pa {
  pub x: Fe,
  pub y: Fe,
}

const W: usize = 16; // 16-bit windows: 16 windows, 64 MB
const D: usize = 256 / W;
const M: usize = (1 << W) - 1; // entries per window, without zero

// i * 2^(W * window) * G for i in 1..2^W: https://www.sav.sk/journals/uploads/0215094304C459.pdf
pub struct GTable(Vec<Pa>);

impl GTable {
  pub fn new() -> Self {
    let mut t = vec![Pe::default(); M * D];
    let mut b = G;
    for w in 0..D {
      let mut p = b;
      t[M * w] = b;
      for j in 1..M {
        p = if j == 1 { dbl(&p) } else { add(&p, &b) };
        t[M * w + j] = p;
      }

      b = add(&p, &b);
    }

    affine_all(&mut t);
    GTable(t.iter().map(|p| Pa { x: p.x, y: p.y }).collect())
  }

  // G * k, not reduced to affine
  pub fn mul(&self, k: &Fe) -> Pe {
    // entries first, so they load from memory together and not one after each addition
    let mut es: [Option<&Pa>; D] = [None; D];
    for (w, e) in es.iter_mut().enumerate() {
      let b = (k[w * W / 64] >> (w * W % 64)) as usize & M;
      if b != 0 {
        let p = &self.0[M * w + b - 1];
        crate::prefetch(p);
        *e = Some(p);
      }
    }

    let mut es = es.into_iter().flatten();
    let Some(q) = es.next() else { return Pe::default() };
    let r = Pe { x: q.x, y: q.y, z: [1, 0, 0, 0] };
    es.fold(r, |r, q| add_affine(&r, q))
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn points() {
    let k = fe::from_hex("b96bcc3f4fc04f3a07cf6e1c2cf3b2c09a74b11a8cd6ac0bc61cfb1e86bc674a");
    let p = mul(&k);
    let k2 = fe::n_add(&k, &k);
    assert_eq!(affine(&dbl(&p)).x, mul(&k2).x);
    assert_eq!(affine(&add(&p, &G)).x, mul(&fe::n_add(&k, &[1, 0, 0, 0])).x);

    // y^2 = x^3 + 7
    assert_eq!(fe::sqr(&p.y), fe::add(&fe::mul(&fe::sqr(&p.x), &p.x), &[7, 0, 0, 0]));

    // endomorphism
    let q = mul(&fe::n_mul(&k, &A1));
    assert_eq!(q.x, fe::mul(&p.x, &B1));
    assert_eq!(q.y, p.y);
  }
}
