// uorbench — execution-as-addressing microbenchmarks for the ONE-ADDRESS architecture.
// Domain objects implement the uor-foundation `Element` ontology trait (blake3 primary digest,
// canonical LE byte serialization per the trait contract). The crate contributes compile-time
// contracts (zero-cost); mechanisms measured here: κ-mint, execution, memoized derivations,
// κ-disjointness parallel scheduling, certify-by-κ vs re-execute.
use std::collections::HashMap;
use std::time::Instant;

use rand::prelude::*;
use rand_distr::Zipf;
use rayon::prelude::*;
use uor_foundation::kernel::address::Element;
use uor_foundation::{DefaultHostTypes, HostTypes};

const N_ACCOUNTS: usize = 1_000_000;
const N_TX: usize = 1_000_000;

#[derive(Clone)]
struct Tx {
    from: u32,
    to: u32,
    amount: u64,
    nonce: u64,
}

impl Tx {
    // canonical byte serialisation: fixed-layout LE, per the Element contract's
    // "canonical byte serialisation of the addressed datum" doctrine
    fn canonical_bytes(&self) -> [u8; 24] {
        let mut b = [0u8; 24];
        b[0..4].copy_from_slice(&self.from.to_le_bytes());
        b[4..8].copy_from_slice(&self.to.to_le_bytes());
        b[8..16].copy_from_slice(&self.amount.to_le_bytes());
        b[16..24].copy_from_slice(&self.nonce.to_le_bytes());
        b
    }
    fn kappa(&self) -> [u8; 32] {
        *blake3::hash(&self.canonical_bytes()).as_bytes()
    }
}

// ---- uor-foundation ontology conformance: Tx as a content-addressable Element ----
struct TxElement {
    canonical: Vec<u8>,
    digest_hex: String, // "blake3:<64 hex>" per trait contract
    algo: String,
}

impl TxElement {
    fn new(tx: &Tx) -> Self {
        let cb = tx.canonical_bytes();
        let d = blake3::hash(&cb);
        Self {
            canonical: cb.to_vec(),
            digest_hex: format!("blake3:{}", d.to_hex()),
            algo: "blake3".to_string(),
        }
    }
}

impl Element<DefaultHostTypes> for TxElement {
    fn length(&self) -> u64 {
        self.digest_hex.len() as u64
    }
    fn addresses(&self) -> &<DefaultHostTypes as HostTypes>::HostString {
        &self.digest_hex
    }
    fn digest(&self) -> &<DefaultHostTypes as HostTypes>::HostString {
        &self.digest_hex
    }
    fn digest_algorithm(&self) -> &<DefaultHostTypes as HostTypes>::HostString {
        &self.algo
    }
    fn canonical_bytes(&self) -> &<DefaultHostTypes as HostTypes>::WitnessBytes {
        &self.canonical
    }
    fn witt_length(&self) -> u64 {
        64
    }
}

// synthetic "contract op": calibrated CPU work standing in for an EVM-class execution
fn contract_op(seed: &[u8; 32], rounds: usize) -> [u8; 32] {
    let mut h = *seed;
    for _ in 0..rounds {
        h = *blake3::hash(&h).as_bytes();
    }
    h
}

fn med(mut xs: Vec<f64>) -> f64 {
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    xs[xs.len() / 2]
}

fn time3<F: FnMut() -> u64>(mut f: F) -> (f64, u64) {
    // 3 reps, median wall seconds; u64 return defeats dead-code elimination
    let mut ts = Vec::new();
    let mut sink = 0u64;
    for _ in 0..3 {
        let t = Instant::now();
        sink = sink.wrapping_add(f());
        ts.push(t.elapsed().as_secs_f64());
    }
    (med(ts), sink)
}

fn gen_txs(rng: &mut StdRng, n: usize, zipf_exp: Option<f64>) -> Vec<Tx> {
    let mut txs = Vec::with_capacity(n);
    if let Some(s) = zipf_exp {
        let z = Zipf::new(N_ACCOUNTS as u64, s).unwrap();
        for i in 0..n {
            let from = (rng.sample(z) as u32) - 1;
            let to = (rng.sample(z) as u32) - 1;
            txs.push(Tx { from, to, amount: 1 + (i as u64 % 1000), nonce: i as u64 });
        }
    } else {
        for i in 0..n {
            txs.push(Tx {
                from: rng.gen_range(0..N_ACCOUNTS as u32),
                to: rng.gen_range(0..N_ACCOUNTS as u32),
                amount: 1 + (i as u64 % 1000),
                nonce: i as u64,
            });
        }
    }
    txs
}

fn main() {
    let mut rng = StdRng::seed_from_u64(42);
    let txs = gen_txs(&mut rng, N_TX, None);
    let mut results: Vec<String> = Vec::new();
    macro_rules! rec {
        ($($t:tt)*) => { let s = format!($($t)*); eprintln!("{s}"); results.push(s); };
    }

    // ---- B0: uor-foundation Element conformance overhead (typed vs raw mint) ----
    let (t_raw, s1) = time3(|| {
        let mut acc = 0u64;
        for tx in &txs[..100_000] {
            acc = acc.wrapping_add(tx.kappa()[0] as u64);
        }
        acc
    });
    let (t_elem, s2) = time3(|| {
        let mut acc = 0u64;
        for tx in &txs[..100_000] {
            let e = TxElement::new(tx);
            acc = acc.wrapping_add(e.digest().len() as u64);
        }
        acc
    });
    rec!("B0 element_conformance: raw_mint {:.0} tx/s, element_mint {:.0} tx/s (overhead = hex-string alloc; trait dispatch zero-cost) [{}{}]",
        100_000.0 / t_raw, 100_000.0 / t_elem, s1 % 2, s2 % 2);

    // ---- B1: κ-mint rate (blake3 = crate-primary digest), 1 core and all cores ----
    let (t1, _) = time3(|| txs.iter().map(|t| t.kappa()[0] as u64).sum::<u64>());
    let (t1p, _) = time3(|| txs.par_iter().map(|t| t.kappa()[0] as u64).sum::<u64>());
    rec!("B1 kappa_mint: {:.2}M tx/s single-core, {:.2}M tx/s {} cores",
        N_TX as f64 / t1 / 1e6, N_TX as f64 / t1p / 1e6, rayon::current_num_threads());

    // ---- B2: sequential transfer execution over in-memory state (upper-bound executor) ----
    let mut balances: Vec<u64> = vec![1_000_000; N_ACCOUNTS];
    let (t2, _) = time3(|| {
        let mut ok = 0u64;
        for tx in &txs {
            let f = tx.from as usize;
            let t = tx.to as usize;
            if balances[f] >= tx.amount {
                balances[f] -= tx.amount;
                balances[t] += tx.amount;
                ok += 1;
            }
        }
        ok
    });
    rec!("B2 seq_transfer_exec: {:.2}M tx/s (in-memory state; disk/trie excluded — upper bound)",
        N_TX as f64 / t2 / 1e6);

    // calibrate contract op to ~10us (EVM-class work)
    let mut rounds = 64;
    loop {
        let t = Instant::now();
        let mut s = [7u8; 32];
        for _ in 0..1000 {
            s = contract_op(&s, rounds);
        }
        let per = t.elapsed().as_secs_f64() / 1000.0;
        if per >= 9e-6 || rounds > 65536 {
            rec!("B3 contract_op calibrated: {} rounds = {:.1} us", rounds, per * 1e6);
            break;
        }
        rounds *= 2;
    }

    // ---- B3: memoized derivations — fraction f of ops repeat a small pattern pool ----
    let n_ops = 200_000usize;
    for f_repeat in [0.0f64, 0.5, 0.9, 0.99] {
        let pool: Vec<[u8; 32]> = (0..64u64).map(|i| *blake3::hash(&i.to_le_bytes()).as_bytes()).collect();
        let inputs: Vec<[u8; 32]> = (0..n_ops)
            .map(|i| {
                if (i as f64 / n_ops as f64) < f_repeat {
                    pool[i % pool.len()]
                } else {
                    *blake3::hash(&(i as u64).to_le_bytes()).as_bytes()
                }
            })
            .collect();
        // recompute-always
        let (t_re, _) = time3(|| inputs.iter().map(|k| contract_op(k, rounds)[0] as u64).sum::<u64>());
        // memoized: derivation cache κ(input) -> κ(output)
        let (t_memo, hits) = time3(|| {
            let mut cache: HashMap<[u8; 32], [u8; 32]> = HashMap::new();
            let mut hits = 0u64;
            for k in &inputs {
                if let Some(out) = cache.get(k) {
                    hits += out[0] as u64 & 1;
                    hits += 1;
                } else {
                    let out = contract_op(k, rounds);
                    cache.insert(*k, out);
                }
            }
            hits
        });
        rec!("B3 memo f={:.2}: recompute {:.0}k ops/s, memoized {:.0}k ops/s, speedup {:.1}x (hits~{})",
            f_repeat, n_ops as f64 / t_re / 1e3, n_ops as f64 / t_memo / 1e3, t_re / t_memo, hits / 3);
    }

    // ---- B4: parallel execution scheduled by κ read/write-set disjointness ----
    for (label, zipf) in [("uniform", None), ("zipf1.2", Some(1.2f64))] {
        let mut r2 = StdRng::seed_from_u64(7);
        let ptxs = gen_txs(&mut r2, N_TX, zipf);
        // greedy conflict-free batching by address intersection (the κ-DAG mechanism)
        let t_batch = Instant::now();
        let mut batches: Vec<Vec<usize>> = Vec::new();
        let mut open: Vec<(Vec<usize>, std::collections::HashSet<u32>)> = Vec::new();
        for (i, tx) in ptxs.iter().enumerate() {
            let mut placed = false;
            for (b, set) in open.iter_mut() {
                if !set.contains(&tx.from) && !set.contains(&tx.to) {
                    b.push(i);
                    set.insert(tx.from);
                    set.insert(tx.to);
                    placed = true;
                    break;
                }
            }
            if !placed {
                let mut s = std::collections::HashSet::new();
                s.insert(tx.from);
                s.insert(tx.to);
                open.push((vec![i], s));
            }
            if open.len() > 8 {
                let (b, _) = open.remove(0);
                batches.push(b);
            }
        }
        for (b, _) in open {
            batches.push(b);
        }
        let batch_s = t_batch.elapsed().as_secs_f64();
        // execute batches: parallel within batch (contract-op weight), sequential across
        let t_par = Instant::now();
        let mut sink = 0u64;
        for b in &batches {
            sink = sink.wrapping_add(
                b.par_iter()
                    .map(|&i| contract_op(&ptxs[i].kappa(), rounds / 8)[0] as u64)
                    .sum::<u64>(),
            );
        }
        let par_s = t_par.elapsed().as_secs_f64();
        let t_seq = Instant::now();
        let mut sink2 = 0u64;
        for tx in &ptxs {
            sink2 = sink2.wrapping_add(contract_op(&tx.kappa(), rounds / 8)[0] as u64);
        }
        let seq_s = t_seq.elapsed().as_secs_f64();
        rec!("B4 kappa_dag {} : seq {:.0}k tx/s, parallel {:.0}k tx/s ({} cores), speedup {:.1}x, batching {:.0}k tx/s [{}{}]",
            label, N_TX as f64 / seq_s / 1e3, N_TX as f64 / par_s / 1e3, rayon::current_num_threads(),
            seq_s / par_s, N_TX as f64 / batch_s / 1e3, sink % 2, sink2 % 2);
    }

    // ---- B5: certify-by-κ vs re-execute (validator verification cost) ----
    let n_ver = 100_000usize;
    let ver_in: Vec<[u8; 32]> = (0..n_ver).map(|i| *blake3::hash(&(i as u64).to_le_bytes()).as_bytes()).collect();
    let ver_out: Vec<[u8; 32]> = ver_in.par_iter().map(|k| contract_op(k, rounds)).collect();
    // trace root κ = blake3(input κ || output κ) — the Certified witness content address
    let traces: Vec<[u8; 32]> = ver_in
        .iter()
        .zip(&ver_out)
        .map(|(i, o)| {
            let mut b = [0u8; 64];
            b[..32].copy_from_slice(i);
            b[32..].copy_from_slice(o);
            *blake3::hash(&b).as_bytes()
        })
        .collect();
    let (t_reexec, _) = time3(|| {
        ver_in.iter().zip(&ver_out).map(|(k, o)| (contract_op(k, rounds) == *o) as u64).sum::<u64>()
    });
    let (t_cert, _) = time3(|| {
        ver_in
            .iter()
            .zip(&ver_out)
            .zip(&traces)
            .map(|((i, o), tr)| {
                let mut b = [0u8; 64];
                b[..32].copy_from_slice(i);
                b[32..].copy_from_slice(o);
                (blake3::hash(&b).as_bytes() == tr) as u64
            })
            .sum::<u64>()
    });
    rec!("B5 verify: re-execute {:.0}k/s vs certify-by-kappa {:.0}k/s -> {:.0}x cheaper per validator",
        n_ver as f64 / t_reexec / 1e3, n_ver as f64 / t_cert / 1e3, t_reexec / t_cert);

    println!("{}", results.join("\n"));
}
