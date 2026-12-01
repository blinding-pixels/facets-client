const BASE64_ENCODE_CHUNK_BYTES = 0x8000;

export const encodeYdocUpdate = (update: Uint8Array): string => {
  let binary = "";
  for (
    let offset = 0;
    offset < update.length;
    offset += BASE64_ENCODE_CHUNK_BYTES
  ) {
    const chunk = update.subarray(offset, offset + BASE64_ENCODE_CHUNK_BYTES);
    binary += String.fromCharCode(...chunk);
  }
  return btoa(binary);
};

export const decodeYdocUpdate = (value: string): Uint8Array => {
  const binary = atob(value);
  const bytes = new Uint8Array(binary.length);
  for (let index = 0; index < binary.length; index += 1) {
    bytes[index] = binary.charCodeAt(index);
  }
  return bytes;
};
