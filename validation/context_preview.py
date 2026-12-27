"""Exercise the CLI compiler's actual JSON encoding on public synthetic facts."""
import json
from pathlib import Path
import subprocess as sp
import sys
import tempfile
import zipfile

deck = Path(__file__).resolve().parents[1]
cli_revision = "7a784ba6c1b1c303029e85045d429cfda5fb40cb"
fixture = r'''
package main

import (
 "encoding/json"
 "os"
 pack "github.com/zxy920319/WuMode-Cli/internal/core/contextpack"
)

func main(){
 b := pack.Basis{ProjectID:"02020202-0202-0202-0202-020202020202",
   TicketID:"05050505-0505-0505-0505-050505050505",
   SnapshotID:"07070707-0707-0707-0707-070707070707",RowVersion:8,State:"in_progress"}
 source:=pack.SourceRef{Source:"hub",ObjectID:b.TicketID,Version:"8",Locator:"status"}
 block:=pack.Block{ID:"status",Kind:"status",Authority:"verified",Required:true,
    Text:"交接 <private-canary> & sample",Refs:[]pack.SourceRef{source}}
 result,err:=pack.Compile(pack.Input{Basis:b,Blocks:[]pack.Block{block}},
    pack.Options{Mode:"preview",Purpose:"recovery",Format:"json",Budget:32000})
 if err!=nil{panic(err)}
 if err=json.NewEncoder(os.Stdout).Encode(result);err!=nil{panic(err)}
}
'''


def verify(work):
    archive = work / "cli.zip"
    sp.run(["git", "archive", "--format=zip", "-o", archive, cli_revision],
           cwd=Path(sys.argv[1]).resolve(strict=True), check=True)
    with zipfile.ZipFile(archive) as source:
        source.extractall(work)
    (work / "preview.go").write_text(fixture, encoding="utf-8")
    package = sp.check_output(["go", "run", "preview.go"], cwd=work)
    assert b"private-canary" in package
    build = sp.check_output(["cargo", "test", "--locked", "-p", "wumode-core", "--lib",
                             "--no-run", "--message-format=json-render-diagnostics"], cwd=deck)
    binary, = [event["executable"] for event in map(json.loads, build.splitlines())
               if event.get("executable") and event["target"]["name"] == "wumode_core"]
    output = sp.check_output([binary, "--ignored", "cli_preview_contract"], input=package, cwd=deck)
    assert b"1 passed" in output and b"private-canary" not in output
    print(output.decode())


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as temp:
        verify(Path(temp))
