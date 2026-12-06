// Rust port of ecloop's add and mul commands, to compare with the C build
#![cfg_attr(feature = "nightly", feature(portable_simd))]
mod blf;
mod ec;
mod fe;
mod hash;
mod lanes;

use blf::Filter;
use ec::Pe;
use fe::Fe;
use hash::{H160, LANES};
use std::fs::File;
use std::io::{BufRead, Write};
use std::sync::{Mutex, mpsc};
use std::thread;
use std::time::Instant;

const GROUP: usize = 2048; // points per group inversion
const MAX_JOB: u64 = 2 * 1024 * 1024; // keys a thread takes at once in add

#[inline(always)]
pub fn prefetch<T>(p: &T) {
  #[cfg(target_arch = "x86_64")]
  unsafe {
    use std::arch::x86_64::*;
    _mm_prefetch::<_MM_HINT_T0>((p as *const T).cast());
  }

  #[cfg(target_arch = "aarch64")]
  unsafe {
    std::arch::asm!(
      "prfm pldl1keep, [{0}]",
      in(reg) p,
      options(nostack, readonly, preserves_flags)
    );
  }
}

struct Log {
  started: Instant,
  printed: Instant,
  checked: u64,
  found: u64,
  out: Option<File>,
}

impl Log {
  fn print(&self, last: bool) {
    let dt = self.started.elapsed().as_secs_f64().max(0.001);
    let speed = self.checked as f64 / dt / 1e6;
    let end = if last { '\n' } else { '\r' };
    eprint!("\x1b[2K\r{dt:.2}s ~ {speed:.2} Mkeys/s ~ {} / {}{end}", self.found, self.checked);
  }
}

struct Ctx {
  filter: Filter,
  c33: bool,
  c65: bool,
  endo: bool,
  quiet: bool,
  log: Mutex<Log>,
}

impl Ctx {
  fn update(&self, checked: u64) {
    let mut log = self.log.lock().unwrap();
    log.checked += checked;
    if log.printed.elapsed().as_millis() >= 100 {
      log.printed = Instant::now();
      log.print(false);
    }
  }

  fn found(&self, c: bool, h: &H160, pk: &Fe) {
    let p = ec::mul(pk);
    let v = if c { hash::addr33(&[p]) } else { hash::addr65(&[p]) };
    assert_eq!(v[0], *h, "hash mismatch for key {}", fe::hex(pk));

    let label = if c { "addr33" } else { "addr65" };
    let (h, pk) = (hash::hex(h), fe::hex(pk));
    let mut log = self.log.lock().unwrap();
    if !self.quiet {
      eprint!("\x1b[2K\r");
      println!("{label}: {h} <- {pk}");
    }

    if let Some(out) = log.out.as_mut() {
      writeln!(out, "{label}\t{h}\t{pk}").unwrap();
    }

    log.found += 1;
    log.print(false);
  }

  // up to 16 affine points; key(i) is the private key of point i, computed only on a match
  fn check(&self, ps: &[Pe], key: impl Fn(usize) -> Fe) {
    let hs33 = self.c33.then(|| hash::addr33(ps));
    let hs65 = self.c65.then(|| hash::addr65(ps));
    for hs in [&hs33, &hs65].into_iter().flatten() {
      hs[..ps.len()].iter().for_each(|h| self.filter.prefetch(h));
    }

    for (c, hs) in [(true, &hs33), (false, &hs65)] {
      for (i, h) in hs.iter().flat_map(|x| x[..ps.len()].iter().enumerate()) {
        if self.filter.has(h) {
          self.found(c, h, &key(i));
        }
      }
    }
  }
}

// MARK: add

// key of an endomorphism point: -k, k * A1, -k * A1, k * A2, -k * A2
fn endo_key(k: &Fe, v: usize) -> Fe {
  let k = match v {
    0 => *k,
    1 | 2 => fe::n_mul(k, &ec::A1),
    _ => fe::n_mul(k, &ec::A2),
  };

  if v % 2 == 0 { fe::n_neg(&k) } else { k }
}

// points of keys ck, ck + 1, .., ck + 2047
fn check_group(ctx: &Ctx, ck: &Fe, bp: &[Pe]) {
  for (b, ps) in bp.chunks(LANES).enumerate() {
    let key = |i: usize| fe::n_add(ck, &[(b * LANES + i) as u64, 0, 0, 0]);
    ctx.check(ps, key);
    if !ctx.endo {
      continue;
    }

    // https://bitcointalk.org/index.php?topic=5527935.msg65000919#msg65000919
    let mut es = [[Pe::default(); LANES]; 5];
    for (i, p) in ps.iter().enumerate() {
      let (ny, x1, x2) = (fe::neg(&p.y), fe::mul(&p.x, &ec::B1), fe::mul(&p.x, &ec::B2));
      for (v, (x, y)) in
        [(p.x, ny), (x1, p.y), (x1, ny), (x2, p.y), (x2, ny)].into_iter().enumerate()
      {
        es[v][i] = Pe { x, y, z: [1, 0, 0, 0] };
      }
    }

    for (v, es) in es.iter().enumerate() {
      ctx.check(es, |i| endo_key(&key(i), v));
    }
  }
}

// checks `count` keys from pk on, rounded up to whole groups
fn batch_add(ctx: &Ctx, gp: &[Pe], stride: &Pe, pk: Fe, count: u64) {
  // a group is K-1024 .. K-1, K, K+1 .. K+1023 around its center K: one inversion for all
  let half = GROUP / 2;
  let mut ck = pk;
  let mut k = ec::mul(&fe::n_add(&pk, &[half as u64, 0, 0, 0]));
  let mut bp = vec![Pe::default(); GROUP];
  let mut dx = vec![[0; 4]; half];

  for _ in 0..count.div_ceil(GROUP as u64) {
    for i in 0..half {
      dx[i] = fe::sub(&gp[i].x, &k.x);
    }

    fe::grpinv(&mut dx);
    bp[half] = k;
    for i in 0..half {
      if i < half - 1 {
        bp[half + 1 + i] = ec::add_dxinv(&k, &gp[i], &dx[i]);
      }

      bp[half - 1 - i] = ec::add_dxinv(&k, &gp[half + i], &dx[i]);
    }

    check_group(ctx, &ck, &bp);
    ck = fe::n_add(&ck, &[GROUP as u64, 0, 0, 0]);
    k = ec::affine(&ec::add(&k, stride));
  }
}

fn cmd_add(ctx: &Ctx, start: Fe, end: Fe, threads: usize) {
  // 1G .. 1024G, then -1G .. -1024G
  let half = GROUP / 2;
  let mut gp = vec![ec::G; GROUP];
  gp[1] = ec::affine(&ec::dbl(&ec::G));
  for i in 2..half {
    gp[i] = ec::affine(&ec::add(&gp[i - 1], &ec::G));
  }

  for i in 0..half {
    gp[half + i] = Pe { y: fe::neg(&gp[i].y), ..gp[i] };
  }

  let stride = ec::mul(&[GROUP as u64, 0, 0, 0]);
  let size = fe::n_sub(&end, &start);
  let job = if size[1..] == [0; 3] { size[0].min(MAX_JOB) } else { MAX_JOB };
  let cur = Mutex::new(start);
  ctx.log.lock().unwrap().started = Instant::now();

  thread::scope(|s| {
    for _ in 0..threads {
      s.spawn(|| {
        loop {
          let pk = {
            let mut c = cur.lock().unwrap();
            if fe::cmp(&c, &end).is_ge() || fe::cmp(&c, &start).is_lt() {
              break; // done or wrapped around N
            }

            let pk = *c;
            *c = fe::n_add(&c, &[job, 0, 0, 0]);
            pk
          };

          batch_add(ctx, &gp, &stride, pk, job);
          ctx.update(if ctx.endo { job * 6 } else { job });
        }
      });
    }
  });
}

// MARK: mul

fn cmd_mul(ctx: &Ctx, threads: usize) {
  let gt = ec::GTable::new();
  let (tx, rx) = mpsc::sync_channel::<Vec<String>>(threads * 3);
  let rx = Mutex::new(rx);
  ctx.log.lock().unwrap().started = Instant::now(); // after the table

  thread::scope(|s| {
    for _ in 0..threads {
      s.spawn(|| {
        loop {
          // not in `while let`: its lock would be held for the whole loop body
          let Ok(lines) = rx.lock().unwrap().recv() else { break };
          // key 0 has no point, and its z = 0 would zero every point of the group inversion
          let pks: Vec<Fe> =
            lines.iter().map(|x| fe::from_hex(x)).filter(|k| *k != [0; 4]).collect();
          let mut ps: Vec<Pe> = pks.iter().map(|k| gt.mul(k)).collect();
          ec::affine_all(&mut ps);
          for (b, ps) in ps.chunks(LANES).enumerate() {
            ctx.check(ps, |i| pks[b * LANES + i]);
          }

          ctx.update(lines.len() as u64);
        }
      });
    }

    let mut job = Vec::with_capacity(GROUP);
    for line in std::io::stdin().lock().split(b'\n') {
      let line = line.expect("read stdin");
      let line = String::from_utf8_lossy(&line); // from_hex skips what is not hex
      let line = line.trim();
      if line.is_empty() {
        continue;
      }

      job.push(line.to_string());
      if job.len() == GROUP {
        tx.send(std::mem::replace(&mut job, Vec::with_capacity(GROUP))).unwrap();
      }
    }

    if !job.is_empty() {
      tx.send(job).unwrap();
    }

    drop(tx);
  });
}

// MARK: main

fn arg<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
  let i = args.iter().position(|x| x == name)?;
  args.get(i + 1).map(String::as_str)
}

fn die(msg: &str) -> ! {
  eprintln!("{msg}");
  std::process::exit(1)
}

fn usage(name: &str) {
  println!("Usage: {name} <add|mul> -f <file> [-t <threads>] [-a <addr_type>] [-r <range>]");
  println!("v{} (Rust port) ~ https://github.com/vladkens/ecloop", env!("CARGO_PKG_VERSION"));
  println!("\nCommands:");
  println!("  add             - search in given range with batch addition");
  println!("  mul             - search hex encoded private keys (from stdin)");
  println!("\nOptions:");
  println!("  -f <file>       - filter file to search (list of hashes or bloom filter)");
  println!("  -o <file>       - output file to write found keys (default: stdout)");
  println!("  -t <threads>    - number of threads to run (default: all cores)");
  println!("  -a <addr_type>  - address type to search: c - addr33, u - addr65 (default: c)");
  println!("  -r <range>      - search range in hex format (example: 8000:ffff, default all)");
  println!("  -q              - quiet mode (no output to stdout; -o required)");
  println!("  -endo           - use endomorphism (default: false)");
}

fn main() {
  let args: Vec<String> = std::env::args().collect();
  let cmd = args.get(1).map_or("", String::as_str);
  if cmd != "add" && cmd != "mul" {
    return usage(&args[0]);
  }

  let path = arg(&args, "-f").unwrap_or_else(|| die("missing filter file (-f <file>)"));
  let filter = Filter::load(path).unwrap_or_else(|e| die(&format!("failed to load {path}: {e}")));

  let addr = arg(&args, "-a").unwrap_or("c");
  let (c65, c33) = (addr.contains('u'), addr.contains('c') || !addr.contains('u'));
  let quiet = args.iter().any(|x| x == "-q");
  let endo = cmd == "add" && args.iter().any(|x| x == "-endo");

  let out = arg(&args, "-o").map(|x| {
    let f = File::options().create(true).append(true).open(x);
    f.unwrap_or_else(|e| die(&format!("failed to open {x}: {e}")))
  });

  if quiet && out.is_none() {
    die("quiet mode chosen without output file");
  }

  let cpus = thread::available_parallelism().map_or(1, |x| x.get());
  let threads = arg(&args, "-t").and_then(|x| x.parse().ok()).unwrap_or(cpus).clamp(1, 320);

  let (start, end) = match arg(&args, "-r") {
    None => ([GROUP as u64, 0, 0, 0], fe::P),
    Some(x) => {
      let (a, b) = x.split_once(':').unwrap_or_else(|| die("invalid range, use: -r 8000:ffff"));
      let (a, b) = (fe::from_hex(a), fe::from_hex(b));
      if fe::cmp(&a, &[GROUP as u64, 0, 0, 0]).is_le() || fe::cmp(&a, &b).is_ge() {
        die(&format!("invalid range: start must be above {GROUP:#x} and below end"));
      }

      (a, b)
    }
  };

  println!(
    "threads: {threads} ~ addr33: {} ~ addr65: {} ~ endo: {} | filter: {}",
    c33 as u8,
    c65 as u8,
    endo as u8,
    filter.info()
  );

  if cmd == "add" {
    println!("range_s: {}\nrange_e: {}", fe::hex(&start), fe::hex(&end));
  }

  println!("----------------------------------------");

  let now = Instant::now();
  let log = Log { started: now, printed: now, checked: 0, found: 0, out };
  let ctx = Ctx { filter, c33, c65, endo, quiet, log: Mutex::new(log) };
  if cmd == "add" {
    cmd_add(&ctx, start, end, threads)
  } else {
    cmd_mul(&ctx, threads)
  }

  ctx.log.lock().unwrap().print(true);
}
