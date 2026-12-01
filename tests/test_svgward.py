# pyright: standard
"""Tests for svgward.cli over corpus.py: every attack is found and removed or refused, the benign logo survives.

Usage: just q-test
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

import pytest
from typer.testing import CliRunner

from svgward import cli as svgward

sys.path.insert(0, str(Path(__file__).resolve().parent))
import corpus

runner = CliRunner()
REFUSED = {"xxe", "billion-laughs"}


@pytest.mark.parametrize("name", sorted(corpus.ATTACKS))
def test_every_attack_is_found(name: str) -> None:
    text = corpus.ATTACKS[name]
    if name in REFUSED:
        with pytest.raises(svgward.RefusedError):
            svgward.inspect(text)
        return
    assert svgward.inspect(text).findings, name


@pytest.mark.parametrize("name", sorted(set(corpus.ATTACKS) - REFUSED))
def test_fixed_output_has_no_marker_and_is_clean(name: str) -> None:
    clean, removed = svgward.sanitize(corpus.ATTACKS[name])
    assert removed
    low = clean.lower()
    assert [m for m in corpus.MARKERS if m in low] == [], clean
    assert svgward.inspect(clean).findings == [], clean


@pytest.mark.parametrize("name", sorted(corpus.DOS))
def test_dos_samples_are_refused(name: str) -> None:
    with pytest.raises(svgward.RefusedError):
        svgward.inspect(corpus.DOS[name])


def test_benign_is_clean_and_keeps_every_feature() -> None:
    assert svgward.inspect(corpus.BENIGN).findings == []
    clean, removed = svgward.sanitize(corpus.BENIGN)
    assert removed == []
    assert [f for f, s in corpus.BENIGN_FEATURES.items() if s not in clean] == []


def test_fix_is_idempotent() -> None:
    once, _ = svgward.sanitize(corpus.ATTACKS["foreignobject"])
    twice, removed = svgward.sanitize(once)
    assert twice == once
    assert removed == []


def test_editor_metadata_and_plain_doctype_are_removed() -> None:
    text = (
        '<?xml version="1.0"?><!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" '
        '"http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd">'
        '<svg xmlns="http://www.w3.org/2000/svg" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape" '
        'xmlns:sodipodi="http://sodipodi.sourceforge.net/DTD/sodipodi-0.dtd" inkscape:version="1.3" viewBox="0 0 1 1">'
        '<sodipodi:namedview id="nv" inkscape:document-units="mm"/><metadata><rdf:RDF '
        'xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"/></metadata><path d="M0 0h1v1z"/></svg>'
    )
    findings = svgward.inspect(text).findings
    assert "doctype" in findings
    assert any(f.startswith("metadata") for f in findings)
    clean, _ = svgward.sanitize(text)
    assert "inkscape" not in clean
    assert "sodipodi" not in clean
    assert "DOCTYPE" not in clean
    assert 'd="M0 0h1v1z"' in clean


def test_data_png_image_is_allowed_and_data_svg_is_not() -> None:
    ok = '<svg xmlns="http://www.w3.org/2000/svg"><image href="data:image/png;base64,iVBORw0KGgo=" width="1"/></svg>'
    assert svgward.inspect(ok).findings == []
    bad = ok.replace("image/png", "image/svg+xml")
    assert svgward.inspect(bad).findings


def test_check_cli_exit_codes(tmp_path: Path) -> None:
    good = tmp_path / "good.svg"
    good.write_text(corpus.BENIGN)
    bad = tmp_path / "bad.svg"
    bad.write_text(corpus.ATTACKS["script"])
    result = runner.invoke(svgward.app, ["check", str(good)])
    assert result.exit_code == 0, result.output
    result = runner.invoke(svgward.app, ["check", str(good), str(bad)])
    assert result.exit_code == 1
    assert f"{bad}: element <script>" in result.output
    assert "2 files, 1 with findings" in result.output


def test_fix_cli_refuses_and_leaves_file_unchanged(tmp_path: Path) -> None:
    xxe = tmp_path / "xxe.svg"
    xxe.write_text(corpus.ATTACKS["xxe"])
    result = runner.invoke(svgward.app, ["fix", str(xxe)])
    assert result.exit_code == 1
    assert "refused: entity declaration" in result.output
    assert xxe.read_text() == corpus.ATTACKS["xxe"]


def test_fix_cli_writes_out(tmp_path: Path) -> None:
    src = tmp_path / "in.svg"
    src.write_text(corpus.ATTACKS["onload"])
    out = tmp_path / "out.svg"
    result = runner.invoke(svgward.app, ["fix", str(src), "--out", str(out)])
    assert result.exit_code == 0, result.output
    assert "onload" not in out.read_text()
    assert src.read_text() == corpus.ATTACKS["onload"]


def test_optimize_runs_the_command_and_checks_again(tmp_path: Path) -> None:
    src = tmp_path / "in.svg"
    src.write_text(corpus.ATTACKS["onload"])
    fake = tmp_path / "fake_svgo.py"
    # A fake svgo that writes a script back: the second check must refuse it.
    fake.write_text(
        "import sys\n"
        "out = sys.argv[sys.argv.index('-o') + 1]\n"
        "open(out, 'w').write('<svg xmlns=\"http://www.w3.org/2000/svg\"><script>x</script></svg>')\n"
    )
    result = runner.invoke(svgward.app, ["fix", str(src), "--optimize", "--svgo", f"{sys.executable} {fake}"])
    assert result.exit_code == 1
    assert "svgo output has findings" in result.output


def test_check_json_contract(tmp_path: Path) -> None:
    good = tmp_path / "good.svg"
    good.write_text(corpus.BENIGN)
    bad = tmp_path / "bad.svg"
    bad.write_text(corpus.ATTACKS["script"])
    xxe = tmp_path / "xxe.svg"
    xxe.write_text(corpus.ATTACKS["xxe"])
    result = runner.invoke(svgward.app, ["check", "--json", str(good), str(bad), str(xxe)])
    assert result.exit_code == 1
    data = json.loads(result.output)
    assert data["schema_version"] == svgward.SCHEMA_VERSION
    assert data["command"] == "check"
    files = {Path(f["path"]).name: f for f in data["files"]}
    assert files["good.svg"] == {"path": str(good), "status": "clean", "findings": []}
    assert files["bad.svg"]["status"] == "findings"
    assert "element <script>" in files["bad.svg"]["findings"]
    assert files["xxe.svg"]["status"] == "refused"
    assert data["summary"] == {"files": 3, "with_findings": 2}


def test_fix_json_contract(tmp_path: Path) -> None:
    src = tmp_path / "in.svg"
    src.write_text(corpus.ATTACKS["onload"])
    clean = tmp_path / "clean.svg"
    clean.write_text(corpus.BENIGN)
    result = runner.invoke(svgward.app, ["fix", "--json", str(src), str(clean)])
    assert result.exit_code == 0, result.output
    data = json.loads(result.output)
    assert data["schema_version"] == svgward.SCHEMA_VERSION
    assert data["command"] == "fix"
    statuses = {Path(f["path"]).name: f["status"] for f in data["files"]}
    assert statuses == {"in.svg": "fixed", "clean.svg": "clean"}
    assert data["summary"] == {"files": 2, "refused": 0}


def test_golden_is_current() -> None:
    import golden  # noqa: PLC0415 - imports svgward.cli; the path is set above

    assert golden.GOLDEN.read_text(encoding="utf-8") == golden.build(), "run: uv run python tests/golden.py"


def test_agent_help_names_the_contract() -> None:
    result = runner.invoke(svgward.app, ["agent-help"])
    assert result.exit_code == 0
    for word in ("check", "fix", "--json", "schema_version", "Exit codes"):
        assert word in result.output
