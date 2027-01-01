import { ErrorCode, OxitoneError, type OxpRegistryAccess } from "@oxitone/protocol";
import { oxpError } from "./format.js";

/** Persist references only. SDK callers may instead resolve a keychain or short-lived grant on demand. */
export interface OxpRegistryAuth {
  tokenEnv?: string;
  licenseIdEnv?: string;
}
export interface OxpRegistryCredentials {
  token?: string;
  licenseId?: string;
}
export type OxpCredentialProvider = () => OxpRegistryCredentials | Promise<OxpRegistryCredentials>;

export function normalizeAuth(input: OxpRegistryAuth | OxpCredentialProvider) {
  if (typeof input === "function") return input;
  if (
    !input ||
    typeof input !== "object" ||
    Array.isArray(input) ||
    !Object.keys(input).length ||
    Object.entries(input).some(
      ([k, v]) =>
        (k !== "tokenEnv" && k !== "licenseIdEnv") ||
        typeof v !== "string" ||
        !/^[A-Za-z_][A-Za-z0-9_]{0,127}$/.test(v),
    )
  )
    throw oxpError("Expected OXP credential environment variable names", ErrorCode.InvalidProject);
  return { ...input };
}

export function authError(status: 401 | 403) {
  return new OxitoneError(
    ErrorCode.AssetUnavailable,
    status === 401
      ? "OXP registry authentication required (HTTP 401). Check your credentials."
      : "OXP registry access denied (HTTP 403). Check your product license.",
    { details: { status } },
  );
}

export async function registryHeaders(auth?: OxpRegistryAuth | OxpCredentialProvider) {
  if (!auth) return;
  const headers: Record<string, string> = {};
  try {
    const { token, licenseId } =
      typeof auth === "function"
        ? await auth()
        : {
            token: auth.tokenEnv ? (process.env[auth.tokenEnv] ?? "") : undefined,
            licenseId: auth.licenseIdEnv ? (process.env[auth.licenseIdEnv] ?? "") : undefined,
          };
    if (token !== undefined) {
      if (typeof token !== "string" || token.length > 4096 || !/^[a-zA-Z0-9._~+/-]+=*$/.test(token))
        throw authError(401);
      headers.Authorization = "Bearer " + token;
    }
    if (licenseId !== undefined) {
      if (typeof licenseId !== "string" || !/^[a-zA-Z0-9._~:-]{1,256}$/.test(licenseId)) throw authError(401);
      headers["X-Oxitone-License-Id"] = licenseId;
    }
    if (!token && !licenseId) throw authError(401);
    return headers;
  } catch {
    // Provider exceptions may contain tokens, account identifiers or password-manager diagnostics.
    throw new OxitoneError(ErrorCode.InvalidProject, "Missing or invalid OXP registry credentials");
  }
}

export function verifyAccess(
  access: OxpRegistryAccess | undefined,
  productId: string | undefined,
  headers: Record<string, string> | undefined,
) {
  if (productId && access?.productId !== productId) throw oxpError("OXP registry product mismatch");
  if (!access) return;
  if (
    (access.tokenRequired && !headers?.Authorization) ||
    (access.licenseIdRequired && !headers?.["X-Oxitone-License-Id"])
  )
    throw authError(401);
}
