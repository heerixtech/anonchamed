export const INPUT_LIMIT = 8 * 1024 * 1024;
export const MAX_PIXELS = 20_000_000;

export function imageDimensions(bytes: Uint8Array): { format: 'png' | 'jpeg' | 'webp'; width: number; height: number } {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const tag = (start: number, value: string) =>
    [...value].every((character, i) => bytes[start + i] === character.charCodeAt(0));
  if (bytes.length >= 24 && view.getUint32(0) === 0x89504e47 && view.getUint32(4) === 0x0d0a1a0a &&
      view.getUint32(8) === 13 && tag(12, 'IHDR')) {
    return { format: 'png', width: view.getUint32(16), height: view.getUint32(20) };
  }
  if (bytes.length >= 30 && tag(0, 'RIFF') && tag(8, 'WEBP') && view.getUint32(4, true) + 8 === bytes.length) {
    if (tag(12, 'VP8X') && view.getUint32(16, true) === 10 && !(bytes[20] & 2)) {
      const size = (offset: number) => 1 + bytes[offset] + (bytes[offset + 1] << 8) + (bytes[offset + 2] << 16);
      return { format: 'webp', width: size(24), height: size(27) };
    }
    if (tag(12, 'VP8L') && bytes[20] === 0x2f) {
      const size = view.getUint32(21, true);
      return { format: 'webp', width: 1 + (size & 0x3fff), height: 1 + ((size >>> 14) & 0x3fff) };
    }
    if (tag(12, 'VP8 ') && bytes[23] === 0x9d && bytes[24] === 0x01 && bytes[25] === 0x2a) {
      return { format: 'webp', width: view.getUint16(26, true) & 0x3fff, height: view.getUint16(28, true) & 0x3fff };
    }
  }
  if (bytes[0] === 0xff && bytes[1] === 0xd8) {
    let offset = 2;
    while (offset + 4 < bytes.length && bytes[offset++] === 0xff) {
      while (bytes[offset] === 0xff) offset++;
      const marker = bytes[offset++];
      if (marker === 0xd9 || marker === 0xda || offset + 2 > bytes.length) break;
      const length = view.getUint16(offset);
      if (length < 2 || offset + length > bytes.length) break;
      if (length >= 8 && marker >= 0xc0 && marker <= 0xcf && ![0xc4, 0xc8, 0xcc].includes(marker)) {
        return { format: 'jpeg', height: view.getUint16(offset + 3), width: view.getUint16(offset + 5) };
      }
      offset += length;
    }
  }
  throw new Error('Choose a JPEG, PNG, or still WebP image.');
}
