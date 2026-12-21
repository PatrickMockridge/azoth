"""Run the design command without turning a missing optional extra into a traceback."""

from __future__ import annotations

import sys


def _main() -> int:
    try:
        from .cli import main
    except ModuleNotFoundError as error:
        if error.name == "pydantic":
            print(
                "azoth.pnid.design needs the optional P&ID design extra: "
                "install it with `pip install 'azoth-engine[pid-design]'`",
                file=sys.stderr,
            )
            return 2
        raise
    return main()


if __name__ == "__main__":
    raise SystemExit(_main())
