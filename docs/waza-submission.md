# Windows submission playback

Deck owns the receiver and overlay independently of its main WebView. A preview
ends on window close. A live session remains in the tray until disconnection,
expiry or exit. Pause and mute cancel current playback. Resume never drains a
queue. Closing the Client pipe ends the session. A hidden or stale thread tab
must be rebound. No global keyboard capture, clipboard history or simulated input.

## Native boundary

Only the visible main view can request a session. `waza_connect` takes a
`launch` object with a fixed-disk project `root`, installed Codex `runtime`,
session UUID and pipe UUID. Use the same reviewed project hook as the pinned
Client. A CLI build without prompt-submit support leaves playback unavailable.
Never accept executable overrides from the WebView. `waza_status` with `take`
returns a single-use loopback URL once, to be opened in the selected thread.
Keep it private. Do not write it into a prompt, history record or settings.
The thread panel must be visible and explicitly confirmed. The foreground
window alone cannot determine a session. The adapter closes after 15 minutes.
`waza_disconnect` releases the connection and clears the local catalog.

`waza_cache_session` accepts raw pack bytes and the item UUID in `x-waza-item`.
The native host checks the authorized catalog and SHA-256, with a 96 MiB session
limit. A current catalog and matching item, effect version and digest are still
required at submission. The UI for connecting and downloading packs follows in
WI-277. No pack or user text is shipped with this change.

The Client sends leases and submissions only over an inherited private pipe.
Reject an expired lease (240 ms), a stale submission (2 s), duplicate, reversed
timestamp, unrelated source, session or activation, missing pack and busy
player. The reader never dispatches submitted text to JavaScript. No Hub call
occurs on submit. The overlay receives only media and physical coordinates.
Native checks guard foreground, geometry, identity and click-through. Stop
on loss, close, timeout or error. Dispose audio and frames on completion.

## Verification

Run `cargo test --locked -p wumode-desktop`, repeat with `--features smoke waza`,
and run `cargo test --locked -p wumode-core waza`. Build and test desktop/ui.
Only a debug build with the smoke feature has the isolated session harness.
Its explicit local pack, item and adapter are test inputs. Never publish them.
The harness registers Alt+W temporarily and exits on stop.test or after 870 s.

Windows Codex 26.1218.14179.0, runtime 0.180.0-alpha.5.1, Client #54. Real
authorized item, private test pack, reviewed project hook and a separately bound
thread. Main view absent. User confirmed audible playback twice and silence
once. Each matching message completed one overlay. Title alone did not play.

| Input | First canvas callback received | Audio | Focus and click-through |
| --- | ---: | --- | --- |
| Unmodified body | 816 ms | scheduled | passed |
| One replacement and another line | 530 ms | scheduled | passed |
| Body with another line, muted | 589 ms | none | passed |

Times start at native message creation. The first draw callback and Web Audio
schedule differed by about 0.4 ms for the two audible cases. This measures
software scheduling only. The first attempt lost its lease when Alt+W took
focus and correctly skipped. The three successful tests explicitly rearmed
the tab after copy. With the CLIENT-044 candidate, a separate Alt+W and Escape test restored the lease automatically. Full two-path
validation, including the browser, remains WI-279.
