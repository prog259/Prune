# Licence and attribution audit

## Project licence and upstream attribution

The supplied project retains an MIT `LICENSE` naming Buggo404 and Prune contributors. `Cargo.toml` declares the application as MIT-licensed. `README.md` identifies Prune as derived from RID Uninstaller by Buggo404. Preserve the upstream copyright and full MIT notice in source distributions and substantial copies. This report is not a legal opinion.

## Declared direct dependencies

The manifest declares the following runtime crates (the lockfile pins exact versions):

| Crate | Version in lockfile | Purpose | Licence review status |
|---|---:|---|---|
| `ratatui` | 0.29.0 | Terminal UI rendering | Commonly distributed under MIT; exact package metadata was not available in this environment. Verify crate archive `LICENSE`/`Cargo.toml` before release. |
| `crossterm` | 0.28.1 | Terminal input, output and mouse events | Commonly distributed under MIT; exact package metadata was not available in this environment. Verify crate archive `LICENSE`/`Cargo.toml` before release. |
| `serde` | 1.0.229 | Local configuration/journal serialization | Commonly distributed under MIT OR Apache-2.0; verify package archive and preserve applicable notices. |
| `serde_json` | 1.0.154 | Local JSON serialization | Commonly distributed under MIT OR Apache-2.0; verify package archive and preserve applicable notices. |
| `winreg` | 0.56.0 | Windows registry access | Commonly distributed under MIT; exact package metadata was not available in this environment. Verify crate archive. |
| `windows-sys` | 0.59.0 | Windows API bindings | Commonly distributed under MIT OR Apache-2.0; verify package archive and notices. |

Version references above are from `Cargo.lock`; licence expressions are identified as expected upstream declarations, not certified by an automated metadata scan in this environment.

## Transitive dependencies

`Cargo.lock` contains the resolved dependency package inventory, but it does not include SPDX licence expressions. Cargo, the local crate cache, `cargo-license`, `cargo-deny`, and package archives were unavailable here, so the complete transitive licence obligations were **not independently established**. Do not interpret this file as a completed, machine-verified SBOM or as proof that every transitive dependency is permissively licensed.

## Release action required

On a tool-equipped build machine, from the repository root:

```powershell
cargo tree --locked
cargo install cargo-license
cargo license --avoid-build-deps --json > dependency-licenses.json
```

Review every resolved crate's licence expression and bundled notices; check for incompatible, unknown or source-redistribution obligations. Preserve required notices in a third-party notices file and ship it with source and binaries as appropriate. Record tool versions and the resulting report. Do not make a release licence-compliance claim until this review is complete.

## Scope limitations

This review covers only project files and dependency versions included in the submitted archive. It does not audit the entire original RID Uninstaller repository (not supplied), build tools, installer compiler, operating system components, or licenses of applications invoked on the user's machine.
