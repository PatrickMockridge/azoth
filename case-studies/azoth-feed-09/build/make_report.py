#!/usr/bin/env python3
"""Build report/AZ-FEED-09-Report.docx and .pdf from report/AZ-FEED-09-Report.md.

python-docx is not installed, so the chain is markdown -> HTML -> DOCX/PDF with
LibreOffice:

    report/AZ-FEED-09-Report.md
        -> build/AZ-FEED-09-Report.html        (this script, with the drawings embedded)
        -> report/AZ-FEED-09-Report.docx       (soffice --convert-to docx)
        -> report/AZ-FEED-09-Report.pdf        (soffice --convert-to pdf)

The markdown source is never modified: the drawings are inserted after the section
headings that discuss them, and two appendices are rendered from the other markdown
files that already exist in the package.

Run:  python build/make_report.py
"""

from __future__ import annotations

import html
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
REPORT_MD = ROOT / "report" / "AZ-FEED-09-Report.md"
BUILD = ROOT / "build"
REPORT = ROOT / "report"
DRAW = ROOT / "drawings"

HTML_PATH = BUILD / "AZ-FEED-09-Report.html"
DOCX_PATH = REPORT / "AZ-FEED-09-Report.docx"
PDF_PATH = REPORT / "AZ-FEED-09-Report.pdf"

SOFFICE = "/usr/bin/soffice"
LO_PROFILE = "file:///tmp/azoth_feed09_lo"

CSS = """
@page { size: A4; margin: 17mm 16mm 17mm 16mm; }
body { font-family: "Liberation Serif", "DejaVu Serif", serif; font-size: 10pt;
       line-height: 1.33; color: #111111; }
h1 { font-family: "Liberation Sans", sans-serif; font-size: 19pt; color: #1F3864;
     margin: 0 0 2pt 0; line-height: 1.15; }
h2 { font-family: "Liberation Sans", sans-serif; font-size: 13pt; color: #1F3864;
     margin: 15pt 0 4pt 0; padding-bottom: 1.5pt; border-bottom: 0.75pt solid #8EA9C8; }
h3 { font-family: "Liberation Sans", sans-serif; font-size: 11pt; color: #1F3864;
     margin: 11pt 0 3pt 0; }
p { margin: 0 0 5pt 0; text-align: justify; }
ul, ol { margin: 3pt 0 6pt 0; padding-left: 16pt; }
li { margin-bottom: 3pt; text-align: justify; }
table { border-collapse: collapse; width: 100%; margin: 6pt 0 8pt 0; font-size: 8.4pt; }
th { background-color: #DCE6F2; border: 0.5pt solid #8EA9C8; padding: 2.5pt 3.5pt;
     text-align: left; font-family: "Liberation Sans", sans-serif; font-size: 8.2pt; }
td { border: 0.5pt solid #8EA9C8; padding: 2.5pt 3.5pt; vertical-align: top; }
code { font-family: "DejaVu Sans Mono", monospace; font-size: 8.6pt; color: #333333; }
a { color: #1F3864; text-decoration: none; }
hr { border: none; border-top: 0.75pt solid #8EA9C8; margin: 9pt 0; }
figure { margin: 8pt 0 10pt 0; text-align: center; }
figure img { border: 0.5pt solid #B4C6E0; }
figcaption { font-family: "Liberation Sans", sans-serif; font-size: 8pt; color: #444444;
             margin-top: 3pt; text-align: center; }
.small { font-size: 8.4pt; color: #444444; }
"""

FIGURES = {
    "3.": [
        (
            DRAW / "AZ-FEED-09-BFD-001.png",
            "Figure 1 - AZ-FEED-09-BFD-001 block flow diagram: the 10 HAZOP nodes with the "
            "headline streams (100 MW NG, 2.0 t/h H2 at 70 barg, 18.1 t/h CO2 at 110 barg, "
            "18.5 t/h process steam, 8.27 t/h flue CO2). Reduced for A4; the A2 vector original "
            "is drawings/AZ-FEED-09-BFD-001.pdf.",
        )
    ],
    "4.": [
        (
            DRAW / "AZ-FEED-09-PFD-001.png",
            "Figure 2 - AZ-FEED-09-PFD-001 process flow diagram: equipment tags, stream table with "
            "flow/P/T, utility header and relief routes. Reduced for A4; the A1 vector original is "
            "drawings/AZ-FEED-09-PFD-001.pdf.",
        )
    ],
}

APPENDICES = [
    ("A", "Appendix A - Utility summary", DRAW / "utility-summary.md"),
    ("B", "Appendix B - FEED-to-energisation schedule", REPORT / "schedule.md"),
]


# ----------------------------------------------------------------------------------
# markdown -> html
# ----------------------------------------------------------------------------------
def inline(source):
    out = html.escape(source, quote=False)
    out = re.sub(r"`([^`]+)`", r"<code>\1</code>", out)
    out = re.sub(r"\*\*([^*]+)\*\*", r"<strong>\1</strong>", out)
    out = re.sub(r"\[([^\]]+)\]\(([^)]+)\)", r'<a href="\2">\1</a>', out)
    out = re.sub(r"(?<![\*\w])\*([^*\n]+)\*(?!\*)", r"<em>\1</em>", out)
    return out


def is_separator(cells):
    return all(c and set(c) <= set("-: ") for c in cells)


def split_row(line):
    return [c.strip() for c in line.strip().strip("|").split("|")]


def figure_html(path, caption, width_px=640, brk=False):
    src = path.resolve().as_uri()
    style = ' style="page-break-before: always"' if brk else ""
    return (
        '<figure%s><img src="%s" width="%d"/>'
        "<figcaption>%s</figcaption></figure>" % (style, src, width_px, html.escape(caption))
    )


def render_markdown(text, demote=0, figures=None, breaks=None):
    figures = figures or {}
    breaks = breaks or set()
    lines = text.splitlines()
    out = []
    i = 0
    n = len(lines)
    while i < n:
        raw = lines[i]
        line = raw.strip()

        if not line:
            i += 1
            continue

        if line.startswith("|"):
            block = []
            while i < n and lines[i].strip().startswith("|"):
                block.append(lines[i].strip())
                i += 1
            rows = [split_row(b) for b in block]
            if rows and is_separator(rows[0]):
                rows = rows[1:]
            if rows:
                head, body = rows[0], rows[1:]
                out.append("<table>")
                out.append("<tr>" + "".join("<th>%s</th>" % inline(c) for c in head) + "</tr>")
                for row in body:
                    if is_separator(row):
                        continue
                    out.append("<tr>" + "".join("<td>%s</td>" % inline(c) for c in row) + "</tr>")
                out.append("</table>")
            continue

        match = re.match(r"^(#{1,4})\s+(.*)$", line)
        if match:
            level = len(match.group(1)) + demote
            level = max(1, min(level, 4))
            title = match.group(2)
            out.append("<h%d>%s</h%d>" % (level, inline(title), level))
            for key, items in figures.items():
                if title.strip().startswith(key):
                    for img, caption in items:
                        out.append(figure_html(img, caption, brk=(key in breaks)))
            i += 1
            continue

        if line in ("---", "***", "___"):
            out.append("<hr/>")
            i += 1
            continue

        if line.startswith("- "):
            items = []
            while i < n and lines[i].strip().startswith("- "):
                items.append(lines[i].strip()[2:].strip())
                i += 1
            out.append("<ul>" + "".join("<li>%s</li>" % inline(t) for t in items) + "</ul>")
            continue

        if re.match(r"^\d+\.\s", line):
            items = []
            while i < n:
                cur = lines[i]
                stripped = cur.strip()
                if re.match(r"^\d+\.\s", stripped):
                    items.append(stripped.split(".", 1)[1].strip())
                    i += 1
                elif stripped and cur.startswith("   ") and items:
                    items[-1] = items[-1] + " " + stripped
                    i += 1
                else:
                    break
            out.append("<ol>" + "".join("<li>%s</li>" % inline(t) for t in items) + "</ol>")
            continue

        if line.startswith(">"):
            quote = []
            while i < n and lines[i].strip().startswith(">"):
                quote.append(lines[i].strip().lstrip(">").strip())
                i += 1
            out.append("<blockquote><p>%s</p></blockquote>" % inline(" ".join(quote)))
            continue

        para = [line]
        i += 1
        while i < n:
            nxt = lines[i]
            s = nxt.strip()
            if not s or s.startswith(("|", "#", "- ", ">")) or re.match(r"^\d+\.\s", s) or s in ("---", "***"):
                break
            para.append(s)
            i += 1
        out.append("<p>%s</p>" % inline(" ".join(para)))

    return "\n".join(out)


def main():
    if not REPORT_MD.exists():
        raise SystemExit("missing %s" % REPORT_MD)
    missing = []
    for key, items in FIGURES.items():
        for img, _caption in items:
            if not img.exists():
                missing.append(img.name)
    if missing:
        raise SystemExit(
            "drawings missing: %s - run build/make_drawings.py first" % ", ".join(missing)
        )
    body = render_markdown(REPORT_MD.read_text(encoding="utf-8"), figures=FIGURES, breaks={"3."})

    appendix_html = []
    for letter, title, path in APPENDICES:
        appendix_html.append('<h2 style="page-break-before: always">%s</h2>' % html.escape(title))
        if path.exists():
            appendix_html.append(render_markdown(path.read_text(encoding="utf-8"), demote=2))
        else:
            appendix_html.append("<p class='small'>Source %s was not present at build time.</p>" % path.name)

    document = (
        "<!DOCTYPE html>\n<html><head><meta charset='utf-8'/>"
        "<title>AZ-FEED-09 - Blue hydrogen FEED report</title>"
        "<meta name='author' content='azoth engineering-data'/>"
        "<style>%s</style></head><body>\n%s\n%s\n</body></html>"
        % (CSS, body, "\n".join(appendix_html))
    )
    HTML_PATH.write_text(document, encoding="utf-8")
    print("wrote %s (%d bytes)" % (HTML_PATH, HTML_PATH.stat().st_size))

    # HTML -> DOCX
    made = BUILD / (HTML_PATH.stem + ".docx")
    if made.exists():
        made.unlink()
    run = [
        SOFFICE, "--headless", "--norestore", "--nolockcheck",
        "-env:UserInstallation=" + LO_PROFILE,
        "--convert-to", "docx:MS Word 2007 XML",
        "--outdir", str(BUILD), str(HTML_PATH),
    ]
    result = subprocess.run(run, capture_output=True, text=True, timeout=600)
    print(result.stdout.strip())
    if result.returncode != 0:
        raise SystemExit("soffice docx conversion failed: %s" % result.stderr.strip())
    if not made.exists():
        raise SystemExit("soffice produced no docx at %s" % made)
    if DOCX_PATH.exists():
        DOCX_PATH.unlink()
    made.replace(DOCX_PATH)
    print("wrote %s (%d bytes)" % (DOCX_PATH, DOCX_PATH.stat().st_size))

    # DOCX -> PDF
    if PDF_PATH.exists():
        PDF_PATH.unlink()
    run = [
        SOFFICE, "--headless", "--norestore", "--nolockcheck",
        "-env:UserInstallation=" + LO_PROFILE,
        "--convert-to", "pdf",
        "--outdir", str(REPORT), str(DOCX_PATH),
    ]
    result = subprocess.run(run, capture_output=True, text=True, timeout=600)
    print(result.stdout.strip())
    if result.returncode != 0:
        raise SystemExit("soffice pdf conversion failed: %s" % result.stderr.strip())
    if not PDF_PATH.exists():
        raise SystemExit("soffice produced no pdf at %s" % PDF_PATH)
    print("wrote %s (%d bytes)" % (PDF_PATH, PDF_PATH.stat().st_size))


if __name__ == "__main__":
    main()
