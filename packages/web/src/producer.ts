import type { PcmRing } from "./ring.js";
import type { WasmRuntime } from "./runtime.js";

/** Worker only. Render whole DSP blocks without waiting for an empty ring. */
export class PcmProducer {
  private readonly left: Float32Array;
  private readonly right: Float32Array;
  private offset: number;

  constructor(private readonly blockSize: number) {
    this.left = new Float32Array(blockSize);
    this.right = new Float32Array(blockSize);
    this.offset = blockSize;
  }

  flush(): void {
    this.offset = this.blockSize;
  }

  fill(source: Pick<WasmRuntime, "process">, ring: PcmRing, target: number): void {
    // Budget from one snapshot. Never chase a concurrently advancing READ.
    const buffered = ring.buffered();
    let needed = Math.min(target, ring.frames) - buffered;
    let space = ring.frames - buffered;
    while (needed > 0) {
      if (this.offset === this.blockSize && this.blockSize <= space) {
        const [left, right] = source.process();
        if (!ring.write(left, right)) throw new Error("Unable to publish Web Audio block");
        needed -= this.blockSize;
        space -= this.blockSize;
        continue;
      }
      if (this.offset === this.blockSize) {
        // A custom ring or control prefill can leave less than one block.
        // Wasm views are invalidated by the next control command.
        const [left, right] = source.process();
        this.left.set(left);
        this.right.set(right);
        this.offset = 0;
      }
      const count = Math.min(this.blockSize - this.offset, space);
      const end = this.offset + count;
      if (!ring.write(this.left.subarray(this.offset, end), this.right.subarray(this.offset, end)))
        throw new Error("Unable to publish Web Audio block remainder");
      this.offset = end;
      needed -= count;
      space -= count;
    }
  }
}
