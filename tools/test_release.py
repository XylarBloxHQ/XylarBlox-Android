import os
from pathlib import Path
import re
import subprocess
import unittest


ROOT = Path(__file__).resolve().parents[1]


def package_version(tag):
    return subprocess.run(
        ["bash", "packaging/version.sh"],
        cwd=ROOT,
        env={**os.environ, "GITHUB_REF": f"refs/tags/{tag}"},
        capture_output=True,
        text=True,
    )


class ReleaseTests(unittest.TestCase):
    def test_tag_matches_manifest_and_asset_version(self):
        manifest = (ROOT / "Cargo.toml").read_text()
        version = re.search(r'^version = "([0-9.]+)"$', manifest, re.M)[1]
        tagged = package_version(f"v{version}")
        self.assertEqual(tagged.returncode, 0, tagged.stderr)
        self.assertIn(f"XYLARBLOX_ANDROID_DESCRIBE={version}", tagged.stdout.splitlines())
        for invalid in [f"v{version}-beta", f"v{version}.1", "vother"]:
            self.assertNotEqual(package_version(invalid).returncode, 0)

    def test_distribution_includes_licences(self):
        for name in [
            "LICENSE",
            "NOTICE",
            "THIRD-PARTY-NOTICES.md",
            "crates/xylarblox-protocol/LICENSE-MIT",
            "crates/xylarblox-protocol/LICENSE-APACHE",
        ]:
            self.assertTrue((ROOT / name).read_text().strip())
        self.assertIn("XylarBlox Android", (ROOT / "NOTICE").read_text())
        self.assertIn("GNU GENERAL PUBLIC LICENSE", (ROOT / "LICENSE").read_text())


if __name__ == "__main__":
    unittest.main()
