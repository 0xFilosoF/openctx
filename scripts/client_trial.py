"""Run real client transports against scripted loopback responses, never a remote model."""

import argparse
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
CLIENTS = ("codex", "claude", "opencode", "pi")


def run(client, tools, binary):
    # No host home, project, Git configuration, credentials or writable host mount.
    flags = ["bwrap", "--unshare-all", "--die-with-parent", "--new-session", "--clearenv",
             "--dev", "/dev", "--proc", "/proc", "--tmpfs", "/tmp", "--tmpfs", "/run",
             "--tmpfs", "/work", "--tmpfs", "/home", "--dir", "/home/test",
             "--ro-bind", "/bin", "/bin", "--ro-bind", "/lib", "/lib",
             "--ro-bind", "/lib64", "/lib64"]
    source = ROOT / "scripts/clients"
    for src, dst in [("/usr", "/usr"), ("/etc/os-release", "/etc/os-release"),
                     ("/etc/hosts", "/etc/hosts"), (tools, "/clients"), (binary, "/opt/openctx"),
                     (source / "run.py", "/opt/run.py"), (source / "protocol.py", "/opt/protocol.py"),
                     (source / "proxy.py", "/commands/openctx"),
                     (ROOT / "examples/delivery/.openctx/knowledge/rules/retry.md", "/opt/retry.md")]:
        flags.extend(["--ro-bind", str(src), dst])
    env = dict(PATH="/commands:/clients/bin:/usr/bin", HOME="/home/test", USER="test",
               SHELL="/bin/bash", LANG="C.UTF-8", NO_COLOR="1", TERM="dumb",
               DISABLE_AUTOUPDATER="1", CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC="1",
               OPENCODE_DISABLE_AUTOUPDATE="true", OPENCODE_DISABLE_MODELS_FETCH="true",
               PI_OFFLINE="1", OPENCTX_SYNTHETIC_CLIENT=client)
    for name, value in env.items():
        flags.extend(["--setenv", name, value])
    return json.loads(subprocess.check_output(
        [*flags, "--chdir", "/work", "--", "/usr/bin/python3", "-B", "/opt/run.py"], timeout=240))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tools", type=Path, required=True, help="Trusted standalone client distribution")
    parser.add_argument("--binary", type=Path, default=ROOT / "target/release/openctx")
    parser.add_argument("--client", choices=CLIENTS, action="append")
    args = parser.parse_args()
    tools = args.tools.resolve(strict=True)
    binary = args.binary.resolve(strict=True)
    results = {}
    for client in args.client or CLIENTS:
        if not (tools / "bin" / client).is_file():
            raise SystemExit(f"Missing bin/{client} in the client distribution")
        try:
            results[client] = run(client, tools, binary)
        except subprocess.CalledProcessError as e:
            raise SystemExit(f"{client} failed in the isolated trial (exit {e.returncode})") from None
        except subprocess.TimeoutExpired:
            raise SystemExit(f"{client} exceeded the isolated trial deadline") from None
    print(json.dumps(results, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
