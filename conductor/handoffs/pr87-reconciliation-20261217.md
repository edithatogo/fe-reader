# PR 87 reconciliation checkpoint — 17 December 2026

## Scope

Reconciled `sync/all-local-branches-to-main` at
`daaebb8743e532f307b5eb5ac6a82bac99e993c1` with current `main` at
`1e42248e5be13bad98482445d48298a928723c2c`. The merge preserves the unique
Wave 1 rendering, extraction, diagnostics, bounds and cache work. It retains
current dependencies, implemented workspace crates, newer APIs, cancellation
support, and existing track completion evidence. Committed conflict markers
and the malformed workspace dependency merge are removed.

## Review fixes

- Both signature stages now enter the shared facade authorization boundary
  with an expected document hash, plan ID and approval token. They produce
  typed patch plans, durable transaction sidecars, verification results and
  audit receipts. External automation sources remain denied by policy.
- Preparation registers the new signature field in AcroForm, preserves
  existing fields, and appends the revised catalog and cross-reference data.
- Finalization targets the exact current ByteRange and empty reserved slot.
  It verifies every signature's signed-byte hash and preserves earlier CMS
  values, allowing a second incremental signature without requiring earlier
  signatures to cover later revisions.
- Regression cases cover guards before output creation, successful journal
  and receipt identity, failed-stage output preservation, existing AcroForm
  data, repeated signatures, and invalid or previously filled slots.

These checks establish PDF structure and signed-byte integrity. They do not
establish CMS cryptographic validity, signer identity or certificate trust.

## Validation and review evidence

- Rust 1.95.0, locked dependencies, one build job: all 29 `fe_reader_pdf_model`
  library tests, 28 `fe_reader_core` library tests and 6 `fe_reader_facade`
  library tests passed (63 total, none ignored or filtered).
- Workspace metadata, `cargo fmt --all -- --check`, strict schema validation,
  ADR validation, architecture compliance, workflow facade and strict contract
  checks passed.
- A separate source review covered the signature object registration,
  exact-range finalization, preservation checks and shared mutation boundary;
  no blocking finding remained in that scoped review.
- Subsequent locked `cargo check -p fe_reader_cli -p fe_reader_render --tests`
  passed. It exposed a duplicate `pixel_dimensions` method from the reconciled
  render implementations; one shared checked calculation now preserves main's
  rounding and full request validation while enforcing the retained tile bounds.
  The added regression compiles and covers rounding, document/rotation guards
  and the 64 MiB allocation bound.
- Native CLI/render validation was interrupted by resource exhaustion
  (`read-fonts` rustc received SIGKILL). The complete workspace clippy/test and
  supply-chain qualification have not been claimed as passing locally.

## Remaining gates

This is a reviewable PR checkpoint, not track closeout. Keep the active
unchecked plan tasks and hosted/native qualification gates open. Obtain green
required GitHub Actions for the final SHA, including native/platform,
supply-chain and API compatibility validation, before merging or declaring
the track complete. See `docs/api-compatibility-governance.md` for the signing
CLI migration, typed operation additions and preview versioning decision.

## Hosted failure follow-through — 20 December 2026

The retained head `0b52ac2290827aa52440f931e38e5fc4050f4bec` completed its
hosted workspace tests, then failed Clippy's `manual_is_multiple_of` lint in
signature finalization. Use the supported integer method with the same even-slot
requirement; the mutation authorization and signed-byte checks are unchanged.

The security-policy job identified serde_json advisories and yanked serde-family
and pin-project-lite versions. Normal Cargo 1.95.0 resolution updates both active
locks to serde/serde_core/serde_derive 1.0.230, serde_json 1.0.157 and
pin-project-lite 0.2.19. The current registry also reports sha2 0.11.2 yanked, so
both locks select 0.11.3. The standalone fuzz lock is reconciled with the existing
lopdf 0.47.0 manifest and its required dependency closure. No dependency policy
exception or manifest feature is changed; broader dependency PR #89 remains
separate.

The Android job's emulator exited because automatic fallback selected software
CPU emulation, which the installed emulator no longer supports. Enable the
official runner's KVM access setup, check the device permissions, and require
hardware acceleration before running the existing emulator smoke command.
Actual emulator execution remains a hosted gate.

Local formatting passes. A one-job Rust 1.95.0 workspace Clippy attempt with
debug information disabled was terminated by SIGKILL while compiling syn; this
is retained as an interrupted qualification, not a native pass or a diagnosed
resource cause. Fresh final-head Clippy, tests, supply-chain and platform checks
remain required before receiving.

The shared offline-security caller remains unchanged. Its two prior runs were
cancelled after queueing for 24 hours. Current central policy still requires the
configured offline self-hosted runner for ordinary consumers; its public-runner
qualification is explicitly restricted to Aegis Archive. Neither this patch nor
that separate qualification establishes Fe Reader offline-security execution.

After executor recovery, the complete locked fuzz dependency tree resolves
successfully. Both lockfiles retain their recorded SHA-256 identities after
validation. CI policy, Conductor lifecycle and the strict-contract aggregate
pass, and independent review accepts the complete fuzz closure and the other
four changed files. The unchanged supply-chain gate passes: cargo-deny 0.20.2
accepts advisories, bans, licenses and sources; cargo-audit 0.22.2 retains six
allowed warnings (basic-toml, bincode, chrono, paste, proc-macro-error2 and rustix).
The standalone fuzz lock also passes cargo-audit with its existing warning
disposition. Cargo-vet is unavailable, so its advisory dependency-audit coverage
is explicitly unverified. These results do not replace the pending final-source
native, emulator and hosted qualification.
