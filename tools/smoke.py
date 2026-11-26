#!/usr/bin/env python3
"""Smoke test against a running device: switches through every mode and checks /api/status.

usage: python tools/smoke.py [http://rigol-check.local]   (or: mise run smoke -- http://<ip>)
Leaves the device idle. Needs only the Python standard library.
"""
import json
import sys
import time
import urllib.error
import urllib.request

BASE = (sys.argv[1] if len(sys.argv) > 1 else "http://rigol-check.local").rstrip("/")


def call(method, path, body=None):
    data = json.dumps(body).encode() if body is not None else None
    req = urllib.request.Request(BASE + path, data=data, method=method, headers={"Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(req, timeout=5) as r:
            return r.status, json.load(r)
    except urllib.error.HTTPError as e:
        return e.code, json.load(e)


def main():
    failures = []
    _, api = call("GET", "/api")
    for mode in api["modes"]:
        code, st = call("PUT", "/api/mode", {"mode": mode})
        time.sleep(1.0)
        _, st = call("GET", "/api/status")
        ok = code == 200 and st["mode"] == mode and st["last_error"] is None and st.get("applied", True)
        # pwm runs in hardware and counts no frames; idle sends nothing
        if mode not in ("idle", "pwm"):
            ok = ok and st["frames_sent"] > 0
        print(f"{'OK ' if ok else 'NG '} {mode:9} frames={st['frames_sent']:<8} {st['last_error'] or st['description']}")
        if not ok:
            failures.append(mode)

    code, err = call("PUT", "/api/mode", {"mode": "uart", "params": {"baud": 1}})
    ok = code == 400 and err.get("field") == "baud"
    print(f"{'OK ' if ok else 'NG '} invalid params rejected: {err}")
    if not ok:
        failures.append("validation")

    call("POST", "/api/stop")
    print("FAILED: " + ", ".join(failures) if failures else "all passed")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
