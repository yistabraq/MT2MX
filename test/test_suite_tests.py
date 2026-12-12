"""Focused tests for scenario discovery in test_scenarios.py."""

import json
import tempfile
import unittest
from pathlib import Path

from test_scenarios import ScenarioManager


class ScenarioManagerTests(unittest.TestCase):
    def test_resolves_configured_relative_package_path(self):
        with tempfile.TemporaryDirectory() as temporary_directory:
            root = Path(temporary_directory)
            package = root / "package"
            scenarios = package / "scenarios"
            scenarios.mkdir(parents=True)
            (scenarios / "index.json").write_text(json.dumps({
                "outgoing": [{
                    "id": "mt103_standard",
                    "source": "MT103",
                    "target": "pacs.008",
                }],
                "incoming": [],
            }))
            config = root / "mt2mx.config.json"
            config.write_text(json.dumps({
                "packages": [{"path": "package", "enabled": True}],
            }))

            manager = ScenarioManager(config)

            self.assertEqual(manager.discover_message_types()["MT"], ["MT103"])
            self.assertEqual(
                manager.load_scenarios_for_type("MT103")[0]["id"],
                "mt103_standard",
            )


if __name__ == "__main__":
    unittest.main()