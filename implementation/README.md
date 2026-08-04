# Implementation

## The measurement patch (apply-ready)

`0001-stream-payload.patch` - +87/-5 against circlefin/malachite `main`. Adds an opt-in
`[test] stream_payload` flag (default false, zero behavior change). When enabled, proposal
`Data` parts carry synthetic transaction bytes honoring the existing `max_block_size` and
`txs_per_part` settings, included in the part-signature hash on build and verify paths.

```bash
git clone https://github.com/circlefin/malachite && cd malachite
git am path/to/0001-stream-payload.patch
cd code && cargo build --release -p arc-malachitebft-test-app
```

With this in place, the three propagation strategies from the benchmarks are pure config:

| Strategy | `[test]` config |
|---|---|
| Full transactions in-band (status quo) | `max_block_size = "1.0 MiB"` |
| 32-byte content-addressed references | `max_block_size = "168 KB"` |
| One ordering commitment | `max_block_size = "136 B"` |

## Live upstream engagement

- Issue: [circlefin/malachite#1576](https://github.com/circlefin/malachite/issues/1576)
- Patch branch: [`feat/test-app-payload-streaming`](https://github.com/humuhumu33/malachite/tree/feat/test-app-payload-streaming)
- Harness branch: [`bench/value-propagation-harness`](https://github.com/humuhumu33/malachite/tree/bench/value-propagation-harness)

## The production path (not yet built)

Full reference-based propagation needs one more component: continuous background transaction
dissemination with a fetch-fallback for anything missing (malachite already ships the fallback:
`crates/sync`). The design, the freshness experiment that gates it, and the robustness suite
are specified in [`../docs/TEST-PLAN.md`](../docs/TEST-PLAN.md).
