# Track D: UI & Native Shell

## Theme

Reader

## Scope

- Tauri v2 shell (macOS, Windows, Linux, Android, iOS)
- Svelte viewer backed by EmbedPDF (`@embedpdf/viewer-svelte`) wired to Rust core
- Annotation and review overlays routed through `OperationIntent` / `PatchPlan`
- Thin native OS wrappers (QuickLook, Explorer preview, D-Bus, Android Intents, iOS App Intents/Files) via `fe_reader_uniffi` / `fe_reader_c_abi`
- Accessible document UX (WCAG 2.2 keyboard & screen-reader parity)

## Contract files

- `contracts/README.md`
- Relevant `contracts/rust/*.rs`
- Relevant platform/application/web/MCP contracts
- Relevant schemas in `schemas/`

## Hard rules

- Map high-risk actions to `FeOperationIntent`.
- Return patch plans for destructive or high-risk mutations.
- Update CLI tests for core operations.
- Run phase gate after every phase.
- Do not introduce ML/RAG dependency unless this is Track M in Wave 6.

## Deliverables

- Compileable crate/module skeletons.
- Unit tests and at least one golden/smoke test.
- Documentation update.
- Contract/schema update where public shape changes.
