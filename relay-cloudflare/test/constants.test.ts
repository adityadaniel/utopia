import { env } from "cloudflare:test";
import { describe, expect, it } from "vitest";

import shared from "../protocol-constants.json";
import { DEFAULT_QUOTA_BYTES } from "../src/graph";
import { PROTOCOL_VERSION } from "../src/protocol";
import { MAX_BODY_BYTES, quotaFrom } from "../src/relay";

describe("protocol-constants.json, shared with utopia-syncd", () => {
  it("names the Worker's protocol version, body limit and default quota", () => {
    expect(PROTOCOL_VERSION).toBe(shared.protocol_version);
    expect(MAX_BODY_BYTES).toBe(shared.max_body_bytes);
    expect(DEFAULT_QUOTA_BYTES).toBe(shared.default_quota_bytes);
  });

  it("is the quota wrangler.jsonc ships", () => {
    expect(quotaFrom(env)).toBe(shared.default_quota_bytes);
  });
});
