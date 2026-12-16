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
