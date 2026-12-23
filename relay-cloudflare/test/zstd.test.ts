import { SELF } from "cloudflare:test";
import { describe, expect, it } from "vitest";

import { BadRequest } from "../src/protocol";
import { MAX_DECODED_BYTES, PayloadTooLarge, inflate } from "../src/relay";
import { zstdCompress } from "./helpers";

const BLOCK = 128 * 1024;

function blockHeader(last: boolean, kind: number, size: number): number[] {
  const h = (last ? 1 : 0) | (kind << 1) | (size << 3);
  return [h & 0xff, (h >> 8) & 0xff, (h >> 16) & 0xff];
}

function padded(prefix: string, total: number): Uint8Array {
  const head = new TextEncoder().encode(prefix);
  const out = [0x28, 0xb5, 0x2f, 0xfd, 0x00, 0x38, ...blockHeader(false, 0, head.length), ...head];
  let left = total - head.length;
  while (left > 0) {
    const size = Math.min(left, BLOCK);
    left -= size;
    out.push(...blockHeader(left === 0, 1, size), 0x20);
  }
  return new Uint8Array(out);
}

describe("P0-2: the zstd decoder stops at its ceiling", () => {
  it("passes a body of exactly the limit and refuses one byte more", () => {
    expect(inflate(padded("{}", 4096), 4096).length).toBe(4096);
    expect(() => inflate(padded("{}", 4097), 4096)).toThrow(PayloadTooLarge);
  });

  it("refuses a declared content size over the limit before it allocates", () => {
    const frame = new Uint8Array([
      0x28, 0xb5, 0x2f, 0xfd, 0xe0, 0, 0, 0, 0, 0, 1, 0, 0, ...blockHeader(true, 1, 1), 0x20,
    ]);
    expect(() => inflate(frame, MAX_DECODED_BYTES)).toThrow(PayloadTooLarge);
  });

  it("refuses a window libzstd would refuse", () => {
    const frame = new Uint8Array([0x28, 0xb5, 0x2f, 0xfd, 0x00, 0xa0, ...blockHeader(true, 1, 1), 0x20]);
    expect(() => inflate(frame, MAX_DECODED_BYTES)).toThrow(BadRequest);
  });

  it("decodes a body of several frames as before", () => {
    const raw = new TextEncoder().encode("x".repeat(100_000));
    expect(inflate(zstdCompress(raw), MAX_DECODED_BYTES)).toEqual(raw);
  });

  it("answers a bomb with 413 on the wire", async () => {
    const response = await SELF.fetch("https://relay/v1/graphs/bomb/pages/page-a/updates", {
      method: "POST",
      headers: {
        authorization: "Bearer alpha",
        "content-encoding": "zstd",
        "content-type": "application/json",
      },
      body: padded('{"updates":[]}', MAX_DECODED_BYTES + 1),
    });
    expect(response.status).toBe(413);
    expect(await response.text()).toBe("payload too large");
  });
});
