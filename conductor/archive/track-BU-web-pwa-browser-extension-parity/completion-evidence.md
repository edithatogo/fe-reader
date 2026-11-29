# Completion Evidence: track-BU-web-pwa-browser-extension-parity

- Completion scope: Added `apps/web-pwa` (user-granted file picker, local search, plan-only postMessage client), `apps/browser-extension` (MV3 minimal `activeTab` PDF handoff), `scripts/web_extension_shell_smoke.py` (Node ESM assertions), and updated `docs/platform-parity-matrix.json`.
- Review evidence: Verified with `scripts/web_extension_shell_smoke.py`, `scripts/web_postmessage_contract_smoke.py`, `scripts/browser_extension_contract_smoke.py`, and `scripts/platform_parity_matrix_check.py`.
- Deferred external gates: Browser extension store submission and full Playwright browser-binary E2E remain external/optional gates (`plan-only` / `documented-limitation` in `docs/platform-parity-matrix.json`; unchecked plan items are not active implementation tasks).
