# Network isolation audit

**Scope:** supplied Prune source, Cargo manifest/lockfile, release artifacts, installer recipe, and the referenced RID Uninstaller upstream at commit `5c42b50b2d15e300e7ffae67fa12c358842b55b2`. Upstream files were inspected as untrusted reference text; no upstream code or script was run.

## Upstream network features found

The original application has network-dependent features. Its public README describes remote leftover-rule lookup, update checking, and user-triggered AI requests through its service. Its Rust core declares `ureq` and contains update/rule/AI client modules; the repository also includes a server with AI, rules and update endpoints. [1] [2] [3] Prune's source removes those client integrations and the server is absent from the delivered project.

## Prune static inspection

- The Rust source and project manifest contain no HTTP/HTTPS client integration, WebSocket client, remote rule lookup, update checker, telemetry SDK, crash uploader, AI client or configured endpoint in the inspected files.
- The dependency lockfile contains the declared TUI, serialization and Windows integration stack. No `reqwest`, `ureq`, `hyper`, TLS/HTTP client or WebSocket crate appears in the inspected lockfile package inventory.
- `src/rules.rs` describes local compiled-in rules. `Cargo.toml` does not declare network clients.
- No original RID server component is present in the supplied project tree.
- The installer recipe copies local project files only and contains no download action. The supplied `setup.exe` was not rebuilt from the revised recipe and was not run.
- Static keyword searches were made in Prune's source, manifest, readme, packaging and test paths for URL/network, AI and telemetry terms. This is a source check, not proof of zero communication.

## Verification results

| Check | Result |
|---|---|
| Prune source/manifest keyword inspection | Performed; no application HTTP client or configured remote endpoint identified. |
| Prune lockfile dependency inventory | Performed; no HTTP/WebSocket/TLS client package identified in the resolved package list inspected. |
| `cargo tree` | **Not run**: Cargo is not installed in the current sandbox. |
| Binary static inspection / import table audit | **Not run**: PE format and SHA-256 were recorded, but no Windows binary-analysis utility was available. |
| Runtime connection monitoring | **Not run**: no Windows runtime, Process Monitor, Resource Monitor, firewall or packet capture is available here. |
| Offline VM / firewall outbound-block test | **Not run**: requires a Windows test host/VM. |
| Installer offline run / download monitoring | **Not run**: no Windows or Inno Setup runtime available. |

## Supplied artifacts inspected

- `release/windows-x64/app.exe`: PE32+ console executable, x86-64; 766,976 bytes; SHA-256 `67e6a69e3e1b4a53ff3c398bbee91c613bca624041ac838e1d984961a932db2c`.
- `release/windows-x64/setup.exe`: PE32 GUI installer executable, Intel 80386; 2,380,209 bytes; SHA-256 `055d42c251edbdd20696190fafa7d35e0a78f2e34da71196760788915673e72f`.

These are supplied artifacts. Their format and hash do not establish provenance or runtime behavior. `app.exe` exactly matches the bundled `target/release/prune.exe` by SHA-256. The installer was not rebuilt after the installer source recipe was adjusted in this audit.

## Conclusion and limitation

Static review found no application network implementation in Prune's inspected source or locked package inventory. This supports the intended offline design, but does **not** establish that the supplied binaries initiate zero external connections. Do not claim independent runtime isolation or packet-level proof until the Windows checks below pass. Windows, PowerShell, package managers and external uninstallers can perform their own network activity; that behavior must be distinguished from Prune itself.

## Required Windows release checks

1. Build from the reviewed source with `cargo build --release --locked` and record the toolchain and hashes.
2. Inspect the app's PE imports and complete dependency tree; manually review networking-capable transitive dependencies.
3. Run the app as an unprivileged test user while monitoring process-owned connections, including startup, discovery, scans, navigation and the local cleanup fixture.
4. Repeat with outbound traffic blocked and internet disconnected; essential local features should still work.
5. Run `setup.exe` under the same monitoring and verify it makes no external connection and downloads no payload.
6. Save logs, OS/build details, test dates and hashes in a release record.

## References

[1]: https://github.com/Buggo404/RID-Uninstaller/blob/5c42b50b2d15e300e7ffae67fa12c358842b55b2/README.md "RID Uninstaller privacy and feature documentation at audited commit"
[2]: https://github.com/Buggo404/RID-Uninstaller/blob/5c42b50b2d15e300e7ffae67fa12c358842b55b2/client/crates/rid-core/Cargo.toml "RID core dependency manifest at audited commit"
[3]: https://github.com/Buggo404/RID-Uninstaller/tree/5c42b50b2d15e300e7ffae67fa12c358842b55b2/server/src "RID server modules at audited commit"
