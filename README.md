# WuMode Deck

Inspect local services, explore disk usage and review delegated work on Windows x64. You can investigate storage without connecting an AI provider.

[Desktop guide](desktop/README.md) · [Local release candidate](desktop/local-release.md) · [Installer rehearsal](desktop/installer/README.md)

**Release status** · A signed per-user candidate is available for local testing. Public distribution is pending.

## What you can check

- **Storage** — Compare directory sizes and filter model weights, incomplete downloads and possible cache files.
- **Service activity** — Review local observations. A listening port alone cannot confirm that a model is loaded or running inference.
- **Optional model review** — Check the displayed scope before sending a question or ticket to a model. A local endpoint may forward requests.

## Build on Windows

Install MSVC, the Windows SDK, WebView2, stable Rust with Cargo, Node.js and npm. Run these commands in PowerShell from the repository root.

```powershell
npm ci --prefix desktop/ui
npm --prefix desktop/ui run build
cargo build --locked -p wumode-file-worker
cargo build --locked -p wumode-desktop
```

Build the worker first. The desktop host embeds its SHA-256 digest, so rebuild the host whenever the worker changes.

## Verify the build

```powershell
npm --prefix desktop/ui test
cargo test --locked --workspace --all-targets -- --test-threads=1
```

Copy tests need scratch space on two volumes. Read the [test setup](desktop/README.md) before running them. The [validation suite](validation/README.md) contains separate architecture experiments.

## License

First-party work in this version is available under the [MIT + No Capture License 1.1](LICENSE) (`LicenseRef-MITNC-1.1`), a source-available license. Third-party materials retain their own licenses. For earlier versions, see the license shipped with that version.
