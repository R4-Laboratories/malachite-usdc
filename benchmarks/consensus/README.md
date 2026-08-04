# Value-propagation benchmark harness

Companion to [issue #1576](https://github.com/circlefin/malachite/issues/1576) and the
[`feat/test-app-payload-streaming`](https://github.com/humuhumu33/malachite/tree/feat/test-app-payload-streaming)
branch. Emulates a 5-region WAN on one Linux host (network namespaces + `tc netem`) and measures
finality / step latency of the test app across value-propagation strategies.

## Requirements

- Linux (or WSL2) with root (network namespaces, tc), `iproute2`
- Node.js >= 18 (driver)
- The test app built from the `feat/test-app-payload-streaming` branch:
  `cargo build --release -p arc-malachitebft-test-app`

## The three arms measured in #1576

At the consensus layer, propagation strategies differ only in bytes per value. With
`stream_payload = true` they are reproduced purely via `max_block_size`:

| Arm | Represents | `[test]` config |
|---|---|---|
| A | Full transactions in-band (status quo) | `max_block_size = "1.0 MiB"` |
| B | 32-byte transaction references (5,243 tx x 200 B block) | `max_block_size = "168 KB"` |
| D | Constant-size ordering commitment | `max_block_size = "136 B"` |

Arms B and D assume transactions are already available at validators via continuous mempool
dissemination (ADR-003, "Consensus by Reference"); reconciliation traffic and cache-miss
fallback are NOT modeled here - that requires the mempool integration and is the stated
limitation in #1576.

## Run

```bash
# 1. one-time: point the driver at your binary
export MALACHITE_BIN=$PWD/code/target/release/malachitebft-test-app

# 2. run a campaign (as root; each cell sets up and tears down its own namespaces)
node geo.mjs cells/sweep1.json results.json 2>progress.log

# 3. teardown safety net if a run is interrupted
./geo-harness.sh teardown
```

`geo-harness.sh setup <n> <rate>` builds: bridge `arcbr0` (10.77.0.0/16), one namespace per
node, per-node htb uplink cap (`<rate>`), per-destination-region netem delay from the one-way
matrix in the script header (regions assigned round-robin: nyc, sfo, fra, sgp, syd). Verify
with `./geo-harness.sh verify <n>` (ping matrix sample).

The driver patches each node's generated `config.toml` (listen addresses onto namespace IPs,
`worker_threads`, `target_time`, `stream_payload = true`), launches nodes inside their
namespaces, waits warmup, snapshots Prometheus metrics, waits the measurement window, snapshots
again, and reports windowed histogram deltas (mean/p50/p99 from bucket interpolation) for
`consensus_time`, `time_per_block`, and `time_per_step{Propose,Prevote,Precommit}`.

## Cells

- `cells/sweep1.json` - finality vs validator count: n in {4,7,10,13,16,20,30} x arms A/B,
  `target_time = "500ms"`, plus unthrottled throughput cells at n = 20 (1 MiB and 4 MiB)
- `cells/onek.json` - arm D (constant-size proposal): n sweep + unthrottled cells

## Raw results

`results/` contains the unmodified output of the runs behind the tables in #1576
(12-vCPU WSL2 host, measured inter-region RTTs 60-210 ms). Cells where host loadavg reached
the vCPU count carry that in `loadavgMid` and were flagged in the issue.

## Caveats

Single-host emulation: shared kernel and CPU, no real WAN weather or cross-traffic. Ratios and
slopes were stable across repeats (< 1-10% at n = 20); absolute numbers should be confirmed on
real multi-region deployments. Keep CPU-heavy work off the host during cells - loadavg is
recorded per cell for exactly this reason.
