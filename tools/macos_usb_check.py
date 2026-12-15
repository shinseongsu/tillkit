"""Sample macOS USB registry entries without opening a USB device."""

import argparse
import plistlib
import subprocess
import time


def snapshot(vendor, product):
    raw = subprocess.check_output(
        ["/usr/sbin/ioreg", "-a", "-r", "-c", "IOUSBHostDevice", "-d", "1"]
    )
    return [
        node.get("IORegistryEntryID")
        for node in plistlib.loads(raw)
        if node.get("idVendor") == vendor and node.get("idProduct") == product
    ]


def summarize(samples):
    if not samples or not any(samples):
        return "absent"
    if any(len(row) > 1 for row in samples):
        return "multiple matches"
    if any(None in row for row in samples):
        return "missing registry ID"
    if not all(row == samples[0] for row in samples):
        return "changed"
    return "same registry entry"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("vid", type=lambda value: int(value, 16))
    parser.add_argument("pid", type=lambda value: int(value, 16))
    args = parser.parse_args()
    samples = []
    start = time.monotonic()
    try:
        for i in range(61):
            time.sleep(max(0, start + i * 0.5 - time.monotonic()))
            samples.append(snapshot(args.vid, args.pid))
    except (OSError, subprocess.CalledProcessError, plistlib.InvalidFileException):
        parser.exit(2, "Cannot read macOS USB registry.\n")
    result = summarize(samples)
    print(f"{result} ({sum(map(bool, samples))}/{len(samples)} samples with a match)")
    return 0 if result == "same registry entry" else 1


if __name__ == "__main__":
    raise SystemExit(main())
