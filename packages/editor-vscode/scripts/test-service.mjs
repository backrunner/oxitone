import { ProjectDocument } from "@oxitone/cli/source";
import { DocumentDispatcher } from "../../cli/dist/source/document/document-dispatch.js";
import { openDocumentBridge } from "../../cli/dist/source/document/document-bridge.js";

const document = await ProjectDocument.open({ entry: process.argv[2] });
if (document.view.status !== "ready") throw new Error(JSON.stringify(document.view.diagnostic));
const dispatcher = new DocumentDispatcher(document);
const stop = await openDocumentBridge(process.argv[3], document, dispatcher);
process.stdout.write("READY\n");
process.once("SIGTERM", async () => {
  await stop();
  dispatcher.close();
  document.close();
});
