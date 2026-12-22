"""Fetch root license files for crates listed as missing in the generated notices.

Requires an authenticated GitHub CLI. Review the fetched files before committing.
"""
import base64
import json
import os
from pathlib import Path
import re
import subprocess
import tomllib

notice = Path("THIRD_PARTY_NOTICES.txt").read_text(encoding="utf-8")
section = notice.split("Packages without a license file in their source distribution:\n", 1)
if len(section) != 2:
    raise SystemExit("No missing license section found.")
packages = re.findall(r"^([^ ]+) ([^ ]+) \(", section[1].split("\n\n", 1)[0], re.MULTILINE)
registry = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")) / "registry" / "src"
cache = {}
for name, version in packages:
    root = next(registry.glob(f"*/{name}-{version}"))
    package = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))["package"]
    repo = re.match(r"https://github.com/([^/]+/[^/]+)", package.get("repository", ""))
    if not repo:
        print("No GitHub repository:", name)
        continue
    sha = json.loads((root / ".cargo_vcs_info.json").read_text(encoding="utf-8"))["git"]["sha1"]
    key = (repo.group(1).removesuffix(".git"), sha)
    if key not in cache:
        result = subprocess.check_output(["gh", "api", f"repos/{key[0]}/contents?ref={sha}"], text=True)
        cache[key] = [item for item in json.loads(result) if item["type"] == "file" and
                      item["name"].upper().startswith(("LICENSE", "COPYING", "NOTICE", "UNLICENSE"))]
    destination = Path("licenses/upstream") / f"{name}-{version}"
    destination.mkdir(parents=True, exist_ok=True)
    for item in cache[key]:
        result = subprocess.check_output(["gh", "api", item["url"]], text=True)
        content = base64.b64decode(json.loads(result)["content"])
        (destination / (item["name"] + ".txt")).write_bytes(content)
    print(name, len(cache[key]))
