# Feature and equivalence audit

**New product identity:** Prune — independent Rust console application using Ratatui and Crossterm.

## Upstream examined

The referenced upstream repository was inspected as inert reference material at commit `5c42b50b2d15e300e7ffae67fa12c358842b55b2`. Its 129 tracked files were inventoried. The README, Rust crate manifests, core source modules, server modules, and a source-wide search for uninstallation, tracing, startup, update, AI, network and safety features were reviewed. No upstream source or script was executed. The upstream structure includes a Tauri application, Rust core and CLI, Vue/TypeScript interface, plus a Node server. [1] [2] [3]

The upstream README and code describe normal/forced and batch/silent uninstall, local and server-assisted leftover scanning, quarantine/restore, startup management, Explorer context-menu integration, installation tracking using ETW, package updates, Store and several package sources, plus optional AI analysis. The source tree contains corresponding modules for `ops`, `scan`, `startup`, `tasks`, `trace`, `traced`, `updates`, `shell`, `ai`, and server-side rules/update/AI endpoints. [1] [2] [3]

## Comparison

| Upstream capability | Prune status | Notes |
|---|---|---|
| Windows installed-app inventory | Partial | Registry 32/64-bit and user/machine registrations, Store metadata, Scoop and Chocolatey paths. Steam inventory/removal is not implemented. Source coverage requires Windows verification. |
| Normal uninstall | Implemented in source | Runs a registered command; native runtime behavior is untested here. |
| Silent uninstall | Partial | Known MSI/Inno/NSIS switches and quiet-uninstall strings; CLI supports `--silent`. Not all installers can be silenced safely. |
| Forced removal | Implemented in source | Local scan and explicit user selection; scan heuristics are intentionally less capable than upstream traced/remote evidence. |
| Leftover detection | Partial | Install location, local app-data name matches, built-in local rules, registry, shortcut-name and service checks. No remote rules and no ETW trace evidence. |
| Evidence/confidence and safety checks | Implemented with narrower evidence | Candidate evidence and confidence are shown; weak name-only matches cannot be selected. Protected path checks and other-program install checks are present. Does not prove all false positives are prevented. |
| Quarantine and restore | Partial | Local file/folder quarantine and registry export/import journal. Permanent mode is irreversible; service removal is not restorable. This is not full parity with upstream's broader batch/quarantine implementation. |
| Batch uninstall | Implemented in source, limited | Marked app uninstallers run sequentially, followed by a batch leftover review. Not runtime-tested. |
| Installation monitoring (ETW) | **Not implemented** | Upstream implements ETW recording of file/registry/process activity. Prune README explicitly defers this; no ETW provider/session code appears in Prune source. |
| Startup manager | **Not implemented** | Upstream supports Run entries, Startup folders, scheduled tasks and Store startup tasks. No such management screen/API in Prune. |
| Explorer context menu | **Not implemented** | Upstream registers actions for shortcuts/installers. Not present in Prune. |
| Application updates | **Not implemented** | Upstream checks multiple package ecosystems and remote app-update metadata. Prune has no update UI/engine. |
| AI analysis | **Intentionally removed** | Upstream has an AI UI/core and server proxy. No corresponding code or feature in Prune. |
| Remote rule service | **Intentionally removed** | Upstream core has a rules client and a server rules API. Prune contains a small compiled-in local rule set and does not query a service. |
| Automatic update check | **Intentionally removed** | Upstream has updater support; Prune contains no updater implementation. |
| English-only UI | Implemented in source | Visible UI and CLI are English; no language switch is present. |
| Ratatui/Crossterm interactive TUI | Implemented in source | Responsive list/details/actions panes, keyboard and optional mouse support; runtime testing remains outstanding. |

## Safety observations

Upstream documents a safety approach with per-item evidence, protected paths, other-program locations, document warnings and restorable quarantine. Prune retains several of these controls: previews, confidence labels, locked weak matches, path checks, local journals and registry exports. It does not preserve every upstream evidence source, and its name-based detection can miss items or produce ambiguous matches. Uninstallers are third-party programs and can make independent changes. This implementation has not completed Windows safety regression tests; users should review every item and keep backups.

## Conclusion

Prune is a genuine architectural rewrite, not a feature-complete port. The key removal, scanning, review and recovery workflow is represented, but installation tracking, startup management, context-menu actions, update management, Steam support and upstream's richer evidence sources are not equivalent. AI, server-backed rule lookup and automatic updating were deliberately removed for the offline/privacy objective. Do not describe feature parity as complete until omissions are addressed or explicitly accepted.

## References

[1]: https://github.com/Buggo404/RID-Uninstaller/blob/5c42b50b2d15e300e7ffae67fa12c358842b55b2/README.md "RID Uninstaller README at audited commit"
[2]: https://github.com/Buggo404/RID-Uninstaller/tree/5c42b50b2d15e300e7ffae67fa12c358842b55b2/client/crates/rid-core/src "RID core source modules at audited commit"
[3]: https://github.com/Buggo404/RID-Uninstaller/tree/5c42b50b2d15e300e7ffae67fa12c358842b55b2/server/src "RID server source modules at audited commit"
