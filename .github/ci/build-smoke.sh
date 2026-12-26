#!/usr/bin/env bash
set -euo pipefail
source .github/ci/setup.sh
python3 -B .github/ci/artifacts_test.py
for platform in linux-amd64 darwin-arm64 windows-amd64; do
  case "$platform" in
    linux-amd64) target_platform=@rules_rs//rs/platforms:x86_64-unknown-linux-gnu ;;
    darwin-arm64) target_platform=@rules_rs//rs/platforms:aarch64-apple-darwin ;;
    windows-amd64) target_platform=@rules_rs//rs/platforms:x86_64-pc-windows-gnullvm ;;
  esac
  echo "--- Build $platform binaries"
  target_flags=(--use_target_platform_for_tests "--platforms=$target_platform")
  bazelisk build "${target_flags[@]}" //.github/ci:smoke_archive
  archive=$(bazelisk cquery "${target_flags[@]}" --output=files //.github/ci:smoke_archive)
  directory="$PWD/.ci-artifacts/smoke/$USE_BAZEL_VERSION/$platform"
  mkdir -p "$directory"
  tar -xzf "$archive" -C "$directory"
  python3 .github/ci/artifacts.py pack "$directory" "$platform"
done
