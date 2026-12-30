export { EditorDocumentSession } from "./session.js";
export type { EditorSessionView } from "./session.js";
export type { EditorBuffer, EditorBufferInput } from "./buffers.js";
export { EditorConnection } from "./connection.js";
export type { EditorConnectionState } from "./connection.js";
// Keep project discovery available to editor hosts without importing the native engine.
export { resolveSourceProject } from "../source/files/project-config.js";
