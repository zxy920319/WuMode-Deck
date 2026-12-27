# Pairing a computer

Open Connect Hub in Deck and paste the HTTPS origin. Compare the 12 hexadecimal digits with the owner page before approving. The CLI alternative is `wumode connect https://hub.example.com:9443`. Both use the same protected device profiles. Selecting a project or linking a checkout is separate.

Deck looks for a pinned `cli/wumode.exe` next to WuMode.exe before the user installation. Ship the matching CLI with the build. An unexpected digest blocks execution. For development the CLI build is `go build -trimpath -buildvcs=false -o <package>/cli/wumode.exe ./cmd/wumode` on Windows. The embedded Skill bytes and toolchain must match. For releases use the existing independent Client and Skill build pins.

## Regression checks

* Run the UI test suite in desktop/ui. The device connection test checks stale routes and retry without a second pairing.
* Set PAIR_TEST_CLIENT to the matching executable and PAIR_TEST_ORIGIN to an HTTPS test Hub. Run `cargo test -p wumode-core --lib tools::onboarding::tests -- --include-ignored`. The native preflight stops before browser launch.
* In the Windows CLI checkout run `go test -c -o <absolute-test-path>.exe ./cmd/wumode`. In Hub install the locked browser dependencies. Set PAIR_TEST_BINARY to that test executable and WUMODE_TEST_POSTGRES to a disposable database. Run `go test ./cmd/core -count=1 -run ^TestDeckBrowserPairing$ -v`. The fixture starts a loopback Hub, uses Edge for owner consent, installs a temporary protected profile and checks read-only discovery with a new session. The fixture certificate only applies to the test process and temporary profile.
