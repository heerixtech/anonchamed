"""Prepare an isolated testnet chain spec and compare validator evidence."""

import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tempfile
from urllib.request import ProxyHandler, Request, build_opener


PUBLIC_KEY = re.compile(r"0x[0-9a-fA-F]{64}")
SLUG = re.compile(r"[a-z0-9]+(?:-[a-z0-9]+)*")
UNIT = 10**12
HIDDEN = getattr(subprocess, "CREATE_NO_WINDOW", 0)
LOCAL_RPC = build_opener(ProxyHandler({}))


def require(condition, message):
    if not condition:
        raise ValueError(message)


def public_key(value):
    require(isinstance(value, str) and PUBLIC_KEY.fullmatch(value), "expected a 32-byte public key in 0x hex")
    require(int(value, 16) != 0, "zero public key")
    return value.lower()


def node_json(node, *args):
    result = subprocess.run([node, *args], capture_output=True, check=True, timeout=30, creationflags=HIDDEN)
    return json.loads(result.stdout)


def inspect(node, key, scheme, raw=True):
    public = ["--public"] if raw else []
    return node_json(node, "key", "inspect", "--scheme", scheme, "--output-type", "json", *public, key)


def build(node, manifest):
    require(isinstance(manifest, dict) and set(manifest) == {"id", "validators", "sudo", "balances"},
            "manifest must contain id, validators, sudo, and balances")
    chain_id = manifest["id"]
    require(isinstance(chain_id, str) and len(chain_id) <= 48 and chain_id.startswith("testnet-")
            and SLUG.fullmatch(chain_id), "id must be a lowercase testnet-* slug of at most 48 characters")
    validators = manifest["validators"]
    require(isinstance(validators, dict) and 4 <= len(validators) <= 16, "expected 4–16 named validators")
    authority_pairs = []
    for name, pair in sorted(validators.items()):
        require(len(name) <= 40 and SLUG.fullmatch(name), "invalid validator label")
        require(isinstance(pair, dict) and set(pair) == {"aura", "grandpa"},
                f"{name} must supply public aura and grandpa keys")
        authority_pairs.append((public_key(pair["aura"]), public_key(pair["grandpa"])))
    authority_keys = [key for pair in authority_pairs for key in pair]
    require(len(set(authority_keys)) == len(authority_keys), "validator keys must be distinct across roles and operators")
    sudo = public_key(manifest["sudo"])
    balances = manifest["balances"]
    require(isinstance(balances, dict) and 1 <= len(balances) <= 128, "expected 1–128 funded wallets")
    funded = {}
    for account, amount in balances.items():
        key = public_key(account)
        require(key not in funded, "duplicate funded wallet")
        require(type(amount) is int and 1 <= amount <= 1_000_000, "balances must be 1–1,000,000 whole test UNIT")
        funded[key] = amount * UNIT
    require(sudo in funded, "fund the sudo wallet for test transactions")
    require(set(authority_keys).isdisjoint(funded), "keep authority keys separate from funded wallets")

    spec = node_json(node, "export-chain-spec", "--chain", "local")
    patch = spec["genesis"]["runtimeGenesis"]["patch"]
    require(set(patch) == {"aura", "grandpa", "sudo", "balances"}, "unrecognized genesis patch layout")
    known_dev = {
        inspect(node, f"//{name}", scheme, raw=False)["publicKey"].lower()
        for name in ("Alice", "Bob", "Charlie", "Dave", "Eve", "Ferdie", "One", "Two")
        for scheme in ("sr25519", "ed25519")
    }
    known_dev.update(inspect(node, address, "sr25519", raw=False)["publicKey"].lower()
                     for address, _ in patch["balances"]["balances"])
    require(known_dev.isdisjoint(set(authority_keys) | set(funded)), "known public development key")

    def address(key, scheme="sr25519"):
        return inspect(node, key, scheme)["ss58Address"]

    patch["aura"] = {"authorities": [address(aura) for aura, _ in authority_pairs]}
    patch["grandpa"] = {"authorities": [[address(grandpa, "ed25519"), 1] for _, grandpa in authority_pairs]}
    patch["balances"] = {"balances": [[address(key), amount] for key, amount in sorted(funded.items())]}
    patch["sudo"] = {"key": address(sudo)}
    spec.update(name=f"Anonchamed {chain_id}", id=chain_id, chainType="Local",
                bootNodes=[], telemetryEndpoints=None, protocolId=chain_id, codeSubstitutes={})
    with tempfile.TemporaryDirectory(prefix="anonchamed-testnet-spec-") as directory:
        draft = Path(directory) / "draft.json"
        draft.write_text(json.dumps(spec), encoding="utf-8")
        return node_json(node, "export-chain-spec", "--chain", str(draft), "--raw")


def rpc(port, method, *params):
    body = json.dumps({"jsonrpc": "2.0", "id": 1, "method": method, "params": params})
    request = Request(f"http://127.0.0.1:{port}", body.encode(), {"Content-Type": "application/json"})
    with LOCAL_RPC.open(request, timeout=5) as response:
        result = json.load(response)
    if "error" in result:
        raise ValueError(f"{method}: {result['error']['message']}")
    return result["result"]


def snapshot(port, operator, height):
    require(1 <= port <= 65535 and height > 0, "expected a valid port and positive height")
    require(len(operator) <= 40 and SLUG.fullmatch(operator), "invalid operator label")
    finalized = rpc(port, "chain_getFinalizedHead")
    finalized_height = int(rpc(port, "chain_getHeader", finalized)["number"], 16)
    require(height <= finalized_height, f"requested block {height} is not finalized locally")
    return dict(operator=operator, peer=rpc(port, "system_localPeerId"), genesis=rpc(port, "chain_getBlockHash", 0),
                height=height, block=rpc(port, "chain_getBlockHash", height), finalized_height=finalized_height)


def compare(reports):
    require(len(reports) >= 2, "supply reports from at least two operators")
    fields = {"operator", "peer", "genesis", "height", "block", "finalized_height"}
    for report in reports:
        require(isinstance(report, dict) and set(report) == fields, "unexpected report fields")
        require(isinstance(report["operator"], str) and SLUG.fullmatch(report["operator"]), "invalid operator label")
        require(isinstance(report["peer"], str) and re.fullmatch(r"[1-9A-HJ-NP-Za-km-z]{32,80}", report["peer"]),
                "invalid peer ID")
        public_key(report["genesis"])
        public_key(report["block"])
        require(type(report["height"]) is int and type(report["finalized_height"]) is int
                and 0 < report["height"] <= report["finalized_height"], "report block is not finalized")
    require(len({report["operator"] for report in reports}) == len(reports), "duplicate operator")
    require(len({report["peer"] for report in reports}) == len(reports), "duplicate network identity")
    require(len({(report["genesis"], report["height"], report["block"]) for report in reports}) == 1,
            "genesis, height, or finalized block hash differs")
    return {key: reports[0][key] for key in ("genesis", "height", "block")}


def encoded(value):
    return (json.dumps(value, indent=2, sort_keys=True) + "\n").encode("utf-8")


def read_document(path):
    def unique_fields(pairs):
        result = dict(pairs)
        require(len(result) == len(pairs), f"duplicate JSON field in {path}")
        return result

    return json.loads(path.read_text(encoding="utf-8-sig"), object_pairs_hook=unique_fields)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    spec = commands.add_parser("build")
    spec.add_argument("--node", required=True)
    spec.add_argument("--manifest", required=True, type=Path)
    spec.add_argument("--out", required=True, type=Path)
    observe = commands.add_parser("snapshot")
    observe.add_argument("--rpc-port", type=int, required=True)
    observe.add_argument("--operator", required=True)
    observe.add_argument("--height", type=int, required=True)
    observe.add_argument("--out", required=True, type=Path)
    summarize = commands.add_parser("compare")
    summarize.add_argument("reports", nargs="+", type=Path)
    args = parser.parse_args()
    try:
        if args.command == "build":
            data = encoded(build(str(Path(args.node).resolve(strict=True)), read_document(args.manifest)))
        elif args.command == "snapshot":
            data = encoded(snapshot(args.rpc_port, args.operator, args.height))
        else:
            print(encoded(compare([read_document(path) for path in args.reports])).decode(), end="")
            return
        with args.out.open("xb") as stream:
            stream.write(data)
        print(f"SHA256 {hashlib.sha256(data).hexdigest()} {args.out}")
    except (ValueError, OSError, subprocess.SubprocessError) as error:
        parser.exit(1, f"{error}\n")


if __name__ == "__main__":
    main()
