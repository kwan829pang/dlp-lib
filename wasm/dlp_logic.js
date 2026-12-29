(function (root, factory) {
  if (typeof module === "object" && module.exports) {
    module.exports = { DlpLogic: factory() };
  } else {
    root.DlpLogic = factory();
  }
})(typeof globalThis !== "undefined" ? globalThis : this, function () {
  const encoder = new TextEncoder();
  const decoder = new TextDecoder();

  function asBytes(input) {
    if (typeof input === "string") {
      return encoder.encode(input);
    }
    if (input instanceof Uint8Array) {
      return input;
    }
    if (input instanceof ArrayBuffer) {
      return new Uint8Array(input);
    }
    return new Uint8Array(input);
  }

  function bytesEqual(left, right) {
    if (left.length !== right.length) {
      return false;
    }
    let diff = 0;
    for (let i = 0; i < left.length; i++) {
      diff |= left[i] ^ right[i];
    }
    return diff === 0;
  }

  async function loadBytes(source, options) {
    if (typeof source === "string") {
      if (!options || options.allowUrl !== true) {
        throw new Error("URL wasm sources require { allowUrl: true }");
      }
      if (!options.expectedBytes) {
        throw new Error("URL wasm sources require { expectedBytes }");
      }
      const response = await fetch(source);
      if (!response.ok) {
        throw new Error("failed to fetch wasm: " + response.status);
      }
      const fetched = new Uint8Array(await response.arrayBuffer());
      const expected = asBytes(options.expectedBytes);
      if (!bytesEqual(fetched, expected)) {
        throw new Error("fetched wasm bytes do not match expectedBytes");
      }
      return fetched;
    }
    if (source instanceof ArrayBuffer) {
      return new Uint8Array(source);
    }
    if (ArrayBuffer.isView(source)) {
      return new Uint8Array(source.buffer, source.byteOffset, source.byteLength);
    }
    throw new Error("wasm source must be an ArrayBuffer, typed array, or URL");
  }

  function lastError(exports) {
    const len = exports.dlp_last_error_len();
    if (!len) {
      return "unknown wasm error";
    }
    const ptr = exports.dlp_last_error_ptr();
    const bytes = new Uint8Array(exports.memory.buffer, ptr, len);
    return decoder.decode(bytes);
  }

  function writeBytes(exports, bytes) {
    const ptr = exports.dlp_alloc(bytes.length);
    if (!ptr && bytes.length) {
      throw new Error("dlp_alloc failed");
    }
    new Uint8Array(exports.memory.buffer, ptr, bytes.length).set(bytes);
    return ptr;
  }

  function readAndFree(exports, ptr, len) {
    const copy = new Uint8Array(len);
    copy.set(new Uint8Array(exports.memory.buffer, ptr, len));
    exports.dlp_free(ptr, len);
    return copy;
  }

  class Engine {
    constructor(exports) {
      this.exports = exports;
      this.handle = 0;
      this.configPtr = 0;
      this.configLen = 0;
    }

    loadConfig(configText) {
      if (this.handle) {
        this.exports.dlp_engine_free(this.handle);
        this.handle = 0;
      }
      if (this.configPtr) {
        this.exports.dlp_free(this.configPtr, this.configLen);
        this.configPtr = 0;
        this.configLen = 0;
      }
      const bytes = encoder.encode(configText);
      this.configPtr = writeBytes(this.exports, bytes);
      this.configLen = bytes.length;
      bytes.fill(0);
      this.handle = this.exports.dlp_engine_new(this.configPtr, this.configLen);
      if (!this.handle) {
        const message = lastError(this.exports);
        this.exports.dlp_free(this.configPtr, this.configLen);
        this.configPtr = 0;
        this.configLen = 0;
        throw new Error(message);
      }
      this.exports.dlp_free(this.configPtr, this.configLen);
      this.configPtr = 0;
      this.configLen = 0;
    }

    transform(name, input) {
      if (!this.handle) {
        throw new Error("config is not loaded");
      }
      const bytes = asBytes(input);
      const inPtr = writeBytes(this.exports, bytes);
      const outPtrPtr = this.exports.dlp_alloc(4);
      const outLenPtr = this.exports.dlp_alloc(4);
      try {
        const status = this.exports[name](
          this.handle,
          inPtr,
          bytes.length,
          outPtrPtr,
          outLenPtr
        );
        if (status !== 0) {
          throw new Error(lastError(this.exports));
        }
        const view = new DataView(this.exports.memory.buffer);
        const outPtr = view.getUint32(outPtrPtr, true);
        const outLen = view.getUint32(outLenPtr, true);
        return readAndFree(this.exports, outPtr, outLen);
      } finally {
        this.exports.dlp_free(inPtr, bytes.length);
        this.exports.dlp_free(outPtrPtr, 4);
        this.exports.dlp_free(outLenPtr, 4);
      }
    }

    obfuscate(input) {
      return this.transform("dlp_obfuscate", input);
    }

    deobfuscate(input) {
      return this.transform("dlp_deobfuscate", input);
    }

    free() {
      if (this.handle) {
        this.exports.dlp_engine_free(this.handle);
        this.handle = 0;
      }
      if (this.configPtr) {
        this.exports.dlp_free(this.configPtr, this.configLen);
        this.configPtr = 0;
        this.configLen = 0;
      }
    }
  }

  return {
    async load(source, options) {
      const bytes = await loadBytes(source, options);
      const { instance } = await WebAssembly.instantiate(bytes, {});
      return new Engine(instance.exports);
    },
  };
});
