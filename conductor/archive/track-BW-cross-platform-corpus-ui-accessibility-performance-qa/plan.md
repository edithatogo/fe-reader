# Implementation Plan

## Phase BW1: Shared QA Manifest

- [x] Task: Define the shared fixture and scenario manifest for platform parity.
- [x] Task: Add report shape for launch/open/search/accessibility/performance results.
- [x] Task: Add checker for missing required platform reports.
- [x] Task: Run the checker locally.

## Phase BW2: Platform Smoke Coverage

- [x] Task: Add or harden macOS, Windows, Linux, Android, iOS, Web/PWA and browser smoke scripts.
- [x] Task: Keep optional real-device or heavy traces out of required PR gates.
- [x] Task: Add CI jobs with minimal permissions, `timeout-minutes` and concurrency.
- [x] Task: Run safe platform checks locally where supported.

## Phase BW3: Evidence Integration and Closeout

- [x] Task: Update `docs/platform-parity-matrix.json` with QA evidence.
- [x] Task: Run platform matrix, baseline parity and accessibility checks.
- [x] Task: Run `conductor-review`, apply high-confidence fixes and rerun focused validation.
- [x] Task: Commit, add a `refs/notes/conductor` note, push commits and notes, wait for required GitHub Actions, then archive the track.
