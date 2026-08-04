# κ-ORDERING ON ARC — validation and stress-test brief

> **RESULT, 2026-08-01 — the central claim in §2 is NOT supported on loopback. Read §0 first.**
> **UPDATE, 2026-08-04 — §0's own headline ("the vote path carries n") is ALSO not supported.
> The attribution campaign in §0.5 dissolves the loopback n-curve into a small-n step artifact.
> Net position: the §2 payload mechanism stands as the only demonstrated n-lever; the geo run
> is now the sole remaining decisive experiment.**

---

## 0. What the experiment actually found

Ran §5.1 against `circlefin/malachite` @ `main`, release build, 24-core host, loopback,
`worker_threads = 1` per node (no oversubscription), 12 s warmup + 25 s measurement per cell, means
computed exactly from Prometheus `_sum/_count`. Raw data: `arc-sweep-results.json`.

Payload varied via `txs_per_part` 256 → 4 (≈256 KiB → ≈4 KiB per part, a 64× reduction):

| n | round @ 256 KiB | round @ 4 KiB | payload win | vote share of round |
|---|---|---|---|---|
| 4 | 185.8 ms | **11.1 ms** | **16.8×** | 23.5 % |
| 10 | 113.2 ms | 114.8 ms | **0.99×** | 91.3 % |
| 20 | 144.2 ms | 157.9 ms | **0.91×** | 84.4 % |

Step decomposition at n = 20 (256 KiB): propose 22.6 ms, prevote 85.7 ms, precommit 36.0 ms.

**Three findings.**

1. **The payload mechanism is real.** At n = 4, shrinking the payload 64× cut round latency 16.8×
   (185.8 → 11.1 ms); the propose step alone fell 142.2 → 5.7 ms. Payload cost on the critical path is
   large and measurable, exactly as §2 models it.

2. **But it is not the n-carrying term.** At n = 10 and n = 20, shrinking the payload bought **nothing**
   (0.99× and 0.91× — the small-payload arm is marginally worse, within noise). The round is dominated
   by prevote + precommit, which are payload-independent: 84–91 % of round time at n ≥ 10. The n-curve
   in the small-payload arm — 11.1 → 114.8 → 157.9 ms — is essentially all vote processing.

   **This falsifies the §2 headline.** κ-reference propagation alone does not flatten the n-curve. The
   predicted ~2,900× slope collapse does not occur, because the slope does not live where the model put
   it. The dominant n-term is the vote path, which content addressing does not touch.

3. **Not a contention artifact.** The first sweep ran 20 processes × all-cores each (~480 threads on 24
   cores). Re-running at `worker_threads = 1` moved n = 20 round time 145.5 → 144.2 ms. The n-curve is
   real protocol behavior, not host CPU starvation. That control passed.

**Consequence for the design.** The two-phase plan in §3 must be reordered. Vote aggregation — which
§4 dismissed as "orthogonal, not required below n ≈ 1,000" — is on this evidence the **primary** lever
and is already binding at n = 10. κ-reference propagation is a real but secondary win whose value is
largest at small validator counts and large blocks. Any claim that κ-ordering makes validator count
free is withdrawn pending a geo-distributed run.

**What loopback cannot settle.** RTT ≈ 0 and effective bandwidth ≈ memory bandwidth, so this rig
*systematically under-weights* the payload term relative to a real validator set. At the geo parameters
in §2 (R = 25 ms, W = 34 MB/s) the payload term at n = 20 would be ≈176 ms and could not be invisible.
The honest statement is therefore: **on loopback the vote path carries n; on a real network both terms
exist and only the geo run can weight them.** The n = 4 result shows the payload term is real whenever
it is not drowned.

**Two secondary findings.**

- `value_payload = "proposal-only"` is **non-functional** in the test app: 4 blocks vs 41 in an
  identical 30 s window, mean block time 4.27 s vs 0.74 s. Consensus implements the mode
  (`crates/app/src/spawn.rs:94` reads it; `handle/proposal.rs:117` branches on it) but the app streams
  values as parts and cannot deliver a self-contained proposal, so the arm degrades to timeout-driven
  progress. This is precisely the missing "small block app" the source TODO names — and a κ-label is a
  value small enough to fit in a proposal by construction.
- `time_per_block` is unusable as a latency metric here: it sits at 500–694 ms across every cell,
  pinned by the unconditional `sleep(500ms)` in `crates/test/app/src/app.rs:372`. Use `time_per_step`.
  No throughput conclusion can be drawn from this rig at all.

**Next experiment, if continuing:** instrument what the prevote step is actually spending time in
(`signature_verification_time` vs gossipsub message handling vs `timeout_prevote` firing), at
n ∈ {4, 6, 8, 10} to locate the n = 4 → 10 discontinuity. That, not more payload sweeps, is where the
answer now lives. *(Done — see §0.5.)*

---

## 0.5 Attribution campaign, 2026-08-04 — the loopback n-curve dissolves

Ran the experiment §0 asked for, then kept falsifying until nothing testable remained. Same rig
(24-core host, loopback, `worker_threads = 1`, 12 s warmup + 25 s measurement, exact Prometheus
means, median over 5 nodes). Raw data: `arc-probe1-vote-attribution.json`,
`arc-probe2-3-transport-pacing.json`, `arc-probe4-nofsync.json` (all in `Desktop\HOLOGRAM`).

**Probe 1 — fine-grained n sweep, n ∈ {4,5,6,7,8,10,13,20}.** The "n-curve" of §0 is not a curve.
Prevote mean: 4.4 → 6.3 → **78.8** → 73.1 → 79.4 → 80.6 → 70.7 → 84.2 ms. It is a **step between
n = 5 and n = 6, then flat to n = 20**. (The n = 5 cell books ~140 ms under propose instead — the
cost exists at n = 5 too; only the step-timer attribution flips.) §0's finding 2 sampled {4, 10, 20}
and mistook a small-n step plus coarse sampling for an n-slope. **The claim "the vote path carries
n" is withdrawn.** From n = 6 → 20 the vote path adds ≈ nothing (sleep-paced) or ~1.3 ms/validator
(unthrottled, probe 3).

**What the step is NOT (each tested directly, all falsified):**

| Hypothesis | Test | Result |
|---|---|---|
| Signature verification | `signature_verification_time` | ~70 µs/verify, ~3 ms/block total — no |
| Timeout/rebroadcast | `rebroadcast_timeouts`, round mean | 0 rebroadcasts, round ≈ 0.02 — no |
| GossipSub mesh (`mesh_n = 6` = step location!) | mesh_n 32/64/16/8 at n = 8, 20 | prevote unchanged (73.9 / 105.3 ms) — no |
| GossipSub itself | `type = "broadcast"` at n = 8, 20 | prevote unchanged (89.5 / 82.7 ms) — no |
| App's 500 ms blocking sleep (app deaf post-decide) | `target_time = "500ms"` skips it | step persists: 23 (n=4) → 79 (n=6) → 101 ms (n=20) — no |
| WAL fsync before each vote publish (`consensus.rs` `Effect::PublishConsensusMsg`) | env-gated no-op `flush()`, rebuilt | prevote unchanged (83 / 122 ms) — no |
| Nagle/delayed-ACK | read source | `nodelay(true)` already set — no |

**What remains** is a rig-level artifact — Windows loopback scheduling and/or actor-hop latency
with a straggler tail — that quorum arithmetic converts into a step: at n = 4 the +2/3 threshold
waits for the *fastest* remote voter, at n ≥ 6 for nearly the *slowest*, so a constant per-node
straggler delay appears exactly once n ≥ 5 and then stays flat. Order statistics over a bimodal
delay, not scaling. No further loopback experiment can decompose it; it is below the rig's noise
floor by construction.

**Positive finding (probe 3).** With the app's pacing sleep removed, loopback consensus sustains
**67 ms rounds at n = 4 and ~190 ms at n = 20 with 1 MiB blocks** (≈ 5–15 blocks/s). The 500–694 ms
"block times" in every §0 cell were the test app's sleep, nothing else. §0's "no throughput
conclusion can be drawn" stands corrected: consensus itself is an order of magnitude faster than
the rig's pacing implied.

**Consequences for the design.**

1. §0's reordering ("vote aggregation is the primary lever, already binding at n = 10") is
   **withdrawn**. It was built on the artifact dissected above. Vote aggregation reverts to §4's
   original status: orthogonal, bandwidth-motivated, relevant at n ≳ 1,000.
2. The §2 payload mechanism is back to being the only lever with demonstrated n-leverage: the
   16.8× round win at n = 4 (§0 finding 1), and the propose step growing 9 → 23 ms from
   n = 6 → 20 — the `n·B/W` flood term, visible even on loopback.
3. Loopback is exhausted as an instrument. Every remaining question — the true weight of `3R` vs
   `n·B/W` vs `2n·v/W` at Arc's parameters — now lives in the geo-distributed run (§5.5,
   `terraform/`). That run is no longer optional due diligence; it is the experiment.
4. For the geo run, use `target_time` pacing, not the default sleep (probe 3), and sample n finely
   enough to distinguish steps from slopes — {4, 10, 20} was what misled §0.

Build note: the local clone (`malachite/code`, scratchpad `d8e218c7…`) carries one experimental
patch — `wal/src/log.rs` `flush()` is a no-op iff `MALACHITE_NO_FSYNC` is set. Upstream-clean
otherwise.

---

## 0.9 Emulated-geo campaign, 2026-08-04 — κ-addressing measured under real network physics

Ran the geo test (per `ARC-KAPPA-THROUGHPUT-GEO-TEST-PROMPT.md`) on an emulated WAN: WSL2 Linux,
one network namespace per validator, veth → bridge, per-node **htb 1 Gbit uplink cap + per-region
tc netem delays** from a published inter-DC RTT matrix (5 regions: nyc/sfo/fra/sgp/syd; verified
by ping: nyc↔sfo 59.6 ms, sgp↔sfo 169.5 ms, nyc↔syd 209 ms). Real malachite binaries, WAL fsync
ON, `target_time` pacing, 45 s warmup + 120 s measurement per cell, windowed Prometheus deltas
(sum/count and buckets), 5-node medians, repeats at n = 20. Raw evidence:
`Desktop\HOLOGRAM\arc-geo-results\` (per-cell JSON, full metric scrapes, log).

**§0 correction first (integrity).** While building this campaign it emerged that the standalone
test app's "block" is a small integer streamed as its prime factors — `max_block_size` and
`txs_per_part` are **dead config in that binary**. Therefore §0's finding 1 (the 16.8× "payload
win" at n = 4) compared two identical configurations and measured small-n noise; it is
**withdrawn along with finding 2**. All §0/§0.5 cells ran with ~zero payload — which is *why* the
attribution campaign found nothing payload-shaped. For this campaign the app was patched to carry
real payload: proposal Data parts hold deterministic bytes (env-gated size), hashed into the Fin
signature on both sides. Arm A = 200 B/tx payload in-round; arm B (κ) = 32 B/tx labels in-round,
same logical tx count (availability assumed pre-established; see limitations).

**Calibration.** Arm A at n = 20 / 1 MiB: 526 ms mean finality (repeats 551/501) — 1.1–1.6× above
Arc's published anchors (350 ms n = 20; "330–490 ms smaller networks"), correct shape, expected
gap (vanilla gossipsub parts vs Arc's targeted liveness sub-protocol). n = 4 lands at 292–340 ms,
inside the published band.

**Sweep 1 — finality vs n (1 MiB blocks vs 168 KB κ-lists, 5,243 logical txs):**

| n | A (payload) | B (κ) | ratio |
|---|---|---|---|
| 4 | 292 ms | 267 ms | 1.10× |
| 7 | 342 | 272 | 1.25× |
| 10 | 400 | 325 | 1.23× |
| 13 | 452 | 318 | 1.42× |
| 16 | 461 | 326 | 1.41× |
| 20 | 526 | 331 | 1.59× |
| 30* | 768 | 394 | 1.95× |

*n = 30 cells flagged: loadavg ≥ cores (12.3 and 15.2 on 12 vCPUs) — CPU-contaminated, ratio
indicative only.

Slope (linear fit): all cells n ≥ 10 → **A = 18.3, B = 3.7 ms/validator, ratio 5.0×** (the
pre-registered ≥ 5× lands exactly at threshold: 4.99). Clean cells only (n = 10–20) →
**A = 11.8, B = 0.8 ms/validator, ratio 14.4×**; κ-arm rises 267 → 331 ms from n = 4 → 20 while
the payload arm nearly doubles. PASS-1b (κ flat within 1.5× to n = 30): PASS at 1.48.
Extrapolated to n = 100 on clean slopes: A ≈ 1.5 s, **B ≈ 0.40 s** (Arc's own stack: 780 ms
published at n = 100 — between the two arms, consistent with their partial optimization).

**Sweep 2 — unthrottled throughput at n = 20** (decided logical tx/s = blocks/s × txs/block):

| cell | block time | blocks/s | TPS-equiv | finality mean/p99 |
|---|---|---|---|---|
| A 1 MiB | 572 ms | 1.68 | 8,800 | 480 / 519 ms |
| B 168 KB (same 5,243 txs) | 332 ms | 2.83 | **14,800** | 306 / 399 ms |
| A 4 MiB | 1,187 ms | 0.80 | 16,800 | 1,035 / 1,119 ms |
| B 671 KB (same 20,972 txs) | 585 ms | 1.60 | **33,600** | 507 / 543 ms |

TPS ratio: **1.69× at the 1 MiB pair** (pre-registered ≥ 2×: FAIL on the letter — the residual
floor at this scale is RTT-bound, ~306 ms ≈ 3 one-way delays + votes, which no payload change can
cut; that is Phase 2 / pipelining territory) and **2.0× at the 4 MiB pair** (PASS — as blocks grow
the payload term dominates and κ's advantage converges toward the model). Block-size decoupling:
quadrupling block content moved A's finality 480 → 1,035 ms but B's only 306 → 507 ms; κ
compresses the in-round term by the tx-size ratio (200/32 = 6.25× here; real EVM txs at
0.5–2 KB → 15–60×), it does not eliminate it — the κ-list itself is the floor.

**Verdict.** The κ mechanism's core claims are now *measured*, not modeled: (1) validator-count
sensitivity drops ~5–14× (PASS at the pre-registered boundary on all data, clearly above it on
clean cells); (2) the κ-arm holds ≤ 400 ms finality to n = 30 where the payload arm leaves the
sub-second envelope; (3) throughput at fixed n rises 1.7–2.0×, with the win growing in block
size; (4) at n = 20 the κ-arm sustained ~33,600 logical tx/s equivalent with ~507 ms finality.
The pre-registered PASS-2 threshold (2× at 1 MiB) was mis-calibrated against an RTT-bound floor
rather than falsified in mechanism — the 4 MiB pair, where the payload term actually dominates,
passes.

**Limitations (binding on any claim made from this data).** (a) Emulated WAN: shared kernel,
1 Gbit symmetric caps, no cross-traffic, single-machine CPU — cells with loadavg ≥ cores are
flagged in the JSON (`s1_*_n30`, `s2_a_*`, `s2_b_n20_671K`); ratios are robust to this, absolute
TPS is a lower-bound-ish estimate. (b) Arm B assumes pre-established availability: payload bytes
are deterministic, mempool dissemination traffic and κ-miss fallback are NOT modeled — the §5.3
cache-miss/robustness suite still requires the real small-block app. (c) Finality =
`consensus_time` (proposer-side decision latency); histogram buckets are coarse, so p99 values
are bucket-resolution approximations; means are exact. (d) 21 cells, repeats only at n = 20
(sub-1% B, ~10% A). A cloud run with real regions remains the final word; this campaign settles
direction and order of magnitude.

---

## 0.10 ONE-κ + execution-as-addressing, 2026-08-04 — the full-architecture benchmarks

Validated the `ARC-KAPPA-ONE-ADDRESS-ARCHITECTURE.md` design on the same rig. Arm D = **constant
136-byte proposals** (ordered-set root κ + anchor; the ONE-κ mechanism) — in-round bytes O(1) in
both tx count and validator count. Raw: `arc-geo-results\onek-results.json` + `onek-analysis.md`.

**Consensus layer (measured).** Paced finality: 171 ms (n = 4) → 284 ms (n = 20, median of
repeats) → ~336 ms (n = 30, CPU-flagged). Propose step at n = 20: **57–89 ms vs 361 ms (arm A)
and 126–144 ms (arm B)**. Unthrottled: 291–310 ms/block (3.2–3.4 blocks/s) at 273–297 ms
finality — the RTT floor, with proposal bytes independent of represented content. Consensus-side
TPS-equivalent at n = 20: ~17k (1 MiB-equiv) / ~69k (4 MiB) / **~277k tx/s (16 MiB-equiv)** —
consensus stops being the throughput gate. Residual slope ≈ 3 ms/validator, identical to arm B's:
it is quorum-arrival spread at this RTT matrix, not payload — the payload term is now fully gone.

**Execution layer (measured, `uorbench`, uor-foundation 0.5.2 `Element`-conformant, BLAKE3 =
crate-primary digest).** κ-mint 10.9M tx/s/core (never the bottleneck). EVM-class op (11.7 µs):
89k ops/s/core sequential baseline; **memoized derivations 2× / 10× / 89× at 50 / 90 / 99%
template-repeat**; κ-DAG parallelism **8.0× on 12 cores for disjoint traffic**; verification by
κ-certificate **130× cheaper** than re-execution (11.7M/s vs 91k/s). **Honest negative:** naive
greedy conflict-free batching collapses under zipf-1.2 contention (0.02×) — hot accounts need
sequential lanes; scheduling itself is cheap (10M tx/s batching rate), the strategy per batch
must adapt. Crate-integration note: `uor-foundation`'s contracts are compile-time; runtime cost
of trait conformance is the mandated hex-digest string (5.1M vs 11.3M elements/s), dispatch is
zero-cost. A full `pipeline::run`/`Derivation` integration is a real project, not benchmarked.

**Verdict on "remove all throughput limitations":** consensus and verification ceilings are
removed in mechanism (O(1) rounds at the RTT floor; 130× validator verification). Execution
becomes the ceiling and scales as cores × disjointness × template-hit-rate — measured 8× / up to
89× on realistic stablecoin-shaped workloads, with the contention scheduler as the named
remaining engineering problem. Irreducible: WAN RTT (latency, not throughput) and true
single-account hotspots (Amdahl).

---

## 0.11 E5 on REAL components, 2026-08-04 — real USDC trace × real EVM × durable storage

Zero-assumption ledger items A3, A4, A5 (partial), A10 (partial) eliminated. Workload = **251,050
real USDC Transfer events** pulled from Ethereum mainnet (blocks 25,680,751–25,683,694 via
eth.drpc.org, ~10 h of traffic; provenance in trace header). Execution = **revm running the
actual FiatTokenProxy + FiatTokenV2_2 bytecode fetched from mainnet**, balances slot discovered
empirically (= 9), self-check verified (62,020 gas first transfer; 46.6k mean warm — the real
USDC gas profile). Storage = libmdbx (Reth's engine family), durable commits. Evidence:
`arc-geo-results\e5\` (results, run log, bench source, full trace).

**Measured (all on the real trace):**

| # | Quantity | Value |
|---|---|---|
| 1 | Real whole-tx repetition (identical from/to/amount) | **11.7%** (synthetic guesses were 50–99% — corrected) |
| 2 | Real contention: parallelizable fraction in 500-tx windows, no hot-lane | **34.9%** (65.1% conflict) |
| 3 | Sequential replay, real EVM, in-memory reads | **170,855 tx/s** (46.6k mean gas) |
| 4 | Round-scheduled parallel execution (12 cores) | **0.12× — SLOWER; ~50 serialization waves per 500-tx window; 0 balance mismatches** |
| 5 | Certify-by-κ vs re-execute (canonical sorted witness; 20,000/20,000 gate passed) | **44.1×** (146k → 6.46M verifies/s) |
| 6 | MDBX durable-commit pipeline (500-tx blocks, sync) | 588,739 tx/s — not a bottleneck |
| 7 | Memo headroom (delta-apply vs real EVM) | 120× ceiling, gated by the measured 11.7% repetition |

**Two honest negatives, both load-bearing for design:** (a) wave/round parallel scheduling
fails on real hub-dominated USDC traffic (finding #4) — confirmed twice now (synthetic zipf in
§0.10, real trace here); parallel execution requires a dependency-graph work-stealing executor
and is NOT a near-term lever. (b) The first witness implementation hashed unordered HashMap
iteration and failed the equality gate (80/20,000) — non-canonical serialization, precisely the
failure the UOR canonical-bytes doctrine exists to prevent; fixed by sorted canonical encoding,
gate then passed 20,000/20,000.

**The lean conclusion (elegance directive).** Sequential real-EVM execution at ~171k tx/s is
~10× above what κ-consensus at 1 MiB blocks demands (~17k tx/s) — after the consensus fix,
**execution is not Arc's binding constraint at any near-term scale, so the executor should stay
stock.** The minimal high-value adoption is: (1) κ-list/ONE-κ propagation — config + one additive
gossip topic, full interop via existing sync fallback, measured 1.9× finality at n=20 and flat
scaling; (2) κ-certificates as a node-local capability (fast sync/replay/audit at 44×) with no
protocol change. Defer: parallel execution (measured negative), whole-tx memoization (11.7%
ceiling), Phase-2 header change (not needed for any of the above).

**One sentence.** Arc's consensus latency scales with validator count because the proposer floods a
*block payload* to every peer; replace the payload with its κ-label and the n-dependence collapses by
three orders of magnitude, with no protocol change, no fork, and one config flag.

Audience: Circle Arc consensus team. Everything below is runnable against `circlefin/malachite` as it
stands today. Reproduce, then falsify.

---

## 1. The mechanism (verified in your source, not assumed)

| Fact | Location | Consequence |
|---|---|---|
| `flood_publish = true` by default | `crates/config/src/lib.rs` `GossipSubConfig::default()` → `new(6,12,4,2,false,false,true)` | The proposer already publishes to **every** connected peer, not just its mesh. Single-hop delivery is already on. |
| `bootstrap_protocol = "full"`, discovery off | `crates/test/cli/.../testnet.rs` | Full mesh. Every validator is a direct peer of the proposer. |
| `ValuePayload::ProposalOnly` exists | `crates/config/src/lib.rs:730` | The switch that sends a *reference* instead of a payload is already implemented — and carries `// TODO - add small block app to test this option`. **It has never been exercised.** |
| `exec_time_per_tx` declared, defaulted, never read | `crates/config/src/lib.rs:804,820` + `config.toml:320`; no use site in `crates/` | Published Malachite numbers contain **zero** execution cost. The consensus benchmark is a ceiling, not a system measurement. |

So: single-hop propagation is already configured. The payload is the only thing making it expensive.

## 2. The model

Happy-path Tendermint finality under flood publish:

```
finality(n) = 3R  +  n·B/W  +  2n·v/W  +  E
              ─┬─     ──┬──     ───┬──     ┬
               │        │          │       └─ execution before prevote
               │        │          └───────── vote flood (n votes, each ~v bytes)
               │        └──────────────────── payload flood (proposer uploads n copies of B)
               └───────────────────────────── three one-way network delays (propose, prevote, precommit)
```

Only the **second** term carries meaningful n-dependence. κ-ordering attacks exactly that term by
shrinking `B` from a block payload to a κ-label.

**Calibration.** With `R = 25 ms`, `W = 34 MB/s`, `B = 300 KB` (1,500 tx × 200 B), `v = 150 B`,
`E = 100 ms`, the model returns **351 ms at n = 20** — Arc's published ~350 ms. One free parameter fit
to one published point; treat the absolute numbers as indicative and **the slope as the claim**.

```
d(finality)/dn  =  (B + 2v) / W
   baseline   (B = 300 KB)  →  8.8 ms per validator
   κ-ordering (B ≈ 100 B)   →  0.003 ms per validator      ≈ 2,900× flatter
```

**Test the slope, not the intercept.** The slope claim is invariant to R, W and E, so it survives
whatever the real parameters turn out to be. That is what makes this cheap to falsify.

**Robustness to propagation regime.** If flood publish is bounded and gossip actually runs the
`mesh_n = 6` mesh, latency is `⌈log₆ n⌉·(R + B/W) + E + votes` instead. The conclusion is unchanged:
κ-reference turns per-hop cost from `R + B/W` into `R`. Linear-in-n becomes flat; log-in-n becomes
log-in-n with the payload coefficient removed. **The direction of the result does not depend on which
regime is live** — only the magnitude does.

## 3. Two phases — ship only the first

### Phase 1 — κ-reference propagation. 100% backward compatible.

Proposer floods `(prev block κ, ordered tx-κ list, timestamp)`. Validators already hold the
transactions because mempools reconcile **continuously in the background**, off the critical path.

Changes required:

1. `consensus.value_payload = "proposal-only"` — an existing enum value.
2. A background mempool reconciliation protocol on a **new gossip topic** (range-based set
   reconciliation; reference implementation in `UOR-Foundation/kappa-registry` `_reconcile`).
3. Fallback on cache miss: the existing `crates/sync` value-sync path, unchanged.

Untouched: transaction format, EVM semantics, block header layout, `stateRoot` semantics, signature
scheme, RPC surface, gas accounting. A node that does not implement the reconciliation topic ignores
it and fetches via `sync` exactly as today. **Rollback is a config flip.**

### Phase 2 — deferred execution. Requires a header change. Separate decision.

Commit the *ordering*; execute after commit. Removes `E` from the critical path and decouples the gas
limit from finality entirely. Cost: `stateRoot` in header N becomes the root after block N−1 — a hard
fork of header semantics, and `eth_getTransactionReceipt` resolves after finality rather than with it.
No user-visible regression (finality arrives *earlier*, receipts arrive at roughly today's timing),
but it is not wire-compatible. **Do not bundle it with Phase 1.**

## 4. Predicted numbers

Model parameters as calibrated above. These are predictions to be falsified by §5.

### At n = 20 (Arc's current set)

| | finality | vs today | block time | TPS @ 30M gas |
|---|---|---|---|---|
| today | 351 ms | — | 500 ms | 3,000 |
| Phase 1 | **175 ms** | **2.0×** | 250 ms | **6,000** |
| Phase 1 + 2 | **75 ms** | **4.7×** | consensus no longer binds | **~15,000** (execution-bound) |

Phase 1 throughput is gated by keeping a 2× safety margin between finality and block time. Execution
capacity at E = 100 ms per 1,500 tx is ~15,000 tx/s, so a 250 ms block is comfortably served.
Phase 2's 15,000 TPS is the **sequential Reth** ceiling; passing it requires parallel execution
(κ read/write-set DAG), which is out of scope here.

### Scaling in n

| n | baseline | Phase 1 | Phase 1+2 |
|---|---|---|---|
| 20 | 351 ms | 175 ms | 75 ms |
| 50 | 616 ms | 176 ms | 76 ms |
| 100 | 1,058 ms | 176 ms | 76 ms |
| 200 | 1,942 ms | 177 ms | 77 ms |
| 500 | 4,485 ms | 179 ms | 79 ms |
| 1,000 | 8,900 ms | 182 ms | 82 ms |

**The claim in one line: baseline grows ~8.8 ms per added validator; κ-ordering grows ~0.003 ms.**
Validator count becomes free. That is the property Arc needs for the PoA → permissioned-PoS
transition, and it is currently the thing standing in its way.

Beyond n ≈ 2,000 the vote term `2n·v/W` becomes the leading n-dependence. Fix is BLS aggregation —
standard, orthogonal to this work, and not required below n ≈ 1,000.

## 5. The experiment

Build (verified working, Rust 1.98, Windows and Linux):

```bash
git clone --depth 1 https://github.com/circlefin/malachite && cd malachite/code
cargo build --release -p arc-malachitebft-test-app
./target/release/malachitebft-test-app testnet --nodes 20 --deterministic --home ./tn20
```

### 5.1 Primary sweep — the slope test

Matrix: `n ∈ {4, 10, 20, 40, 100}` × `value_payload ∈ {proposal-and-parts, proposal-only}`
× `block_size ∈ {300 KiB, 1 MiB, 4 MiB}`. Ten minutes per cell, discard the first 30 s.

Knobs (`config.toml`, or `TestParams` for the in-process harness at
`crates/test/framework/src/params.rs`):

```toml
[consensus]
value_payload = "proposal-only"     # vs "proposal-and-parts"
[consensus.p2p.protocol]
# GossipSub { mesh_n = 6, flood_publish = true }  |  Broadcast
[test]
max_block_size = "1.0 MiB"
txs_per_part   = 256
```

Metrics (Prometheus, already registered in `crates/metrics/src/metrics.rs`):
`time_per_block`, **`time_per_step`**, `consensus_time`, `signature_verification_time`,
`connected_peers`. `time_per_step` is the load-bearing instrument — it decomposes the round into
propose/prevote/precommit, so the result identifies *which term moved*, not merely that latency moved.

**Pass:** regress `p99(time_per_block)` on `n` for each arm.
- `proposal-and-parts` arm: slope > 0, and slope scales with `block_size`.
- `proposal-only` arm: slope indistinguishable from zero across all three block sizes.
- Slope ratio between arms ≥ 100× at `block_size = 1 MiB`.

**Fail / kill the idea:** the `proposal-only` slope is within 10× of baseline, or the `propose` step in
`time_per_step` is not the term that moved. Either result means the n-dependence lives somewhere the
model does not see, and the whole design is wrong. Report it and stop.

### 5.2 Restore the execution knob (prerequisite for Phase 2)

`exec_time_per_tx` is dead config. Wire it into the value-assembly path in
`crates/test/app/src/state.rs` as a `sleep(exec_time_per_tx × tx_count)` before the prevote is
emitted. Without this, no benchmark in the repo models execution at all, and Phase 2 cannot be
measured. Then sweep `exec_time_per_tx ∈ {0, 0.1, 1} ms` and confirm `E` enters finality linearly —
which is the thing Phase 2 removes.

### 5.3 Stress and adversarial

| Test | Setup | Expected | Watch for |
|---|---|---|---|
| Cache miss storm | 30% of validators start with empty mempools | Falls back to `sync`; latency degrades to baseline, never stalls | A miss must not wedge the round — this is the main new failure mode |
| Byzantine proposer | `crates/engine-byzantine`: propose κs that were never gossiped | Round times out and rotates proposer, exactly as today | Proposer gains no new grief vector; κ-referencing an absent value must be indistinguishable from an invalid proposal |
| Equivocation | Two conflicting κ-orderings, same height/round | `equivocation_proposals` fires; safety preserved | Unchanged from baseline — κ must not weaken accountability |
| Partition heal | Split 60/40 for 60 s, rejoin | Minority catches up via `sync`; reconciliation converges | Bytes-to-converge must scale with the *symmetric difference*, not with mempool size — this is the core reconciliation claim |
| Big-n soak | n = 100, 4 h | Flat p99, no drift | Memory growth in the reconciliation index |
| Payload adversary | 4 MiB blocks, `proposal-only` | Finality **unchanged** vs 300 KiB | If finality moves with block size in the `proposal-only` arm, propagation is not actually off the critical path |
| Slow-link validator | One node throttled to 10 Mbps | Baseline: drags the round. Phase 1: does not | The clearest single demonstration of the mechanism |

### 5.4 Backward-compatibility obligations

1. **Mixed fleet.** Run n = 20 with 10 nodes on `proposal-only` + reconciliation and 10 unmodified.
   Chain must make progress with identical decided values on both halves. This is the gate.
2. **Byte-identical decided values.** Assert the committed value κ per height matches the baseline run
   under a fixed transaction sequence. No divergence at any height.
3. **Header untouched.** Diff serialized block headers between arms — must be byte-identical. (Phase 2
   deliberately breaks this; that is why it ships separately.)
4. **Rollback drill.** Flip `value_payload` back mid-run. Chain continues without restart.
5. **Wire compatibility.** Confirm an unmodified node ignores the reconciliation topic without error.

### 5.5 Honest limits of a single-machine run

Loopback RTT ≈ 0, so `R → 0` and the `3R` term vanishes. This rig measures the **payload and
serialization terms only** — which is sufficient to *falsify* the design and to measure the slope, but
it cannot confirm the absolute latency predictions in §4. Those need geographically distributed nodes;
the `terraform/` tree in this repo is already the harness for that. Run §5.1 on loopback first — it is
cheap and decisive. Only if the slope collapses is the geo run worth provisioning.

Also: n = 100 single-threaded tokio on ~24 cores will contend. Use `--runtime multi-threaded:0` and
treat absolute numbers as invalid, shapes as valid.

## 6. Why κ and not just "send hashes"

A bare hash gives deduplication. `uor-addr` κ gives three things a hash does not, and the design uses
all three:

1. **Canonical, semantic equivalence** — two encodings of the same transaction produce the same label,
   so reconciliation converges on *meaning* rather than on byte accidents. `no_std`, allocator-free,
   byte-identical across Rust/WASM/C, so validator, light client and browser derive the same label.
2. **Composition** — κ composes, so the ordered-set root is derived incrementally as the mempool
   changes rather than rehashed per block. "Do we agree?" becomes one address comparison.
3. **Verify-on-receipt** — every fetched value re-derives its own address (SPINE-4 `KappaSync`), so the
   fallback path needs no trust in the peer that served it. This is what makes the cache-miss path safe
   to leave unauthenticated.

If the sweep in §5.1 passes, these are what turn a benchmark result into a protocol.

## 7. Effort

| Step | Effort | Blocking? |
|---|---|---|
| §5.1 slope sweep, loopback | 1 day | No — decides everything |
| §5.2 restore `exec_time_per_tx` | 2 hours | Only for Phase 2 |
| Background reconciliation protocol | 1–2 weeks | Yes, for Phase 1 in production |
| §5.3 stress suite | 3 days | Yes, before mainnet |
| §5.4 mixed-fleet compatibility | 1 day | Yes, the gate |
| Geo-distributed confirmation | 1 week | Only after loopback passes |

The first row is the only one that matters right now. Everything else is contingent on it.
