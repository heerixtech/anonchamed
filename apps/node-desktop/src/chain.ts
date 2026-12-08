import type { EventRecord } from '@polkadot/types/interfaces';
import type { Codec } from '@polkadot/types/types';
import type { Option, Struct, Vec } from '@polkadot/types-codec';

const WINDOW = 24;
const DEADLINE = 18_000;

export type Settlement = { id: string; block: number; amount: string };
export type Contract = { id: string; bytes: string; price: string; state: string; deadline: string; content: string };
export type Channel = { id: string; deposit: string; paid: string; expiry: string };
export type ChainSnapshot = {
  chain: string;
  genesis: string;
  height: number;
  from: number;
  unit: string;
  decimals: number;
  owner?: string;
  stake?: string;
  active?: string;
  settlements: Settlement[];
  contract?: Contract;
  channel?: Channel;
};

export function loopbackRpc(input: string) {
  const url = new URL(input.trim());
  if (url.protocol !== 'ws:' || url.hostname !== '127.0.0.1' ||
      !url.port || url.username || url.password || url.pathname !== '/' || url.hash || url.search) {
    throw new Error('Use a local WebSocket address such as ws://127.0.0.1:9944.');
  }
  return url.origin;
}

function some<T extends Codec>(value: Codec) {
  const option = value as Option<T>;
  return option.isSome ? option.unwrap() : undefined;
}

function value(struct: Struct, field: string) {
  const found = struct.get(field);
  if (!found) throw new Error('The local runtime exposes an incompatible resource record.');
  return found;
}

export async function readChain(endpoint: string, nodeKey: string, id: string, kind: 'contract' | 'channel'): Promise<ChainSnapshot> {
  const url = loopbackRpc(endpoint);
  if (!/^[0-9a-f]{64}$/.test(nodeKey)) throw new Error('The node key is unavailable.');
  if (id && (!/^\d{1,20}$/.test(id) || BigInt(id) > 18_446_744_073_709_551_615n)) {
    throw new Error('Enter a valid contract or channel ID.');
  }
  const { ApiPromise, WsProvider } = await import('@polkadot/api');
  const provider = new WsProvider(url, false, {}, DEADLINE, 0);
  let timer: ReturnType<typeof setTimeout> | undefined;
  const query = async (): Promise<ChainSnapshot> => {
    const [api] = await Promise.all([
      ApiPromise.create({ provider, initWasm: false, noInitWarn: true, throwOnConnect: true }),
      provider.connect(),
    ]);
    const finalized = await api.rpc.chain.getFinalizedHead();
    const [header, chain, at] = await Promise.all([
      api.rpc.chain.getHeader(finalized), api.rpc.system.chain(), api.at(finalized),
    ]);
    const height = header.number.toNumber();
    const from = Math.max(1, height - WINDOW + 1);
    const economy = at.query.resourceEconomy;
    if (!economy?.nodeOwners) throw new Error('The local runtime has no ResourceEconomy pallet.');
    const result: ChainSnapshot = {
      chain: chain.toString(), genesis: api.genesisHash.toHex(), height, from,
      unit: api.registry.chainTokens[0] ?? 'UNIT', decimals: api.registry.chainDecimals[0] ?? 12,
      settlements: [],
    };
    const owner = some(await economy.nodeOwners(`0x${nodeKey}`));
    if (!owner) return result;
    const record = some<Struct>(await economy.providers(owner));
    if (!record || value(record, 'nodeKey').toHex() !== `0x${nodeKey}`) {
      throw new Error('The finalized provider and node key do not match.');
    }
    result.owner = owner.toString();
    result.stake = value(record, 'stake').toString();
    result.active = value(record, 'active').toString();

    const ownerHex = owner.toHex();
    if (id && kind === 'contract') {
      const contract = some<Struct>(await economy.contracts(id));
      if (contract && value(contract, 'provider').toHex() === ownerHex &&
          value(contract, 'nodeKey').toHex() === `0x${nodeKey}`) {
        const deadline = value(contract, 'deadline').toString();
        const accepted = !!some(value(contract, 'challenge'));
        const graceEnd = Number(value(contract, 'graceEnd').toString());
        result.contract = {
          id, deadline, bytes: value(contract, 'bytes').toString(), price: value(contract, 'price').toString(),
          state: accepted ? (height > graceEnd ? 'Refund eligible' : 'Accepted')
            : (height >= Number(deadline) ? 'Expired offer' : 'Offered'),
          content: value(contract, 'content').toHex(),
        };
      }
    }
    if (id && kind === 'channel') {
      const channel = some<Struct>(await economy.channels(id));
      if (channel && value(channel, 'payee').toHex() === ownerHex) {
        result.channel = {
          id, deposit: value(channel, 'deposit').toString(), paid: value(channel, 'paid').toString(),
          expiry: value(channel, 'expires').toString(),
        };
      }
    }
    for (let top = height; top >= from; top -= 6) {
      const blocks = Array.from({ length: Math.min(6, top - from + 1) }, (_, index) => top - index);
      const batches = await Promise.all(blocks.map(async (block) => {
        const hash = await api.rpc.chain.getBlockHash(block);
        const historic = await api.at(hash);
        return (await historic.query.system.events()) as Vec<EventRecord>;
      }));
      for (const [index, events] of batches.entries()) {
        for (const { event } of events) {
          if (event.section === 'resourceEconomy' && event.method === 'ContractSettled' && event.data[1].toHex() === ownerHex) {
            result.settlements.push({ id: event.data[0].toString(), block: blocks[index], amount: event.data[2].toString() });
          }
        }
      }
    }
    return result;
  };
  try {
    return await Promise.race([
      query(),
      new Promise<never>((_, reject) => {
        timer = setTimeout(() => reject(new Error('The local chain did not respond in time.')), DEADLINE);
      }),
    ]);
  } finally {
    clearTimeout(timer);
    await provider.disconnect().catch(() => {});
  }
}

export function formatUnits(raw: string, decimals: number) {
  const digits = BigInt(raw).toString().padStart(decimals + 1, '0');
  if (decimals === 0) return digits;
  const fraction = digits.slice(-decimals).replace(/0+$/, '');
  return digits.slice(0, -decimals) + (fraction ? `.${fraction}` : '');
}
