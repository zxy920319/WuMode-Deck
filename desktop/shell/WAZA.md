# Waza desktop preview

Open **Settings → General → Waza desktop effects**. Select a simulated Hub, Deck or Harness event and play the built-in dragon. To use your own timeline, load a local `.waza` archive exported from the [web editor](../../waza/README.md). Only the mute and enable switches persist. Playback starts muted. Stopping, leaving the panel or closing the main window cancels playback. The operating system or WebView may block sound.

## Coordinate and event contract

- All three test sources originate at the preview button. The renderer sends an origin, random event ID, issue time in Unix milliseconds and optional normalized client point. The source defaults to the center of the initiating window. The host converts the point to signed physical screen pixels. Nothing in an archive supplies window handles or target coordinates.
- To simulate a second session, enable the three-second option and bring the intended application to the foreground. Keep it there until playback starts. The host binds that foreground window to a one-use test token. This does **not** identify a real conversation or connect to a task. A production adapter must establish session ownership separately. It must not infer ownership from focus, a title or a process alone.
- The host validates visibility, handle, process and thread before resolving a token. The destination is the target window center. An absent binding uses a point inside Deck. A changed target while loading aborts playback. With no valid source, skip. The opaque target token is separate from the event ID and origin.
- Fresh events have at most six seconds to start. Drop future, expired, repeated and overlapping events. No backlog, network, model calls, task changes or delivery receipts. The recent-ID cache lasts 30 seconds in the running process.
- The host positions a non-activating transparent window using physical bounds across monitors. Canvas anchors are relative to the overlay origin. Width and height must each fit 16,384 pixels and the total area is capped at 24 million pixels. The overlay receives only local asset bytes and geometry. The pack remains data, using the existing v1 parser, media limits and fixed archive entries. On failure, cancel, expiry or completion, destroy the overlay. A 17-second watchdog bounds playback after window creation.

## Verification

Run the UI build first. On a Windows desktop with a negative-X monitor at a different scale, run `cargo run -p wumode-desktop --features smoke -- --waza-smoke`. This isolated, muted check uses synthetic anchors, compares physical bounds, foreground and click hit tests, then checks an invalid archive and cancellation. Exit 0 indicates success. Exit 11 requires a monitor to the left, 23 requires a different scale. Codes 14–22 indicate window, input or playback failures and 24 indicates a cleanup failure. No clicks are injected.

Manually verify the three-second target with a test window, cancel while playing, minimize the target, toggle mute, then play a replacement archive. Confirm that the tray and main window remain usable. A preview never establishes task delivery.
