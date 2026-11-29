import { previewResponseSchema, type PreviewResponse } from "@oxitone/protocol";

/**
 * Validate a native reply envelope separately from its reverse Document requests. The Document Service
 * validates each request and answers a malformed but correlatable one with a rejected response, so one
 * invalid GUI command cannot terminate the viewer connection and discard unsaved source drafts.
 */
export function parsePreviewResponse(value: unknown): { response: PreviewResponse; documentRequests: unknown[] } {
  if (typeof value !== "object" || value === null || Array.isArray(value) || !("documentRequests" in value))
    return { response: previewResponseSchema.parse(value), documentRequests: [] };
  const { documentRequests, ...envelope } = value as Record<string, unknown>;
  const response = previewResponseSchema.parse(envelope);
  if (documentRequests === undefined) return { response, documentRequests: [] };
  if (
    (response.type !== "state" && response.type !== "rejected") ||
    !Array.isArray(documentRequests) ||
    documentRequests.length > 64
  )
    throw new Error("Preview response carries an invalid document request batch");
  return { response, documentRequests };
}
