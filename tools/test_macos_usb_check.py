import plistlib
import unittest
from unittest.mock import patch

from macos_usb_check import snapshot, summarize


class RegistryTests(unittest.TestCase):
    def test_sample_sequences(self):
        cases = [
            ([[1], [1]], "same registry entry"),
            ([[], []], "absent"),
            ([[1], [], [1]], "changed"),
            ([[], [1]], "changed"),
            ([[1], [2]], "changed"),
            ([[1, 2]], "multiple matches"),
            ([[None]], "missing registry ID"),
        ]
        for samples, expected in cases:
            with self.subTest(samples=samples):
                self.assertEqual(summarize(samples), expected)

    @patch("macos_usb_check.subprocess.check_output")
    def test_filters_both_ids(self, read):
        read.return_value = plistlib.dumps([
            dict(idVendor=1, idProduct=2, IORegistryEntryID=7),
            dict(idVendor=2, idProduct=2, IORegistryEntryID=8),
            dict(idVendor=1, idProduct=3, IORegistryEntryID=9),
        ])
        self.assertEqual(snapshot(1, 2), [7])


if __name__ == "__main__":
    unittest.main()
