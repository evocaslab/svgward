import 'just/quality.just'

default:
    @just --list

# Cut a release: the gate first, then an annotated tag `v<version>` on a clean main (`push` also pushes the tag).
[group('release')]
release version push="": q-check
    scripts/release.sh "{{version}}" "{{push}}"
