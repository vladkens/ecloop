// filter of hashes to find: a bloom filter (.blf file, same format as the C build) or a hash list
use crate::hash::H160;
use std::io::{Error, ErrorKind, Result};

const MAGIC: u32 = 0x45434246; // ECBF
const VERSION: u32 = 1;

pub struct Blf(Vec<u64>);

impl Blf {
  pub fn load(path: &str) -> Result<Self> {
    let dat = std::fs::read(path)?;
    let u32_at = |i: usize| u32::from_le_bytes(dat[i..i + 4].try_into().unwrap());
    if dat.len() < 16 || u32_at(0) != MAGIC || u32_at(4) != VERSION {
      return Err(Error::new(ErrorKind::InvalidData, "invalid bloom filter version"));
    }

    let bits: Vec<u64> =
      dat[16..].chunks_exact(8).map(|x| u64::from_le_bytes(x.try_into().unwrap())).collect();
    if bits.len() as u64 != u64::from_le_bytes(dat[8..16].try_into().unwrap()) {
      return Err(Error::new(ErrorKind::InvalidData, "bloom filter size mismatch"));
    }

    Ok(Blf(bits))
  }

  // 20 bit positions from the five 64-bit windows of the hash
  #[inline(always)]
  fn bits(h: &H160) -> impl Iterator<Item = u64> {
    let [h0, h1, h2, h3, h4] = h.map(|x| x as u64);
    let a = [h0 << 32 | h1, h2 << 32 | h3, h4 << 32 | h0, h1 << 32 | h2, h3 << 32 | h4];
    [24, 28, 36, 40]
      .into_iter()
      .flat_map(move |s| (0..5).map(move |i| a[i] << s | a[(i + 1) % 5] >> s))
  }

  #[inline(always)]
  fn word(&self, bit: u64) -> usize {
    (bit % (self.0.len() as u64 * 64) / 64) as usize
  }

  fn add(&mut self, h: &H160) {
    for b in Self::bits(h) {
      let w = self.word(b);
      self.0[w] |= 1 << (b % 64);
    }
  }

  #[inline(always)]
  fn has(&self, h: &H160) -> bool {
    Self::bits(h).all(|b| self.0[self.word(b)] >> (b % 64) & 1 == 1)
  }

  // start loading the words of the first two bits: most lookups stop at one of them
  #[inline(always)]
  fn prefetch(&self, h: &H160) {
    for b in Self::bits(h).take(2) {
      crate::prefetch(&self.0[self.word(b)]);
    }
  }
}

pub struct Filter {
  blf: Blf,
  list: Option<Vec<H160>>, // sorted, checked after the in-memory bloom filter
}

impl Filter {
  pub fn load(path: &str) -> Result<Self> {
    if path.ends_with(".blf") {
      return Ok(Filter { blf: Blf::load(path)?, list: None });
    }

    let text = std::fs::read_to_string(path)?;
    let mut list: Vec<H160> = text.lines().filter_map(|x| parse(x.trim())).collect();
    list.sort();
    list.dedup();
    if list.is_empty() {
      return Err(Error::new(ErrorKind::InvalidData, "no hashes in the file"));
    }

    let mut blf = Blf(vec![0; list.len() * 2]);
    for h in &list {
      blf.add(h);
    }

    Ok(Filter { blf, list: Some(list) })
  }

  pub fn info(&self) -> String {
    self.list.as_ref().map_or("bloom".into(), |x| format!("list ({})", x.len()))
  }

  #[inline(always)]
  pub fn has(&self, h: &H160) -> bool {
    self.blf.has(h) && self.list.as_ref().is_none_or(|x| x.binary_search(h).is_ok())
  }

  #[inline(always)]
  pub fn prefetch(&self, h: &H160) {
    self.blf.prefetch(h);
  }
}

fn parse(s: &str) -> Option<H160> {
  if s.len() != 40 || !s.is_ascii() {
    return None;
  }

  let mut h = [0; 5];
  for (i, x) in h.iter_mut().enumerate() {
    *x = u32::from_str_radix(&s[i * 8..i * 8 + 8], 16).ok()?;
  }

  Some(h)
}
