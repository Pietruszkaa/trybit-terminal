#!/usr/bin/env python3
"""Summary: generates THIRD-PARTY-NOTICES.md from cargo metadata and local licence files, or checks it with --check."""

import argparse
import hashlib
import json
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "THIRD-PARTY-NOTICES.md"
PREFIXES = ("license", "licence", "copying", "notice", "unlicense")

MIT_TEMPLATE = """MIT License

Copyright (c) {copyright}

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
"""


def metadata():
    output = subprocess.check_output(
        ["cargo", "metadata", "--offline", "--format-version", "1"], cwd=ROOT
    )
    return json.loads(output)


def licence_files(package):
    base = Path(package["manifest_path"]).parent
    roots = [base]
    if str(package.get("source") or "").startswith("git+"):
        # A git workspace can keep one licence file at its checkout root.
        parent = base.parent
        if parent != ROOT and parent.is_dir():
            roots.append(parent)
            if parent.parent.is_dir():
                roots.append(parent.parent)
    found = []
    seen = set()
    for root in roots:
        try:
            entries = sorted(root.iterdir())
        except OSError:
            continue
        for path in entries:
            if not path.is_file():
                continue
            if not path.name.lower().startswith(PREFIXES):
                continue
            if path.name in seen:
                continue
            seen.add(path.name)
            found.append(path)
        if found:
            break
    return found


def find_standard(texts, marker, minimum=0):
    matches = [text for text in texts if marker in text and len(text) >= minimum]
    if not matches:
        raise SystemExit("cannot find a standard licence text containing: " + marker)
    return min(matches, key=len)


def fallback_texts(all_texts):
    return {
        "Apache-2.0": find_standard(
            all_texts,
            "Apache License\n                              Version 2.0",
            10000,
        )
        if any("Apache License\n                              Version 2.0" in t for t in all_texts)
        else find_standard(all_texts, "Apache License", 10000),
        "BSL-1.0": find_standard(all_texts, "Boost Software License - Version 1.0"),
        "CC0-1.0": find_standard(all_texts, "CC0 1.0 Universal", 4000),
        "Zlib": find_standard(all_texts, "This software is provided 'as-is'"),
    }


def fallback_for(token, package, templates):
    token = token.strip()
    if token == "MIT":
        authors = ", ".join(package.get("authors") or []) or "the crate authors"
        return MIT_TEMPLATE.format(copyright=authors)
    if token.startswith("MIT "):
        return fallback_for("MIT", package, templates)
    if token == "Apache-2.0":
        return templates["Apache-2.0"]
    if token.startswith("Apache-2.0 WITH "):
        # The only WITH form in the allowed set adds an exception to Apache-2.0;
        # no dependency omits its licence file for that form.
        return "Apache-2.0 WITH LLVM-exception: see the Apache-2.0 text below."
    if token in templates:
        return templates[token]
    return None


def licence_tokens(expression):
    if not expression:
        return []
    tokens = []
    for part in re.split(r"\s+(?:OR|AND)\s+", expression):
        for sub in part.split("/"):
            sub = sub.strip()
            if sub and sub not in tokens:
                tokens.append(sub)
    return tokens


def build():
    meta = metadata()
    packages = sorted(
        (p for p in meta["packages"] if p["name"] != "trybit-terminal"),
        key=lambda p: (p["name"].lower(), p["version"]),
    )

    all_texts = []
    package_files = {}
    for package in packages:
        files = []
        for path in licence_files(package):
            try:
                text = path.read_text(encoding="utf-8", errors="replace").strip() + "\n"
            except OSError:
                continue
            files.append((path.name, text))
            all_texts.append(text)
        package_files[(package["name"], package["version"])] = files

    templates = fallback_texts(all_texts)
    entries = []  # [{"text": str, "packages": [str]}]
    by_hash = {}

    def add_text(text, package_label):
        digest = hashlib.sha256(text.encode("utf-8")).hexdigest()
        if digest not in by_hash:
            by_hash[digest] = len(entries) + 1
            entries.append({"text": text, "packages": []})
        number = by_hash[digest]
        if package_label not in entries[number - 1]["packages"]:
            entries[number - 1]["packages"].append(package_label)
        return number

    rows = []
    for package in packages:
        label = package["name"] + " " + package["version"]
        key = (package["name"], package["version"])
        files = package_files[key]
        refs = []
        standard = False
        if files:
            for _filename, text in files:
                refs.append(add_text(text, label))
        else:
            standard = True
            for token in licence_tokens(package.get("license")):
                text = fallback_for(token, package, templates)
                if text is None:
                    if "LGPL" in token:
                        # Dual/triple-licensed crates are taken under MIT or Apache-2.0.
                        continue
                    raise SystemExit(
                        f"no licence text for {label}: {token!r} in {package.get('license')!r}"
                    )
                refs.append(add_text(text, label))
        rows.append((package, refs, standard))

    lines = []
    lines.append(
        "Summary: third-party notices for TryBit Terminal, generated from cargo metadata and local licence files."
    )
    lines.append("")
    lines.append("# Third-party notices")
    lines.append("")
    lines.append(
        "TryBit Terminal is distributed under the MIT License; see `LICENSE`. This file "
        "reproduces the licence texts of the third-party crates and assets that ship "
        "with it."
    )
    lines.append("")
    lines.append(
        "Generated by `python3 scripts/notices.py`. Do not edit this file by hand; "
        "rerun the script when dependencies change."
    )
    lines.append("")
    lines.append(
        "WezTerm is used as the pinned crate `wezterm-term`; its MIT notice is included "
        "in the dependency notices below. Tabby's MIT notice is included although no "
        "Tabby code is used: its product design informed this terminal."
    )
    lines.append("")
    lines.append("## Bundled assets")
    lines.append("")
    lines.append(
        "- **Liberation Mono Nerd Font Mono** (`assets/fonts/LiterationMonoNerdFontMono-Regular.ttf`): "
        "the font's licence is reproduced in `LICENSES/liberation-mono-nerd-font.txt` and in "
        "the package under `share/licenses/trybit-terminal/`."
    )
    lines.append(
        "- **Roboto** (`assets/fonts/Roboto-Regular.ttf`, `assets/fonts/Roboto-Medium.ttf`): "
        "the UI font of the egui shell; the Apache License 2.0 text is reproduced in "
        "`LICENSES/roboto.txt` and in the package under `share/licenses/trybit-terminal/`."
    )
    lines.append(
        "- **Lucide icons** (`src/ui/icons.rs`): the ISC licence and Feather/Lucide "
        "attribution are reproduced in `LICENSES/lucide.txt` and in the package under "
        "`share/licenses/trybit-terminal/`."
    )
    tabby = MIT_TEMPLATE.format(copyright="2017 Tabby Developers")
    tabby_number = add_text(tabby, "Tabby (design attribution only; no Tabby code used)")
    lines.append(
        f"- **Tabby** (product design reference only; no Tabby code is used): MIT notice "
        f"in [{tabby_number}](#notice-{tabby_number})."
    )
    lines.append("")
    lines.append("## Dependency packages")
    lines.append("")
    lines.append(
        "Every package in the cargo metadata graph (including platform-specific crates) "
        "is listed. The Notice column points to the reproduced licence text below; "
        "`standard text` means the crate package omitted its licence file, so the "
        "standard licence text for its declared expression is reproduced with the "
        "crate's authors."
    )
    lines.append("")
    lines.append("| Package | Version | Licence | Notice |")
    lines.append("|---|---|---|---|")
    for package, refs, standard in rows:
        license_expr = package.get("license") or "unknown"
        ref_text = ", ".join(f"[{n}](#notice-{n})" for n in refs)
        if standard:
            ref_text += " (standard text)"
        lines.append(
            f"| `{package['name']}` | {package['version']} | {license_expr} | {ref_text} |"
        )
    lines.append("")
    lines.append("## Licence texts")
    lines.append("")
    for index, entry in enumerate(entries, start=1):
        lines.append(f"### <a id=\"notice-{index}\"></a>Notice {index}")
        lines.append("")
        names = entry["packages"]
        lines.append("Used by: " + "; ".join(names) + ".")
        lines.append("")
        fence = "```"
        while fence in entry["text"]:
            fence += "`"
        lines.append(f"{fence}text")
        lines.append(entry["text"].rstrip())
        lines.append(fence)
        lines.append("")
    return "\n".join(lines).rstrip() + "\n"


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    content = build()
    if args.check:
        if not OUT.exists():
            print(f"{OUT.name} is missing; run python3 scripts/notices.py", file=sys.stderr)
            return 1
        if OUT.read_text(encoding="utf-8") != content:
            print(
                f"{OUT.name} is stale; run python3 scripts/notices.py",
                file=sys.stderr,
            )
            return 1
        print(f"notices ok: {OUT.name}")
        return 0
    OUT.write_text(content, encoding="utf-8")
    print(f"wrote {OUT.name} ({len(content.splitlines())} lines)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
