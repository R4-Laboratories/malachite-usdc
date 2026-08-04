# ONE ADDRESS PER BLOCK — removing Arc's throughput ceilings with UOR κ-addressing

> Design study, 2026-08-04. Grounded in: (a) the measured emulated-geo campaign
> (`ARC-KAPPA-ORDERING-VALIDATION.md` §0.9), (b) the `uor-foundation` 0.5.2 crate API
> (docs.rs/uor-foundation), (c) Arc's published architecture (Malachite + Reth, reference-based
> consensus, 350 ms @ n=20 → 780 ms @ n=100 with 1 MB blocks). Each mechanism below names the
> ceiling it removes, the evidence, and the crate primitive it stands on.

## 0. The organizing principle

Every remaining throughput limit in Arc is a place where the system **moves or recomputes
something that validators could instead address**:

| Ceiling | What still moves/recomputes | Measured/published cost |
|---|---|---|
| C1. Payload in round | block bytes (Arc) or κ-list (our Phase 1) | A-arm 18.3 ms/validator slope; κ-list floor = 32 B/tx |
| C2. Round-trip floor | 3 sequential WAN one-ways per height | ~306 ms residual at n=20 (measured, payload-independent) |
| C3. Execution | every validator re-executes every tx | ~15k TPS sequential-Reth ceiling (Arc-published class) |
| C4. Votes | n signatures per step per height | grows with n; binding at n ≳ 1000 |
| C5. State | full-state sync and storage for every joiner | unbounded growth |

κ-addressing, taken to its fixed point, deletes each: **consensus agrees on one address;
data, ordering, execution, and state are dereferences of it.**

## 1. C1 → ONE-κ proposals: in-round bytes become O(1)

Phase 1 (measured: 5–14× flatter n-slope, 1.7–2× TPS) still streams 32 B per tx in-round —
at 100k tx/blocks that is 3.2 MB and becomes the new payload. Delete it:

- Validators continuously reconcile mempools in the background (range-based set reconciliation
  over κ-labels; the ordered-set root updates **incrementally** as txs arrive — the crate's
  composable `ContentAddress` model, `Triad` composition).
- A canonical, deterministic ordering rule (fee-priority, arrival-window, κ-tiebreak) is part of
  consensus params. Both proposer and validators can compute the same ordered block from the same
  reconciled set.
- The proposal is then **one κ: the ordered-set root**, plus an anchor (height, prev-κ, cutoff
  seed). ~100 bytes per block. Validators do not receive the block — they *derive* it locally
  and compare roots. Mismatch → per-κ diff fetch (symmetric difference only), timeout → today's
  sync path.

Consequence: **in-round bandwidth is constant in both tx count and validator count.** Block size
exits the consensus latency equation entirely (our 4 MiB cell measured the trend: A-arm finality
+555 ms, κ-arm +201 ms; ONE-κ arm → +~0). C1 is gone; the binding constraint moves to background
reconciliation bandwidth — which is off the critical path, batchable, and horizontally scalable.

## 2. C2 → pipelined heights: the RTT floor caps latency, not throughput

Physics keeps per-block finality ≥ ~3 one-way delays (measured floor: ~306 ms at n=20 geo).
It does NOT cap block *rate*: with O(1) proposals, height H+1's propose/prevote can overlap H's
precommit (streamlined/pipelined BFT — chained rounds). Rate rises from 1/(3R) to ~1/R:
at R ≈ 100 ms one-way worst-region, ~10 blocks/s of *finalized* heights, each of unbounded size.
Honest statement: per-tx **latency** keeps the speed-of-light floor (~0.3 s globally); per-system
**throughput** does not.

## 3. C3 → execution as addressing: compute once, anywhere, ever

This is where `uor-foundation` is categorically more than a hash library. Its model:
a computation is a `Term` (initial-algebra AST), its evaluation is `pipeline::run` (catamorphism),
and its result carries a **`Derivation` — a replay-capable, content-addressed trace witness** that
anyone can check via `Derivation::replay()` / `certify_from_trace()` → `Certified<C>`, in
`no_std`, byte-identical on any host. Three stacked mechanisms:

1. **Parallel scheduling by address intersection.** Each tx's read/write set is a κ-set (declared,
   or predicted from its pattern's trace history). Non-intersecting txs commute — execute them in
   parallel; the conflict DAG is computed by address intersection, not by optimistic re-execution
   and rollback. Stablecoin flows are dominantly disjoint account pairs: near-linear core scaling
   on the real workload, worst case degrades to today's sequential order for the contended subset.
2. **Memoized transitions (the Rekursiv result, applied to money).** A transfer's state delta is a
   function of (pattern, inputs). Content-address the *derivation itself*: κ(pattern, input-κs) →
   output-κs + `Certified` trace. Payment traffic is template-heavy — the hot path becomes an
   address lookup, not an EVM run. Locally proven in this workspace: warm content-addressed
   recursion = 0 computed ops (`rekursiv-kappa`, fib(30) warm 0.5 ms); same collapse mechanism,
   different domain.
3. **Certify instead of re-execute.** Today all n validators run every tx (n× redundant work).
   With per-tx `Certified` traces, the executor produces witnesses; validators replay only
   spot-checks and disputes. Execution redundancy drops from n× toward 1× + audit — while
   *strengthening* verifiability (traces are portable proofs, verify-on-receipt).

Ceiling after (1)+(2)+(3): aggregate executor cores × memoization hit-rate — outside the
consensus path, horizontally scalable. Phase-2's header change (stateRoot lags one block) is the
enabler and remains a separate, wire-breaking decision.

## 4. C4 → one κ to vote on, one signature to carry

Votes attest to a single κ already; at PoS scale, BLS-aggregate them (standard, orthogonal).
With ONE-κ proposals + aggregated votes, per-height wire cost is ~constant in both n and TPS:
consensus becomes a fixed-size heartbeat.

## 5. C5 → state is already κ-space

State fragments are content-addressed objects: new validators sync by address with
verify-on-receipt (no trusted snapshots), light clients verify single accounts, storage
deduplicates structurally identical fragments across heights. Joining cost scales with state
*touched*, not chain history.

## 6. What remains — irreducible, and honestly stated

1. **Latency floor:** ~1–3 WAN one-ways per confirmation. Physics. Pipelining hides it from
   throughput, nothing hides it from a single tx's finality clock.
2. **Adversarial contention:** a workload hammering one account serializes at that account
   (Amdahl). The design degrades to today's performance, never below it.
3. **Reconciliation freshness:** ONE-κ proposals require the proposer's cutoff to be derivable by
   ≥ 2/3 of validators. The cutoff rule (arrival-window watermark) is the new consensus-critical
   parameter; mis-tuning costs a diff-fetch round trip, not safety.
4. **Determinism discipline:** the ordering rule and execution traces must be bit-reproducible —
   exactly the property the crate's `no_std`, allocator-free, host-independent design exists to
   pin down.

## 7. Adoption ladder (each step ships alone, each is measured before the next)

| Step | Mechanism | Ceiling removed | Cost | Status |
|---|---|---|---|---|
| 1 | κ-list proposals + background reconciliation | C1 (mostly) | config + mempool protocol | **measured: 5–14× slope, 1.7–2× TPS** |
| 2 | ONE-κ proposals (canonical ordering rule) | C1 (fully) | ordering rule in consensus params | **measured 2026-08-04 (§0.10): 284 ms @ n=20, 3.3 blocks/s O(1)-bytes → ~277k tx/s-equiv consensus-side** |
| 3 | Height pipelining | C2 (throughput) | engine scheduling change | standard technique, needs Malachite work |
| 4 | κ read/write-set parallel execution | C3 (partly) | executor change, no wire change | **measured: 8.0×/12 cores disjoint; ⚠ naive batching fails under zipf contention — needs hot-lane scheduler** |
| 5 | Memoized + certified execution | C3 (fully) | uor-foundation integration in executor | **measured: memo 2–89× by hit-rate; certify-by-κ 130× vs re-execute** |
| 6 | BLS vote aggregation | C4 | standard crypto | orthogonal, defer to n ≳ 1000 |

**One sentence:** make the block a name, not a payload — then make execution a lookup, not a
computation — and Arc's throughput is bounded only by background bandwidth and cores, neither of
which sits in a consensus round.
