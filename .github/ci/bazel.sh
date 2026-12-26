#!/usr/bin/env bash
set -euo pipefail

startup=()
while [[ $# -gt 0 && "$1" == -* ]]; do
  startup+=("$1")
  shift
done
[[ $# -gt 0 ]] || exec "$CI_CACHE_DIR/bin/bazelisk-real" ${startup[@]+"${startup[@]}"}
command=$1
shift

case "$command" in
  build|test|run|coverage|fetch)
    remote=()
    if [[ -n "${BUILDBUDDY_ARTIFACTS_DIRECTORY:-}" ]]; then
      startup+=("--bazelrc=$GITHUB_WORKSPACE/.github/ci/buildbuddy.bazelrc")
      remote=(--config=ci)
      # Only post-merge builds may write the cache that main reads.
      if [[ "${GIT_PR_NUMBER:-}" == 0 && "${GIT_BRANCH:-}" == main ]]; then
        remote+=(--remote_upload_local_results)
      else
        remote+=(--remote_instance_name=pr --noremote_upload_local_results)
      fi
    fi
    contents_cache=()
    # Bazel 9 repository contents can retain LLVM symlinks into old agents.
    if [[ "${USE_BAZEL_VERSION%%.*}" -ge 9 ]]; then
      contents_cache=(--repo_contents_cache=)
    fi
    exec "$CI_CACHE_DIR/bin/bazelisk-real" ${startup[@]+"${startup[@]}"} "$command" \
      --repository_cache="$CI_CACHE_DIR/repository" \
      ${remote[@]+"${remote[@]}"} ${contents_cache[@]+"${contents_cache[@]}"} "$@"
    ;;
  *) exec "$CI_CACHE_DIR/bin/bazelisk-real" ${startup[@]+"${startup[@]}"} "$command" "$@" ;;
esac
