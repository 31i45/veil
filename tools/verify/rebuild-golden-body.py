#!/usr/bin/env python3
"""Rewrite golden bodies for visual wave 1 (HTML blocks + Callout).

Two body-level changes, both deterministic string surgery:

1. Block HTML allowlist (HTML_BLOCK_TAGS): top-level `<div>` / `<p align=...>`
   blocks are no longer escaped into visible text. Only the tags the corpus
   actually contains are rewritten, and the script refuses to run if it sees
   any other escaped tag (so a new case cannot slip through unnoticed).
2. Callout: the accent colour moved from inline styles to the theme CSS
   (`.callout-<name>`), the rail is 3px and the geometry lives in CSS. Built-in
   kinds therefore carry no inline style; custom callouts keep `--cal` + tint.
"""

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
GOLDEN_DIR = ROOT / "docs/qa/golden/html"

BUILTIN = {"note", "tip", "important", "warning", "caution"}

DIV_OPEN = re.compile(r'<div class="callout callout-([a-z0-9_-]+)" style="border-left:4px solid '
                      r'#([0-9a-f]{6});background:rgba\((\d+),(\d+),(\d+),0\.10\);'
                      r'padding:\.5em \.9em;border-radius:4px;margin:1em 0">')
TITLE = re.compile(r'<p class="callout-title" style="color:#([0-9a-f]{6});font-weight:600;'
                   r'margin:0 0 \.3em;font-size:\.92em">')


def fix_callouts(text, stats):
    def div(m):
        name, hexc, r, g, b = m.group(1), m.group(2), m.group(3), m.group(4), m.group(5)
        stats["callout"] += 1
        if name in BUILTIN:
            return f'<div class="callout callout-{name}">'
        # 自定义 callout：作者色无法预置在主题 CSS 里，保留 --cal + 10% tint
        return (f'<div class="callout callout-{name}" '
                f'style="--cal:#{hexc};background:rgba({r},{g},{b},0.10)">')

    def title(m):
        stats["title"] += 1
        return '<p class="callout-title">'

    return TITLE.sub(title, DIV_OPEN.sub(div, text))


def fix_escaped_tags(text, path, stats):
    escaped = re.findall(r"&lt;(/?[A-Za-z][A-Za-z0-9-]*)", text)
    allowed = {"div", "/div", "p", "/p", "script", "/script"}
    unexpected = [t for t in escaped if t not in allowed]
    if unexpected:
        raise SystemExit(f"{path.name}: unexpected escaped tags {sorted(set(unexpected))}")
    # <script> 只出现在围栏代码块内（转义是正确的），不得改写
    out = text
    if "&lt;div&gt;" in out:
        stats["div"] += 1
        out = out.replace("&lt;div&gt;", "<div>").replace("&lt;/div&gt;", "</div>")
    if path.name == "CASE-IMG-008.html" and '&lt;p align="center"&gt;' in out:
        stats["p"] += 1
        out = out.replace('&lt;p align="center"&gt;', '<p align="center">')
        out = out.replace("&lt;/p&gt;", "</p>")
    return out


def main():
    apply = "--apply" in sys.argv
    stats = {"callout": 0, "title": 0, "div": 0, "p": 0, "files": 0}
    changed = []
    for p in sorted(GOLDEN_DIR.glob("*.html")):
        text = p.read_text(encoding="utf-8")
        before = (stats["callout"], stats["title"], stats["div"], stats["p"])
        new = fix_callouts(text, stats)
        new = fix_escaped_tags(new, p, stats)
        if new != text:
            changed.append(p.name)
            stats["files"] += 1
            if apply:
                p.write_text(new, encoding="utf-8")
        after = (stats["callout"], stats["title"], stats["div"], stats["p"])
        if before != after:
            print(f"{p.name}: callout+{after[0]-before[0]} title+{after[1]-before[1]} "
                  f"div+{after[2]-before[2]} p+{after[3]-before[3]}")
    print(f"files_changed={stats['files']} callout={stats['callout']} title={stats['title']} "
          f"div={stats['div']} p={stats['p']}")
    if not apply:
        print("(dry run; pass --apply to rewrite goldens)")


if __name__ == "__main__":
    main()
