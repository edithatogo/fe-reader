# Plan: PR Triage, Main Sync & Dependency Hygiene

## Phase 1 — Park local work & inspect remote drift

- [ ] Park current uncommitted local work onto a backup branch (`wip/ponytail-wave1-pre-sync`).
- [ ] Fetch `origin/main` (`dffebe0`) and diff remote `conductor/dependency-rationalisation-20261113.md`, `track-BR..BY`, and `#47`/`#50` against local changes.

## Phase 2 — Triage and settle the 23 open GitHub PRs

- [ ] Review, undraft if ready, and merge security/fuzz PRs `#53`, `#51`, and `#45`.
- [ ] Review and merge CI hardening PRs `#7` and `#49`.
- [ ] Close superseded/duplicate Rust bot PRs `#34`, `#39`, and unused-dependency PRs `#52`, `#46`, `#37`, `#27`, `#24`, `#21`.
- [ ] Batch-merge or triage the 10 isolated `/docs-site` Dependabot PRs (`#43`, `#41`, `#38`, `#31`, `#30`, `#29`, `#26`, `#20`, `#19`, `#8`).
- [ ] Consolidate Cargo dependency automation to a single bot (disable duplicate Cargo updates in either `.github/dependabot.yml` or `renovate.json`).

## Phase 3 — Rebase & verify local Wave 1 and architecture work onto synced `origin/main`

- [ ] Fast-forward local `main` to updated `origin/main` and create a clean PR branch.
- [ ] Re-apply non-overlapping local changes (fail-closed `jsonschema`/ADR checks, `conductor_phase_gate.sh` `uv` fallback, `hayro` + `HayroRenderBackend`, text/search/lab CLI, UniFFI `document_byte_len`, render bounds, ADR-0011, and unused-dep/stub pruning) reconciled with remote `lopdf 0.42.0` and `track-BR..BY`.
- [ ] Run `bash scripts/conductor_phase_gate.sh --phase pr-triage-and-main-sync` and confirm zero warnings and all gates pass.
