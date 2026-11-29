# Prune

Uninstall cleanly. Leave nothing behind.

Prune is an offline, keyboard-first uninstaller for Windows 11 x64 with a
terminal interface. It finds installed programs, runs their own uninstallers,
then shows exactly what was left behind and removes only what you confirm.

It is an independent terminal application: a native Rust program using
Ratatui and Crossterm, with no browser, web view, account, or AI feature. The
inspected source contains no application network client; see `NETWORK_AUDIT.md`
for the audit scope and runtime-verification limitations.

## What it does

- Reads installed programs from the 64-bit and 32-bit registry, Microsoft
  Store (AppX), Scoop and Chocolatey.
- Search as you type, filter by source, sort by name, size, date or publisher.
- Run the program's own uninstaller, or force-remove a broken installation.
- Use silent switches when the installer type is recognised (MSI, Inno, NSIS).
- Scan for leftover folders, files, shortcuts, registry keys and services.
  Every item carries the evidence that found it and a confidence level.
- Preview before deleting, with `certain`, `likely` and `similar name` marked.
  Name-only matches are never selected automatically and are never deleted.
- Move removed items to quarantine, with a full journal, and restore them later.
- Batch uninstall marked programs.
- Detect orphans: entries whose uninstaller or install folder has disappeared.
- Activity history for every cleanup, with restore and permanent purge.
- Guardrails: drive roots, Windows, Program Files, ProgramData, your profile
  root, personal folders and other programs' install folders are refused.
- Optional mouse support: wheel scrolls, click selects.

## Install

The installer recipe defaults to a per-user directory and allows choosing
another destination, without requiring administrator rights. The `setup.exe`
in this archive was not rebuilt from the revised recipe; rebuild it using
`BUILD.md` before relying on those installer settings. The intended install
location is:

- `%LOCALAPPDATA%\Programs\Prune\app.exe`
- Start Menu shortcut (desktop shortcut is an option)
- An entry in Windows Settings > Apps

The installer recipe contains no download action; the supplied installer was
not run under a network monitor. Uninstall from Windows Settings or from the
Start Menu shortcut's folder.

You can also copy `app.exe` anywhere and run it. There is nothing else to
install.

## Use

Launch `app.exe` with no arguments to open the interface.

| Key | Action |
| --- | --- |
| type | search names and publishers |
| `/` | start a search |
| `↑` `↓`, `j` `k` | move |
| `PgUp` `PgDn`, `Home` `End` | jump |
| `Tab` | switch list / actions pane |
| `Space` | mark for batch work |
| `f`, `t` | cycle filter, cycle sort |
| `Enter`, `u` | uninstall (with confirmation) |
| `F` | forced removal |
| `s` | scan for leftovers |
| `o` | open install folder |
| `d` | remove a stale uninstall entry |
| `b` | uninstall marked programs |
| `q` | quarantine and restore |
| `i` | activity history |
| `Ctrl+P` | command palette |
| `F5` | rescan |
| `?` | help |
| `Ctrl+Q` | quit |

Uninstallers run in the normal console. Prune steps aside while they run and
resumes afterwards.

## Command line

The interface is the normal way to use Prune. A small CLI is available for
scripting:

```
app.exe --list [--json]
app.exe --scan "Some Program"
app.exe --uninstall "Some Program" [--silent] [--yes] [--permanent]
app.exe --clean "Some Program" [--yes] [--permanent]
app.exe --history
app.exe --restore <operation-id>
app.exe --purge <operation-id>
```

`--yes` applies a cleanup that has already been listed. Without it, Prune
prints the exact list and changes nothing.

## Where data lives

- Quarantine: `%LOCALAPPDATA%\Prune\quarantine\<operation-id>\`
- Journals: `%LOCALAPPDATA%\Prune\journal\<operation-id>.json`

Nothing is sent anywhere. Removing the folder removes all Prune state.

## Safety model

1. Nothing is deleted from the main list. Uninstalling always asks first.
2. Leftovers are listed with path, type, size, confidence and evidence.
3. Weak name-similarity matches are shown but cannot be selected.
4. Before each deletion, the path is checked again against protected folders
   and every other program's install location.
5. Files and registry keys are exported/moved to quarantine first; permanent
   deletion is opt-in per operation.
6. Registry keys are exported with `reg.exe export` so they can be restored.
7. User documents inside a folder are counted and shown as a warning.
8. Services are only removed when their executable lives in the program's own
   install folder, and only after being stopped.
9. Junctions and symlinks are skipped, never followed.

## Build

See `BUILD.md` for build and packaging steps. Short version, with a Rust
toolchain and Visual Studio Build Tools installed:

```
cargo build --release
```

The binary is `target\release\prune.exe`; it is shipped as `app.exe`.

## Known omissions

These are deliberate, not accidental. See `FEATURE_AUDIT.md`.

- No update checker, remote rule database, AI, telemetry or crash upload.
- English only.
- No Explorer context menu and no startup manager.
- Store apps are uninstalled through `Remove-AppxPackage`.
- Steam games are left to the Steam client.
- Installation monitoring is not included in 1.0. See `FEATURE_AUDIT.md`.
- Windows 11 runtime, offline network monitoring and installer lifecycle tests
  have not been run for the supplied binaries in this environment. See
  `INSTALLATION_TEST.md` before treating them as a verified release.

## Audit documents

- `FEATURE_AUDIT.md` — feature coverage and parity limitations.
- `NETWORK_AUDIT.md` — static network review and required Windows runtime checks.
- `INSTALLATION_TEST.md` — release artifact and installation test status.
- `LICENSE_AUDIT.md` — dependency licence review status and remaining checks.

## License

MIT. Prune is derived from RID Uninstaller by Buggo404; the original copyright
notice is preserved in `LICENSE`.
