/* Raw WASM host: WebAssembly.instantiate only, no dlp_logic.js loader. */
const fs = require("fs");
const path = require("path");

const CONFIG = `reverse_mask=21
keyword=alpha
keyword=bravo
keyword=charlie
keyword=delta
keyword=echo
keyword=foxtrot
`;

function lastError(exports) {
  const len = exports.dlp_last_error_len();
  if (!len) {
    return "unknown wasm error";
  }
  const ptr = exports.dlp_last_error_ptr();
  return Buffer.from(exports.memory.buffer, ptr, len).toString("utf8");
}

function allocCopy(exports, bytes) {
  const ptr = exports.dlp_alloc(bytes.length);
  Buffer.from(exports.memory.buffer, ptr, bytes.length).set(bytes);
  return ptr;
}

function transform(exports, handle, name, input) {
  const inPtr = allocCopy(exports, input);
  const outPtrPtr = exports.dlp_alloc(4);
  const outLenPtr = exports.dlp_alloc(4);
  const status = exports[name](handle, inPtr, input.length, outPtrPtr, outLenPtr);
  if (status !== 0) {
    throw new Error(lastError(exports));
  }
  const view = new DataView(exports.memory.buffer);
  const outPtr = view.getUint32(outPtrPtr, true);
  const outLen = view.getUint32(outLenPtr, true);
  const out = Buffer.from(exports.memory.buffer, outPtr, outLen);
  const copy = Buffer.from(out);
  exports.dlp_free(outPtr, outLen);
  exports.dlp_free(inPtr, input.length);
  exports.dlp_free(outPtrPtr, 4);
  exports.dlp_free(outLenPtr, 4);
  return copy;
}

async function main() {
  const wasmPath = path.join(__dirname, "..", "dlp_logic.wasm");
  const bytes = fs.readFileSync(wasmPath);
  const { instance } = await WebAssembly.instantiate(bytes, {});
  const exports = instance.exports;

  const configBytes = Buffer.from(CONFIG, "utf8");
  const configPtr = allocCopy(exports, configBytes);
  const handle = exports.dlp_engine_new(configPtr, configBytes.length);
  if (!handle) {
    throw new Error(lastError(exports));
  }

  const input = Buffer.from("secret log line\nuser=alice", "utf8");
  const cipher = transform(exports, handle, "dlp_obfuscate", input);
  const plain = transform(exports, handle, "dlp_deobfuscate", cipher);
  if (!plain.equals(input)) {
    throw new Error("round-trip mismatch");
  }
  if (cipher[cipher.indexOf(0x0a)] !== 0x0a && !cipher.includes(0x0a)) {
    throw new Error("newline was not preserved");
  }

  exports.dlp_engine_free(handle);
  exports.dlp_free(configPtr, configBytes.length);
  console.log("raw wasm round-trip ok");
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
