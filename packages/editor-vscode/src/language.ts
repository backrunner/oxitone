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

  constructor(private readonly sessions: ReadonlyMap<string, LinkedSession>) {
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
    this.diagnostics.clear();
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
      const item = new vscode.Diagnostic(range, mapped.message, vscode.DiagnosticSeverity.Error);
      item.source = "oxitone";
      item.code = mapped.code;
      this.diagnostics.set(uri, [item]);
    }
  }

  dispose(): void {
    this.diagnostics.dispose();
    this.completion.dispose();
  }
}
