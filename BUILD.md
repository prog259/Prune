# Build Prune

This repository builds **Prune**, a native Windows console program. It is not a GUI or web application. The checked-in release binaries were supplied with the project; the instructions below describe how to reproduce them.

## Requirements

- Windows 11 x64.
- Rust 1.75 or later with the `x86_64-pc-windows-msvc` target.
- Visual Studio 2022 Build Tools with the Desktop development with C++ workload and Windows SDK.
- Inno Setup 6 to rebuild `setup.exe`.

The application itself uses only local Windows APIs and local files. Cargo must be able to resolve the locked crates for a build; after build, the application does not need Cargo or internet access.

## Reproducible build

From the project directory in PowerShell:

```powershell
rustup target add x86_64-pc-windows-msvc
cargo test --locked --target x86_64-pc-windows-msvc
cargo build --release --locked --target x86_64-pc-windows-msvc
Copy-Item target\x86_64-pc-windows-msvc\release\prune.exe release\windows-x64\app.exe -Force
```

`Cargo.lock` pins the resolved crate versions. Do not update dependencies as part of a release without reviewing their licences and repeating the offline/network audit.

## Installer build

Install Inno Setup 6, then compile `packaging\prune.iss` from the project directory:

```powershell
iscc packaging\prune.iss
```

The script writes `release\windows-x64\setup.exe` and embeds the application binary, licence and readme. Confirm the installer and `app.exe` hashes and sizes after building; record results in `INSTALLATION_TEST.md`.

## Runtime packaging

`app.exe` is a 64-bit Windows console PE executable. It starts the TUI when no arguments are supplied. There is no browser runtime, separate data service, or required sidecar DLL documented by this project. Do not label an artifact a verified standalone release until it has been launched on a clean Windows 11 x64 machine without Rust or developer tools.

## Tests

The source contains Rust unit tests for safety path checks and TUI rendering. Run them with `cargo test --locked --target x86_64-pc-windows-msvc`. The harmless PowerShell end-to-end fixture can be run on a disposable Windows user account:

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File tests\fixtures\run-e2e.ps1 -Exe .\release\windows-x64\app.exe
```

The fixture creates and removes only test data under the current user's profile and HKCU. Review the script before running it. Do not run against actual applications as a substitute for this fixture.
