# Contributing to Fe Reader

Start with `docs/v9-coding-agent-start-here.md`, `AGENTS.md`,
`conductor/waves.yaml` and `contracts/README.md`.

## Contributor Statement

Fe Reader welcomes contributions that make local PDF workflows safer, more
private, more verifiable and more accessible. Contributions should be grounded
in reproducible evidence rather than broad claims.

By contributing, you agree that:

- You have the right to submit the contribution.
- You will not include private PDFs, credentials, support bundles, private
  paths, document text or proprietary fixtures without permission.
- You will follow `CODE_OF_CONDUCT.md` and report sensitive vulnerabilities
  through `SECURITY.md`.
- You will preserve the core/adapters architecture unless an ADR accepts a
  change.
- You will not bypass the mutation pipeline:
  `OperationIntent -> PatchPlan -> Review/Policy -> Apply -> Verify -> AuditReceipt`.

## Contribution Requirements

Contributions must preserve core boundaries, include tests or evidence, and
update traceability/ADR docs when they change public contracts or architecture.

Every core feature needs at least one of:

- CLI golden test
- schema validation
- fuzz target
- visual regression fixture
- differential test against a reference renderer/tool
- platform contract smoke test
- performance scenario budget

Public API changes to Rust crates, UniFFI, CLI, MCP, plugins, COM,
AppleScript, D-Bus, Android intents, iOS App Intents or package manifests must
include a compatibility note and versioning decision.

## Developer Checks

Run the smallest relevant checks for your change, then the full gate before
release-facing work:

```bash
cargo fmt --all -- --check
cargo test --workspace --all-targets
python3 scripts/validate_schemas.py
python3 scripts/ci_policy_check.py
```

For phase-level work:

```bash
bash scripts/conductor_phase_gate.sh --phase <phase-id> --auto-fix
```

### Owner maintenance on a public branch

For a public software change, the owner can run
[Local agent maintenance](.github/workflows/local-agent-maintenance.yml)
from the default branch. Start with a preview. Give the task a small scope
and an acceptance check. Use synthetic examples. Never paste PDFs, document
contents, private findings or credentials into an assignment.

- For a conflict or failing PR, supply both revisions and the expected
  result. Use `merge-conflict` or `ci-repair`.
- For a quality, safety, privacy or issue fix, use `fix` with a public
  reproduction. Use `docs` for documentation.
- For a ready Conductor task, use `maintenance` with its track ID, permitted
  files and required tests.

Review the patch and CI policy checks. To request a new candidate branch,
turn off `dry_run` and turn on `allow_write_branch`. Review the new result
again before opening a PR. The integrator remains responsible for merges,
issue closure and verified track completion. Follow the [Track AM checks and rollback procedure](conductor/tracks/track-AM-repository-ci-cd/owner-maintenance-20261228.md).

## Certificate of Origin

Fe Reader currently uses a lightweight contributor statement rather than a CLA.
Maintainers may add a Developer Certificate of Origin requirement before
accepting outside production-bound contributions.
