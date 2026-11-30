"""``python -m azoth.qos``: write a packet, or verify one already written."""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

from .errors import QosError
from .packet import build, verify
from .verify import VerifyReport


def _pairs(values: list[str]) -> dict[str, str]:
    out: dict[str, str] = {}
    for value in values:
        if "=" not in value:
            raise QosError(f"--rgen expects id=path, got {value!r}")
        identifier, path = value.split("=", 1)
        if identifier == "" or path == "":
            raise QosError(f"--rgen expects id=path, got {value!r}")
        if identifier in out:
            raise QosError(f"--rgen names {identifier!r} twice")
        out[identifier] = path
    return out


def _summary(report: VerifyReport) -> str:
    state = "verified" if report.ok else "failed"
    return (
        f"azoth.qos: {state} {report.documents} document(s), "
        f"{report.payloads} payload(s), {report.rgen_bundles} r-gen bundle(s); "
        f"packet {report.packet_hash[:16]}"
    )


def _packet(args: argparse.Namespace) -> int:
    try:
        packet = build(
            args.study,
            rgen_paths=_pairs(args.rgen),
            qos_commit=args.qos_commit,
        )
        packet.write(args.out, force=args.force)
    except (QosError, OSError) as error:
        print(f"azoth.qos: {error}", file=sys.stderr)
        return 2
    if args.json:
        print(json.dumps(packet.manifest, indent=2, sort_keys=True))
    else:
        counts = packet.manifest["counts"]
        print(
            f"azoth.qos: {packet.study.id} -> {args.out} "
            f"({counts['obligations']} obligation(s), {counts['claims']} claim(s), "
            f"{counts['rgen_bundles']} r-gen bundle(s), status {packet.manifest['status']})"
        )
    return 0


def _verify(args: argparse.Namespace) -> int:
    try:
        report = verify(args.packet, _pairs(args.rgen))
    except (QosError, OSError) as error:
        print(f"azoth.qos: {error}", file=sys.stderr)
        return 2
    if args.json:
        print(json.dumps(report.to_dict(), indent=2, sort_keys=True))
    else:
        print(_summary(report))
        for problem in report.problems:
            print(f"azoth.qos: {problem}", file=sys.stderr)
    return 0 if report.ok else 1


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(prog="python -m azoth.qos")
    sub = parser.add_subparsers(dest="command", required=True)

    emitted = sub.add_parser("packet", help="write a q-os coordination packet")
    emitted.add_argument("--study", type=Path, required=True, help="the study TOML")
    emitted.add_argument("--out", type=Path, required=True, help="the packet directory")
    emitted.add_argument(
        "--rgen",
        action="append",
        default=[],
        metavar="ID=PATH",
        help="override or supply an r-gen bundle path",
    )
    emitted.add_argument(
        "--qos-commit",
        default="unspecified",
        help="the q-os commit the room operator used; pin it for a demo",
    )
    emitted.add_argument("--force", action="store_true", help="write into a non-empty directory")
    emitted.add_argument("--json", action="store_true")

    checked = sub.add_parser("verify", help="re-hash a packet and its r-gen bundles")
    checked.add_argument("--packet", type=Path, required=True)
    checked.add_argument(
        "--rgen",
        action="append",
        default=[],
        metavar="ID=PATH",
        help="the bundle path for an id recorded in the packet",
    )
    checked.add_argument("--json", action="store_true")

    args = parser.parse_args(argv)
    if args.command == "packet":
        return _packet(args)
    return _verify(args)


if __name__ == "__main__":
    raise SystemExit(main())
