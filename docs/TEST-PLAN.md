# PROMPT — Full-rigor validation of the ONE-ADDRESS (κ) architecture for Circle Arc

> You are executing the final validation campaign for the κ-addressing proposal. Two prior
> campaigns exist and their evidence is binding context: the emulated-geo campaign
> (`ARC-KAPPA-ORDERING-VALIDATION.md` §0.9–§0.10, raw data `Desktop\HOLOGRAM\arc-geo-results\`)
> and the design (`ARC-KAPPA-ONE-ADDRESS-ARCHITECTURE.md`). Your mandate: **eliminate every
> assumption those campaigns made, one by one, with a measurement.** Nothing may be asserted that
> is not recorded. Every number you publish must trace to a raw artifact a skeptic can reopen.

## 0. Operating rules (non-negotiable, read twice)

1. **Pre-register before running.** Every pass/fail criterion, exclusion rule, and analysis
   formula in §6 is frozen before the first cell runs. If a criterion later proves mis-calibrated
   (it happened in campaign 1: the 2× TPS bar at an RTT-bound operating point), you report FAIL on
   the letter plus the mechanism analysis — you do not retro-fit the bar.
2. **Record everything.** A cell that crashes, a run you discard, a config you mistyped — all go
   in the log with a reason. Silent discards are falsification.
3. **Flag rules are ex-ante.** A cell is CPU-flagged if any node's 1-min loadavg ≥ 0.8 × vCPUs
   during measurement; clock-flagged if NTP offset > 5 ms on any node; net-flagged if packet loss
   > 0.1% on any measured path outside injected faults. Flagged cells are reported with flags,
   never used for headline claims, and re-run once on remedied conditions.
4. **Every prior assumption gets a test.** The ledger in §1 maps each assumption (A1–A10) to the
   experiment that eliminates it. The campaign is complete when the ledger is empty or each
   remaining item is documented as untestable with a reason.
5. **Negative results get equal prominence.** Campaign 2 found naive parallel batching collapses
   0.02× under contention — that class of finding is a deliverable, not an embarrassment.
6. **No tuning past a kill.** Kill criteria in §6 stop the arm, not trigger a parameter search.

## 1. The zero-assumption ledger — what prior campaigns assumed, and the test that removes it

| # | Assumption made (where) | Eliminating experiment |
|---|---|---|
| A1 | Pre-established availability: arms B/D generated payload deterministically; mempool traffic + κ-miss never modeled (§0.9b, §0.10) | Build the REAL reconciliation mempool (§2.1); measure derivable-fraction, κ-miss rate, and finality under live injection (E2, E4) |
| A2 | Emulated WAN: netns/netem, shared kernel, no cross-traffic (§0.9) | Real cloud, ≥ 5 regions / 3 continents, one VM per validator (§3); publish measured RTT/bandwidth matrices before AND after each sweep |
| A3 | Execution = synthetic 11.7 µs blake3 op (uorbench B3) | Real Reth (or revm) executing real transaction bytecode (E5); report µs/tx distribution, not one constant |
| A4 | Template-repeat fractions {50/90/99%} chosen, not observed | Replay a REAL USDC transfer trace (Ethereum mainnet USDC contract, ≥ 10M txs via public dataset) through the memo layer; report the MEASURED hit-rate and speedup at that hit-rate (E5) |
| A5 | State in memory (326M tx/s "upper bound") | Same executor over Reth's MDBX-backed state at realistic state size (≥ 50M accounts synthetic + trace-derived); report with fsync on (E5) |
| A6 | Finality = proposer-side `consensus_time`, coarse buckets | Client-observed latency: load generator timestamps submit→finalized per tx (chrony-disciplined, offsets logged); plus per-height event timeline from structured logs (§4) |
| A7 | n = 30 saturated the 12-vCPU host | One VM per validator, sized so loadavg flag never trips at target n (§3); sweep to n = 100 |
| A8 | No adversarial/robustness testing | Full suite E6: cache-miss storm, slow link, partition heal, Byzantine proposer (never-gossiped κs), equivocation, mixed fleet, mid-run rollback |
| A9 | ONE-κ ordering cutoff derivability asserted | Measure derivable-fraction vs cutoff window under live load and region skew (E4) — THE go/no-go number for ONE-κ |
| A10 | uor-foundation used only at `Element` conformance level | Integrate the crate's trace path in the executor bench: per-tx trace → content-addressed witness → `certify`-style verification; report overhead vs campaign-2's hand-rolled equivalent (E5c) |

## 2. Systems to build (all code committed, SHAs recorded)

### 2.1 The real small-block app (removes A1, A9)
Extend `circlefin/malachite` `crates/test/app` (payload-patch lineage from campaign 1 is in WSL
`~/arc/malachite`; start clean from upstream + cherry-pick the payload patch):
- **Mempool**: wire `crates/test/mempool` (gossipsub `/mempool` topic). Load generator submits
  txs to random nodes at a controlled aggregate rate; txs gossip immediately, off-round.
- **κ-labels**: BLAKE3-32 over canonical LE bytes (`uor-foundation` `Element` contract, as in
  `arc-geo-results/uorbench/src/main.rs`). Maintain κ-keyed mempool + incremental ordered-set root.
- **Arm B (κ-list)**: `GetValue()` = ordered κ-list part(s). Receiver materializes from mempool;
  missing κ → fetch via `crates/sync`; count `kappa_miss_total`, `sync_fallback_total`.
- **Arm D (ONE-κ)**: `GetValue()` = (set-root κ, prev-κ, cutoff watermark, seed) — ≤ 200 B.
  Receiver derives the ordered block from its own mempool using the canonical ordering rule
  (fee-priority → arrival-watermark → κ-tiebreak), compares roots. Mismatch → κ-diff request
  (symmetric difference protocol; log bytes), then timeout → sync. Count `root_match_total`,
  `root_diff_total`, `diff_bytes_total`.
- **Arm A (baseline)**: unmodified parts streaming with real payload bytes (campaign-1 patch).
- Metrics: everything campaign 1 exposed PLUS per-topic libp2p bandwidth counters, mempool size,
  reconciliation lag (p50/p99 age of tx at proposal time), and the counters above.

### 2.2 Executor bench v2 (removes A3, A4, A5, A10)
- revm/Reth in-process harness; state = MDBX, populated with ≥ 50M accounts.
- Workloads: (w1) real USDC transfer trace (public dataset; document source + extraction script);
  (w2) uniform synthetic transfers; (w3) zipf(1.2) contended synthetic.
- Layers, each measured separately then composed: sequential baseline; κ-memo layer (key =
  κ(code-path pattern ‖ input state κs), measured hit-rate on w1); κ-DAG parallel with the
  **hot-lane scheduler** (hot accounts → sequential lanes, remainder → parallel; this is the
  fix for campaign 2's negative result — its success criterion is ≥ 4× on w3, where naive
  batching gave 0.02×); certify-vs-re-execute via uor-foundation trace path (A10).

### 2.3 Harness (removes A6, A7)
- Terraform for ≥ 5 regions (the repo's `terraform/main.tf` is a single-region stub — replace).
  Validators: ≥ 8 dedicated vCPU, 16 GB, NVMe, one per VM. Load generators: separate VMs, 2 per
  region. Chrony on all nodes against region-local NTP; log max |offset| per cell.
- Pre/post each sweep: full pairwise RTT (100 pings) + iperf3 (10 s) matrices → JSON artifacts.
- Per cell record (JSON schema, one file per cell): config hash, binary SHA, cell params, UTC
  start/stop, per-node loadavg samples (10 s cadence), NTP offsets, flags, all Prometheus scrapes
  (t0/t1 raw), client-side per-tx latency histogram, per-topic bytes, counter snapshots, verdicts.

## 3. Testbed parameters

Regions: nyc, sfo, fra, sgp, syd (or provider equivalents; record actual). n ∈ {4, 7, 10, 13, 16,
20, 30, 50, 75, 100} — fine sampling is mandatory (campaign 0's coarse {4,10,20} produced a false
conclusion; this is why). Warmup ≥ 60 s discard; measurement ≥ 300 s; ≥ 3 repeats for every
headline cell (n ∈ {20, 50, 100} all arms); report median and min–max. Budget note: n = 100 ≈
$15–25/hr across providers — plan sweep order so big-n cells run once conditions are proven clean.

## 4. Experiment matrix

- **E1 Calibration.** Arm A, 1 MiB blocks, n ∈ {10, 20}: must land within 1.5× of Arc's published
  anchors (350 ms @ n=20; 780 ms @ n=100 when you get there) — else reconcile the rig first.
- **E2 Live-load finality vs n.** All three arms × n sweep × 1 MiB-equivalent content at 80% of
  arm-A's sustainable injection rate. THE headline table. Includes A1 elimination: κ-miss and
  reconciliation-lag are now real and recorded.
- **E3 Throughput frontier.** Injection ramp until p99 client-latency SLO (1 s) breaks; record
  sustained decided-tx/s at SLO per arm per n ∈ {20, 50, 100}; block content 1/4/16 MiB-equiv.
- **E4 ONE-κ freshness (A9 — go/no-go).** Arm D derivable-fraction (`root_match/(match+diff)`)
  vs cutoff window {250, 500, 1000, 2000 ms} × injection rate × region skew. PASS: a window
  exists with match ≥ 99% and finality within 10% of E2's arm-D. FAIL: no window → ONE-κ demoted
  to κ-list (arm B), which then carries the recommendation.
- **E5 Execution (A3–A5, A10).** As §2.2. Headline: real-trace memo hit-rate + composed
  executor tx/s (sequential vs full stack) on MDBX state, and the uor-foundation trace-path
  overhead number.
- **E6 Robustness.** 30% cold-mempool storm (expect: degrade toward arm A, never stall); one
  validator throttled 10 Mbps (expect: drags A, not B/D); 60/40 partition 60 s + heal; Byzantine
  proposer with never-gossiped κs (expect: indistinguishable from invalid proposal, no new grief);
  equivocation (accountability unchanged); mixed fleet 10 modified + 10 stock (identical decided
  values, byte-identical headers — THE compatibility gate); `value_payload` rollback mid-run.
- **E7 Soak.** n = 50, arm D, 4 h at 50% SLO rate: flat p99 drift < 10%, no memory growth in
  reconciliation index > 10%/h after first hour.

## 5. Recording discipline (what "detailed benchmarks" means)

Per cell: the §2.3 JSON artifact. Per sweep: a table (n × arm → mean/p50/p99/min–max across
repeats) generated by committed analysis code — no hand-transcribed numbers. Global: RTT/iperf
matrices, cost ledger, full run log including discarded cells, and a `LIMITATIONS.md` enumerating
every residual assumption with severity. Publish per-tx client latency CDFs for headline cells,
not just summary stats. All artifacts under one directory with a manifest; nothing summarized
without its raw file present.

## 6. Pre-registered criteria (frozen now)

- **P1 slope:** E2 linear-fit finality-vs-n (n ≥ 10, unflagged cells): arm A / arm D ratio ≥ 5×,
  and arm D n=100 ≤ 1.5 × arm D n=20.
- **P2 throughput:** E3 at n = 20: arm D sustained-at-SLO ≥ 1.5× arm A at 1 MiB-equiv (campaign 1
  measured 1.69× under the RTT-bound floor — the bar is set below it deliberately); ≥ 2× at
  4 MiB-equiv; at n = 100: ≥ 3× at any content size.
- **P3 freshness:** E4 as stated (≥ 99% derivable at some window ≤ 2 s).
- **P4 execution:** E5 composed stack ≥ 5× sequential Reth on the real trace (w1); hot-lane
  scheduler ≥ 4× on w3 (the campaign-2 failure case); certify path ≥ 50× vs re-execute on MDBX.
- **P5 compatibility:** E6 mixed fleet + rollback pass with zero decided-value divergence.
- **KILL:** arm D slope within 2× of arm A on clean cells; or E4 total fail; or any safety
  violation (divergent decided values) anywhere — full stop, report, no tuning.

## 7. Deliverables

1. `arc-cloud-results/` — manifest + every §5 artifact.
2. `ARC-KAPPA-ORDERING-VALIDATION.md` §0.11 — the cloud campaign, criteria verdicts, ledger
   closure table (A1–A10 → eliminated/residual), limitations.
3. One-page brief for the Arc consensus team: measured finality-vs-n and TPS-at-SLO against their
   published anchors, the E4 freshness number, integration cost revised from what §2.1 actually
   took to build, and the explicit list of what remains between this evidence and a mainnet pilot.

**Discipline inherited from campaigns 0–2, binding:** fine n-sampling (a coarse sweep produced a
false headline once); serialize CPU-heavy work away from latency cells (a concurrent build
contaminated a cell once); verify the instrument before trusting it (dead config invalidated a
16.8× claim once); attribute surprises by falsification before believing them; report the letter
of pre-registered criteria even when the mechanism analysis says the bar was mis-set.
