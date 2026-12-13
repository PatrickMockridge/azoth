"""The cockpit verifier's parsing and its local model stub.

The browser proof itself is `tools/verify_dsh_ui.py` in the `dsh-e2e` job; these tests
hold the pieces that can be checked without booting the harness - the URL line, token
redaction and the stub's two wire shapes.
"""

from __future__ import annotations

import json
import sys
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))

import verify_dsh_ui  # type: ignore[import-not-found]  # noqa: E402


def test_the_printed_url_line_is_the_one_parsed() -> None:
    match = verify_dsh_ui.URL_RE.match("dsh web: http://127.0.0.1:8781/?token=abc\n")
    assert match is not None
    assert match.group(1).endswith("token=abc")
    assert verify_dsh_ui.URL_RE.match("dsh web: http://127.0.0.1:8781/\n") is None


def test_redaction_hides_the_token() -> None:
    redacted = verify_dsh_ui.redact("http://127.0.0.1:8781/?token=secret")
    assert "secret" not in redacted
    assert redacted.endswith("token=<redacted>")


def test_free_port_is_bindable() -> None:
    port = verify_dsh_ui.free_port()
    assert 0 < port < 65536


def _post(port: int, body: dict[str, object]) -> bytes:
    request = urllib.request.Request(
        f"http://127.0.0.1:{port}/v1/chat/completions",
        data=json.dumps(body).encode(),
        headers={"content-type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(request, timeout=5) as response:
        return bytes(response.read())


def test_the_stub_answers_a_chat_completion() -> None:
    server, port = verify_dsh_ui.start_stub()
    try:
        payload = json.loads(_post(port, {"model": "fake"}))
        assert payload["choices"][0]["message"]["content"] == "Ready."
        stream = _post(port, {"model": "fake", "stream": True})
        assert b"data: [DONE]" in stream
    finally:
        server.shutdown()
        server.server_close()
