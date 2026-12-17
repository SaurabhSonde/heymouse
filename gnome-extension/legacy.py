#!/usr/bin/env python3
"""Builds the extension for GNOME Shell 42 to 44.

GNOME 45 and newer load extensions as ES modules, which is how the source
in heymouse@heymouse.app is written. GNOME 42 to 44 use the older format:
`imports.gi.X` instead of `import X from 'gi://X'`, files that share with
`var` and `function` instead of `export`, and an `init()` function instead
of an `Extension` class. The code in between is the same, so this turns
one into the other instead of keeping a second copy by hand.

    python3 gnome-extension/legacy.py SOURCE_DIR OUT_DIR

copies SOURCE_DIR to OUT_DIR, rewrites every .js file in it and sets
metadata.json's shell-version to 42, 43 and 44. It stops with an error if
a file uses a form of import or export it doesn't know, so nothing is
shipped half converted.
"""

import json
import re
import shutil
import sys
from pathlib import Path

LEGACY_SHELLS = ["42", "43", "44"]

# Where GNOME Shell's own ES modules live in the old `imports` tree.
RESOURCE = re.compile(r"^resource:///org/gnome/shell/(ui|misc)/(\w+)\.js$")


def module_expr(source):
    """The old-style expression for an ES module path."""
    if source.startswith("gi://"):
        return f"imports.gi.{source[5:]}"
    m = RESOURCE.match(source)
    if m:
        return f"imports.{m.group(1)}.{m.group(2)}"
    if source.startswith("./") and source.endswith(".js") and "/" not in source[2:]:
        return f"Me.imports.{source[2:-3]}"
    raise ValueError(f"don't know how to import {source!r} on GNOME 42 to 44")


IMPORT = re.compile(
    r"^import\s+(?P<what>[^'\"]+?)\s+from\s+'(?P<source>[^']+)';[ \t]*$",
    re.MULTILINE | re.DOTALL,
)
EXTENSION_BASE = "resource:///org/gnome/shell/extensions/extension.js"
DEFAULT_CLASS = re.compile(
    r"^export default class (\w+) extends Extension \{", re.MULTILINE
)


def convert(text, name):
    uses_me = False

    def one_import(m):
        nonlocal uses_me
        what = " ".join(m.group("what").split())
        source = m.group("source")
        if source == EXTENSION_BASE:
            if what != "{Extension}":
                raise ValueError(f"{name}: only Extension can come from {source}")
            # The class goes; init() takes its place (see below).
            return ""
        expr = module_expr(source)
        uses_me |= expr.startswith("Me.")
        if what.startswith("* as "):
            return f"const {what[5:]} = {expr};"
        if what.startswith("{") and what.endswith("}"):
            names = ", ".join(n.strip() for n in what[1:-1].split(",") if n.strip())
            return f"const {{{names}}} = {expr};"
        if re.fullmatch(r"\w+", what):
            return f"const {what} = {expr};"
        raise ValueError(f"{name}: can't convert `import {what} from '{source}'`")

    text = IMPORT.sub(one_import, text)

    default = DEFAULT_CLASS.search(text)
    if default:
        cls = default.group(1)
        text = DEFAULT_CLASS.sub(f"class {cls} {{", text)
        text = text.rstrip() + f"\n\nfunction init() {{\n    return new {cls}();\n}}\n"

    # Only `var` and functions are seen by other files in the old format.
    text = re.sub(r"^export const ", "var ", text, flags=re.MULTILINE)
    text = re.sub(r"^export function ", "function ", text, flags=re.MULTILINE)
    text = re.sub(r"^export class (\w+)", r"var \1 = class \1", text, flags=re.MULTILINE)

    left = re.search(r"^\s*(import|export)\b.*$", text, re.MULTILINE)
    if left:
        raise ValueError(f"{name}: left unconverted: {left.group(0).strip()}")

    if uses_me:
        header = "const Me = imports.misc.extensionUtils.getCurrentExtension();\n"
        # After the leading comment, before the first line of code.
        lines = text.split("\n")
        i = 0
        while i < len(lines) and (lines[i].startswith("//") or not lines[i].strip()):
            i += 1
        lines.insert(i, header)
        text = "\n".join(lines)

    return "// Built from the ES module source by legacy.py, for GNOME 42 to 44.\n" + text


def build(src, out):
    src, out = Path(src), Path(out)
    if out.exists():
        shutil.rmtree(out)
    shutil.copytree(src, out)
    for js in sorted(out.glob("*.js")):
        js.write_text(convert(js.read_text(), js.name))
    meta_path = out / "metadata.json"
    meta = json.loads(meta_path.read_text())
    meta["shell-version"] = LEGACY_SHELLS
    meta_path.write_text(json.dumps(meta, indent=2) + "\n")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    try:
        build(sys.argv[1], sys.argv[2])
    except ValueError as e:
        sys.exit(f"legacy.py: {e}")
