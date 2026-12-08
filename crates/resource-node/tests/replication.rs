use std::{
    fs,
    io::{BufRead, BufReader},
    path::Path,
    process::{Child, Command, Output, Stdio},
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant},
};

const NODE: &str = env!("CARGO_BIN_EXE_resource-node");

struct RunningNode {
    process: Child,
    lines: Receiver<String>,
}

impl RunningNode {
    fn start(store: &Path, args: &[&str]) -> Self {
        let mut process = Command::new(NODE)
            .arg("--data-dir")
            .arg(store)
            .arg("serve")
            .args(args)
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let stderr = process.stderr.take().unwrap();
        let (sender, lines) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        Self { process, lines }
    }

    fn wait_for(&self, prefix: &str) -> String {
        let deadline = Instant::now() + Duration::from_secs(45);
        let mut received = Vec::new();
        while let Ok(line) = self
            .lines
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
        {
            if let Some(value) = line.strip_prefix(prefix) {
                return value.to_owned();
            }
            received.push(line);
        }
        panic!("node never reported {prefix:?}. Output: {received:?}");
    }

    fn stop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

impl Drop for RunningNode {
    fn drop(&mut self) {
        self.stop();
    }
}

fn fetch(dir: &Path, output: &Path, id: &str, bootstrap: Option<&str>, timeout: &str) -> Output {
    let mut command = Command::new(NODE);
    command
        .arg("--data-dir")
        .arg(dir)
        .args(["fetch", "--timeout-seconds", timeout]);
    if let Some(address) = bootstrap {
        command.args(["--bootstrap", address]);
    }
    command.arg(id).arg(output).output().unwrap()
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "resource node exited with {}: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn discovers_a_provider_through_a_peer_and_recovers_a_replica_after_disconnect() {
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path();
    let seed_dir = root.join("seed");
    let relay_dir = root.join("replica");
    let reader_dir = root.join("reader");
    let payload = b"Anonchamed content addressed object";
    let file = root.join("source.txt");
    fs::write(&file, payload).unwrap();
    let import = Command::new(NODE)
        .arg("--data-dir")
        .arg(&seed_dir)
        .arg("add")
        .arg(file)
        .output()
        .unwrap();
    assert_success(&import);
    let id = String::from_utf8(import.stdout).unwrap();
    let id = id.trim();
    let genesis = [1u8; 32];
    let account = [2u8; 32];
    let registration = Command::new(NODE)
        .arg("--data-dir")
        .arg(&seed_dir)
        .arg("registration-proof")
        .args([
            hex::encode(genesis),
            hex::encode(account),
            "7".into(),
            "14".into(),
        ])
        .output()
        .unwrap();
    assert_success(&registration);
    let proof = String::from_utf8(registration.stdout).unwrap();
    let (key_hex, signature) = proof.trim().split_once(' ').unwrap();
    let key = hex::decode(key_hex).unwrap();
    let public = libp2p::identity::ed25519::PublicKey::try_from_bytes(&key).unwrap();
    let mut message = b"anonchamed/resource-registration/v1".to_vec();
    message.extend(genesis);
    message.extend(account);
    message.extend(key);
    message.extend(7u64.to_le_bytes());
    message.extend(14u32.to_le_bytes());
    assert!(public.verify(&message, &hex::decode(signature).unwrap()));

    let mut relay = RunningNode::start(&relay_dir, &[]);
    let relay_address = relay.wait_for("LISTEN ");
    let mut seed = RunningNode::start(&seed_dir, &["--bootstrap", &relay_address]);
    let seed_address = seed.wait_for("LISTEN ");

    let first_output = root.join("first.txt");
    assert_success(&fetch(
        &reader_dir,
        &first_output,
        id,
        Some(&relay_address),
        "35",
    ));
    assert_eq!(fs::read(first_output).unwrap(), payload);
    assert!(!relay_dir.join("objects").join(id).exists());
    let verifier = root.join("verifier");
    let challenge = hex::encode([3; 32]);
    let bytes = payload.len().to_string();
    let prove = |address: &str, timeout: &str| {
        Command::new(NODE)
            .arg("--data-dir")
            .arg(&verifier)
            .args([
                "verify-retrieval",
                "--timeout-seconds",
                timeout,
                address,
                key_hex,
                &challenge,
                id,
                &bytes,
            ])
            .output()
            .unwrap()
    };
    let result = prove(&seed_address, "15");
    assert_success(&result);
    assert!(String::from_utf8_lossy(&result.stdout)
        .starts_with(&format!("ATTEST {challenge} {id} {bytes}")));
    let wrong_peer = prove(&relay_address, "3");
    assert!(!wrong_peer.status.success());
    assert!(String::from_utf8_lossy(&wrong_peer.stderr)
        .contains("does not match the registered node key"));

    seed.stop();
    relay.stop();
    let relay_listener = relay_address.split_once("/p2p/").unwrap().0;
    let seed_listener = seed_address.split_once("/p2p/").unwrap().0;
    let mut replica = RunningNode::start(
        &relay_dir,
        &[
            "--listen",
            relay_listener,
            "--bootstrap",
            &seed_address,
            "--replicate",
            id,
        ],
    );
    assert_eq!(replica.wait_for("LISTEN "), relay_address);
    let unavailable_output = root.join("unavailable.txt");
    let unavailable = fetch(
        &root.join("retry-reader"),
        &unavailable_output,
        id,
        Some(&relay_address),
        "3",
    );
    assert!(!unavailable.status.success());
    assert!(String::from_utf8_lossy(&unavailable.stderr).contains("timed out fetching"));
    assert!(!unavailable_output.exists());

    let mut restarted = RunningNode::start(
        &seed_dir,
        &["--listen", seed_listener, "--bootstrap", &relay_address],
    );
    assert_eq!(restarted.wait_for("LISTEN "), seed_address);
    assert_eq!(replica.wait_for("STORED "), id);
    restarted.stop();

    let replica_output = root.join("replica.txt");
    assert_success(&fetch(
        &root.join("retry-reader"),
        &replica_output,
        id,
        Some(&relay_address),
        "30",
    ));
    assert_eq!(fs::read(replica_output).unwrap(), payload);
    let cached_proof = prove(&seed_address, "3");
    assert!(!cached_proof.status.success());
    assert!(String::from_utf8_lossy(&cached_proof.stderr).contains("timed out verifying"));
    replica.stop();

    let cached_output = root.join("cached.txt");
    assert_success(&fetch(&reader_dir, &cached_output, id, None, "3"));
    assert_eq!(fs::read(cached_output).unwrap(), payload);
}
