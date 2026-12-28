# Owner-requested maintenance under Track AM

Task AM-MC02 covers repository maintenance. The existing [CI/CD plan](plan.md)
and completed product tracks retain their status. The starting revision is
`e2b983689222d8070517d3a6f14f2880793c26fd`.

## Acceptance

Only the owner can dispatch the caller against the public default branch.
Preview is the default. Review the actual patch and tests before asking for
a write. A separate run can produce a different patch. It must pass its own
checks before the publisher creates a new candidate branch. Review the branch
through the ordinary PR process. This caller cannot create or merge a PR.

The job runs on a standard GitHub Linux CPU. The model runs locally. Keep
private PDFs, document contents and credentials out of assignments. No
runtime dependency, product API or document transaction policy changes.

## What the policy permits

The existing policy checker binds the named caller to its entire UTF-8 text
after line-ending normalization. Its SHA-256 is
`5a31959aa1f7389fda66eb0a5a4b13a15148f5efb52bc1d5f1b84a2a9573a9e9`.
The job and tooling reference the same [shared revision](https://github.com/edithatogo/repository-standards/blob/06cbb4d763719f0ef00ea22b519c9f496482b8de/.github/workflows/local-agent-maintenance.yml).
The shared workflow has SHA-256
`56d390e57305e336f997386aaac55f22144dcdd19c831035ad6cd0c90aa85bdf`.

The shared workflow owns the timeouts. Routing, app verification, branch
publication and PR creation each have a five-minute bound. The agent has a
twenty-minute bound. Only the branch publisher has contents write access.
The caller supplies no app credentials and leaves app verification and PR
creation disabled.

For a pin update, review both references, the shared permissions, timeouts,
runner, dispatch conditions, trusted checks and write defaults. Recompute
the caller digest with `git show :'.github/workflows/local-agent-maintenance.yml' | sha256sum`
after staging the LF version. Update the review and policy in the same change.
To retire this option, revert the caller and its policy entry together.

## Local review

The original policy refused the caller. After the scoped change, the strict
contracts, repository CI/CD, CI policy, architecture, schemas, ADRs, Conductor
lifecycle and workflow lint all passed. The existing PyYAML dependency parses
the workflow contracts. The caller uses a hash-checked Linux wheel.

An isolated test ran the policy checker on 18 inputs. Both LF and CRLF forms
passed. It rejected missing and symlinked callers, a copy under another
non-release name, and 13 edits to the dispatch, owner, visibility, rerun
identity, branch, source pins, PR permission, defaults, command or runner.
The shared source was checked at the pinned revision. Hosted Rust, platform,
release and preview evidence remain separate from these checks.
