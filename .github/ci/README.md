# CI

BuildBuddy Workflows runs the Bazel 8/9 test and examples suites from
[`buildbuddy.yaml`](../../buildbuddy.yaml). BuildBuddy supplies credentials to
its own runs, so the repository stores no BuildBuddy keys.

GitHub Actions runs hook checks, cross-builds Linux, macOS and Windows binaries
without a remote cache, then runs them on native hosts. Native jobs verify the
commit, run attempt, repository, platform and SHA-256, and never compile.
`CI` fails if any of these jobs or any BuildBuddy action fails or is missing.

`CI` waits up to 90 minutes for BuildBuddy. After rerunning a failed BuildBuddy
action, rerun the failed GitHub Actions jobs too.

Pull requests and merge queues use a separate remote cache from `main`; only
post-merge builds write the cache `main` reads. Bazel 9 repository contents
caches stay disabled because LLVM repositories can retain absolute symlinks.

Releases require successful main CI at the exact tagged commit. Publishing stays
in GitHub Actions. Releases package Git source with `git archive`; they do not
compile with Bazel or read the shared action cache. If compiled release
artifacts are added, build them outside the CI cache.
