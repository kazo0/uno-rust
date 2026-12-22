"""Compares out/png/win-*.png with out/png/and-*.png: size, differing pixels, largest channel difference."""
import glob
from PIL import Image, ImageChops
for win in sorted(glob.glob("out/png/win-*.png")):
    a, b = Image.open(win).convert("RGB"), Image.open(win.replace("win-", "and-")).convert("RGB")
    assert a.size == b.size
    d = ImageChops.difference(a, b)
    r, g, bl = d.split()
    m = ImageChops.lighter(ImageChops.lighter(r, g), bl)
    h = m.histogram(); n = a.size[0] * a.size[1]
    print(f"{win[12:-4]:18} {a.size[0]}x{a.size[1]} differ={100*(n-h[0])/n:.3f}% over16={100*sum(h[17:])/n:.3f}% max={m.getextrema()[1]} bbox={m.getbbox()}")
