# Conductor Workflow

1. Before starting any track or phase, run `git fetch origin`, verify local `main` is synced with `origin/main`, and triage open PRs that touch the same subsystem so work is never built on a stale base.
2. Maintain context in `conductor/*.md`.
3. Use `conductor/waves.yaml` to identify the active wave.
4. Use `conductor/tracks/<track>/spec.md` and `plan.md` to implement track work.
5. After each phase, run `scripts/conductor_phase_gate.sh --phase <phase-id> --auto-fix`.
6. If the phase gate fails architecture, security, redaction, platform permission, or distribution signing checks, stop and create a fix plan.
7. Do not auto-proceed through high-risk failures.
8. Maintain a single dependency update bot (either Renovate or Dependabot, never both) per package ecosystem (Cargo, npm, GitHub Actions) to prevent duplicate conflicting PRs.
