# WClang Adoption & Marketing Playbook

Sprint 4 commits WClang to a public adoption track. This document is the
operational checklist for the next three months.

## 1. Documentation first

- [x] [`README.md`](../README.md) — top-level elevator pitch + quick start.
- [x] [`docs/SPECIFICATION.md`](../docs/SPECIFICATION.md) — language spec.
- [x] [`docs/QUICK_REFERENCE.md`](../docs/QUICK_REFERENCE.md) — one-page
      syntax cheatsheet.
- [x] [`docs/STDLIB_REFERENCE.md`](../docs/STDLIB_REFERENCE.md) — standard
      library catalog.
- [x] [`docs/AI_PERF.md`](AI_PERF.md) — baseline table for AI/CV/LLM.
- [x] [`docs/BENCHMARK.md`](BENCHMARK.md) — internal pipeline benchmarks.
- [x] [`docs/PERFORMANCE.md`](../docs/PERFORMANCE.md) — optimisation guide.
- [ ] `docs/ARCHITECTURE_DECISIONS.md` — start populating once we have
      the first three ADRs.

## 2. Public benchmarks

1. Publish the `cargo bench --all-features` HTML report on every release.
2. Hand-run an apples-to-apples comparison with NumPy / PyTorch / Mojo /
   Julia for at least `matmul_1024` and `mnist_inference`. Save raw CSV
   under `bench-results/<date>/` and reference it from `AI_PERF.md`.
3. Once numbers are stable, write a `bench-results/2026-Q3/report.md`
   summarising the headline takeaway.

## 3. Editorial pipeline

| Slot | Cadence | Format |
|------|---------|--------|
| Roadmap update | Monthly | `CHANGELOG.md` + GitHub release notes |
| Benchmark blog post | Quarterly | dev.to / hashnode / medium |
| Deep dive | Every 6 weeks | long-form, technical, ADRs included |
| Office hours | Weekly | Discord stage channel |

Track them in `docs/blog/` and link from the README once the first one
ships.

## 4. Community channels

- GitHub Discussions enabled for "Q&A", "Show and tell", "Ideas".
- Discord server: `WClang` (channels `#general`, `#compiler`, `#ml`, `#cv`).
- Office hours: every Thursday 18:00 UTC, hosted by a maintainer.

> Until the Discord is live, link to the GitHub Discussions tab as the
> default community hub.

## 5. End-to-end demo

A flagship demo closes the Sprint 4 loop:

```
WClang microservice (REST + WS) ─┐
  ├─ calls Python/NumPy via polyglot bridge
  ├─ calls C tensor kernel via FFI
  └─ runs a YOLO inference on a webcam frame

deploy to Cloud Run / Fly.io via `wclang cloud deploy` (planned Sprint 5)
```

The demo source lives under `examples/e2e/` and is exercised in CI on every
PR. Keep it under 300 lines so it remains readable.

## 6. Adoption metrics

- Weekly active contributors (rolling 4-week average).
- Star count, fork count, issue open/close ratio.
- Discord members, Discord weekly active.
- Number of community benchmarks submitted via PR.

Track these monthly in `bench-results/adoption.csv`.