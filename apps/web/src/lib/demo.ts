import { saveMedia } from './db';
import { DAY, digest, hex, publicKey, signEvent, threadId, type RecordEntry, type Topic } from './social';

const examples: { topic: Topic; title: string; text: string; minutes: number; replies: string[]; votes: number }[] = [
  {
    topic: 'Creative', title: 'The city sounds different after midnight',
    text: 'Took the long way home last night. There’s something about empty stations and the hum of the last train that makes a familiar place feel completely new.',
    minutes: 24, replies: ['The reflections make this feel like a film still.', 'Blue hour stays underrated.'], votes: 24
  },
  {
    topic: 'Privacy', title: 'What makes a good online identity?',
    text: 'I like the idea of being recognizable inside a conversation without carrying a permanent profile into every new room. How much continuity do you really need?',
    minutes: 82, replies: ['Enough to follow a conversation, for me.', 'Thread-scoped names feel like a useful middle ground.'], votes: 17
  },
  {
    topic: 'Technology', title: 'Notes from running a tiny node at home',
    text: 'A spare machine, a few watts, and a weekend of reading network logs. The nicest part was watching a cached object survive a peer restart.',
    minutes: 166, replies: ['Did you try a three-peer setup?'], votes: 9
  },
  {
    topic: 'General', title: 'What have you been making lately?',
    text: 'Small projects welcome. Mine is a notebook of field recordings from places I’ve only passed through once.',
    minutes: 298, replies: ['A tiny radio from salvaged parts.'], votes: 6
  },
  {
    topic: 'Off Topic', title: 'No skip albums for a slow morning',
    text: 'Something with enough space in the mix to let the room in. I’m building a little list for weekends.',
    minutes: 420, replies: [], votes: 4
  }
];

export async function demoFeed(): Promise<RecordEntry[]> {
  const now = Date.now();
  let media: { id: string; bytes: number; expires: number; sensitive: boolean } | undefined;
  try {
    const response = await fetch(`${import.meta.env.BASE_URL}blue-hour-station.webp`);
    if (response.ok) {
      const image = await response.blob();
      const id = await digest(await image.arrayBuffer());
      await saveMedia(id, image);
      media = { id, bytes: image.size, expires: now + 7 * DAY, sensitive: false };
    }
  } catch {
    // The sample threads also work without their bundled image.
  }
  const output: RecordEntry[] = [];
  for (const [index, example] of examples.entries()) {
    const key = new Uint8Array(32).fill(index + 1);
    const author = publicKey(key);
    const nonce = hex(new Uint8Array(32).fill(index + 31));
    const thread = await threadId(author, nonce);
    const at = now - example.minutes * 60_000;
    const post = await signEvent({
      v: 1, kind: 'post', thread, nonce, author, at, title: example.title, text: example.text, topic: example.topic,
      ...(index === 0 && media ? { media } : {})
    }, key);
    output.push({ ...post, local: false, sample: true });
    for (const [replyIndex, message] of example.replies.entries()) {
      const replyKey = new Uint8Array(32).fill(51 + index * 3 + replyIndex);
      output.push({
        ...await signEvent({ v: 1, kind: 'comment', thread, author: publicKey(replyKey), at: at + 1000 + replyIndex, text: message }, replyKey),
        local: false, sample: true,
      });
    }
    for (let vote = 0; vote < example.votes; vote++) {
      const voteKey = new Uint8Array(32).fill(90 + vote);
      voteKey[0] = index;
      output.push({
        ...await signEvent({ v: 1, kind: 'reaction', thread, author: publicKey(voteKey), at: at + 5000 + vote, on: true }, voteKey),
        local: false, sample: true
      });
    }
  }
  return output;
}

