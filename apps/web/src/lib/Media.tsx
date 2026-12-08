import { Eye, ImageOff } from 'lucide-react';
import { useEffect, useState } from 'react';
import { loadImage } from './peers';
import { mediaExpiry, type ThreadView } from './social';
import type { Peer } from './db';

export default function Media({
  thread,
  peers,
  networkSignal,
  hideSensitive,
  now,
  compact = false,
}: {
  thread: ThreadView;
  peers: Peer[];
  networkSignal: AbortSignal;
  hideSensitive: boolean;
  now: number;
  compact?: boolean;
}) {
  const [revealedId, setRevealedId] = useState('');
  const [url, setUrl] = useState('');
  const [unavailable, setUnavailable] = useState(false);
  const media = thread.media;
  const expired = now >= mediaExpiry(thread);
  const obscured = Boolean(media?.sensitive && hideSensitive && revealedId !== media.id);

  useEffect(() => {
    setUrl('');
    setUnavailable(false);
    if (!media || expired || obscured) return;
    const controller = new AbortController();
    const signal = AbortSignal.any([controller.signal, networkSignal]);
    let objectUrl = '';
    void loadImage(media, peers, signal)
      .then((blob) => {
        if (signal.aborted) return;
        if (blob) {
          objectUrl = URL.createObjectURL(blob);
          setUrl(objectUrl);
        } else {
          setUnavailable(true);
        }
      })
      .catch(() => {
        if (!signal.aborted) setUnavailable(true);
      });
    return () => {
      controller.abort();
      if (objectUrl) URL.revokeObjectURL(objectUrl);
    };
  }, [media, peers, networkSignal, expired, obscured]);

  if (!media) return null;
  if (expired)
    return (
      <div className="media-state">
        <ImageOff size={17} /> Media retention expired
      </div>
    );
  if (obscured)
    return (
      <button className="media-state" onClick={() => setRevealedId(media.id)}>
        <Eye size={17} /> Reveal sensitive image
      </button>
    );
  if (url)
    return (
      <img
        className={compact ? 'thread-image compact' : 'thread-image'}
        src={url}
        alt={`Attachment for ${thread.title}`}
      />
    );
  if (unavailable)
    return (
      <div className="media-state">
        <ImageOff size={17} /> Media currently unavailable
      </div>
    );
  return null;
}
