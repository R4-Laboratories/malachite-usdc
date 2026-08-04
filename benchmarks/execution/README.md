# Execution benchmarks

## uorbench2 - real components (headline)

Replays **251,050 real USDC transfers** (Ethereum mainnet, blocks 25,680,751-25,683,694;
provenance in the trace header) through **revm executing the actual USDC contract bytecode**
(FiatToken proxy + implementation, fetched from mainnet; balances storage slot discovered
empirically and self-checked). Storage durability measured against libmdbx.

Key results (`results.json`, log in `run.log`):
- Sequential execution: 170,855 tx/s (46.6k mean gas - the real USDC gas profile)
- Verify-by-content-address vs re-execute: 44x (correctness gate 20,000/20,000)
- Durable state-commit pipeline: 588k tx/s - storage is not the bottleneck
- Real traffic structure: 11.7% exact repeats; only ~35% conflict-free per 500-tx window
- Measured negative: scheduled parallel execution is SLOWER (0.12x) on real traffic -
  hub accounts dominate. Recommendation: keep execution sequential.

Run: `gunzip -k trace/usdc-trace-250k.jsonl.gz && cargo run --release -- trace/usdc-trace-250k.jsonl`

## uorbench - mechanism microbenchmarks (synthetic, superseded where they disagree)

Earlier synthetic benchmark of the same mechanisms. Where it disagrees with uorbench2
(parallel speedup, repeat rates), **the real-trace numbers govern** - the synthetic workload
was too optimistic. Kept for transparency.

Both benches implement the content-addressing contracts of the
[`uor-foundation`](https://crates.io/crates/uor-foundation) crate ([UOR Foundation](https://uor.foundation/)):
canonical byte serialization, BLAKE3 primary digest, verify-on-receipt.
