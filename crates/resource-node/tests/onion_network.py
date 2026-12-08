"""Exercise the social HTTP bridge on a private, loopback-only Tor test network."""

import argparse
from contextlib import ExitStack
from functools import partial
import hashlib
import http.client
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import json
from pathlib import Path
import re
import socket
import subprocess
import tempfile
from threading import Thread
import time


WEB_ORIGIN = "http://127.0.0.1:4173"
SERVICE_ORIGIN = "http://anonchamed.invalid"
HIDDEN = getattr(subprocess, "CREATE_NO_WINDOW", 0)


def ports(count):
    with ExitStack() as stack:
        sockets = [stack.enter_context(socket.socket()) for _ in range(count)]
        for sock in sockets:
            sock.bind(("127.0.0.1", 0))
        return [sock.getsockname()[1] for sock in sockets]


def torrc(directory, nickname, settings):
    directory.mkdir(exist_ok=True)
    config = directory / "torrc"
    config.write_text(
        f'DataDirectory "{directory.as_posix()}"\nNickname {nickname}\n'
        "RunAsDaemon 0\nLog notice stdout\n" + settings,
        encoding="utf-8",
    )
    return config


def stop(process):
    if process.poll() is None:
        process.terminate()
        try:
            process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()


def launch(stack, root, name, args):
    with (root / f"{name}.log").open("wb") as stdout:
        process = subprocess.Popen(
            args, stdout=stdout, stderr=subprocess.STDOUT, creationflags=HIDDEN
        )
    stack.callback(stop, process)
    return process


def wait(check, deadline, label, interval=0.5):
    while time.monotonic() < deadline:
        try:
            value = check()
            if value:
                return value
        except OSError:
            pass
        time.sleep(interval)
    raise RuntimeError(f"Timed out waiting for {label}")


def request(port, path, method="GET", data=None, origin=WEB_ORIGIN, timeout=24):
    connection = http.client.HTTPConnection("127.0.0.1", port, timeout=timeout)
    headers = {} if origin is None else {"Origin": origin}
    if data is not None:
        headers["Content-Type"] = "application/octet-stream"
    try:
        connection.request(method, path, body=data, headers=headers)
        response = connection.getresponse()
        return response.status, response.read()
    finally:
        connection.close()


def control(port, cookie, key):
    with socket.create_connection(("127.0.0.1", port), timeout=3) as connection:
        with connection.makefile("rwb") as stream:
            stream.write(f"AUTHENTICATE {cookie.read_bytes().hex()}\r\n".encode())
            stream.flush()
            if stream.readline().strip() != b"250 OK":
                raise RuntimeError("Test control authentication rejected")
            stream.write(f"GETINFO {key}\r\n".encode())
            stream.flush()
            lines = []
            inside_data = False
            while line := stream.readline().decode().strip():
                if inside_data:
                    if line == ".":
                        inside_data = False
                    else:
                        lines.append(line)
                    continue
                if line.startswith("250+"):
                    inside_data = True
                    continue
                if line == "250 OK":
                    return lines
                if line.startswith(("5", "4")) and len(line) > 3 and line[:3].isdigit() and line[3] == " ":
                    raise RuntimeError(f"Tor control error: {line}")
                lines.append(line)
    raise RuntimeError("Incomplete Tor control reply")


def fixture():
    # A disposable Ed25519 key signs both the valid event and an event with wallet data.
    source = """
    const { createHash, generateKeyPairSync, sign } = require('node:crypto');
    const { publicKey, privateKey } = generateKeyPairSync('ed25519');
    const author = publicKey.export({ type: 'spki', format: 'der' }).subarray(-32).toString('hex');
    const nonce = 'dc'.repeat(32);
    const thread = createHash('sha256').update('anonchamed-thread-v1:' + author + ':' + nonce).digest('hex');
    const post = { v: 1, kind: 'post', author, nonce, thread, at: Date.now(),
      topic: 'Privacy', title: 'Local onion check', text: 'Disposable test content' };
    const envelope = (event) => {
      const body = JSON.stringify(event);
      return JSON.stringify({ body, signature: sign(null, Buffer.from(body), privateKey).toString('hex') });
    };
    console.log(JSON.stringify([envelope(post), envelope({ ...post, wallet: 'fixture-wallet' })]));
    """
    return [value.encode() for value in json.loads(subprocess.check_output(
        ["node", "-e", source], creationflags=HIDDEN,
    ))]


class StaticWebHandler(SimpleHTTPRequestHandler):
    extensions_map = {**SimpleHTTPRequestHandler.extensions_map, ".js": "text/javascript"}

    def log_request(self, code="-", size="-"):
        if isinstance(code, int) and code >= 400:
            super().log_request(code, size)


def browser_check(options, service_http, bridge_http, bridge, client):
    handler = partial(StaticWebHandler, directory=options.web_build)
    with ThreadingHTTPServer(("127.0.0.1", 4173), handler) as server:
        thread = Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            result = subprocess.run([
                "node", str(Path(__file__).with_name("onion_browser.cjs")),
                options.browser_module, options.chrome, options.web_build, WEB_ORIGIN,
                str(service_http), str(bridge_http), str(client.pid), str(bridge.pid),
            ], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding="utf-8",
                timeout=180, creationflags=HIDDEN)
            print(result.stdout, end="", flush=True)
            result.check_returncode()
        finally:
            server.shutdown()
            thread.join()


def exercise(root, options):
    authority_or, directory, *rest = ports(options.relays + 6)
    relay_ports = rest[:-4]
    service_http, bridge_http, socks, control_port = rest[-4:]
    authority = root / "authority"
    keys = authority / "keys"
    keys.mkdir(parents=True)
    seed = torrc(authority, "phaseauth", f"""SocksPort 0
ORPort 127.0.0.1:{authority_or}
Address 127.0.0.1
ExitRelay 0
ExitPolicy reject *:*
""")
    identity = subprocess.check_output(
        [options.tor, "-f", str(seed), "--list-fingerprint"], creationflags=HIDDEN
    ).decode()
    fingerprint = re.search(r"(?m)^phaseauth ([0-9A-F ]+)\s*$", identity)[1].replace(" ", "")
    certificate = keys / "authority_certificate"
    subprocess.run(
        [options.gencert, "--create-identity-key", "--passphrase-fd", "0",
         "-i", str(keys / "authority_identity_key"), "-s", str(keys / "authority_signing_key"),
         "-c", str(certificate), "-a", f"127.0.0.1:{directory}"],
        input=b"disposable-loopback-authority\n", check=True, creationflags=HIDDEN,
    )
    v3 = re.search(r"(?m)^fingerprint ([0-9A-F]{40})\b", certificate.read_text())[1]
    common = f"""TestingTorNetwork 1
DirAuthority phaseauth orport={authority_or} no-v2 v3ident={v3} 127.0.0.1:{directory} {fingerprint}
UseDefaultFallbackDirs 0
ClientUseIPv6 0
DirAllowPrivateAddresses 1
ExtendAllowPrivateAddresses 1
EnforceDistinctSubnets 0
AssumeReachable 1
ExitRelay 0
ExitPolicy reject *:*
"""

    def start_tor(stack, name, text, folder=None):
        config = torrc(folder or root / name, name, common + text)
        return launch(stack, root, name, [options.tor, "-f", str(config)])

    with ExitStack() as children:
        start_tor(children, "phaseauth", f"""AuthoritativeDirectory 1
V3AuthoritativeDirectory 1
ContactInfo test@anonchamed.invalid
Address 127.0.0.1
ORPort 127.0.0.1:{authority_or}
DirPort 127.0.0.1:{directory}
SocksPort 0
TestingDirAuthVoteGuard *
TestingDirAuthVoteHSDir *
TestingV3AuthInitialVotingInterval 20
TestingV3AuthInitialVoteDelay 4
TestingV3AuthInitialDistDelay 4
V3AuthVotingInterval 20
V3AuthNIntervalsValid 12
V3AuthVoteDelay 4
V3AuthDistDelay 4
""", authority)
        for index, port in enumerate(relay_ports):
            start_tor(children, f"relay{index}", f"""ORPort 127.0.0.1:{port}
Address 127.0.0.1
SocksPort 0
""")
        launch(children, root, "resource", [
            options.node, "--data-dir", str(root / "store"), "serve", "--http-listen",
            f"127.0.0.1:{service_http}", "--web-origin", SERVICE_ORIGIN,
        ])
        hidden_service = root / "onion-service"
        start_tor(children, "service", f"""SocksPort 0
ClientOnly 1
HiddenServiceDir "{hidden_service.as_posix()}"
HiddenServicePort 80 127.0.0.1:{service_http}
""")
        client = start_tor(children, "client", f"""ClientOnly 1
SocksPort 127.0.0.1:{socks} IsolateSOCKSAuth OnionTrafficOnly
ControlPort 127.0.0.1:{control_port}
CookieAuthentication 1
MaxCircuitDirtiness 60
""")
        deadline = time.monotonic() + options.timeout
        onion = wait(lambda: (hidden_service / "hostname").read_text().strip(), deadline, "onion hostname")
        bridge = launch(children, root, "bridge", [
            options.node, "onion-gateway", "--http-listen", f"127.0.0.1:{bridge_http}",
            "--socks", f"127.0.0.1:{socks}", "--onion", onion, "--web-origin", WEB_ORIGIN,
        ])
        wait(lambda: request(bridge_http, "/v1/route", timeout=3) == (200, b"tor-onion-v1"),
             deadline, "local bridge marker")
        assert request(bridge_http, "/v1/index?target=invalid")[0] == 403
        assert request(bridge_http, "/v1/index", origin="http://foreign.invalid")[0] == 403
        assert request(bridge_http, "/v1/index", method="PUT")[0] == 405
        assert request(bridge_http, "/unlisted")[0] == 404
        assert request(bridge_http, "/v1/objects/not-a-digest")[0] == 400
        wait(lambda: "Bootstrapped 100%" in (root / "service.log").read_text(errors="replace"),
             deadline, "the onion service to bootstrap")
        wait(lambda: request(bridge_http, "/v1/index") == (200, b"[]"),
             deadline, "an onion index via Tor", interval=3)

        event, contaminated = fixture()
        assert request(bridge_http, "/v1/objects", "POST", event, origin=None)[0] == 403
        assert request(bridge_http, "/v1/objects", "POST", contaminated)[0] == 422
        digest = hashlib.sha256(event).hexdigest()
        assert request(bridge_http, "/v1/objects", "POST", event) == (201, digest.encode())
        assert request(bridge_http, f"/v1/objects/{digest}") == (200, event)
        status, index = request(bridge_http, "/v1/index")
        assert status == 200 and [row["id"] for row in json.loads(index)] == [digest]

        cookie = root / "client" / "control_auth_cookie"
        circuit_status = control(control_port, cookie, "circuit-status")
        paths = []
        for line in circuit_status:
            parts = line.split()
            if len(parts) > 3 and parts[1] == "BUILT" and "PURPOSE=HS_CLIENT_REND" in parts:
                paths.append(parts[2].split(","))
        assert any(len(path) >= 3 and len(set(path)) == len(path) for path in paths), circuit_status
        consensus = (root / "client" / "cached-microdesc-consensus").read_text()
        assert not any("Exit" in line.split() for line in consensus.splitlines() if line.startswith("s "))
        print("Onion rendezvous built through at least three distinct relays", flush=True)

        if options.web_build:
            browser_check(options, service_http, bridge_http, bridge, client)
        else:
            stop(client)
            assert request(bridge_http, f"/v1/objects/{digest}")[0] in (502, 504)
        assert request(service_http, f"/v1/objects/{digest}") == (200, event)
        print("Signed publication, index and read passed. Wallet field rejected. No direct fallback.", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tor", required=True)
    parser.add_argument("--gencert", required=True)
    parser.add_argument("--node", required=True)
    parser.add_argument("--relays", type=int, choices=range(5, 9), default=6)
    parser.add_argument("--timeout", type=int, default=240)
    parser.add_argument("--web-build", help="Built React PWA directory for the optional browser test")
    parser.add_argument("--browser-module", help="Absolute path to the playwright-core module")
    parser.add_argument("--chrome", help="Absolute path to the Chrome executable")
    options = parser.parse_args()
    browser_arguments = (options.web_build, options.browser_module, options.chrome)
    if any(browser_arguments) and not all(browser_arguments):
        parser.error("--web-build, --browser-module, and --chrome are required together")
    state = Path(tempfile.mkdtemp(prefix="anonchamed-tor-test-"))
    print(f"Test logs and disposable keys: {state}", flush=True)
    exercise(state, options)
