"""Measure fresh verified retrievals from one resource peer in the testnet."""

import argparse
from datetime import datetime, timezone
import hashlib
import ipaddress
import json
from pathlib import Path
import re
import secrets
import subprocess
import tempfile
import time


DIGEST = re.compile(r"[0-9a-f]{64}")
PEER = re.compile(r"/(ip4|ip6)/([^/]+)/tcp/([0-9]{1,5})/p2p/([1-9A-HJ-NP-Za-km-z]{32,80})")
STAGES = {"baseline": True, "source-down": True, "all-down": False, "replica-back": True}
HIDDEN = getattr(subprocess, "CREATE_NO_WINDOW", 0)


def validate_peer(address):
    match = PEER.fullmatch(address)
    if not match:
        raise ValueError("Expected an IP/TCP multiaddress with a peer ID.")
    version, host, port, peer_id = match.groups()
    ip = ipaddress.ip_address(host)
    if (str(ip.version) != version[-1] or not 1 <= int(port) <= 65535
            or ip.is_unspecified or ip.is_multicast or not (ip.is_loopback or ip.is_private)):
        raise ValueError("Use a concrete address on the private test network.")
    return peer_id


def read_once(args, on_start=None):
    challenge = secrets.token_hex(32)
    with tempfile.TemporaryDirectory(prefix="anonchamed-testnet-reader-") as directory:
        started = time.monotonic()
        with subprocess.Popen([
            str(args.node), "--data-dir", directory, "verify-retrieval",
            "--timeout-seconds", str(args.timeout), args.peer, args.node_key,
            challenge, args.digest, str(args.bytes),
        ], stdout=subprocess.PIPE, stderr=subprocess.PIPE, creationflags=HIDDEN) as run:
            try:
                if on_start is not None:
                    on_start()
                stdout, stderr = run.communicate(timeout=args.timeout + 8)
            except BaseException:
                run.kill()
                run.communicate()
                raise
        elapsed = round(time.monotonic() - started, 3)
        evidence = Path(directory) / "objects" / args.digest
        if run.returncode == 0:
            verified = stdout.decode().strip().split()
            if verified != ["ATTEST", challenge, args.digest, str(args.bytes), args.peer_id]:
                raise ValueError("The response does not match the requested peer and object.")
            actual = evidence.read_bytes()
            if len(actual) != args.bytes or hashlib.sha256(actual).hexdigest() != args.digest:
                raise ValueError("Retrieved bytes do not match the expected content.")
            return {"seconds": elapsed, "result": "verified"}
        if evidence.exists() or b"timed out verifying" not in stderr:
            raise ValueError(stderr.decode(errors="replace").strip() or "Retrieval failed.")
        return {"seconds": elapsed, "result": "unavailable"}


def sample(args):
    measurement = read_once(args)
    if (measurement["result"] == "verified") != STAGES[args.stage]:
        raise ValueError("Retrieval outcome did not match the selected stage.")
    return measurement


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--node", required=True, type=Path)
    parser.add_argument("--peer", required=True)
    parser.add_argument("--node-key", required=True)
    parser.add_argument("--digest", required=True)
    parser.add_argument("--bytes", required=True, type=int)
    parser.add_argument("--stage", required=True, choices=STAGES)
    parser.add_argument("--samples", type=int, default=1)
    parser.add_argument("--interval", type=int, default=2, help="Seconds between samples")
    parser.add_argument("--timeout", type=int, default=15, help="Seconds allowed per retrieval")
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    try:
        args.node = args.node.resolve(strict=True)
        args.peer_id = validate_peer(args.peer)
        if not DIGEST.fullmatch(args.digest) or not DIGEST.fullmatch(args.node_key):
            raise ValueError("Expected lowercase SHA-256 and public node key hex.")
        if not (1 <= args.bytes <= 1024 * 1024 and 1 <= args.samples <= 120
                and 1 <= args.interval <= 60 and 1 <= args.timeout <= 120):
            raise ValueError("Bytes, sample count, interval, or timeout are outside the probe limits.")
        if args.out.exists():
            raise ValueError("Choose a new report path.")
        started = datetime.now(timezone.utc).isoformat()
        measurements = []
        for index in range(args.samples):
            if index:
                time.sleep(args.interval)
            measurements.append(sample(args))
        report = dict(stage=args.stage, started_utc=started, peer=args.peer, node_key=args.node_key,
                      digest=args.digest, bytes=args.bytes, samples=measurements)
        with args.out.open("x", encoding="utf-8") as stream:
            json.dump(report, stream, indent=2)
            stream.write("\n")
        print(f"{args.stage}: {len(measurements)} {measurements[0]['result']} sample(s)")
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        parser.exit(1, f"{error}\n")


if __name__ == "__main__":
    main()
