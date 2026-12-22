"""Reproduce the Linux benchmark in a four-core, 8 GiB address-space envelope."""

import json
import os
from pathlib import Path
import platform
import subprocess
import tempfile

build = subprocess.run(
    ["cargo", "bench", "--locked", "--bench", "retrieval", "--no-run",
     "--message-format=json"], capture_output=True, text=True, check=True
)
artifacts = (json.loads(row) for row in build.stdout.splitlines())
binary = next(msg["executable"] for msg in artifacts if msg.get("executable")
              and msg["target"]["name"] == "retrieval")
cpus = sorted(os.sched_getaffinity(0))[:4]
if len(cpus) < 4:
    raise SystemExit("Select a host with at least four cores")
cpu_list = ",".join(map(str, cpus))
command = ["taskset", "--cpu-list", cpu_list, "prlimit", "--as=8589934592", binary]
# Read resource usage for the benchmark process tree alone. The maximum for
# all children of this script would also include Cargo and rustc.
with tempfile.TemporaryFile() as output:
    with subprocess.Popen(command, stdout=output) as child:
        _, status, usage = os.wait4(child.pid, 0)
        child.returncode = os.waitstatus_to_exitcode(status)
        if child.returncode:
            raise SystemExit(child.returncode)
    output.seek(0)
    result = json.load(output)
result["peak_process_kib"] = usage.ru_maxrss
result["environment"] = {
    "cpu": next(line.split(":", 1)[1].strip()
                for line in Path("/proc/cpuinfo").read_text().splitlines()
                if line.startswith("model name")),
    "logical_cpus": cpus,
    "os": f"{platform.system()} {platform.release()} {platform.machine()}",
    "address_space_limit_gib": 8,
    "rustc": subprocess.check_output(["rustc", "-V"], text=True).strip(),
    "profile": "release",
    "cold_cache": "unmeasured",
}
print(json.dumps(result, sort_keys=True, indent=2))
