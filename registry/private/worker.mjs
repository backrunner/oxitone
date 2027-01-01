import { Buffer } from "node:buffer";
import { createHash, timingSafeEqual } from "node:crypto";

const product = /^[a-z0-9][a-z0-9_-]{0,63}$/;
const identifier = /^[a-zA-Z0-9._~:-]{1,256}$/;
const route = /^\/v1\/([a-z0-9][a-z0-9_-]{0,63})\/(registry\.json(?:\.sig)?|[a-f0-9]{64}\.oxp)$/;
const responseHeaders = {
  "Cache-Control": "private, no-store",
  Vary: "Authorization, X-Oxitone-License-Id",
  "X-Content-Type-Options": "nosniff",
};

function reject(status) {
  return new Response(null, {
    status,
    headers: {
      ...responseHeaders,
      ...(status === 401 ? { "WWW-Authenticate": 'Bearer realm="oxp"' } : {}),
      ...(status === 405 ? { Allow: "GET" } : {}),
    },
  });
}

function validGrant(grant) {
  return (
    grant &&
    typeof grant.licenseId === "string" &&
    identifier.test(grant.licenseId) &&
    typeof grant.tokenSha256 === "string" &&
    /^[a-f0-9]{64}$/.test(grant.tokenSha256) &&
    Array.isArray(grant.products) &&
    grant.products.every((id) => typeof id === "string" && product.test(id)) &&
    typeof grant.expiresAt === "string" &&
    new Date(grant.expiresAt).toISOString() === grant.expiresAt &&
    (grant.disabled === undefined || typeof grant.disabled === "boolean")
  );
}

// Replace this function with the vendor's account / entitlement service for larger deployments.
// Only a SHA-256 digest of a randomly generated high-entropy bearer token belongs here.
export async function authorize(request, env, productId) {
  const licenseId = request.headers.get("X-Oxitone-License-Id");
  const bearer = /^Bearer ([a-zA-Z0-9._~+/-]+=*)$/i.exec(request.headers.get("Authorization") ?? "")?.[1];
  if (!licenseId || !identifier.test(licenseId) || !bearer || bearer.length > 4096) return 401;

  const store = JSON.parse(env.OXP_LICENSES);
  if (
    store.formatVersion !== 1 ||
    !Array.isArray(store.grants) ||
    !store.grants.every(validGrant) ||
    new Set(store.grants.map((grant) => grant.licenseId)).size !== store.grants.length
  )
    return 503;
  const grant = store.grants.find((entry) => entry.licenseId === licenseId);
  const digest = createHash("sha256").update(bearer).digest();
  const expected = grant ? Buffer.from(grant.tokenSha256, "hex") : Buffer.alloc(32);
  if (!timingSafeEqual(digest, expected) || !grant) return 401;
  if (grant.disabled || Date.parse(grant.expiresAt) <= Date.now() || !grant.products.includes(productId)) return 403;
  return 200;
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    const match = route.exec(url.pathname);
    if (request.method !== "GET") return reject(405);
    if (url.protocol !== "https:" || url.search || !match) return reject(404);
    try {
      const status = await authorize(request, env, match[1]);
      if (status !== 200) return reject(status);
      // A fresh Request keeps credentials, cookies and client-controlled range headers out of asset storage.
      const asset = await env.ASSETS.fetch(new Request(url));
      if (asset.status !== 200) return reject(asset.status === 404 ? 404 : 503);
      return new Response(asset.body, {
        headers: {
          ...responseHeaders,
          "Content-Type": match[2] === "registry.json" ? "application/json" : "application/octet-stream",
        },
      });
    } catch {
      return reject(503);
    }
  },
};
