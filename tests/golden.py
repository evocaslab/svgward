"""Write tests/golden.json: what the Python svgward reports and writes for every corpus entry (B-261129-rust-port).

Usage: uv run python tests/golden.py     regenerate the file after a corpus or rule change

The Rust port reads the same file (crates/svgward/tests/golden.rs) and must give the same findings, statuses and
output; tests/test_svgward.py::test_golden_is_current keeps the file in step with the Python code. Once the Python
code is gone, the file is the behaviour spec.
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

from svgward import cli

sys.path.insert(0, str(Path(__file__).resolve().parent))
import corpus

GOLDEN = Path(__file__).resolve().parent / "golden.json"


def cases() -> dict[str, str]:
    """Every corpus entry by a prefixed name."""
    out = {f"attack:{k}": v for k, v in corpus.ATTACKS.items()}
    out |= {f"dos:{k}": v for k, v in corpus.DOS.items()}
    out |= {f"parity:{k}": v for k, v in corpus.PARITY.items()}
    out["benign"] = corpus.BENIGN
    return dict(sorted(out.items()))


def expected(text: str) -> dict[str, object]:
    """The check and fix results of one input, as the CLI reports them."""
    try:
        findings = cli.inspect(text).findings
        check_status = "findings" if findings else "clean"
    except cli.RefusedError as err:
        findings = [f"refused: {err}"]
        check_status = "refused"
    try:
        output, removed = cli.sanitize(text)
        fix: dict[str, object] = {
            "status": "fixed" if removed else "clean",
            "removed": removed,
            "output": output,
            "error": None,
        }
    except cli.RefusedError as err:
        fix = {"status": "refused", "removed": [], "output": None, "error": str(err)}
    return {"check": {"status": check_status, "findings": findings}, "fix": fix}


def build() -> str:
    """The golden file's text."""
    rows = [{"name": name, "input": text, **expected(text)} for name, text in cases().items()]
    return json.dumps({"cases": rows}, indent=2, ensure_ascii=False) + "\n"


if __name__ == "__main__":
    GOLDEN.write_text(build(), encoding="utf-8")
