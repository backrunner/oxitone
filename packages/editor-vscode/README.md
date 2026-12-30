# Oxitone for VS Code

Edit TypeScript and the GPUI DAW through the same live Document Service. No source IDs or binding annotations are required.

1. Install the development VSIX (`pnpm --filter oxitone-vscode package` produces `target/oxitone-vscode.vsix`). Use **Extensions: Install from VSIX** in VS Code.
2. In a trusted local workspace, run **Oxitone: New Project** or click the new file icon in **Oxitone Project**. Choose a single `.oxi` file or a TypeScript folder and give it a name. The DAW opens the new song and VS Code opens the linked `src/song.ts`.
3. Edit the sources in the **Oxitone Project** explorer. These linked TypeScript tabs synchronize unsaved text with the DAW. **Cmd+S**, **Save All**, and auto save persist through the project's transaction journal.

The explorer shows the project name and relative file paths. If a syntax error stops the build, select its entry in **Problems** to open the affected line. The marker clears when the draft builds again.

For an existing song, run **Oxitone: Open Project in DAW** from an open `.ts`, `.mts` or `oxitone.json` file, or select a project folder or `.oxi` file in the picker. When you start from a module in a manifest project, the DAW loads the song and VS Code opens the selected module.

The extension looks for an installed `node_modules/.bin/oxitone` from the project folder up to its workspace root, then uses `oxitone` on PATH. Opening a new song needs no dependency install. To select a specific CLI, set `oxitone.executable` to its path. Leave `oxitone.arguments` empty unless you use a custom launcher.

You can also run `oxitone daw song.ts` in a terminal, then use **Oxitone: Connect to DAW Session** with the printed document socket path. Multiple sessions are supported. The server and extension must run on the same machine; the current GPUI application targets macOS.

**Oxitone: Undo Project Transaction** and **Redo Project Transaction** use the DAW's shared history (`Cmd+Alt+Z` / `Cmd+Alt+Shift+Z` on macOS). Normal editor Undo retains VS Code's text editing behavior and synchronizes the resulting text as a new project transaction.

Closing a linked tab does not undo transactions already synchronized to the DAW. Use project Undo to discard a transaction or Save to persist the project. The status bar distinguishes source and accepted revisions.

Concurrent edits keep both versions. **Oxitone: Review Editor Conflict** opens a DAW/editor diff and offers the common base before choosing a version. A choice expires when either version changes. Disconnection retains unsaved text; reconnecting the same socket reconciles it before submission. Invalid source remains editable with the last accepted DAW graph; the current server requires valid source for journal Save.

Only the linked `oxitone:` tabs participate in unsaved synchronization and journal Save. Ordinary filesystem tabs continue to use disk watching. Save those tabs before starting a DAW session and edit the linked tabs while it runs. Source import/export statements remain normal TypeScript; evaluation and npm resolution run in the project's Node service. The linked scheme provides TypeScript highlighting; full TypeScript language-service navigation across npm dependencies is not yet integrated.

**Oxitone: Create TypeScript Source File** suggests the next free module beside the entry, such as `src/part-1.ts`. Enter `beat.ts` to create a sibling, or `src/beat.ts` for a path relative to the project folder. The parent directory must exist and be writable in this session. Other linked modules can import or re-export the file before Save. Use `.js` imports for `.ts` and `.mjs` for `.mts`. Creating a file joins the shared Undo/Redo history, and project Save persists its creation or removal after Undo.

**Oxitone: Install Plugin Package** accepts an npm package name and optional version. Installation runs through the Document Service. Plugin discovery and materialization review are available in GPUI; materializing notes or effect chains writes local project code and preserves dependency source.

The service restricts source writes to enrolled project roots. **Rename TypeScript Source File** and **Delete TypeScript Source File** protect the entry and manifest. A bare name keeps a renamed file in the same folder. Paths containing directories are relative to the project folder. Session endpoints and source baselines stay in VS Code's local workspace state for recovery.

Development: build the workspace dependencies and `cargo build -p oxitone-preview`, then `pnpm --filter oxitone-vscode build`. `pnpm --filter oxitone-vscode test:host` downloads an isolated VS Code 1.96.4 test host and exercises real editor buffers, auto save, reconnection and the production launch command. Its GPUI runs headless with a simulated sink; it never opens an audio device. Bundle/VSIX output belongs in ignored `dist`/`target`; no marketplace publishing is performed.
