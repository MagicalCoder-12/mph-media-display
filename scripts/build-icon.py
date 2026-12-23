"""Render app-icon.svg to PNG and a multi-resolution Windows ICO.

Requires Pillow and resvg-py.
"""
from io import BytesIO
from pathlib import Path

from PIL import Image
import resvg_py

root = Path(__file__).resolve().parent.parent
svg = (root / "assets/app-icon.svg").read_text(encoding="utf-8")
png = resvg_py.svg_to_bytes(svg_string=svg, width=1024, height=1024)
image = Image.open(BytesIO(png)).convert("RGBA")
image.resize((256, 256), Image.Resampling.LANCZOS).save(root / "assets/app-icon.png")
image.save(root / "assets/app-icon.ico", sizes=[(16, 16), (24, 24), (32, 32), (48, 48),
                                                (64, 64), (128, 128), (256, 256)])
