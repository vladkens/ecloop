// u32 of 16 messages at once: 4 NEON, 2 AVX2 or 1 AVX-512 registers, or std::simd on nightly
#![allow(unused_unsafe)] // intrinsics are safe in some contexts and not in others

pub const LANES: usize = 16;

// operators on V([T; K]), register by register
#[cfg(not(feature = "nightly"))]
macro_rules! ops {
  ($add:expr, $and:expr, $or:expr, $xor:expr, $not:expr) => {
    use std::ops::{Add, BitAnd, BitOr, BitXor, Not};

    impl Add for V {
      type Output = V;
      #[inline(always)]
      fn add(self, o: V) -> V {
        V(std::array::from_fn(|i| unsafe { $add(self.0[i], o.0[i]) }))
      }
    }

    impl BitAnd for V {
      type Output = V;
      #[inline(always)]
      fn bitand(self, o: V) -> V {
        V(std::array::from_fn(|i| unsafe { $and(self.0[i], o.0[i]) }))
      }
    }

    impl BitOr for V {
      type Output = V;
      #[inline(always)]
      fn bitor(self, o: V) -> V {
        V(std::array::from_fn(|i| unsafe { $or(self.0[i], o.0[i]) }))
      }
    }

    impl BitXor for V {
      type Output = V;
      #[inline(always)]
      fn bitxor(self, o: V) -> V {
        V(std::array::from_fn(|i| unsafe { $xor(self.0[i], o.0[i]) }))
      }
    }

    impl Not for V {
      type Output = V;
      #[inline(always)]
      fn not(self) -> V {
        V(self.0.map(|x| unsafe { $not(x) }))
      }
    }
  };
}

#[cfg(all(target_arch = "aarch64", not(feature = "nightly")))]
mod imp {
  use super::*;
  use std::arch::aarch64::*;

  #[derive(Clone, Copy)]
  pub struct V([uint32x4_t; 4]);
  ops!(vaddq_u32, vandq_u32, vorrq_u32, veorq_u32, vmvnq_u32);

  #[inline(always)]
  pub fn splat(x: u32) -> V {
    let v = unsafe { vdupq_n_u32(x) };
    V([v, v, v, v]) // not [v; 4]: a loop, after which LLVM runs the registers one by one
  }

  #[inline(always)]
  pub fn rot<const L: i32, const R: i32>(x: V) -> V {
    V(x.0.map(|x| unsafe { vsriq_n_u32::<R>(vshlq_n_u32::<L>(x), x) }))
  }

  #[inline(always)]
  pub fn load(x: [u32; LANES]) -> V {
    V(std::array::from_fn(|i| unsafe { vld1q_u32(x[i * 4..].as_ptr()) }))
  }

  #[inline(always)]
  pub fn store(x: V) -> [u32; LANES] {
    unsafe { std::mem::transmute(x.0) }
  }
}

#[cfg(all(target_arch = "x86_64", target_feature = "avx512f", not(feature = "nightly")))]
mod imp {
  use super::*;
  use std::arch::x86_64::*;

  #[derive(Clone, Copy)]
  pub struct V([__m512i; 1]);
  ops!(_mm512_add_epi32, _mm512_and_si512, _mm512_or_si512, _mm512_xor_si512, |x| {
    _mm512_xor_si512(x, _mm512_set1_epi32(-1))
  });

  #[inline(always)]
  pub fn splat(x: u32) -> V {
    V([unsafe { _mm512_set1_epi32(x as i32) }])
  }

  #[inline(always)]
  pub fn rot<const L: i32, const R: i32>(x: V) -> V {
    V([unsafe { _mm512_rol_epi32::<L>(x.0[0]) }])
  }

  #[inline(always)]
  pub fn load(x: [u32; LANES]) -> V {
    V([unsafe { _mm512_loadu_si512(x.as_ptr().cast()) }])
  }

  #[inline(always)]
  pub fn store(x: V) -> [u32; LANES] {
    unsafe { std::mem::transmute(x.0) }
  }
}

#[cfg(all(
  target_arch = "x86_64",
  target_feature = "avx2",
  not(target_feature = "avx512f"),
  not(feature = "nightly")
))]
mod imp {
  use super::*;
  use std::arch::x86_64::*;

  #[derive(Clone, Copy)]
  pub struct V([__m256i; 2]);
  ops!(_mm256_add_epi32, _mm256_and_si256, _mm256_or_si256, _mm256_xor_si256, |x| {
    _mm256_xor_si256(x, _mm256_set1_epi32(-1))
  });

  #[inline(always)]
  pub fn splat(x: u32) -> V {
    let v = unsafe { _mm256_set1_epi32(x as i32) };
    V([v, v])
  }

  #[inline(always)]
  pub fn rot<const L: i32, const R: i32>(x: V) -> V {
    V(x.0.map(|x| unsafe { _mm256_or_si256(_mm256_slli_epi32::<L>(x), _mm256_srli_epi32::<R>(x)) }))
  }

  #[inline(always)]
  pub fn load(x: [u32; LANES]) -> V {
    V(std::array::from_fn(|i| unsafe { _mm256_loadu_si256(x[i * 8..].as_ptr().cast()) }))
  }

  #[inline(always)]
  pub fn store(x: V) -> [u32; LANES] {
    unsafe { std::mem::transmute(x.0) }
  }
}

// std::simd: one portable type for every CPU
#[cfg(feature = "nightly")]
mod imp {
  use super::LANES;
  use std::simd::Simd;

  pub type V = Simd<u32, LANES>;

  #[inline(always)]
  pub fn splat(x: u32) -> V {
    V::splat(x)
  }

  #[inline(always)]
  pub fn rot<const L: i32, const R: i32>(x: V) -> V {
    (x << L as u32) | (x >> R as u32)
  }

  #[inline(always)]
  pub fn load(x: [u32; LANES]) -> V {
    V::from_array(x)
  }

  #[inline(always)]
  pub fn store(x: V) -> [u32; LANES] {
    x.to_array()
  }
}

// other CPUs: plain arrays, one lane after another
#[cfg(not(any(
  target_arch = "aarch64",
  all(target_arch = "x86_64", target_feature = "avx2"),
  feature = "nightly"
)))]
mod imp {
  use super::*;

  #[derive(Clone, Copy)]
  pub struct V([u32; LANES]);
  ops!(u32::wrapping_add, |a, b| a & b, |a, b| a | b, |a, b| a ^ b, |x: u32| !x);

  #[inline(always)]
  pub fn splat(x: u32) -> V {
    V(std::array::from_fn(|_| x)) // not [x; LANES], as in the NEON splat: 2x slower
  }

  #[inline(always)]
  pub fn rot<const L: i32, const R: i32>(x: V) -> V {
    V(x.0.map(|x| x.rotate_left(L as u32)))
  }

  #[inline(always)]
  pub fn load(x: [u32; LANES]) -> V {
    V(x)
  }

  #[inline(always)]
  pub fn store(x: V) -> [u32; LANES] {
    x.0
  }
}

pub use imp::{V, load, splat, store};

// rotation by a constant: every RIPEMD-160 amount, so the intrinsics get it as an immediate
#[inline(always)]
pub fn rotl(x: V, n: u32) -> V {
  macro_rules! by {
    ($($n:literal)*) => {
      match n {
        $($n => imp::rot::<$n, { 32 - $n }>(x),)*
        _ => unreachable!(),
      }
    };
  }

  by!(5 6 7 8 9 10 11 12 13 14 15)
}
