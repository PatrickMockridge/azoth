"""FEED deliverables: calculation sheets, economics bands, the risk register and the package.

This is delivery tooling, not a calculation library. It consumes the records the harness
wrote and the results a study produced, and it writes the folder a FEED study is issued as.
The numbers stay with the calculation that made them; this package checks, bands, registers
and packages them.
"""

from azoth.feed.sheets import SheetPaths, render_markdown, write_from_records, write_sheet

__all__ = ["SheetPaths", "render_markdown", "write_from_records", "write_sheet"]
