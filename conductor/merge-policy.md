# Merge Policy

A change may merge only when:

- the active phase gate passes;
- `fe_reader_core` has no forbidden dependencies;
- schemas updated if public JSON changed;
- CLI contract tests updated if output changed;
- high-risk operation tests cover failure and approval paths;
- platform integration changes document permission implications;
- distribution changes update package matrix;
- third-party dependency changes update fork/supply-chain notes;
- the branch is rebased/synced onto current `origin/main`;
- all `jsonschema`-backed schema, contract, and ADR checks run fail-closed (no silent skip when `jsonschema` is absent);
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` passes with zero `unused_dependencies` / `unused_workspace_dependencies` warnings and no empty placeholder crates;
- superseded or duplicate dependency-bot PRs are closed rather than stacked.
