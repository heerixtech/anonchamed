"""Load an isolated WSL2 replica from fresh Windows resource readers."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import math
from pathlib import Path
import re
import runpy
from statistics import median
import subprocess
from threading import Event
import tempfile
import time
from types import SimpleNamespace


PROBE = runpy.run_path(str(Path(__file__).with_name("phase8-probe.py")))
HIDDEN = getattr(subprocess, "CREATE_NO_WINDOW", 0)
MIB = 1024 * 1024
SUPERVISOR = """
import json, os, pathlib, subprocess, sys

process = subprocess.Popen(sys.argv[1:], stdin=subprocess.DEVNULL, stdout=sys.stderr)
proc = pathlib.Path('/proc') / str(process.pid)
try:
    for line in sys.stdin:
        port = int(line)
        stat = (proc / 'stat').read_text().rsplit(')', 1)[-1].split()
        status = dict(line.split(':', 1) for line in (proc / 'status').read_text().splitlines())
        tcp = pathlib.Path('/proc/net/tcp').read_text().splitlines()[1:]
        linked = sum(int(row[1].split(':')[1], 16) == port and row[3] == '01'
                     for row in (line.split() for line in tcp))
        receive = pathlib.Path('/sys/class/net/lo/statistics/rx_bytes')
        transmit = pathlib.Path('/sys/class/net/lo/statistics/tx_bytes')
        print(json.dumps(dict(cpu_seconds=(int(stat[11])+int(stat[12]))/os.sysconf('SC_CLK_TCK'),
                              peak_rss_kib=int(status['VmHWM'].split()[0]), established=linked,
                              lo_rx_bytes=int(receive.read_text()), lo_tx_bytes=int(transmit.read_text()))),
              flush=True)
finally:
    if process.poll() is None:
        process.terminate()
    process.wait(timeout=10)
"""


class Replica:
    def __init__(self, command, supervisor, binary, store, port, log):
        self.log = log
        with log.open("w", encoding="utf-8") as errors:
            self.process = subprocess.Popen(
                [*command, "python3", "-u", supervisor, binary, "--data-dir", store, "serve",
                 "--listen", f"/ip4/127.0.0.1/tcp/{port}"],
                stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=errors,
                text=True, encoding="utf-8", creationflags=HIDDEN,
            )

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.stop()

    def address(self):
        end = time.monotonic() + 20
        while time.monotonic() < end:
            text = self.log.read_text(encoding="utf-8", errors="replace")
            match = re.search(r"(?m)^LISTEN (\S+)", text)
            if match:
                return match[1]
            if self.process.poll() is not None:
                break
            time.sleep(0.1)
        raise RuntimeError(f"Replica did not listen. See {self.log}.")

    def stats(self, port):
        self.process.stdin.write(f"{port}\n")
        self.process.stdin.flush()
        return json.loads(self.process.stdout.readline())

    def stop(self):
        if self.process.poll() is None:
            self.process.stdin.close()
            self.process.wait(timeout=20)


def measure(replica, port, reader, workers, seconds):
    before = replica.stats(port)
    started = time.monotonic()
    deadline = started + seconds

    def stream():
        samples = []
        while time.monotonic() < deadline:
            samples.append(PROBE["read_once"](reader))
        return samples

    with ThreadPoolExecutor(max_workers=workers) as pool:
        samples = [sample for batch in pool.map(lambda _: stream(), range(workers)) for sample in batch]
    duration = time.monotonic() - started
    after = replica.stats(port)
    timings = sorted(sample["seconds"] for sample in samples if sample["result"] == "verified")
    if not timings:
        raise RuntimeError("Steady load did not return a verified object.")
    return dict(
        concurrency=workers, elapsed_seconds=round(duration, 3), verified=len(timings),
        timeouts=len(samples) - len(timings), p95_seconds=timings[math.ceil(len(timings) * 0.95) - 1],
        median_seconds=round(median(timings), 3),
        payload_mib_per_second=round(len(timings) * reader.bytes / MIB / duration, 3),
        guest_cpu_seconds=round(after["cpu_seconds"] - before["cpu_seconds"], 3),
        guest_peak_rss_kib=after["peak_rss_kib"],
        guest_loopback_rx_bytes=after["lo_rx_bytes"] - before["lo_rx_bytes"],
        guest_loopback_tx_bytes=after["lo_tx_bytes"] - before["lo_tx_bytes"],
    )


def interrupt(replica, port, reader, workers):
    launched = [Event() for _ in range(workers)]
    with ThreadPoolExecutor(max_workers=workers) as pool:
        pending = [pool.submit(PROBE["read_once"], reader, event.set) for event in launched]
        if not all(event.wait(5) for event in launched):
            raise RuntimeError("The Windows readers did not start.")
        deadline = time.monotonic() + 5
        connections = 0
        while not connections and time.monotonic() < deadline:
            connections = replica.stats(port)["established"]
            if not connections:
                time.sleep(0.02)
        in_flight = sum(not item.done() for item in pending)
        if not connections or not in_flight:
            raise RuntimeError("No active reader connections were observed at the time of the cut.")
        replica.stop()
        results = [item.result() for item in pending]
    unavailable = sum(item["result"] == "unavailable" for item in results)
    if not unavailable:
        raise RuntimeError("The cut did not interrupt a read.")
    return dict(established_at_cut=connections, in_flight_at_cut=in_flight,
                timeouts=unavailable, verified=len(results) - unavailable)


def exercise(args, root):
    wsl = ["wsl.exe", "-d", args.distro, "--"]

    def guest(*command):
        return subprocess.check_output([*wsl, *command], creationflags=HIDDEN, timeout=30).decode().strip()

    def guest_path(path):
        return guest("wslpath", "-a", path.as_posix())

    store = guest("mktemp", "-d", "/var/tmp/anonchamed-load-replica.XXXXXXXX")
    fixture = root / "fixture.bin"
    fixture.write_bytes(bytes(range(256)) * (MIB // 256))
    digest = hashlib.sha256(fixture.read_bytes()).hexdigest()
    if guest(args.replica, "--data-dir", store, "add", guest_path(fixture)) != digest:
        raise RuntimeError("The VM imported a different object.")
    node_key = guest(args.replica, "--data-dir", store, "registration-proof", "11" * 32, "22" * 32, "0", "1").split()[0]
    script = root / "supervisor.py"
    script.write_text(SUPERVISOR, encoding="utf-8")
    supervisor = guest_path(script)
    with Replica(wsl, supervisor, args.replica, store, 0, root / "replica.log") as replica:
        address = replica.address()
        peer_id = PROBE["validate_peer"](address)
        port = int(address.split("/")[4])
        reader = SimpleNamespace(node=args.reader, peer=address, peer_id=peer_id,
                                 node_key=node_key, digest=digest, bytes=MIB, timeout=8)
        if PROBE["read_once"](reader)["result"] != "verified":
            raise RuntimeError("Baseline retrieval failed.")
        phases = []
        for workers in args.concurrency:
            result = measure(replica, port, reader, workers, args.seconds)
            print(json.dumps(result), flush=True)
            phases.append(result)
        interruption = interrupt(replica, port, reader, args.concurrency[-1])
        print(json.dumps(interruption), flush=True)
    resumed = time.monotonic()
    with Replica(wsl, supervisor, args.replica, store, port, root / "restart.log") as restarted:
        if restarted.address() != address:
            raise RuntimeError("Replica address or identity changed on restart.")
        with ThreadPoolExecutor(max_workers=args.concurrency[-1]) as pool:
            recovered = list(pool.map(lambda _: PROBE["read_once"](reader), range(args.concurrency[-1])))
        if any(item["result"] != "verified" for item in recovered):
            raise RuntimeError("A post-restart reader failed to verify the object.")
        recovery_seconds = round(time.monotonic() - resumed, 3)
    return dict(distro=args.distro, digest=digest, bytes=MIB, steady=phases,
                interruption=interruption, recovered=len(recovered),
                restart_and_recovery_seconds=recovery_seconds)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--distro", default="Ubuntu-24.04")
    parser.add_argument("--replica", required=True, help="Absolute path to the native Linux resource-node binary")
    parser.add_argument("--reader", required=True, type=Path, help="Windows resource-node executable")
    parser.add_argument("--concurrency", nargs="+", type=int, default=[4, 8])
    parser.add_argument("--seconds", type=int, default=20, help="Steady run interval per concurrency level")
    args = parser.parse_args()
    if not (1 <= len(args.concurrency) <= 3 and all(2 <= n <= 8 for n in args.concurrency)
            and 8 <= args.seconds <= 120):
        parser.error("Choose up to three concurrency levels of 2–8 readers and 8–120 seconds per level.")
    args.reader = args.reader.resolve(strict=True)
    root = Path(tempfile.mkdtemp(prefix="anonchamed-wsl-load-"))
    print(f"Evidence directory: {root}", flush=True)
    report = exercise(args, root)
    evidence = json.dumps(report, indent=2)
    (root / "report.json").write_text(evidence + "\n", encoding="utf-8")
    print(evidence, flush=True)


if __name__ == "__main__":
    main()
