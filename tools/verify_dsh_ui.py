#!/usr/bin/env python3
"""Prove the Azoth cockpit renders in a real DeepSeek Harness session.

The unit tests around ``agents/deepseek/ui`` run the browser entry against a stubbed
slot registry, so they pass whether or not the host ever serves or mounts it - which is
exactly how a merged cockpit can be absent from the UI. This boots the harness the repo
launches, drives a first turn through a local OpenAI-compatible stub (no network, no
provider key), and asserts against the served page:

* the ``__AZOTH_*`` globals and the brand arrive;
* the welcome surface carries ``New study workspace``;
* a started session's view bar carries a tab labelled exactly ``Project``;
* selecting it renders ``Deliverables and checks`` and ``Delegate a work package``;
* the session header carries the project strip;
* the page raised no JavaScript error.

The Project tab is session-scoped: a blank session hides the conversation chrome, so the
first turn is part of the reach path, not a convenience.

    python tools/verify_dsh_ui.py            # boot, assert, tear down
    python tools/launch_dsh.py --verify-ui   # the same, from the launcher

Requires ``playwright`` and its Chromium build (``pip install playwright`` then
``python -m playwright install chromium``). CI installs both for the ``dsh-e2e`` job.
"""

from __future__ import annotations

import argparse
import contextlib
import json
import os
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parent.parent
URL_RE = re.compile(r"^dsh web: (http://\S+\?token=\S+)\s*$")
WELCOME = "New study workspace"
TAB = "Project"
STRIP_SLOT = "conversation.session.header.actions"


class StubModel(BaseHTTPRequestHandler):
    """A minimal OpenAI chat-completions endpoint: one fixed assistant reply."""

    protocol_version = "HTTP/1.1"

    def log_message(self, *args: Any) -> None:
        pass

    def _json(self, payload: dict[str, Any]) -> None:
        data = json.dumps(payload).encode()
        self.send_response(200)
        self.send_header("content-type", "application/json")
        self.send_header("content-length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self) -> None:
        self._json({"object": "list", "data": [{"id": "fake", "object": "model"}]})

    def do_POST(self) -> None:
        length = int(self.headers.get("content-length", 0))
        body = json.loads(self.rfile.read(length) or b"{}")
        model = body.get("model", "fake")
        if body.get("stream"):
            self.send_response(200)
            self.send_header("content-type", "text/event-stream")
            self.send_header("connection", "close")
            self.end_headers()
            chunk = {
                "id": "x",
                "object": "chat.completion.chunk",
                "created": 0,
                "model": model,
                "choices": [
                    {
                        "index": 0,
                        "delta": {"role": "assistant", "content": "Ready."},
                        "finish_reason": None,
                    }
                ],
            }
            done = {
                "id": "x",
                "object": "chat.completion.chunk",
                "created": 0,
                "model": model,
                "choices": [{"index": 0, "delta": {}, "finish_reason": "stop"}],
            }
            self.wfile.write(f"data: {json.dumps(chunk)}\n\n".encode())
            self.wfile.write(f"data: {json.dumps(done)}\n\n".encode())
            self.wfile.write(b"data: [DONE]\n\n")
            self.wfile.flush()
            self.close_connection = True
            return
        self._json(
            {
                "id": "x",
                "object": "chat.completion",
                "created": 0,
                "model": model,
                "choices": [
                    {
                        "index": 0,
                        "message": {"role": "assistant", "content": "Ready."},
                        "finish_reason": "stop",
                    }
                ],
                "usage": {"prompt_tokens": 1, "completion_tokens": 1, "total_tokens": 2},
            }
        )


def free_port() -> int:
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return int(sock.getsockname()[1])


def redact(url: str) -> str:
    return re.sub(r"token=\S+", "token=<redacted>", url)


def start_stub() -> tuple[ThreadingHTTPServer, int]:
    server = ThreadingHTTPServer(("127.0.0.1", 0), StubModel)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    return server, int(server.server_address[1])


def launch(
    args: argparse.Namespace, home: Path, port: int, stub: int
) -> tuple[subprocess.Popen[str], str]:
    argv = [
        sys.executable,
        str(ROOT / "tools" / "launch_dsh.py"),
        "web",
        "--permission-mode",
        "read-only",
        "--port",
        str(port),
        "--no-open",
        "--no-flowsheet",
        "--dsh-home",
        str(home),
        "--base-url",
        f"http://127.0.0.1:{stub}/v1",
        "--model",
        "fake",
    ]
    if args.dsh:
        argv.extend(["--dsh", args.dsh])
    if args.no_npx:
        argv.append("--no-npx")
    env = os.environ.copy()
    env["AZOTH_DSH_API_KEY"] = "azoth-e2e-not-a-real-key"
    env["PYTHONUNBUFFERED"] = "1"
    proc = subprocess.Popen(
        argv,
        cwd=ROOT,
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        start_new_session=True,
    )
    return proc, " ".join(argv)


def wait_for_url(proc: subprocess.Popen[str], deadline: float) -> str:
    assert proc.stdout is not None
    lines: list[str] = []
    while time.monotonic() < deadline:
        line = proc.stdout.readline()
        if not line:
            if proc.poll() is not None:
                break
            continue
        lines.append(line.rstrip())
        match = URL_RE.match(line.strip())
        if match:
            return match.group(1)
    tail = "\n".join(lines[-20:])
    raise SystemExit(f"verify_dsh_ui: the harness did not print a web URL.\n{tail}")


def verify(args: argparse.Namespace, url: str) -> None:
    try:
        from playwright.sync_api import sync_playwright
    except ImportError as exc:  # pragma: no cover - environment
        raise SystemExit(
            "verify_dsh_ui: playwright is not installed. "
            "Run `pip install playwright && python -m playwright install chromium`."
        ) from exc
    with sync_playwright() as pw:
        browser = pw.chromium.launch(headless=not args.headed)
        page = browser.new_page()
        errors: list[str] = []
        page.on("pageerror", lambda error: errors.append(str(error)))
        page.goto(url, wait_until="domcontentloaded", timeout=args.timeout * 1000)
        page.wait_for_function(
            "() => globalThis.__AZOTH_BRAND__"
            " && document.body.innerText.includes('New study workspace')",
            timeout=args.timeout * 1000,
        )
        brand = page.evaluate("() => globalThis.__AZOTH_BRAND__")
        if not brand or brand.get("product") != "Azoth":
            raise SystemExit(f"verify_dsh_ui: the Azoth brand did not arrive: {brand!r}")
        title = page.title()
        if not title.startswith("Azoth"):
            raise SystemExit(f"verify_dsh_ui: the title is not Azoth-first: {title!r}")
        body = page.inner_text("body")
        if WELCOME not in body:
            raise SystemExit("verify_dsh_ui: the welcome surface has no `New study workspace`")
        # The provider dialog is the app's first-run step; the gateway the launcher
        # configured is what unlocks the composer, so dismissing it is safe here.
        with contextlib.suppress(Exception):
            page.get_by_role("button", name="Configure later").click(timeout=3000)
        editor = page.locator("[contenteditable]").first
        editor.click(timeout=args.timeout * 1000)
        editor.press_sequentially("hello", timeout=args.timeout * 1000)
        page.keyboard.press("Enter")
        tab = page.get_by_role("tab", name=TAB, exact=True).first
        tab.wait_for(timeout=args.timeout * 1000)
        tab.click()
        page.wait_for_function(
            "() => document.body.innerText.includes('Deliverables and checks') "
            "&& document.body.innerText.includes('Delegate a work package')",
            timeout=args.timeout * 1000,
        )
        strip = page.evaluate(
            'slot => { const e = document.querySelector(`[data-slot="${slot}"]`);'
            " return e ? e.innerText : ''; }",
            STRIP_SLOT,
        )
        if TAB not in str(strip):
            raise SystemExit(f"verify_dsh_ui: the header strip did not render: {strip!r}")
        if errors:
            raise SystemExit(
                "verify_dsh_ui: the page raised JavaScript errors:\n" + "\n".join(errors[:5])
            )
        browser.close()


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--dsh", help="harness executable or npm name; the launcher's default when omitted"
    )
    parser.add_argument("--no-npx", action="store_true", help="do not fall back to npx")
    parser.add_argument("--timeout", type=float, default=60.0, help="seconds per wait")
    parser.add_argument("--keep-home", action="store_true", help="keep the temporary DSH_HOME")
    parser.add_argument("--headed", action="store_true", help="show the browser")
    args = parser.parse_args()

    stub, stub_port = start_stub()
    home = Path(tempfile.mkdtemp(prefix="azoth-dsh-e2e-"))
    port = free_port()
    proc, command = launch(args, home, port, stub_port)
    try:
        print(f"verify_dsh_ui: launching: {command}")
        url = wait_for_url(proc, time.monotonic() + max(args.timeout, 120.0))
        print(f"verify_dsh_ui: {redact(url)}")
        verify(args, url)
        print("verify_dsh_ui: OK - Project tab and cockpit render in a real session")
        return 0
    finally:
        stub.shutdown()
        stub.server_close()
        with contextlib.suppress(ProcessLookupError, PermissionError):
            os.killpg(proc.pid, 15)
        try:
            proc.wait(timeout=20)
        except subprocess.TimeoutExpired:
            with contextlib.suppress(ProcessLookupError, PermissionError):
                os.killpg(proc.pid, 9)
        if args.keep_home:
            print(f"verify_dsh_ui: home kept at {home}")
        else:
            shutil.rmtree(home, ignore_errors=True)


if __name__ == "__main__":
    raise SystemExit(main())
