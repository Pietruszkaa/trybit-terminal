#!/usr/bin/env python3
import sys
from pathlib import Path

DX = 0

PALETTE = {
    None: {
        "dark":  ("#F2F4F7", "#FF6B6B", "#5FD38D", "#6EA8FF"),
        "light": ("#14171C", "#C92A2A", "#2B9A5B", "#2F5FD0"),
    },
    "red": {
        "dark":  ("#FF6B6B", "#FFA3A3", "#FF6B6B", "#E5484D"),
        "light": ("#C92A2A", "#E5484D", "#C92A2A", "#8F1D1D"),
    },
    "green": {
        "dark":  ("#5FD38D", "#A6E8C0", "#5FD38D", "#34B26E"),
        "light": ("#2B9A5B", "#34B26E", "#2B9A5B", "#1B6B3E"),
    },
    "blue": {
        "dark":  ("#6EA8FF", "#B3D1FF", "#6EA8FF", "#3E7BEF"),
        "light": ("#2F5FD0", "#3E7BEF", "#2F5FD0", "#1E3A8A"),
    },
}


def x(v):
    return v + DX


def svg(chev, l1, l2, l3):
    """Wersja statyczna: kolory jako atrybuty (największa kompatybilność)."""
    return (
        '<svg viewBox="0 0 120 80" xmlns="http://www.w3.org/2000/svg">\n'
        f'  <path d="M{x(17)} 15 L{x(46)} 40 L{x(17)} 65" fill="none" stroke="{chev}"'
        ' stroke-width="12" stroke-linecap="round" stroke-linejoin="round"/>\n'
        f'  <circle cx="{x(63)}" cy="40" r="6" fill="{l1}"/>\n'
        f'  <circle cx="{x(80)}" cy="40" r="6" fill="{l2}"/>\n'
        f'  <circle cx="{x(97)}" cy="40" r="6" fill="{l3}"/>\n'
        '</svg>\n'
    )


def svg_auto():
    """Wersja neutralna z @media (prefers-color-scheme), reaguje na motyw systemu."""
    def rules(p):
        return f".c{{stroke:{p[0]}}}.a{{fill:{p[1]}}}.b{{fill:{p[2]}}}.d{{fill:{p[3]}}}"

    style = (
        rules(PALETTE[None]["light"])
        + "@media (prefers-color-scheme:dark){" + rules(PALETTE[None]["dark"]) + "}"
    )
    return (
        '<svg viewBox="0 0 120 80" xmlns="http://www.w3.org/2000/svg">\n'
        f'  <style>{style}</style>\n'
        f'  <path class="c" d="M{x(17)} 15 L{x(46)} 40 L{x(17)} 65" fill="none"'
        ' stroke-width="12" stroke-linecap="round" stroke-linejoin="round"/>\n'
        f'  <circle class="a" cx="{x(63)}" cy="40" r="6"/>\n'
        f'  <circle class="b" cx="{x(80)}" cy="40" r="6"/>\n'
        f'  <circle class="d" cx="{x(97)}" cy="40" r="6"/>\n'
        '</svg>\n'
    )


def css():
    """Te same kolory jako zmienne CSS (data-theme + data-accent na tym samym elemencie)."""
    lines = ["/* Wygenerowane przez generate_trybit_logos.py */"]
    for accent, themes in PALETTE.items():
        for theme, (c, a, b, d) in themes.items():
            sel = f'[data-theme="{theme}"]'
            if accent:
                sel += f'[data-accent="{accent}"]'
            lines.append(f"{sel} {{ --chev:{c}; --led1:{a}; --led2:{b}; --led3:{d}; }}")
    return "\n".join(lines) + "\n"


def main():
    out = Path(sys.argv[1] if len(sys.argv) > 1 else "dist")
    out.mkdir(parents=True, exist_ok=True)

    written = []
    for accent, themes in PALETTE.items():
        for theme, colors in themes.items():
            name = "trybit-" + (f"{accent}-" if accent else "") + f"{theme}.svg"
            (out / name).write_text(svg(*colors), encoding="utf-8")
            written.append(name)

    (out / "trybit-auto.svg").write_text(svg_auto(), encoding="utf-8")
    (out / "trybit-theme.css").write_text(css(), encoding="utf-8")
    written += ["trybit-auto.svg", "trybit-theme.css"]

    print(f"Zapisano {len(written)} plików w {out.resolve()}:")
    for name in written:
        print(f"  {name}")


if __name__ == "__main__":
    main()
