import os
import sys

import pytest


def main() -> None:
    args = [
        "-c",
        os.path.abspath("pyproject.toml"),
        "-p",
        "no:cacheprovider",
        f"--basetemp={os.environ['TEST_TMPDIR']}",
        f"--junitxml={os.environ['XML_OUTPUT_FILE']}",
        *sys.argv[1:],
    ]
    sys.exit(pytest.main(args))


if __name__ == "__main__":
    main()
