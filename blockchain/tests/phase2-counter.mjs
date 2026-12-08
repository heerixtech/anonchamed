import assert from 'node:assert/strict';
import { ApiPromise, Keyring, WsProvider } from '@polkadot/api';

const provider = new WsProvider('ws://127.0.0.1:9944');
const timeout = setTimeout(() => {
  console.error('Timed out waiting for the local development chain');
  process.exit(1);
}, 120_000);

async function submitCounter(api, signer, expectedValue) {
  const transaction = api.tx.template.incrementCounter();
  assert.deepEqual([...transaction.callIndex], [7, 2]);
  const feeEstimate = (await transaction.paymentInfo(signer)).partialFee.toBigInt();
  let unsubscribe;
  try {
    const result = await new Promise((resolve, reject) => {
      transaction.signAndSend(signer, (update) => {
        if (update.dispatchError) {
          reject(new Error(update.dispatchError.toString()));
        } else if (update.isError) {
          reject(new Error(update.status.toString()));
        } else if (update.status.isFinalized) {
          resolve(update);
        }
      }).then((stop) => { unsubscribe = stop; }, reject);
    });
    const events = result.events.map(({ event }) => event);
    const counter = events.find(api.events.template.CounterIncremented.is);
    const fee = events.find(api.events.transactionPayment.TransactionFeePaid.is);
    assert.ok(events.some(api.events.system.ExtrinsicSuccess.is));
    assert.ok(counter);
    assert.ok(fee);
    assert.equal(counter.data[0].toString(), signer.address);
    assert.equal(counter.data[1].toNumber(), expectedValue);
    const actualFee = fee.data[1].toBigInt();
    assert.ok(actualFee > 0n);
    return {
      hash: result.txHash.toHex(),
      blockHash: result.status.asFinalized.toHex(),
      estimatedFee: feeEstimate.toString(),
      actualFee: actualFee.toString(),
    };
  } finally {
    unsubscribe?.();
  }
}

try {
  const api = await ApiPromise.create({ provider, noInitWarn: true, throwOnConnect: true });
  const keyring = new Keyring({ type: 'sr25519', ss58Format: 42 });
  const alice = keyring.addFromUri('//Alice');
  const bob = keyring.addFromUri('//Bob');
  assert.ok(api.runtimeVersion.specVersion.toNumber() >= 101);
  assert.equal(api.registry.chainTokens[0], 'UNIT');
  assert.equal(api.registry.chainDecimals[0], 12);
  assert.equal(api.registry.chainSS58, 42);
  assert.equal(api.consts.balances.existentialDeposit.toBigInt(), 1_000_000_000n);
  const feeFor123Bytes = await api.call.transactionPaymentApi.queryLengthToFee(123);
  assert.equal(feeFor123Bytes.toBigInt(), 123n);

  const originalSomething = (await api.query.template.something()).toHex();
  assert.equal((await api.query.template.counterByAccount(alice.address)).toNumber(), 0);
  assert.equal((await api.query.template.counterByAccount(bob.address)).toNumber(), 0);
  assert.deepEqual([...api.tx.template.doSomething(42).callIndex], [7, 0]);
  assert.deepEqual([...api.tx.template.causeError().callIndex], [7, 1]);

  const first = await submitCounter(api, alice, 1);
  const afterAlice = await api.at(first.blockHash);
  assert.equal((await afterAlice.query.template.counterByAccount(alice.address)).toNumber(), 1);
  assert.equal((await afterAlice.query.template.counterByAccount(bob.address)).toNumber(), 0);

  const second = await submitCounter(api, alice, 2);
  const third = await submitCounter(api, bob, 1);
  const final = await api.at(third.blockHash);
  const counters = {
    alice: (await final.query.template.counterByAccount(alice.address)).toNumber(),
    bob: (await final.query.template.counterByAccount(bob.address)).toNumber(),
  };
  assert.deepEqual(counters, { alice: 2, bob: 1 });
  assert.equal((await final.query.template.something()).toHex(), originalSomething);
  console.log(JSON.stringify({ counters, transactions: [first, second, third] }, null, 2));
} finally {
  clearTimeout(timeout);
  await provider.disconnect();
}
