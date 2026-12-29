# Delegated context modes

Hub negotiates version 1 before Deck advertises per-purpose capabilities.
The old path remains available without an explicit mode.

- Clean review uses the independent brief only. Loopback Ollama uses a
  single stateless request. The pinned Codex text adapter starts in an empty
  working directory with ephemeral mode, host skill discovery skipped,
  user configuration ignored, and memory, plugins, shell and hooks disabled.
  The tool keeps its own authorized login. This is a material review,
  without GUI access or OS isolation.
- Normal rechecks the digest of the Hub-compiled projection. Review uses
  ticket fields only. Development receives the scoped requirements.
- Native review selects fields from a fixed catalog before the second call.
  Native development can request ticket, instruction, specs, ancestors and
  dependencies from the coordinator. It may read approved sources itself.
  The independent readiness check stays with the coordinator. Ticket writes
  and delivery remain its responsibility.

Mode bindings travel with the sealed checkpoint. A changed binding, snapshot,
adapter version or unsupported transfer stops recovery. A successful turn
is reported separately from ticket completion. Local usage and reports
keep their existing storage policies. The Hub receives no raw prompts.

Run `cargo test --locked -p wumode-core --lib context_mode` for routing,
projection and launch policy tests. With an explicitly selected local
Ollama model, set `WUMODE_TEST_MODEL` and run `cargo test --locked -p
wumode-core --lib context_mode_live_ollama -- --ignored --nocapture`.
The fixture uses synthetic tasks. It does not measure GUI performance,
delayed native memory writes, or comparative QA accuracy.
