"""Windows only. Pass a local WuMode-Cli checkout containing the tested revision."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess as sp
import sys
import tempfile
import zipfile

deck = Path(__file__).resolve().parents[1]
revision = "b00dac9ec3feeaebf18e6b0e0de0524e609a86a9"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def verify(work):
    archive = work / "cli.zip"
    sp.run(["git", "archive", "--format=zip", "-o", archive, revision],
           cwd=Path(sys.argv[1]).resolve(strict=True), check=True)
    with zipfile.ZipFile(archive) as source:
        source.extractall(work)
    cli = work / "wumode.exe"
    package = work / "cmd/wumode"
    sp.run(["go", "build", "-o", cli, "./cmd/wumode"], cwd=work, check=True)
    shutil.copyfile(deck / "validation/hub_move_windows_test.go",
                    package / "deck_restore_windows_test.go")
    env = dict(os.environ, WUMODE_FIXTURE_CLI=str(cli),
               WUMODE_INDEPENDENT_CLIENT_SHA256=digest(cli),
               WUMODE_EMBEDDED_SKILL_SHA256=digest(package / "SKILL.md"))
    build = sp.check_output(["cargo", "test", "--locked", "-p", "wumode-core", "--lib",
                             "--no-run", "--message-format=json-render-diagnostics"],
                            cwd=deck, env=env)
    binary, = [event["executable"] for event in map(json.loads, build.splitlines())
               if event.get("executable") and event["target"]["name"] == "wumode_core"]
    sp.run(["go", "test", "./cmd/wumode", "-run", "^Test(DeckRestore|HubRelocate)$",
            "-count=1", "-v"], cwd=work, env=dict(env, RUST_TEST=binary), check=True, timeout=100)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as temp:
        verify(Path(temp))
