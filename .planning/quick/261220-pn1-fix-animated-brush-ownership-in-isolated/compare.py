"""Compare diagnostic captures to the seven original Uno references, including masked pixels."""

import hashlib
import json
from pathlib import Path
import sys

from PIL import Image, ImageChops


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def pixels(path):
    with Image.open(path) as image:
        require(image.size == (1024, 720), path)
        return image.convert("RGBA")


work = Path(sys.argv[1])
patch = sys.argv[2]
changes = 0
references = sorted(Path("tests/golden").glob("catalog-rangeprogress-*.json"))
require(len(references) == 7, "wrong reference set")
for reference in references:
    meta = json.loads(reference.read_bytes())
    stem = reference.stem
    original = reference.with_suffix(".png")
    expected = pixels(original)
    for variant in ("baseline", "patched"):
        dll = hashlib.sha256((work / f"{variant}.dll").read_bytes()).hexdigest().upper()
        runs = [work / f"{variant}-{i}" for i in (1, 2)]
        for directory in runs:
            actual = json.loads((directory / reference.name).read_bytes())
            require(actual.pop("diagnostic_patch") == (patch if variant == "patched" else "none"), stem)
            require(actual.pop("diagnostic_dll") == dll, stem)
            actual["uno_sha"] = actual.pop("diagnostic_base")
            require(actual == meta, f"{directory}/{stem} metadata differs")
        one, two = [directory / original.name for directory in runs]
        require(one.read_bytes() == two.read_bytes(), f"{variant} unstable {stem}")
        if variant == "baseline" or meta["high_contrast"]:
            require(one.read_bytes() == original.read_bytes(), f"{variant} differs {stem}")

    # Combine all four absolute channel differences into a single nonzero pixel count.
    patched = work / "patched-1" / original.name
    delta = ImageChops.difference(expected, pixels(patched))
    r, g, b, a = delta.split()
    mask = ImageChops.lighter(ImageChops.lighter(r, g), ImageChops.lighter(b, a))
    count = sum(mask.histogram()[1:])
    changes += count != 0
    print(stem, count, hashlib.sha256(patched.read_bytes()).hexdigest())
    predicted = 0 if meta["high_contrast"] else (2818 if meta["state"] == "pointerover" else 3565)
    require(count == predicted, f"{stem} unexpected pixel delta")
require(changes == 5, "wrong change set")
print("PASS 28 captures, 5 changed sheets, 2 unchanged HC sheets, same masks and diagnostics")
