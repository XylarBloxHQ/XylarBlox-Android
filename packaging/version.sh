#!/usr/bin/env bash
# Derive a *package* version from `git describe`, and print it as shell
# assignments.
#
# **This is not where the window title's version comes from, and this comment
# used to say it was.** It claimed AGENTS.md named `git describe --tags
# --always --dirty` as the source for both; the title's version is
# `Cargo.toml`'s and has been since crates/xylarblox-host-core/build.rs stopped
# computing one. What that build script still takes from here is
# `XYLARBLOX_ANDROID_GIT_SHA`, the provenance half, which the deb and AppImage scripts
# export as printed below and the rpm spec derives the same way.
#
# A package version needs something the manifest cannot give it: dpkg, rpm and
# pacman all compare versions to decide whether an upgrade is an upgrade, so
# two builds cut between one tag and the next must order, and a bare 0.14.0
# repeated does not. That is what the distance-from-tag component is for, and
# it is why this file keeps deriving from `git describe` rather than reading
# the manifest.
#
# Printed rather than exported, so this is meant to be evaluated rather than
# sourced or run for effect:
#
#     eval "$(packaging/version.sh)"
#     echo "$XYLARBLOX_ANDROID_VERSION"
#
# That is a deliberate choice over `source`-ing it: a sourced script that
# forgets to `export` leaves the caller with nothing and no error, and one
# that changes `set -e` underneath a caller's own shell options is a footgun
# for exactly the reason this project's own justfile avoids it. `eval` fails
# loudly if this script fails, because a broken command substitution with
# `set -e` upstream stops the pipeline.
#
# packaging/rpm/make-srpm.sh carries its own copy of this derivation rather
# than calling this script. That script already works and is exercised by
# Copr builds; reworking it to share this file was judged not worth the risk
# to something that already ships. If you change the transform here, check
# whether make-srpm.sh's needs the same fix -- they are two implementations of
# one idea and can drift.
#
# Sets:
#   XYLARBLOX_ANDROID_DESCRIBE   the raw `git describe --tags --long` string with the
#                      leading v stripped, e.g. 0.7.0-37-gcbd53e5. Used to name
#                      the AppImage and to build the .deb and .rpm versions.
#                      It once fed a XYLARBLOX_ANDROID_BUILD_VERSION that no longer
#                      exists; nothing reads that variable now.
#   XYLARBLOX_ANDROID_VERSION    the tag alone, e.g. 0.7.0
#   XYLARBLOX_ANDROID_COMMITS    commits since that tag; 0 at an exact tag
#   XYLARBLOX_ANDROID_SHORTHASH  the abbreviated commit, e.g. cbd53e5
#   XYLARBLOX_ANDROID_GIT_SHA    the same, and empty at a clean exact tag: a release
#                      shows no commit, and the launcher calls a build with one
#                      Nightly. An edited tree adds -dirty, as build.rs does
set -euo pipefail

# Before the first tag there is only the manifest's version and the commit.
describe=$(git describe --tags --long --abbrev=7 2>/dev/null) \
    || describe="v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)-$(git rev-list --count HEAD)-g$(git rev-parse --short=7 HEAD)"
case "$describe" in
    v*) ;;
    *)
        echo "expected a v-prefixed tag reachable from HEAD, got '$describe' -- fetch tags (git fetch --tags) or check out a release" >&2
        exit 1
        ;;
esac

version=${describe#v}; version=${version%%-*}
rest=${describe#v${version}-}
commits=${rest%%-*}
shorthash=${rest#*-g}

package=${describe#v}
if [[ ${GITHUB_REF:-} == refs/tags/v* ]]; then
    manifest=$(sed -n 's/^version = "\([0-9.]*\)"/\1/p' Cargo.toml | head -1)
    if [[ ! $manifest =~ ^[0-9]+\.[0-9]+\.[0-9]+$ || $GITHUB_REF != "refs/tags/v$manifest" ]]; then
        echo "Expected refs/tags/v$manifest, got $GITHUB_REF" >&2
        exit 1
    fi
    package=$manifest
fi
printf 'XYLARBLOX_ANDROID_DESCRIBE=%s\n' "$package"
printf 'XYLARBLOX_ANDROID_VERSION=%s\n' "$version"
printf 'XYLARBLOX_ANDROID_COMMITS=%s\n' "$commits"
printf 'XYLARBLOX_ANDROID_SHORTHASH=%s\n' "$shorthash"
sha=$shorthash
if [ -n "$(git status --porcelain --untracked-files=no --ignore-submodules=dirty)" ]; then
    sha=$sha-dirty
elif [ "$commits" = 0 ]; then
    sha=
fi
printf 'XYLARBLOX_ANDROID_GIT_SHA=%s\n' "$sha"
