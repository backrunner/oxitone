import { ErrorCode, OxitoneError } from "@oxitone/protocol";

/** A newer document operation invalidated this work. Disk conflicts use the same public code. */
export class DocumentRevisionChanged extends OxitoneError {
  constructor() {
    super(ErrorCode.SourceChanged, "document revision changed or conflicts with external source");
  }
}
