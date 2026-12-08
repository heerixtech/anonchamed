"""Exercise validator partitions and resource replicas on Windows loopback."""

import argparse
from contextlib import ExitStack
import hashlib
import json
from pathlib import Path
import re
import socket
import subprocess
import tempfile
import threading
import time
from urllib.request import ProxyHandler, Request, build_opener


HIDDEN = getattr(subprocess, "CREATE_NO_WINDOW", 0)
LOCAL_RPC = build_opener(ProxyHandler({}))


def free_ports(count):
    with ExitStack() as stack:
        sockets = [stack.enter_context(socket.socket()) for _ in range(count)]
        for listener in sockets:
            listener.bind(("127.0.0.1", 0))
        return [listener.getsockname()[1] for listener in sockets]


def rpc_reply(port, method, *params):
    body = json.dumps({"jsonrpc": "2.0", "id": 1, "method": method, "params": params})
    request = Request(f"http://127.0.0.1:{port}", body.encode(), {"Content-Type": "application/json"})
    with LOCAL_RPC.open(request, timeout=3) as response:
        return json.load(response)


def rpc(port, method, *params):
    result = rpc_reply(port, method, *params)
    if "error" in result:
        raise RuntimeError(f"{method}: {result['error']}")
    return result["result"]


def wait(check, label, timeout=95):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        try:
            answer = check()
            if answer:
                return answer
        except OSError:
            pass
        time.sleep(0.5)
    raise RuntimeError(f"Timed out waiting for {label}")


def close(socket_handle):
    try:
        socket_handle.shutdown(socket.SHUT_RDWR)
    except OSError:
        pass
    socket_handle.close()


class Link:
    """Forward only between known loopback endpoints and close all streams on a cut."""

    def __init__(self, upstream):
        self.lock = threading.Lock()
        self.connections = set()
        self.listener = socket.socket()
        self.listener.bind(("127.0.0.1", 0))
        self.listener.listen()
        self.port = self.listener.getsockname()[1]
        self.upstream = upstream
        self.enabled = True
        self.stopped = False
        self.thread = threading.Thread(target=self.accept, daemon=True)
        self.thread.start()

    def accept(self):
        while not self.stopped:
            try:
                incoming, _ = self.listener.accept()
            except OSError:
                return
            with self.lock:
                if not self.enabled:
                    close(incoming)
                    continue
                try:
                    outgoing = socket.create_connection(("127.0.0.1", self.upstream), timeout=1)
                    outgoing.settimeout(None)
                except OSError:
                    close(incoming)
                    continue
                pair = (incoming, outgoing)
                self.connections.add(pair)
            for source, target in (pair, pair[::-1]):
                threading.Thread(target=self.relay, args=(source, target, pair), daemon=True).start()

    def relay(self, source, target, pair):
        try:
            while data := source.recv(65_536):
                target.sendall(data)
        except OSError:
            pass
        finally:
            with self.lock:
                if pair in self.connections:
                    self.connections.remove(pair)
                    for stream in pair:
                        close(stream)

    def set_enabled(self, enabled):
        with self.lock:
            self.enabled = enabled
            if not enabled:
                for pair in self.connections:
                    for stream in pair:
                        close(stream)
                self.connections.clear()

    def stop(self):
        self.stopped = True
        self.set_enabled(False)
        close(self.listener)
        self.thread.join(timeout=2)


def stop(process):
    if process.poll() is None:
        process.terminate()
        process.wait(timeout=20)


def launch(stack, path, command, log):
    with (path / log).open("wb") as stream:
        process = subprocess.Popen(command, stdout=stream, stderr=subprocess.STDOUT, creationflags=HIDDEN)
    stack.callback(stop, process)
    return process


def peer_id(node, key):
    result = subprocess.run(
        [node, "key", "generate-node-key", "--file", str(key)], capture_output=True,
        check=True, timeout=15, creationflags=HIDDEN,
    )
    return re.search(rb"\b12D3Koo[A-Za-z0-9]+\b", result.stderr)[0].decode()


def height(port, finalized=False):
    arguments = (rpc(port, "chain_getFinalizedHead"),) if finalized else ()
    return int(rpc(port, "chain_getHeader", *arguments)["number"], 16)


def common_finalized(ports):
    common = min(height(port, True) for port in ports)
    hashes = [rpc(port, "chain_getBlockHash", common) for port in ports]
    if not hashes[0] or hashes[0] != hashes[1]:
        raise AssertionError(f"Finalized hashes differed at height {common}: {hashes}")
    return common


def counters(powershell, processes):
    ids = ",".join(str(process.pid) for process in processes)
    output = subprocess.check_output(
        [powershell, "-NoProfile", "-NonInteractive", "-Command",
         f"Get-Process -Id {ids} | Select-Object Id,CPU,WorkingSet64,PrivateMemorySize64 | ConvertTo-Json -Compress"],
        timeout=15, creationflags=HIDDEN,
    )
    return {row["Id"]: row for row in json.loads(output)}


def disk_bytes(path):
    return sum(file.stat().st_size for file in path.rglob("*") if file.is_file())


def executable(value):
    return str(Path(value).resolve(strict=True))


def local_raw_spec(value):
    try:
        path = Path(value).resolve(strict=True)
        document = json.loads(path.read_text(encoding="utf-8-sig"))
    except (OSError, ValueError) as error:
        raise argparse.ArgumentTypeError(str(error)) from error
    if not isinstance(document, dict) or document.get("bootNodes") != []:
        raise argparse.ArgumentTypeError("the loopback chain spec must have an empty bootNodes list")
    genesis = document.get("genesis")
    if not isinstance(genesis, dict) or not isinstance(genesis.get("raw"), dict):
        raise argparse.ArgumentTypeError("the loopback chain spec must contain raw genesis storage")
    return str(path)


def exercise(node, powershell, root, chain="local", network_backend=None):
    tcp_a, tcp_b, rpc_a, rpc_b = free_ports(4)
    rpcs = (rpc_a, rpc_b)
    alice = root / "alice-network-key"
    bob = root / "bob-network-key"
    keys = (alice, bob)
    peers = (peer_id(node, alice), peer_id(node, bob))
    with ExitStack() as children:
        links = (Link(tcp_a), Link(tcp_b))
        for link in links:
            children.callback(link.stop)
        addresses = [f"/ip4/127.0.0.1/tcp/{link.port}/p2p/{peer}" for link, peer in zip(links, peers)]

        def start(index, suffix):
            authority = ("alice", "bob")[index]
            command = [
                node, "--chain", chain, f"--{authority}", "--validator", "--force-authoring",
                "--base-path", str(root / authority), "--node-key-file", str(keys[index]),
                "--listen-addr", f"/ip4/127.0.0.1/tcp/{(tcp_a, tcp_b)[index]}",
                "--public-addr", addresses[index], "--bootnodes", addresses[1 - index],
                "--reserved-nodes", addresses[1 - index], "--reserved-only",
                "--rpc-port", str(rpcs[index]), "--rpc-methods", "safe",
                "--no-telemetry", "--no-mdns", "--no-prometheus", "--no-private-ip",
            ]
            if network_backend:
                command.extend(["--network-backend", network_backend])
            return launch(children, root, command, f"{authority}-{suffix}.log")

        original = [start(index, "initial") for index in range(2)]
        wait(lambda: all(rpc(port, "system_health")["peers"] >= 1 for port in rpcs), "both validators to peer")
        genesis_hashes = [rpc(port, "chain_getBlockHash", 0) for port in rpcs]
        assert genesis_hashes[0] and genesis_hashes[0] == genesis_hashes[1], genesis_hashes
        for port in rpcs:
            reply = rpc_reply(port, "system_addReservedPeer", "invalid-local-test-address")
            assert reply.get("error", {}).get("message") == "RPC call is unsafe to be called externally", reply
        initial = wait(lambda: (block if (block := common_finalized(rpcs)) >= 2 else None), "a shared finalized block")
        print(f"Validators agree on finalized block {initial}.", flush=True)
        measured_at = time.monotonic()
        first = counters(powershell, original)
        time.sleep(12)
        last = counters(powershell, original)
        sample_seconds = time.monotonic() - measured_at
        benchmark = {}
        for name, process in zip(("alice", "bob"), original):
            row = last[process.pid]
            benchmark[name] = {
                "cpu_seconds": round(row["CPU"] - first[process.pid]["CPU"], 3),
                "working_set_bytes": row["WorkingSet64"],
                "private_bytes": row["PrivateMemorySize64"],
                "database_file_bytes": disk_bytes(root / name),
            }
        for link in links:
            link.set_enabled(False)
        wait(lambda: all(rpc(port, "system_health")["peers"] == 0 for port in rpcs),
             "both still-running validators to lose their P2P connection", timeout=25)
        before = [height(port, True) for port in rpcs]
        best_before = [height(port) for port in rpcs]
        cut_until = time.monotonic() + 18
        while time.monotonic() < cut_until:
            assert all(process.poll() is None for process in original)
            connected = [rpc(port, "system_health")["peers"] for port in rpcs]
            assert connected == [0, 0], f"A validator bypassed the disabled links: {connected}"
            time.sleep(1)
        after = [height(port, True) for port in rpcs]
        best_after = [height(port) for port in rpcs]
        assert before == after, (before, after)
        print(f"Finality stalled at {after} with both processes alive and no peer connection.", flush=True)
        reunion_at = time.monotonic()
        for link in links:
            link.set_enabled(True)
        recovered = wait(lambda: (block if (block := common_finalized(rpcs)) > max(after) else None),
                         "finality to resume")
        recovery_seconds = time.monotonic() - reunion_at
        stop(original[1])
        replacement = start(1, "restart")
        restarted = wait(lambda: (block if (block := common_finalized(rpcs)) > recovered else None),
                         "the restarted validator to agree on a newer finalized block")
        assert rpc(rpc_b, "system_localPeerId") == peers[1]
        assert replacement.poll() is None
        return {
            "genesis_block_hash": genesis_hashes[0],
            "network_backend": network_backend,
            "initial_finalized": initial, "partition_finalized": after,
            "partition_best_before": best_before, "partition_best_after": best_after,
            "recovered_finalized": recovered, "recovery_seconds": round(recovery_seconds, 2),
            "restart_finalized": restarted, "sample_seconds": round(sample_seconds, 2),
            "safe_rpc_rejected_peer_admin": True,
            "idle_benchmark": benchmark,
        }


def exercise_resources(node, powershell, root):
    payload = bytes(range(256)) * 4096
    fixture = root / "resource.bin"
    fixture.write_bytes(payload)
    digest = hashlib.sha256(payload).hexdigest()

    def command(name, *args, expected=0):
        result = subprocess.run([node, "--data-dir", str(root / name), *args],
                                capture_output=True, timeout=55, creationflags=HIDDEN)
        if result.returncode != expected:
            raise RuntimeError(result.stderr.decode(errors="replace"))
        return result

    def listen(name, *options, log=None):
        logfile = log or f"{name}.log"
        process = launch(children, root, [node, "--data-dir", str(root / name), "serve", *options], logfile)

        def address():
            if process.poll() is not None:
                raise RuntimeError(f"Resource node {name} exited. Check {logfile}.")
            output = (root / logfile).read_text(errors="replace")
            match = re.search(r"(?m)^LISTEN (\S+)", output)
            return match[1] if match else None

        return process, wait(address, f"{name} to listen", timeout=10)

    def fetch(name, peer):
        output = root / f"{name}.bin"
        started = time.monotonic()
        command(name, "fetch", "--timeout-seconds", "25", "--bootstrap", peer, digest, str(output))
        assert output.read_bytes() == payload
        return round(time.monotonic() - started, 2)

    assert command("source", "add", str(fixture)).stdout.decode().strip() == digest
    with ExitStack() as children:
        source, source_address = listen("source")
        replica, replica_address = listen("replica", "--bootstrap", source_address, "--replicate", digest)
        copied = root / "replica" / "objects" / digest
        wait(copied.is_file, "the replica to store the fixture", timeout=35)
        assert copied.read_bytes() == payload
        first = counters(powershell, (source, replica))
        measured_at = time.monotonic()
        rounds = [fetch(f"reader-{index}", replica_address) for index in range(3)]
        last = counters(powershell, (source, replica))
        duration = round(time.monotonic() - measured_at, 2)
        stop(source)
        after_source = fetch("reader-source-down", replica_address)
        stop(replica)
        missing = command("reader-no-providers", "fetch", "--timeout-seconds", "4",
                          "--bootstrap", replica_address, digest, str(root / "unavailable.bin"), expected=1)
        assert b"timed out fetching" in missing.stderr
        assert not (root / "unavailable.bin").exists()
        _, restarted = listen("replica", log="replica-restart.log")
        assert restarted.rsplit("/", 1)[-1] == replica_address.rsplit("/", 1)[-1]
        after_replica = fetch("reader-replica-restored", restarted)
        return {
            "payload_bytes": len(payload), "sha256": digest, "fetch_seconds": rounds,
            "source_down_fetch_seconds": after_source, "all_providers_down_failed": True,
            "replica_restarted_fetch_seconds": after_replica, "sample_seconds": duration,
            "load_benchmark": {
                name: {
                    "cpu_seconds": round(last[process.pid]["CPU"] - first[process.pid]["CPU"], 3),
                    "working_set_bytes": last[process.pid]["WorkingSet64"],
                    "private_bytes": last[process.pid]["PrivateMemorySize64"],
                    "store_file_bytes": disk_bytes(root / name),
                }
                for name, process in (("source", source), ("replica", replica))
            },
        }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--node", type=executable)
    parser.add_argument("--resource-node", type=executable)
    parser.add_argument("--powershell", default="powershell.exe")
    parser.add_argument("--chain-spec", type=local_raw_spec, help="Use a saved raw local spec with Alice/Bob and no bootnodes")
    parser.add_argument("--network-backend", choices=("libp2p", "litep2p"))
    args = parser.parse_args()
    if not args.node and not args.resource_node:
        parser.error("supply --node, --resource-node, or both")
    if not args.node and (args.chain_spec or args.network_backend):
        parser.error("--chain-spec and --network-backend require --node")
    root = Path(tempfile.mkdtemp(prefix="anonchamed-phase8-local-"))
    print(f"Local test logs: {root}", flush=True)
    evidence = {}
    if args.node:
        evidence["validators"] = exercise(
            args.node, args.powershell, root, args.chain_spec or "local", args.network_backend,
        )
    if args.resource_node:
        evidence["resources"] = exercise_resources(args.resource_node, args.powershell, root)
    report = json.dumps(evidence, indent=2)
    (root / "report.json").write_text(report + "\n", encoding="utf-8")
    print(report, flush=True)
