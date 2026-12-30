import * as vscode from "vscode";
import { completionsForLinePrefix, mapDocumentDiagnostic, type CompletionEntry } from "./language-model";
import type { LinkedSession } from "./linked-session";
import { scheme, sourceUri } from "./uris";

function completionKind(kind: CompletionEntry["kind"]): vscode.CompletionItemKind {
  switch (kind) {
    case "method":
      return vscode.CompletionItemKind.Method;
    case "property":
      return vscode.CompletionItemKind.Property;
    case "function":
      return vscode.CompletionItemKind.Function;
    case "class":
      return vscode.CompletionItemKind.Class;
  }
}

/** Publishes live Document Service diagnostics and Oxitone SDK completions for `oxitone:` buffers. */
export class OxitoneLanguageSupport implements vscode.Disposable {
  private readonly diagnostics = vscode.languages.createDiagnosticCollection("oxitone");
  private readonly completion: vscode.Disposable;
  private readonly onProblemsChanged: vscode.Disposable;

  constructor(private readonly sessions: ReadonlyMap<string, LinkedSession>) {
    this.onProblemsChanged = vscode.languages.onDidChangeDiagnostics(({ uris }) => {
      if (uris.some((uri) => uri.scheme === scheme && this.sessions.has(uri.authority))) this.refresh();
    });
    this.completion = vscode.languages.registerCompletionItemProvider(
      { scheme },
      {
        provideCompletionItems(document, position) {
          if (!/\.(?:[cm]?ts|tsx)$/i.test(document.uri.path)) return [];
          const prefix = document.lineAt(position.line).text.slice(0, position.character);
          return completionsForLinePrefix(prefix).map((entry) => {
            const item = new vscode.CompletionItem(entry.label, completionKind(entry.kind));
            item.detail = entry.detail;
            if (entry.insertText) item.insertText = new vscode.SnippetString(entry.insertText);
            return item;
          });
        },
      },
      ".",
    );
  }

  refresh(): void {
    // The built-in TypeScript service can publish the same error before or
    // after us. Update only changed entries so our own events settle immediately.
    const stale = new Map<string, vscode.Uri>();
    this.diagnostics.forEach((uri) => stale.set(uri.toString(), uri));
    for (const session of this.sessions.values()) {
      const doc = session.view.document;
      if (!doc || doc.status === "ready") continue;
      const fallbackPath = doc.entry ?? doc.files[0]?.path;
      if (!fallbackPath) continue;
      const mapped = mapDocumentDiagnostic(
        doc.diagnostic,
        fallbackPath,
        doc.files.map((f) => f.path),
      );
      if (!mapped) continue;
      const uri = sourceUri(session.id, mapped.filePath);
      const range = new vscode.Range(mapped.line, mapped.column, mapped.line, mapped.column + 1);
      if (
        doc.diagnostic?.location &&
        vscode.languages
          .getDiagnostics(uri)
          .some(
            (item) =>
              item.source === "ts" &&
              item.severity === vscode.DiagnosticSeverity.Error &&
              item.message === mapped.message &&
              item.range.start.isEqual(range.start),
          )
      )
        continue;
      stale.delete(uri.toString());
      const current = this.diagnostics.get(uri)?.[0];
      if (current?.code === mapped.code && current.message === mapped.message && current.range.isEqual(range)) continue;
      const item = new vscode.Diagnostic(range, mapped.message, vscode.DiagnosticSeverity.Error);
      item.source = "oxitone";
      item.code = mapped.code;
      this.diagnostics.set(uri, [item]);
    }
    for (const uri of stale.values()) this.diagnostics.delete(uri);
  }

  dispose(): void {
    this.onProblemsChanged.dispose();
    this.diagnostics.dispose();
    this.completion.dispose();
  }
}
