#!/usr/bin/env bash
set -euo pipefail
source .github/ci/setup.sh

case "${1:-}" in
  test)
    bazelisk test //...
    ;;
  examples)
    for example in basic composite edge_cases file_mode project_mode naming_conventions; do
      echo "--- examples/$example"
      (
        cd "examples/$example"
        bazelisk test //...
        bazelisk run //:gazelle -- update -mode=diff
      )
    done
    # Analysis catches cross-platform toolchain regressions without linking.
    cd examples/cross_compile
    for triple in aarch64-apple-darwin x86_64-apple-darwin \
      aarch64-pc-windows-gnullvm x86_64-pc-windows-gnullvm; do
      echo "--- --platforms=$triple"
      bazelisk build --nobuild "--platforms=@rules_rs//rs/platforms:$triple" //:gazelle_bin
    done
    ;;
  *) echo 'Unknown CI suite' >&2; exit 1 ;;
esac
