export async function compressImage(file: File) {
  const worker = new Worker(new URL('./media.worker.ts', import.meta.url), { type: 'module' });
  let deadline: ReturnType<typeof setTimeout> | undefined;
  try {
    return await new Promise<Blob>((resolve, reject) => {
      deadline = setTimeout(() => reject(new Error('Image compression timed out.')), 20_000);
      worker.onmessage = ({ data }) => data.blob ? resolve(data.blob) : reject(new Error(data.error));
      worker.onerror = () => reject(new Error('Image processing could not start.'));
      worker.postMessage(file);
    });
  } finally {
    clearTimeout(deadline);
    worker.terminate();
  }
}
