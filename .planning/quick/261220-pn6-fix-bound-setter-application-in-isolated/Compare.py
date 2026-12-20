"""Full-frame RGBA comparison of isolated diagnostics, after all captures finish."""

import hashlib
import sys
from functools import reduce
from pathlib import Path

from PIL import Image, ImageChops


def rgba(path):
    with Image.open(path) as image:
        return image.convert("RGBA")


def delta(a, b):
    if a.size != b.size:
        raise ValueError(f"Size mismatch {a.size} vs {b.size}")
    diff = reduce(ImageChops.lighter, ImageChops.difference(a, b).split())
    histogram = diff.histogram()
    return sum(histogram[1:]), sum(histogram[5:]), diff.getbbox()


root = Path(sys.argv[1])
references = sorted(Path("tests/golden").glob("catalog-navigationview-*.png"))
if len(references) != 4:
    raise ValueError("Expected four references")

for reference in references:
    name = reference.name
    golden = rgba(reference)
    print(name, golden.size)
    for run in (1, 2):
        original = rgba(root / f"original-{run}" / name)
        patched = rgba(root / f"patched-{run}" / name)
        if delta(golden, original)[0]:
            raise ValueError(f"Original differs from tracked image on run {run}")
        print("  run", run, "original vs patch T0, T4, box (exclusive end)", delta(original, patched))
        if len(sys.argv) > 2:
            pfs = Path(sys.argv[2])
            rust = rgba(pfs / "rust" / name)
            print("  pfs both vs patch", delta(rgba(pfs / "both" / name), patched))
            print("  original vs Rust", delta(original, rust), "patch vs Rust", delta(patched, rust))
    for variant in ("original", "patched"):
        first = root / f"{variant}-1" / name
        second = root / f"{variant}-2" / name
        if first.read_bytes() != second.read_bytes() or first.with_suffix(".log").read_text() != second.with_suffix(".log").read_text():
            raise ValueError(f"Unstable captures or widths for {variant} {name}")
        print(" ", variant, hashlib.sha256(first.read_bytes()).hexdigest())
