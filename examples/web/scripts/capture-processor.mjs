/* global AudioWorkletProcessor, registerProcessor */
// Test-only tap attached after the production worklet on a verified no-device context.
// A fixed buffer bounds the recording. The host reads it only after suspension.
class CaptureProcessor extends AudioWorkletProcessor {
  constructor({ processorOptions }) {
    super();
    this.left = new Float32Array(processorOptions.left);
    this.right = new Float32Array(processorOptions.right);
    this.offset = 0;
  }
  process(inputs) {
    const input = inputs[0];
    if (input.length === 2 && this.offset + input[0].length <= this.left.length) {
      this.left.set(input[0], this.offset);
      this.right.set(input[1], this.offset);
      this.offset += input[0].length;
    }
    return true;
  }
}
registerProcessor("oxitone-capture", CaptureProcessor);
