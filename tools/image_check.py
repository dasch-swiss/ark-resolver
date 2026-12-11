#!/usr/bin/env python3

import glob
import importlib.util
import os
import sys

failures = []


def check(name, condition):
    status = "PASS" if condition else "FAIL"
    print(f"{status}: {name}")
    if not condition:
        failures.append(name)


check("entrypoint interpreter exists", os.path.exists(sys.executable))

sys.path[:0] = [
    "/app/ark_resolver_bin.runfiles/_main",
    *glob.glob("/app/ark_resolver_bin.runfiles/*/site-packages"),
]

try:
    import ark_resolver._rust  # noqa: F401
    import httptools  # noqa: F401
    import sanic  # noqa: F401
    import uvloop  # noqa: F401

    check("import ark_resolver._rust, sanic, uvloop, httptools", True)
except ImportError as e:
    check(f"import ark_resolver._rust, sanic, uvloop, httptools ({e})", False)

check("pip is not importable", importlib.util.find_spec("pip") is None)
check("wheel is not importable", importlib.util.find_spec("wheel") is None)
check("ensurepip is not importable", importlib.util.find_spec("ensurepip") is None)

check("healthcheck binary is executable", os.access("/app/healthcheck", os.X_OK))
check("ca-certificates.crt exists", os.path.exists("/etc/ssl/certs/ca-certificates.crt"))
check("zoneinfo exists", os.path.isdir("/usr/share/zoneinfo"))

DISTROLESS_NONROOT_UID = 65532
check("runs as uid 65532", os.getuid() == DISTROLESS_NONROOT_UID)

if failures:
    print(f"\n{len(failures)} check(s) failed: {', '.join(failures)}")
    sys.exit(1)

print("\nall checks passed")
sys.exit(0)
