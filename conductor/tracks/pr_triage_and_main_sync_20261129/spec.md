# Track: PR Triage, Main Sync & Dependency Hygiene

## Goal

Reconcile local `main` (`609dc30`) with remote `origin/main` (`dffebe0`, including `#33`, `#40`, `#44`, `#47`, `#50`, `conductor/dependency-rationalisation-20261113.md`, and cross-platform parity tracks `track-BR`–`track-BY`), triage all 23 open GitHub PRs, eliminate duplicate Cargo bot automation (Renovate vs Dependabot), and re-apply only the still-needed local hardening, Wave 1 Reader Core, and ADR-0011 changes cleanly on top of current `origin/main`.

## PR Triage Matrix

- **Human draft security/fuzz PRs (review & land first):**
  - `#53`: fail-closed Cargo supply-chain scans
  - `#51`: real PDF parser fuzzing + regressions
  - `#45`: offline 4-layer CI profile
- **CI/Actions hardening PRs (land before workflow edits):**
  - `#7`: GitHub Actions group bump across 10 workflows
  - `#49`: StepSecurity best practices (`privacy-secrets.yml`, `.pre-commit-config.yaml`)
- **Superseded / unused-dependency Rust bot PRs (close):**
  - `#39`: `lopdf 0.42.0` (superseded by merged `#40`)
  - `#34`: `rmcp 2.1.0` (`CONFLICTING`, superseded by merged `#33`)
  - `#52`, `#46`, `#37`, `#27`, `#24`, `#21`: close once unused Cargo dependencies are pruned
- **Isolated `/docs-site` npm Dependabot PRs (batch-merge or triage independently):**
  - `#43`, `#41`, `#38`, `#31`, `#30`, `#29`, `#26`, `#20`, `#19`, `#8`

## Constraints

- Preserve uncommitted local work on a backup branch (`wip/ponytail-wave1-pre-sync`) before syncing `main`.
- Keep `fe_reader_core` dependency-free.
- Keep all schema, ADR, and supply-chain checks fail-closed.
