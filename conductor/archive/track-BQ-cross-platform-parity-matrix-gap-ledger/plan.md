# Implementation Plan

## Phase BQ1: Matrix Contract

- [x] Task: Review `docs/platform-parity-matrix.json`, `schemas/platform-parity-matrix.schema.json` and `scripts/platform_parity_matrix_check.py`.
- [x] Task: Ensure the matrix covers all target platforms and the required full-workflow capability families.
- [x] Task: Add missing evidence paths or limitations without inflating support claims.
- [x] Task: Run `python3 scripts/platform_parity_matrix_check.py`.

## Phase BQ2: Claim Boundary

- [x] Task: Align matrix statuses with `docs/pdf-baseline-parity-matrix.json`, `docs/platform-integration-plan.md` and `packaging/registry-status.yaml`.
- [x] Task: Ensure external release gates are represented as `external-gate`, not pending implementation.
- [x] Task: Confirm mutating capabilities require the canonical mutation pipeline.
- [x] Task: Run `python3 scripts/pdf_baseline_parity_check.py` and `python3 scripts/platform_parity_matrix_check.py`.

## Phase BQ3: Conductor Closeout

- [x] Task: Run `python3 scripts/validate_schemas.py`.
- [x] Task: Run `python3 scripts/conductor_lifecycle_check.py --require-git-note`.
- [x] Task: Run `conductor-review`, apply high-confidence fixes and rerun focused validation.
- [x] Task: Commit, add a `refs/notes/conductor` note, push commits and notes, wait for required GitHub Actions, then archive the track.
