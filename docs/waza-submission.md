# Windows submission playback

Open Tools → Waza → Autoplay and enable once for this Codex user. Review
the async UserPromptSubmit command in Codex /hooks on first use. Deck never
accepts trust for the user. It merges one rule into the user hooks file and
removes only its own rule on disable. A deleted rule is not recreated by the
background worker. Pausing, muting, disabling and quitting remain independent.

Codex Desktop launches the hook with PowerShell 7. The command uses the
call operator and passes stdin unchanged. It reads only the numeric version
from the per-user MSI registration, opens the bundled CLI under the fixed
Programs directory, and checks its SHA-256 while holding the file open.
Deck-only upgrades with the same Client and pipe keep the command identical.
The corrected command and any later change of Client digest need review in
`/hooks`. The previous quoted command is matched only to migrate an exact
registration. Never copy or edit Codex trust records.

To diagnose playback, distinguish a successful local preview from a real
desktop submission. Verify that Codex lists the user hook as enabled and
trusted. Submit a matching prompt with the desktop in the foreground and
check the Autoplay panel for a received submission. A running receiver by
itself does not confirm that the shell executed the command.

## Native boundary

A verified Windows Client advertising native_turn_v1 is required. Build Deck
with the reviewed independent Client and Skill pins for the matching release.
The visible main window can enable or disable the integration but cannot
supply an executable, project, thread or target. A stable local pipe identifies
the receiver. The installed Codex runtime is located through Windows MSIX.
Every live hook is checked against its own root conversation, native user
item and foreground process. The private channel carries ready, lease and
submit frames. No browser, tab heartbeat, thread ID entry or authorization
timer is required. Receiver exit is recovered while opt-in is still present.
The listener can report ready before Codex has trusted or run the hook.
Windows can verify focus and process lifetime, not a tab change in one HWND.

`waza_cache_session` accepts raw pack bytes and the item UUID in `x-waza-item`.
The native host checks the authorized catalog and SHA-256, with a 96 MiB session
limit. A current catalog and matching item, effect version and digest are still
required at submission. Authorized effects are prepared outside the submit handler. No pack or user text is shipped with this change.

The Client sends leases and submissions only over an inherited private pipe.
Reject an expired lease (240 ms), a stale submission (2 s), duplicate, reversed
timestamp, unrelated source, session or activation, missing pack and busy
player. The reader never dispatches submitted text to JavaScript. No Hub call
occurs on submit. The overlay receives only media and physical coordinates.
Native checks guard foreground, geometry, identity and click-through. Stop
on loss, close, timeout or error. Dispose audio and frames on completion.

## Verification

Run the Waza tests for wumode-desktop and wumode-core and the UI checks below.
The native Rust test advances the clock over 1,030 days and changes threads.
Use only fixture packs and mocked submissions for unattended tests. The
older panel experiment does not constitute a live test of native_turn_v1.

## Library and local preferences

The main page and Alt+W use the same in-memory catalog, workspace-scoped
pin and recent ID lists, native clipboard function and candidate resolver.
A successful copy contains the unchanged body. Search and preview never create
a copy intent. Browser pairing is a separate capability.

With autoplay enabled, Deck preloads bound effects into its 96 MiB cache. Manual downloads remain available. Deck retrieves 256 KiB chunks
over the authorized Client, checks the stable size and SHA-256, decodes the
media locally and rechecks the authorized binding before replacing the cached
entry. A failed transfer cannot install a partial file. Expired authorization,
missing files, changed bindings and workspaces all suppress playback. The
session refreshes outside the submit handler. Cached packs live in memory.
Clear them in the library or quit Deck. Offline persistent bodies are disabled.

The first run is muted. Device settings include volume, size, vertical position,
reduced motion (silent still), edit matching and the Codex desktop switch.
Preferences are saved in waza-local.json and the registration in waza-hook.json. The settings page also offers
shortcut setup and local preview. The headless service accepts waza_preferences
and waza_configure on an authorized live epoch. The latter requires a local
confirmation, including all settings. There is no headless submission, path,
hook installer or window handle input. A complete example for the service is

```json
{"action":"waza_configure","epoch":1,"waza":{"enabled":true,"muted":true,"volume":30,"scale":100,"position":0,"reduced":false,"edits":true,"codex":true}}
```

Set WUMODE_WAZA_TEST=1 and run node desktop/ui/tests/feedback.browser.cjs with
Playwright and CHROMIUM_PATH. This uses synthetic rows and mocked IPC. It
checks Ctrl+K discovery, unavailable authorization and retry, keyboard copy,
pinning, failed media load and layout at 1140×760, 840×570 and 672×456.
