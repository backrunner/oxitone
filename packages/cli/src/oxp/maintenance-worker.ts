import { maintainOxpLibrary } from "./maintenance.js";

maintainOxpLibrary().catch((error) => {
  console.error("[OXP] " + String(error));
  process.exitCode = 1;
});
