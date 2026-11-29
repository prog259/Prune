# Windows installation and release test report

**Report status:** artifact inspection completed; Windows installation/runtime lifecycle not executed in this environment.

## Environment

The work environment is an Ubuntu Linux sandbox without `rustc`, `cargo`, Wine, PowerShell, Windows, or Inno Setup (`iscc`). The original repository was not supplied. This prevents a clean Windows 11 x64 installation test, interactive TUI test, fixture run, offline-firewall test, installer rebuild and uninstaller lifecycle test.

## Supplied artifacts

| File | Format detected | Size | SHA-256 |
|---|---|---:|---|
| `release/windows-x64/app.exe` | PE32+ console, x86-64 | 766,976 bytes | `67e6a69e3e1b4a53ff3c398bbee91c613bca624041ac838e1d984961a932db2c` |
| `release/windows-x64/setup.exe` | PE32 GUI, Intel 80386 | 2,380,209 bytes | `055d42c251edbdd20696190fafa7d35e0a78f2e34da71196788915673e72f` |

`app.exe` is byte-identical to `target/release/prune.exe` in the archive (matching SHA-256). This establishes correspondence between these two supplied files, not reproducible build provenance.

## Test matrix

| Test | Status | Evidence / next step |
|---|---|---|
| Executable file format and x64 console type | Pass (static) | `file` identified `app.exe` as PE32+ console x86-64. |
| Installer file format | Pass (static) | `file` identified a PE32 GUI installer; installer architecture setting and behavior need Windows validation. |
| App launch without arguments | Not run | Launch `app.exe` on clean Windows 11 x64; confirm the TUI opens in Windows Terminal, PowerShell and CMD. |
| Keyboard navigation / resize / mouse | Not run | Exercise documented shortcuts and small/wide terminal sizes. |
| Unit tests | Not run | Rust toolchain unavailable; run `cargo test --locked --target x86_64-pc-windows-msvc`. |
| Harmless end-to-end fixture | Not run | Run `tests/fixtures/run-e2e.ps1` in a disposable Windows user profile. |
| Fresh install / choose path / shortcuts | Not run | Install `setup.exe` offline; confirm chosen path, Start Menu, optional desktop shortcut and Apps entry. |
| AppX / package sources | Not run | Verify on a Windows test image with Store/Scoop/Chocolatey presence/absence as appropriate. |
| Normal and forced uninstall / leftovers | Not run | Use only disposable fixture programs and data. |
| Quarantine / restore / purge | Not run | Verify restored files/registry and permanent-purge behavior using fixture. |
| Installer registration/uninstall | Not run | Verify Windows Settings uninstaller, shortcuts, binaries and retained user data. |
| Offline installation and runtime network monitor | Not run | Disable network and monitor process-owned outbound connections. |
| Clean Windows host without Rust | Not run | Confirm no missing runtime DLLs or developer tools are required. |

## Installer source change

During this audit, `packaging/prune.iss` was corrected to set a per-user default destination under `%LOCALAPPDATA%\Programs\Prune` and show the directory selection page. The bundled `setup.exe` was not rebuilt because Inno Setup is unavailable. Consequently, the supplied installer cannot be assumed to reflect this updated recipe; rebuild it using the instructions in `BUILD.md` before release.

## Release decision

The files are delivered as supplied Windows artifacts, but they are **not verified release builds** under the acceptance criteria in the project brief. Rebuild from source and complete the Windows test matrix before calling the binaries standalone, installer-tested or Windows 11 verified. Do not use the destructive cleanup features on valuable systems until that testing and an independent safety review are complete.
