# Source-pinned conflict observer — AM-MC01

## Scoped maintenance plan

This task adds the already reviewed central repository observer under
[Track AM's CI/CD specification](spec.md). It is a maintenance phase named
`observer-adoption-20261202`, task `AM-MC01`, authorised by the user's
conflict-first repository rollout instruction. The original Track AM completion
record remains historical; this new task does not claim a new track closeout.

Base `1e42248e5be13bad98482445d48298a928723c2c`; actual Git tree
`7ed101a60859a11a12af907757f6d4dd37246649`; default branch `main`.
Fresh default-ref and open-PR head checks matched the retained complete file
ownership inventory. No active PR owns the five paths below. PR87 retains its
shared Conductor/workflow/triage records; PR68/72/76/86/89 retain their current
work. No existing PR or shared track registry is modified.

Owned paths:

- `.github/workflows/merge-conflict-reconcile.yml` (new)
- `scripts/repository_ci_cd_check.py` (narrow immutable-reference correction)
- `scripts/strict_contract_check.py` (ADR-0013 exception only)
- `docs/adr/0013-source-pinned-conflict-observer.json` (new)
- `conductor/tracks/track-AM-repository-ci-cd/merge-conflict-detector-adoption-20261202.md` (new)

## Source and security contract

[ADR-0013](../../../docs/adr/0013-source-pinned-conflict-observer.json)
retains the exact shared workflow at
[repository-standards 815472862ddc38564816363f1d7d98a9a83306dd](https://github.com/edithatogo/repository-standards/blob/815472862ddc38564816363f1d7d98a9a83306dd/.github/workflows/reusable-merge-conflict-reconcile.yml).
Its Git blob is `8f05c4e0f48445c1c45da0027a9f3541a2dd49f2` and SHA256 is
`6d88a693cd681cbe03b426679deb68c1b780948c87e8467931eca636a46c90a4`.
The caller's LF-normalised SHA256 is
`d9b2339cc4e9619f1542b62dae92c6a7e89870399ecba4f3d65b1a19735e8452` (with the
wildcard `workflow_run` trigger removed to prevent cascading runs).

The checker reads at most 16 KiB of the regular ADR file. Only the accepted
named ADR, exact caller digest and exact shared-source identity/content qualify.
The actual 12-minute bound is read from those verified source bytes, not from an
invalid caller-level timeout field. Ordinary target-trigger workflows remain
forbidden. A changed caller pin, source, permissions, secrets, local code,
additional job or loop guard fails closed and needs a fresh source review.

The ordinary action-reference check now accepts a full immutable SHA without
requiring the old bootstrap waiver. This aligns with the existing
`ci_policy_check.py`; unmarked mutable/short/non-hex references remain refused,
and the pre-existing explicit bootstrap exception is unchanged.

The observer uses only read-only contents/PR permissions. It checks out immutable
central source, never Fe Reader/PR code, inherits no secrets and disables
credential persistence. Metadata wakeups and bounded disposable public-object
proposals confer no branch-write, merge, model, PDF-processing or clinical
capability. The daily backstop and event triggers are part of the authorised
observer rollout. Existing release, platform and mutation-contract gates remain.

## Local qualification

- [x] Read the applicable instructions, Track AM specification/plan, all three
  styleguides and the project's review shim.
- [x] Reproduce both policy failures before editing: base checks pass; the
  unmodified canonical caller fails the obsolete bootstrap-marker rule and
  unconditional target-trigger rule.
- [x] The real repository, strict-contract, CI-policy and Conductor-lifecycle
  commands pass after the bounded corrections. Strict-contract checking also
  runs its existing mutation/matrix/frontier/provenance child checks.
- [x] Isolated real-command regressions pass **44 cases**, including **40
  expected refusals** for altered caller/source/authority, missing/malformed/
  oversized/symlink ADRs and an ordinary unapproved target-trigger workflow.
  Four positive cases retain the exact observer, ordinary immutable references
  and the existing explicit bootstrap exception.
- [x] Actionlint 1.7.12 and Zizmor 1.31.1 offline/pedantic pass on the new caller.
- [x] `scripts/adr_validate.py` and `scripts/validate_schemas.py` pass.
- [x] Apply the pinned `conductor-review` procedure to this exact scoped diff;
  no remaining local source finding. Publication/native gates below stay open.
- [~] Prepare the source commit with Conductor trailers and the exact task note.
- [ ] Publish and verify the task commit and `refs/notes/conductor` note.
- [ ] Inspect the required hosted checks on the final source SHA and receive
  through normal protected integration before reporting observer deployment.

Policy/regression checks used CPython 3.15.2 and PyYAML 6.0.3. ADR/schema checks
used CPython 3.12.16 with jsonschema 4.26.0. The local regression log SHA256 is
`4d2ca8bb52af61b1604fa197ddc070c8a351a2a4b1194f08e12e8cdd0bacf694`.
This is focused source qualification, not a Rust/platform build receipt.
Cargo/Rust/platform/release-facing checks and actual final-head GitHub Actions
remain required and unclaimed in this environment. No existing gate was skipped
or weakened to manufacture a pass.

## Conductor review and publication boundary

The review follows the project-pinned Conductor skill at commit
`f06add33b598f4262a190f234828dda551db70d7`,
`skills/conductor-review/SKILL.md`, Git blob
`62f197b0db0eb5742de074e75ac4cd9eb2c37e62`.
Project context, plan fit, security/correctness, style, focused tests and negative
controls were examined. This is an applied review procedure; it does not claim
that an extension was installed on the user's computer.

On 2 December, native Git read back existing remote `refs/notes/conductor` at
`138c31ad2971fb8f58ac945d6d449c6191d61933`. A non-mutating push dry-run to that
same value, using the canonical GitHub URL and `GIT_TERMINAL_PROMPT=0`, exited 128:
`could not read Username for 'https://github.com': terminal prompts disabled`.
No credentials, hooks or remote refs changed. The prepared task note must be
attached to the exact published commit, preserving existing notes, and published
through an authenticated normal Git route before claiming this lifecycle gate
complete. A branch-only connector is not a substitute for a notes ref.

Rollback removes the caller/ADR/scoped record and reverts these two narrow
checker changes. Other workflow, shared governance and application source stays
unchanged. A future pin update must carry a new source-bound review and native
qualification; this exception does not admit arbitrary reusable workflows.
