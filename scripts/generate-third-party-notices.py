"""Collect license files for the Windows dependency tree after cargo fetch."""
import os
from pathlib import Path
import re
import subprocess
import tomllib

tree = subprocess.check_output([
    "cargo", "tree", "--locked", "--target", "x86_64-pc-windows-msvc",
    "--edges", "normal,build", "--prefix", "none", "--format", "{p}",
], text=True, encoding="utf-8")
packages = set(re.findall(r"^([^\s]+) v([^\s]+)", tree, re.MULTILINE))
packages = {(name, version) for name, version in packages if name != "mph-projector-core"}
registry = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")) / "registry" / "src"
texts = {}
missing = []
for name, version in sorted(packages):
    roots = list(registry.glob(f"*/{name}-{version}"))
    if not roots:
        missing.append(f"{name} {version} (source missing)")
        continue
    root = roots[0]
    package = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))["package"]
    files = [p for p in root.rglob("*") if p.is_file() and
             (p.name.upper().startswith(("LICENSE", "COPYING", "NOTICE", "UNLICENSE"))
              or (p.suffix.lower() == ".txt" and
                  ("license" in p.name.lower() or p.name.upper() in ("OFL.TXT", "UFL.TXT", "HACK-REGULAR.TXT"))))]
    if package.get("license-file"):
        files.append(root / package["license-file"])
    upstream = Path("licenses/upstream") / f"{name}-{version}"
    if not files and upstream.is_dir():
        files = list(upstream.glob("*.txt"))
    if not files:
        missing.append(f"{name} {version} ({package.get('license', 'unspecified')})")
    for file in sorted(set(files)):
        content = file.read_text(encoding="utf-8", errors="replace").strip()
        if content:
            label = file.relative_to(root) if file.is_relative_to(root) else file.name
            texts.setdefault(content, []).append(f"{name} {version} / {label}")
lines = ["Third-party notices for MPH media display",
         "Includes Windows build and runtime dependency license files.",
         "Bundled Telugu font licenses are in assets/fonts/*OFL.txt.", ""]
if missing:
    lines += ["Packages without a license file in their source distribution:",
              *missing, ""]
for content, names in texts.items():
    lines += ["=" * 72, *names, "-" * 72, content, ""]
Path("THIRD_PARTY_NOTICES.txt").write_text("\n".join(lines), encoding="utf-8")
print(f"Collected {len(packages)} packages; {len(missing)} lack license files.")
if missing:
    print("\n".join(missing))
