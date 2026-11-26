# User stories: svgward

Reviewed against the code on 2026-11-26.

One entry per goal a person or agent reaches with svgward, the Given/When/Then lines that confirm it, and the test
that proves it. Status: `built` (every line names a test that exists), `partial`, `planned`, `gap`. What is allowed
and refused is in [policy.md](policy.md).

## Index

| Id | Goal | Actor | Status |
| --- | --- | --- | --- |
| US-1 | reject an unsafe uploaded SVG | developer accepting SVG uploads | built |
| US-2 | keep the image but drop what is unsafe | developer who must keep the user's image | built |
| US-3 | strip editor metadata and shrink the file | designer exporting from an editor | built |
| US-4 | fail the build on an unsafe committed SVG | CI maintainer | built |
| US-5 | check an SVG I wrote and read the result | AI agent | built |

## US-1: reject an unsafe uploaded SVG

```yaml
schema: 1
id: US-1
actor: developer accepting SVG uploads
goal: reject an unsafe uploaded SVG
why: so that a file with a script, event handler or external fetch is never stored or served
status: built
accept:
  - gwt: Given an SVG with a script, when svgward check runs, then it names the finding and exits 1.
    test: test_check_cli_exit_codes
  - gwt: Given any attack from the corpus, when it is inspected, then a finding is reported or the file is refused.
    test: test_every_attack_is_found
proof:
  cmd: uv run svgward check FILE
```

## US-2: keep the image but drop what is unsafe

```yaml
schema: 1
id: US-2
actor: developer who must keep the user's image
goal: keep the image but drop what is unsafe
why: so that the picture still renders without anything outside the allowlist
status: built
accept:
  - gwt: Given an SVG with an onload handler, when svgward fix runs with --out, then the output has no handler and the input is unchanged.
    test: test_fix_cli_writes_out
  - gwt: Given the benign logo, when it is fixed, then every allowed feature survives.
    test: test_benign_is_clean_and_keeps_every_feature
  - gwt: Given an SVG with an entity declaration, when svgward fix runs, then it is refused and the file is unchanged.
    test: test_fix_cli_refuses_and_leaves_file_unchanged
proof:
  cmd: uv run svgward fix FILE
```

## US-3: strip editor metadata and shrink the file

```yaml
schema: 1
id: US-3
actor: designer exporting from an editor
goal: strip editor metadata and shrink the file
why: so that the shipped asset is small and still passes the check
status: built
accept:
  - gwt: Given an editor export with metadata, when it is fixed, then the editor namespaces and metadata are gone.
    test: test_editor_metadata_and_plain_doctype_are_removed
  - gwt: Given an optimiser that writes a script back, when svgward fix --optimize runs, then the second check refuses it.
    test: test_optimize_runs_the_command_and_checks_again
proof:
  cmd: uv run svgward fix FILE --optimize
```

## US-4: fail the build on an unsafe committed SVG

```yaml
schema: 1
id: US-4
actor: CI maintainer
goal: fail the build on an unsafe committed SVG
why: so that an unsafe asset never reaches the main branch
status: built
accept:
  - gwt: Given one clean and one unsafe file, when svgward check runs over both, then it exits 1 and counts one file with findings.
    test: test_check_cli_exit_codes
proof:
  cmd: uv run svgward check assets/*.svg
```

## US-5: check an SVG I wrote and read the result

```yaml
schema: 1
id: US-5
actor: AI agent
goal: check an SVG I wrote and read the result
why: so that I hand back only files that pass, without parsing text lines
status: built
accept:
  - gwt: Given clean, unsafe and refused files, when svgward check --json runs, then each file has a status and the object has schema_version.
    test: test_check_json_contract
  - gwt: Given an unsafe and a clean file, when svgward fix --json runs, then each file is fixed or clean.
    test: test_fix_json_contract
  - gwt: Given an agent, when svgward agent-help runs, then it prints the commands, exit codes and the --json shapes.
    test: test_agent_help_names_the_contract
proof:
  cmd: uv run svgward agent-help
```
