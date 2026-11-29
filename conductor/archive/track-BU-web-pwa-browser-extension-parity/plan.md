# Implementation Plan

## Phase BU1: Web Local Reader

- [x] Task: Add web-local/PWA scaffold using the existing web postMessage contract.
- [x] Task: Implement user-granted PDF open, inspect, search and validate paths.
- [x] Task: Add plan-only workflow action surfaces.
- [x] Task: Run `python3 scripts/web_postmessage_contract_smoke.py`.

## Phase BU2: Browser Extension Handoff

- [x] Task: Add browser-extension scaffold for embedded PDF/link detection and handoff.
- [x] Task: Support inspect and plan-workflow messages only.
- [x] Task: Ensure no direct local mutation, hidden upload or unapproved persistence.
- [x] Task: Run `python3 scripts/browser_extension_contract_smoke.py`.

## Phase BU3: Web QA and Closeout

- [x] Task: Add Playwright or equivalent smoke for web-local/PWA fixture open and search.
- [x] Task: Update `docs/platform-parity-matrix.json` web and browser evidence.
- [x] Task: Run `conductor-review`, apply high-confidence fixes and rerun focused validation.
- [x] Task: Commit, add a `refs/notes/conductor` note, push commits and notes, wait for required GitHub Actions, then archive the track.
