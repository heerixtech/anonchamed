import assert from 'node:assert/strict';
import { execFile, spawn } from 'node:child_process';
import { mkdtemp, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import { promisify } from 'node:util';
import { ApiPromise, Keyring, WsProvider } from '@polkadot/api';

const exec = promisify(execFile);
const binary = process.env.ANONCHAMED_RESOURCE_NODE;
assert.ok(binary, 'Set ANONCHAMED_RESOURCE_NODE to the built resource-node executable');
const scratch = await mkdtemp(join(tmpdir(), 'anonchamed-economy-'));
const store = join(scratch, 'provider');
const verifier = join(scratch, 'verifier');
const payload = Buffer.from('Anonchamed development storage contract fixture');
const unit = 1_000_000_000_000n;
const port = process.env.ANONCHAMED_DEV_RPC_PORT ?? '9944';
assert.match(port, /^\d{1,5}$/);
assert.ok(Number(port) > 0 && Number(port) <= 65535);
const provider = new WsProvider(`ws://127.0.0.1:${port}`);
const checkRejectedCalls = process.argv.includes('--check-rejected-calls');
let resource;
const timeout = setTimeout(() => {
  resource?.kill();
  console.error('Timed out waiting for finalized development transactions');
  process.exit(1);
}, 360_000);

async function submit(api, transaction, signer) {
  let unsubscribe;
  try {
    return await new Promise((resolve, reject) => {
      transaction.signAndSend(signer, (update) => {
        if (update.dispatchError) {
          const error = update.dispatchError;
          const detail = error.isModule ? api.registry.findMetaError(error.asModule).name : error.toString();
          reject(new Error(detail));
        } else if (update.isError) {
          reject(new Error(update.status.toString()));
        } else if (update.status.isFinalized) {
          resolve(update.events.map(({ event }) => event));
        }
      }).then((stop) => { unsubscribe = stop; }, reject);
    });
  } finally {
    unsubscribe?.();
  }
}

async function startServing() {
  resource = spawn(binary, ['--data-dir', store, 'serve'], {
    stdio: ['ignore', 'ignore', 'pipe'],
    windowsHide: true,
  });
  const lines = createInterface({ input: resource.stderr });
  try {
    for await (const line of lines) {
      if (line.startsWith('LISTEN ')) return line.slice('LISTEN '.length);
    }
    throw new Error('Resource node closed before advertising a listen address');
  } finally {
    lines.close();
    resource.stderr.resume();
  }
}

try {
  const api = await ApiPromise.create({ provider, noInitWarn: true, throwOnConnect: true });
  assert.equal((await api.rpc.system.chain()).toString(), 'Development');
  assert.ok(api.runtimeVersion.specVersion.toNumber() >= 102);
  const keyring = new Keyring({ type: 'sr25519' });
  const alice = keyring.addFromUri('//Alice');
  const bob = keyring.addFromUri('//Bob');
  const economy = api.tx.resourceEconomy;
  const query = api.query.resourceEconomy;
  const genesis = api.genesisHash.toHex();
  const expiry = async () => (await api.rpc.chain.getHeader()).number.toNumber() + 200;

  const input = join(scratch, 'fixture.txt');
  await writeFile(input, payload);
  const digest = (await exec(binary, ['--data-dir', store, 'add', input])).stdout.trim();
  const nodeProofExpiry = await expiry();
  const nonce = (await query.registrationNonces(bob.address)).toString();
  const [nodeKey, proof] = (await exec(binary, [
    '--data-dir', store, 'registration-proof', genesis, Buffer.from(bob.publicKey).toString('hex'),
    nonce, String(nodeProofExpiry),
  ])).stdout.trim().split(' ');
  if (checkRejectedCalls) {
    await assert.rejects(submit(api, economy.registerProvider('0x' + nodeKey, nodeProofExpiry, '0x' + proof), alice), /InvalidNodeProof/);
    assert.ok((await query.providers(alice.address)).isNone);
  }
  await submit(api, economy.registerProvider('0x' + nodeKey, nodeProofExpiry, '0x' + proof), bob);
  assert.equal((await query.providers(bob.address)).unwrap().stake.toBigInt(), 0n);

  const offered = await submit(
    api, economy.offerStorage(bob.address, '0x' + digest, payload.length, (5n * unit).toString(), await expiry()), alice,
  );
  const contractId = offered.find(api.events.resourceEconomy.ContractOffered.is).data[0];
  await submit(api, economy.acceptStorage(contractId), bob);
  const contract = (await query.contracts(contractId)).unwrap();
  const challenge = contract.challenge.unwrap().toHex();
  const attestation = (challenge) => economy.attestStorage(contractId, challenge, '0x' + digest, payload.length);
  if (checkRejectedCalls) {
    await assert.rejects(submit(api, attestation(challenge), bob), /BadOrigin/);
    const mismatch = '0x' + '00'.repeat(32);
    assert.notEqual(mismatch, challenge);
    const failed = await submit(api, api.tx.sudo.sudo(attestation(mismatch)), alice);
    const inner = failed.find(api.events.sudo.Sudid.is).data[0];
    assert.ok(inner.isErr && inner.asErr.isModule);
    assert.equal(api.registry.findMetaError(inner.asErr.asModule).name, 'InvalidAttestation');
    assert.equal((await query.contracts(contractId)).unwrap().toHex(), contract.toHex());
  }
  const address = await startServing();
  const witness = await exec(binary, [
    '--data-dir', verifier, 'verify-retrieval', address, nodeKey, challenge, digest, String(payload.length),
  ], { timeout: 40_000 });
  assert.ok(witness.stdout.trim().startsWith(`ATTEST ${challenge.slice(2)} ${digest} ${payload.length} `));

  const settled = await submit(api, api.tx.sudo.sudo(attestation(challenge)), alice);
  const payout = settled.find(api.events.resourceEconomy.ContractSettled.is);
  assert.ok(payout);
  assert.equal(payout.data[2].toBigInt(), 5n * unit);
  assert.ok((await query.contracts(contractId)).isNone);
  assert.equal((await query.providers(bob.address)).unwrap().active.toNumber(), 0);

  const opened = await submit(api, economy.openChannel(bob.address, (2n * unit).toString(), await expiry()), alice);
  const id = opened.find(api.events.resourceEconomy.ChannelOpened.is).data[0];
  const makeVoucher = (amount) => alice.sign(Buffer.concat([
    Buffer.from('anonchamed/resource-voucher/v1'),
    Buffer.from(api.genesisHash.toU8a()),
    Buffer.from(id.toU8a()),
    Buffer.from(api.registry.createType('u128', amount.toString()).toU8a()),
  ]), { withType: true });
  const first = unit * 3n / 10n;
  const second = unit * 7n / 10n;
  const firstVoucher = makeVoucher(first);
  if (checkRejectedCalls) {
    await assert.rejects(submit(api, economy.redeemVoucher(id, second.toString(), firstVoucher), bob), /InvalidVoucher/);
    assert.equal((await query.channels(id)).unwrap().paid.toBigInt(), 0n);
  }
  await submit(api, economy.redeemVoucher(id, first.toString(), firstVoucher), bob);
  await assert.rejects(submit(api, economy.redeemVoucher(id, first.toString(), firstVoucher), bob), /InvalidAmount/);
  const redeemed = await submit(api, economy.redeemVoucher(id, second.toString(), makeVoucher(second)), bob);
  const payment = redeemed.find(api.events.resourceEconomy.VoucherRedeemed.is);
  assert.equal(payment.data[1].toBigInt(), second - first);
  assert.equal((await query.channels(id)).unwrap().paid.toBigInt(), second);
  console.log(JSON.stringify({
    contract: contractId.toString(),
    resourceBytes: payload.length,
    storageReward: payout.data[2].toString(),
    channel: id.toString(),
    cumulativePayment: second.toString(),
    lastVoucherDelta: payment.data[1].toString(),
    replayRejected: true,
    invalidRegistrationAttestationAndVoucherChecked: checkRejectedCalls,
  }, null, 2));
} finally {
  clearTimeout(timeout);
  resource?.kill();
  await provider.disconnect();
}
