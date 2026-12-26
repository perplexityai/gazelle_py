"""Exercise BuildBuddy cache selection at the Bazel process boundary."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


WRAPPER = Path(__file__).with_name("bazel.sh").resolve()
MAIN = {
    "BUILDBUDDY_ARTIFACTS_DIRECTORY": "/artifacts",
    "GIT_BRANCH": "main", "GIT_PR_NUMBER": "0",
}


class BazelWrapperTests(unittest.TestCase):
    def setUp(self):
        self.work = tempfile.TemporaryDirectory()
        self.addCleanup(self.work.cleanup)
        self.root = Path(self.work.name)
        (self.root / "bin").mkdir()
        bazel = self.root / "bin/bazelisk-real"
        bazel.write_text(f"#!{sys.executable}\nimport json, sys\nprint(json.dumps(sys.argv[1:]))\n")
        bazel.chmod(0o755)

    def run_bazel(self, changes, command=("--batch", "build", "//...")):
        environment = {key: value for key, value in os.environ.items() if key not in MAIN}
        result = subprocess.run(
            ["bash", str(WRAPPER), *command], text=True, capture_output=True, check=True,
            env=environment | {"CI_CACHE_DIR": str(self.root), "GITHUB_WORKSPACE": str(self.root),
                               "USE_BAZEL_VERSION": "9.0.0"} | changes)
        return json.loads(result.stdout)

    def test_only_main_pushes_write_the_shared_cache(self):
        arguments = self.run_bazel(MAIN)
        self.assertIn("--remote_upload_local_results", arguments)
        self.assertNotIn("--remote_instance_name=pr", arguments)
        for changes in (
            {"GIT_PR_NUMBER": "1"}, {"GIT_PR_NUMBER": ""}, {"GIT_BRANCH": "feature"},
            {"GIT_BRANCH": "gh-readonly-queue/main/pr-1"},
        ):
            with self.subTest(changes=changes):
                arguments = self.run_bazel(MAIN | changes)
                self.assertIn("--config=ci", arguments)
                self.assertIn("--remote_instance_name=pr", arguments)
                self.assertNotIn("--remote_upload_local_results", arguments)

    def test_builds_outside_buildbuddy_stay_local(self):
        arguments = self.run_bazel({})
        self.assertFalse([value for value in arguments if "remote" in value or "--config" in value])
        self.assertEqual((arguments[0], arguments[-1]), ("--batch", "//..."))

    def test_other_commands_pass_through(self):
        self.assertEqual(self.run_bazel(MAIN, ("version",)), ["version"])


if __name__ == "__main__":
    unittest.main()
