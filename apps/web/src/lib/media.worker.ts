/// <reference lib="webworker" />
import { imageDimensions, INPUT_LIMIT, MAX_PIXELS } from './image-format';
import { MEDIA_LIMIT } from './social';

const worker = self as unknown as DedicatedWorkerGlobalScope;

worker.addEventListener('message', async ({ data }: MessageEvent<File>) => {
  let image: ImageBitmap | undefined;
  try {
    if (data.size > INPUT_LIMIT) throw new Error('The source image exceeds 8 MB.');
    const size = imageDimensions(new Uint8Array(await data.arrayBuffer()));
    if (!size.width || !size.height || Math.max(size.width, size.height) > 6_000 ||
        size.width * size.height > MAX_PIXELS) throw new Error('The source image dimensions are too large.');
    image = await createImageBitmap(data, { imageOrientation: 'from-image' });
    const ratio = Math.min(1, 1280 / Math.max(image.width, image.height));
    const canvas = new OffscreenCanvas(Math.max(1, Math.round(image.width * ratio)), Math.max(1, Math.round(image.height * ratio)));
    const draw = canvas.getContext('2d');
    if (!draw) throw new Error('Image compression is unavailable in this browser.');
    draw.drawImage(image, 0, 0, canvas.width, canvas.height);
    let blob: Blob | undefined;
    for (const quality of [0.86, 0.74, 0.62, 0.49, 0.37, 0.25]) {
      blob = await canvas.convertToBlob({ type: 'image/webp', quality });
      if (blob.type !== 'image/webp') throw new Error('WebP encoding is unavailable in this browser.');
      if (blob.size <= 150_000) break;
    }
    if (!blob || blob.size > MEDIA_LIMIT) throw new Error('This image could not be compressed below 300 KB.');
    worker.postMessage({ blob });
  } catch (error) {
    worker.postMessage({ error: error instanceof Error ? error.message : 'Image compression failed.' });
  } finally {
    image?.close();
  }
});
