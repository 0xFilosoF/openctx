#!/usr/bin/python3
"""Inside the disposable client job, count deliveries without recording evidence or tool input."""

import json
import os
from pathlib import Path
import subprocess
import sys

EXE = "/opt/openctx"


def main():
    if Path(__file__) != Path("/commands/openctx") or not Path("/work/condition").is_file():
        raise SystemExit("Use scripts/client_trial.py")
    args = sys.argv[1:]
    if args[:1] not in (["hook"], ["mcp"], ["pack"]):
        os.execv(EXE, [EXE, *args])
    condition = Path("/work/condition").read_text()
    trace = Path("/tmp") / (condition + ".log")

    def record(event):
        with trace.open("a") as out:
            print(event, file=out)

    if args[0] == "pack":
        record("cli_pack")
        os.execv(EXE, [EXE, *args])
    if args[0] == "hook":
        data = sys.stdin.buffer.read()
        result = subprocess.run([EXE, *args], input=data, capture_output=True, timeout=9)
        reply = json.loads(result.stdout)
        if "openctx evidence delivered" in str(reply):
            record("late_delivery" if Path("src/delivery/probe.rs").exists() else "hook_delivery")
        sys.stdout.buffer.write(result.stdout)
        raise SystemExit(result.returncode)

    with subprocess.Popen([EXE, *args], stdout=subprocess.PIPE) as server:
        for line in server.stdout:
            response = json.loads(line)
            result = response.get("result")
            if isinstance(result, dict):
                if "instructions" in result and condition.endswith("stripped"):
                    del result["instructions"]
                    record("stripped")
                if result.get("structuredContent", {}).get("schema") == "packet.v1":
                    record("pack")
            print(json.dumps(response), flush=True)
        raise SystemExit(server.wait())


if __name__ == "__main__":
    main()
