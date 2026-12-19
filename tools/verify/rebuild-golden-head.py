#!/usr/bin/env python3
"""Rebuild the byte-exact export <head> for docs/qa/golden/html/*.html.

The golden corpus embeds the full HTML document, and all 295 files share one
byte-identical head (everything before `<body>`). This script recreates that
head from the *actual* Rust template in crates/veil/src/export/head.rs, so the
goldens cannot drift from the renderer by a single byte.

Steps:
  1. extract the format! string literal from head.rs and un-escape it exactly
     the way rustc does (\\n, \\", \\\\ and backslash-newline continuations);
  2. substitute the {placeholders} with values derived from veil-ui tokens
     (duplicated here deliberately: the script is a *verification* tool, and
     the values it uses are printed for review);
  3. replace the head prefix of every golden, and report a line-level diff
     against the old prefix so unintended changes are visible.
"""

import hashlib
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
HEAD_RS = ROOT / "crates/veil/src/export/head.rs"
GOLDEN_DIR = ROOT / "docs/qa/golden/html"


def f32(v):
    """Rust f32 Display: integral values lose the fractional part."""
    v = float(v)
    if v.is_integer():
        return str(int(v))
    return repr(v)


def hexc(c):
    return "#%02x%02x%02x" % tuple(c)


def extract_template(src: str) -> str:
    """Extract the document template literal (the format! inside head())."""
    start = src.index("pub(super) fn head(")
    start = src.index("format!(", start)
    q = src.index('"', start)
    out = []
    i = q + 1
    while i < len(src):
        ch = src[i]
        if ch == "\\":
            nxt = src[i + 1]
            if nxt == "n":
                out.append("\n")
                i += 2
            elif nxt == "t":
                out.append("\t")
                i += 2
            elif nxt == '"':
                out.append('"')
                i += 2
            elif nxt == "\\":
                out.append("\\")
                i += 2
            elif nxt == "\n":
                # line continuation: newline + following indentation is dropped
                i += 2
                while i < len(src) and src[i] in " \t":
                    i += 1
            else:
                raise SystemExit(f"unsupported escape \\{nxt} at {i}")
        elif ch == '"':
            return "".join(out)
        else:
            out.append(ch)
            i += 1
    raise SystemExit("unterminated literal")


def build_head(values, callout_rules):
    tmpl = extract_template(HEAD_RS.read_text(encoding="utf-8"))
    # Rust format strings mix three brace meanings: `{name}` = argument, `{{`/`}}` = literal.
    # Protect the arguments first, unescape the literal braces second, substitute last —
    # otherwise `{link}}}` would be read as `{link` + `}}` and lose its placeholder.
    protected = re.sub(r"\{([a-z0-9_]+)\}", lambda m: "\x02" + m.group(1) + "\x03", tmpl)
    protected = protected.replace("{{", "{").replace("}}", "}")

    def sub(m):
        key = m.group(1)
        if key == "callout_rules":
            return callout_rules
        if key not in values:
            raise SystemExit(f"unknown placeholder {{{key}}}")
        return values[key]

    return re.sub(r"\x02([a-z0-9_]+)\x03", sub, protected)


# ---- veil-ui token values (printed below for review) ----------------------
BODY_SIZE, BODY_LH = 16.0, 26.0
CODE_SIZE, CODE_LH = 14.0, 21.0
CODE_PAD_X, CODE_PAD_Y = 12.0, 8.0
TABLE_PAD_X, TABLE_PAD_Y = 12.0, 8.0
LIST_INDENT, QUOTE_INSET = 24.0, 8.0
PARA_GAP, BLANK_LINE_H, HEADING_GAP = 8.0, 8.0, 16.0
RAIL, HAIRLINE = 3.0, 1.0
TINT = 0.10
HEADING_SCALE = [2.0, 1.625, 1.375, 1.1875, 1.0, 1.0]
HEADING_LH = [38.0, 32.0, 28.0, 25.0, 22.0, 22.0]
CALL_OUTS = [
    (9, 105, 218),
    (26, 127, 55),
    (130, 80, 223),
    (154, 103, 0),
    (207, 34, 46),
]
KINDS = ["note", "tip", "important", "warning", "caution"]

LIGHT = dict(
    bg=(255, 255, 255),
    text=(30, 30, 30),
    # ExportStyle::default() 的既有固定值（muted/border 与 from_theme 的浅色主题
    # 取值不同：默认快照沿用派生前的硬编码色，金样即按默认快照渲染）。
    muted=(0x66, 0x66, 0x66),
    link=(43, 108, 176),
    code_bg=(245, 245, 245),
    border=(0xDD, 0xDD, 0xDD),
    table_head=(246, 248, 250),
    grid=(136, 141, 148),
    mark_bg=(255, 249, 183),
    danger=(178, 34, 34),
    callouts=CALL_OUTS,
)


def head_for(pal):
    block_gap = PARA_GAP + BLANK_LINE_H
    values = {
        "scheme": "",
        "bg": hexc(pal["bg"]),
        "text": hexc(pal["text"]),
        "muted": hexc(pal["muted"]),
        "link": hexc(pal["link"]),
        "code_bg": hexc(pal["code_bg"]),
        "border": hexc(pal["border"]),
        "table_head": hexc(pal["table_head"]),
        "grid": hexc(pal["grid"]),
        "mark_bg": hexc(pal["mark_bg"]),
        "danger": hexc(pal["danger"]),
        "body_font": "system-ui,sans-serif",
        "body_size": f32(BODY_SIZE),
        "body_lh": f32(BODY_LH),
        "code_size": f32(CODE_SIZE),
        "code_lh": f32(CODE_LH),
        "code_pad_x": f32(CODE_PAD_X),
        "code_pad_y": f32(CODE_PAD_Y),
        "table_pad_x": f32(TABLE_PAD_X),
        "table_pad_y": f32(TABLE_PAD_Y),
        "list_indent": f32(LIST_INDENT),
        "quote_inset": f32(QUOTE_INSET),
        "para_gap": f32(PARA_GAP),
        "block_gap": f32(block_gap),
        "heading_gap": f32(HEADING_GAP),
        "h1_before": f32(HEADING_GAP * 2.0),
        "h2_before": f32(HEADING_GAP + PARA_GAP),
        "h3_before": f32(HEADING_GAP),
        "hairline": f32(HAIRLINE),
        "rail": f32(RAIL),
        "tint": f32(TINT),
        "callout_pad_left": f32(QUOTE_INSET - RAIL),
        "cal0hex": hexc(pal["callouts"][0]),
        "cal0r": str(pal["callouts"][0][0]),
        "cal0g": str(pal["callouts"][0][1]),
        "cal0b": str(pal["callouts"][0][2]),
    }
    for i in range(1, 6):
        values[f"h{i}"] = f32(HEADING_SCALE[i - 1])
        values[f"lh{i}"] = f32(HEADING_LH[i - 1])
    rules = []
    for kind, c in zip(KINDS, pal["callouts"]):
        rules.append(
            ".callout-%s{--cal:%s;background:rgba(%d,%d,%d,%s)}\n"
            % (kind, hexc(c), c[0], c[1], c[2], f32(TINT))
        )
    return build_head(values, "".join(rules))


def split_head(text):
    marker = "<body>\n"
    idx = text.index(marker)
    return text[: idx + len(marker)], text[idx + len(marker) :]


def main():
    apply = "--apply" in sys.argv
    new_head = head_for(LIGHT)
    files = sorted(GOLDEN_DIR.glob("*.html"))
    if not files:
        raise SystemExit("no goldens found")
    old_heads = set()
    for p in files:
        head, _ = split_head(p.read_text(encoding="utf-8"))
        old_heads.add(head)
    if len(old_heads) != 1:
        raise SystemExit(f"goldens do not share one head ({len(old_heads)} variants)")
    old_head = old_heads.pop()
    print(f"goldens={len(files)} old_head_sha={hashlib.sha256(old_head.encode()).hexdigest()[:16]}")
    print(f"new_head_sha={hashlib.sha256(new_head.encode()).hexdigest()[:16]}")
    if old_head == new_head:
        print("head already up to date")
        return
    print("--- line diff (old -> new) ---")
    old_lines = old_head.splitlines()
    new_lines = new_head.splitlines()
    import difflib

    for line in difflib.unified_diff(old_lines, new_lines, "old", "new", lineterm="", n=1):
        print(line)
    if not apply:
        print("(dry run; pass --apply to rewrite goldens)")
        return
    for p in files:
        text = p.read_text(encoding="utf-8")
        _, body = split_head(text)
        p.write_text(new_head + body, encoding="utf-8")
    print(f"rewrote head in {len(files)} goldens")


if __name__ == "__main__":
    main()
