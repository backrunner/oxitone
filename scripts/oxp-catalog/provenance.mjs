import { createVerifier } from "sigstore";

const predicate = "https://slsa.dev/provenance/v1";
const verifiers = new Map();

export function checkStatement(statement, { spec, integrity }, policy) {
  const workflow = statement?.predicate?.buildDefinition?.externalParameters?.workflow;
  const subject = statement?.subject?.[0];
  if (
    statement?.predicateType !== predicate ||
    statement?.subject?.length !== 1 ||
    subject?.name !== "pkg:npm/" + spec.replace(/^@/, "%40") ||
    subject?.digest?.sha512 !== Buffer.from(integrity.slice(7), "base64").toString("hex") ||
    workflow?.ref !== policy.ref ||
    workflow?.repository !== "https://github.com/" + policy.repository ||
    workflow?.path !== ".github/workflows/" + policy.workflow
  )
    throw new Error("npm provenance does not match the approved release " + spec);
}

async function attestations(spec) {
  const response = await fetch("https://registry.npmjs.org/-/npm/v1/attestations/" + spec.replace("/", "%2f"), {
    redirect: "error",
    signal: AbortSignal.timeout(15000),
  });
  if (!response.ok) throw new Error("Missing npm provenance for " + spec);
  const chunks = [];
  let total = 0;
  for await (const chunk of response.body) {
    if ((total += chunk.length) > 1024 ** 2) throw new Error("Oversized npm attestation");
    chunks.push(chunk);
  }
  return JSON.parse(Buffer.concat(chunks)).attestations;
}

/** Check the issuer and exact workflow certificate as well as the signed tarball subject. */
export async function checkProvenance(release, policy) {
  const list = await attestations(release.spec);
  const bundle = list.find((a) => a.predicateType === predicate)?.bundle;
  if (!bundle?.dsseEnvelope) throw new Error("Missing SLSA provenance for " + release.spec);
  const uri = "https://github.com/" + policy.repository + "/.github/workflows/" + policy.workflow + "@" + policy.ref;
  if (!verifiers.has(uri)) {
    verifiers.set(
      uri,
      createVerifier({
        certificateIssuer: "https://token.actions.githubusercontent.com",
        certificateIdentityURI: uri,
      }),
    );
  }
  const verifier = await verifiers.get(uri);
  verifier.verify(bundle);
  checkStatement(JSON.parse(Buffer.from(bundle.dsseEnvelope.payload, "base64")), release, policy);
}
