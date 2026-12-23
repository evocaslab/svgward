#!/usr/bin/env bash
# Tag a release. Run it as `just release <version> [push]`, which runs the gate (`just q-check`) first.
# Usage: scripts/release.sh <version> [push]
#   <version>  e.g. 0.3.0, no "v"; must equal the version in Cargo.toml ([workspace.package])
#   push       also push the tag to origin, which starts the build-only release workflow
# Refuses unless: on main, clean tree, HEAD equals origin/main, the tag is free and CHANGELOG.md has a
# "## <version> - <date>" section. It publishes nothing (AGENTS.md).
set -euo pipefail

die() {
    echo "release: $1" >&2
    exit 1
}

version="${1:-}"
push="${2:-}"
if [[ ! "${version}" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || [[ -n "${push}" && "${push}" != push ]]; then
    echo "usage: scripts/release.sh <X.Y.Z> [push]" >&2
    exit 2
fi
tag="v${version}"

cd "$(git rev-parse --show-toplevel)"
branch="$(git branch --show-current)"
[[ "${branch}" == main ]] || die "not on main"
changes="$(git status --porcelain)"
[[ -z "${changes}" ]] || die "the tree has uncommitted changes"
git fetch --quiet origin main --tags
head="$(git rev-parse HEAD)"
remote="$(git rev-parse origin/main)"
[[ "${head}" == "${remote}" ]] || die "main differs from origin/main"
if git rev-parse --quiet --verify "refs/tags/${tag}" >/dev/null; then
    die "tag ${tag} exists"
fi
grep -q "^version = \"${version//./\\.}\"\$" Cargo.toml ||
    die "Cargo.toml ([workspace.package]) does not have version ${version}"
grep -Eq "^## (\[${version//./\\.}\]|${version//./\\.}) - " CHANGELOG.md || die "CHANGELOG.md has no '## ${version} - <date>' section"

git tag -a "${tag}" -m "Release ${tag}"
echo "release: created tag ${tag} on ${head}"
if [[ "${push}" == push ]]; then
    git push origin "${tag}"
    echo "release: pushed ${tag}"
else
    echo "release: not pushed; run: git push origin ${tag}"
fi
