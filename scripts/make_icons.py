#!/usr/bin/env python3
"""Generate Flux app icons for Linux, Windows and macOS from one design.

Concept: a folder whose body is split into three Miller columns, fading into
the orange accent. Each platform gets its own idiom:

  linux/    flat rounded tile, dark + light       -> SVG + hicolor PNGs
  windows/  Fluent: no backplate, soft gradients   -> SVG + PNGs + flux.ico
  macos/    squircle on Apple's 1024 grid, depth   -> SVG + PNGs + flux.icns

Needs: rsvg-convert, ImageMagick (magick). Run from anywhere:
  python3 scripts/make_icons.py
"""
import math, os, struct, subprocess, pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent / "assets" / "icon"
ACC, ACC_HI, ACC_LO = "#ff5a1f", "#ff8a57", "#e8470f"


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)


def png(svg, out, size):
    out.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(["rsvg-convert", "-w", str(size), "-h", str(size), str(svg), "-o", str(out)], check=True)


# ---------------------------------------------------------------- Linux: flat tile

def linux(light):
    tile, rim = ("#f2f0eb", "#d9d5cc") if light else ("#1c1c1c", "#3a3a3a")
    tab, c1, c2 = ("#b9b6ae", "#d3d0c8", "#8a8780") if light else ("#8a8780", "#6e6c67", "#b9b6ae")
    return f'''<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 512 512">
  <!-- Flux (Linux): flat tile, folder split into Miller columns fading into the accent. -->
  <rect x="8" y="8" width="496" height="496" rx="116" fill="{tile}"/>
  <rect x="9.5" y="9.5" width="493" height="493" rx="114.5" fill="none" stroke="{rim}" stroke-width="3"/>
  <path d="M104 176a24 24 0 0 1 24-24h82l30 30h144a24 24 0 0 1 24 24v6H104z" fill="{tab}"/>
  <rect x="104" y="208" width="96" height="164" rx="14" fill="{c1}"/>
  <rect x="208" y="208" width="96" height="164" rx="14" fill="{c2}"/>
  <rect x="312" y="208" width="96" height="164" rx="14" fill="{ACC}"/>
</svg>
'''


# ---------------------------------------------------------------- Windows: Fluent, no plate

def windows():
    # 256 grid; artwork fills most of it, Fluent-style top light + soft shadow.
    edges = "".join(
        f'<rect x="{x + 0.75}" y="98.75" width="54.5" height="100.5" rx="7.25" fill="none" stroke="#000000" stroke-opacity=".45" stroke-width="1.5"/>'
        f'<rect x="{x + 2}" y="100" width="52" height="98" rx="6" fill="none" stroke="url(#rim)" stroke-width="1.25"/>'
        for x in (40, 100, 160)
    )
    return f'''<svg xmlns="http://www.w3.org/2000/svg" width="256" height="256" viewBox="0 0 256 256">
  <!-- Flux (Windows 11 / Fluent): no backplate, soft gradients, reads on light and dark taskbars. -->
  <defs>
    <linearGradient id="tab" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#9a978f"/><stop offset="1" stop-color="#6f6c66"/></linearGradient>
    <linearGradient id="body" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#3a3a3a"/><stop offset="1" stop-color="#1e1e1e"/></linearGradient>
    <linearGradient id="c1" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#7a7872"/><stop offset="1" stop-color="#5a5853"/></linearGradient>
    <linearGradient id="c2" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#d6d3cb"/><stop offset="1" stop-color="#a9a69e"/></linearGradient>
    <linearGradient id="c3" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{ACC_HI}"/><stop offset="1" stop-color="{ACC_LO}"/></linearGradient>
    <linearGradient id="rim" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff" stop-opacity=".4"/><stop offset=".35" stop-color="#ffffff" stop-opacity=".06"/><stop offset="1" stop-color="#ffffff" stop-opacity="0"/></linearGradient>
    <filter id="sh" x="-20%" y="-20%" width="140%" height="150%">
      <feGaussianBlur in="SourceAlpha" stdDeviation="5"/><feOffset dy="5"/>
      <feComponentTransfer><feFuncA type="linear" slope="0.35"/></feComponentTransfer>
      <feMerge><feMergeNode/><feMergeNode in="SourceGraphic"/></feMerge>
    </filter>
  </defs>
  <g filter="url(#sh)">
    <path d="M24 62a14 14 0 0 1 14-14h58l18 18h104a14 14 0 0 1 14 14v6H24z" fill="url(#tab)"/>
    <rect x="24" y="80" width="208" height="136" rx="16" fill="url(#body)"/>
    <rect x="24.75" y="80.75" width="206.5" height="134.5" rx="15.25" fill="none" stroke="#ffffff" stroke-opacity=".14" stroke-width="1.5"/>
    <rect x="40" y="98" width="56" height="102" rx="8" fill="url(#c1)"/>
    <rect x="100" y="98" width="56" height="102" rx="8" fill="url(#c2)"/>
    <rect x="160" y="98" width="56" height="102" rx="8" fill="url(#c3)"/>
    <!-- column edges: a soft dark border and a light rim on top -->
    {edges}
  </g>
</svg>
'''


# ---------------------------------------------------------------- macOS: squircle, depth

def squircle(x, y, size, n=5.0, steps=96):
    """Superellipse path approximating Apple's continuous-corner icon shape."""
    a = size / 2
    cx, cy = x + a, y + a
    pts = []
    for i in range(steps):
        t = 2 * math.pi * i / steps
        c, s = math.cos(t), math.sin(t)
        px = cx + a * math.copysign(abs(c) ** (2 / n), c)
        py = cy + a * math.copysign(abs(s) ** (2 / n), s)
        pts.append(f"{px:.1f},{py:.1f}")
    return "M" + " L".join(pts) + " Z"


def macos(dark):
    # Apple grid: 1024 canvas, 824 body at 100px inset; artwork includes its shadow.
    shape = squircle(100, 100, 824)
    if dark:
        bg_top, bg_bot, tab, c1a, c1b, c2a, c2b = "#232323", "#0c0c0c", "#77746d", "#4a4946", "#363532", "#a9a69e", "#85827b"
    else:
        bg_top, bg_bot, tab, c1a, c1b, c2a, c2b = "#3a3a3a", "#161616", "#9a978f", "#6e6c67", "#55534f", "#e2dfd7", "#b9b6ae"
    edges = "".join(
        f'<rect x="{x + 2}" y="420" width="156" height="276" rx="24" fill="none" stroke="#000000" stroke-opacity=".42" stroke-width="4"/>'
        f'<rect x="{x + 5}" y="423" width="150" height="270" rx="21" fill="none" stroke="url(#rim)" stroke-width="3"/>'
        for x in (262, 432, 602)
    )
    return f'''<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 1024 1024">
  <!-- Flux (macOS): squircle on Apple's 1024 grid, soft depth and a glass highlight. -->
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{bg_top}"/><stop offset="1" stop-color="{bg_bot}"/></linearGradient>
    <linearGradient id="gloss" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff" stop-opacity=".16"/><stop offset=".45" stop-color="#ffffff" stop-opacity="0"/></linearGradient>
    <linearGradient id="c1" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{c1a}"/><stop offset="1" stop-color="{c1b}"/></linearGradient>
    <linearGradient id="c2" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{c2a}"/><stop offset="1" stop-color="{c2b}"/></linearGradient>
    <linearGradient id="c3" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{ACC_HI}"/><stop offset="1" stop-color="{ACC_LO}"/></linearGradient>
    <linearGradient id="shine" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff" stop-opacity=".35"/><stop offset="1" stop-color="#ffffff" stop-opacity="0"/></linearGradient>
    <linearGradient id="rim" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff" stop-opacity=".38"/><stop offset=".35" stop-color="#ffffff" stop-opacity=".06"/><stop offset="1" stop-color="#ffffff" stop-opacity="0"/></linearGradient>
    <clipPath id="clip"><path d="{shape}"/></clipPath>
    <filter id="drop" x="-10%" y="-10%" width="120%" height="125%">
      <feGaussianBlur in="SourceAlpha" stdDeviation="14"/><feOffset dy="12"/>
      <feComponentTransfer><feFuncA type="linear" slope="0.38"/></feComponentTransfer>
      <feMerge><feMergeNode/><feMergeNode in="SourceGraphic"/></feMerge>
    </filter>
    <filter id="lift" x="-20%" y="-20%" width="140%" height="150%">
      <feGaussianBlur in="SourceAlpha" stdDeviation="10"/><feOffset dy="10"/>
      <feComponentTransfer><feFuncA type="linear" slope="0.45"/></feComponentTransfer>
      <feMerge><feMergeNode/><feMergeNode in="SourceGraphic"/></feMerge>
    </filter>
  </defs>
  <g filter="url(#drop)">
    <path d="{shape}" fill="url(#bg)"/>
    <g clip-path="url(#clip)"><rect x="100" y="100" width="824" height="824" fill="url(#gloss)"/></g>
    <path d="{shape}" fill="none" stroke="#ffffff" stroke-opacity=".12" stroke-width="3"/>
  </g>
  <g filter="url(#lift)">
    <path d="M262 366a34 34 0 0 1 34-34h150l54 54h228a34 34 0 0 1 34 34v8H262z" fill="{tab}"/>
    <rect x="262" y="418" width="160" height="280" rx="26" fill="url(#c1)"/>
    <rect x="432" y="418" width="160" height="280" rx="26" fill="url(#c2)"/>
    <rect x="602" y="418" width="160" height="280" rx="26" fill="url(#c3)"/>
    <rect x="602" y="418" width="160" height="110" rx="26" fill="url(#shine)"/>
    <rect x="432" y="418" width="160" height="90" rx="26" fill="url(#shine)" opacity=".5"/>
    <!-- column edges: a soft dark border and a light rim on top -->
    {edges}
  </g>
</svg>
'''


# ---------------------------------------------------------------- containers

def icns(pngs, out):
    """Apple .icns from PNG chunks: {type: path}."""
    chunks = b""
    for kind, path in pngs:
        data = pathlib.Path(path).read_bytes()
        chunks += kind.encode() + struct.pack(">I", len(data) + 8) + data
    out.write_bytes(b"icns" + struct.pack(">I", len(chunks) + 8) + chunks)


def main():
    # Linux
    for v, light in (("dark", False), ("light", True)):
        svg = ROOT / f"flux-{v}.svg"          # embedded by src/icon.rs
        write(svg, linux(light))
        for s in (16, 22, 24, 32, 48, 64, 128, 256, 512):
            png(svg, ROOT / "png" / f"{v}-{s}.png", s)

    # Windows
    wdir = ROOT / "windows"
    write(wdir / "flux.svg", windows())
    sizes = (16, 20, 24, 32, 40, 48, 64, 256)
    for s in sizes:
        png(wdir / "flux.svg", wdir / "png" / f"{s}.png", s)
    subprocess.run(["magick", *[str(wdir / "png" / f"{s}.png") for s in sizes], str(wdir / "flux.ico")], check=True)

    # macOS
    mdir = ROOT / "macos"
    for v, dark in (("default", False), ("dark", True)):
        svg = mdir / f"flux-{v}.svg"
        write(svg, macos(dark))
        for s in (16, 32, 64, 128, 256, 512, 1024):
            png(svg, mdir / "png" / f"{v}-{s}.png", s)
    p = lambda s: mdir / "png" / f"default-{s}.png"
    icns([("ic11", p(32)), ("ic12", p(64)), ("ic07", p(128)), ("ic13", p(256)),
          ("ic08", p(256)), ("ic14", p(512)), ("ic09", p(512)), ("ic10", p(1024))], mdir / "flux.icns")
    print("icons written to", ROOT)


if __name__ == "__main__":
    main()
