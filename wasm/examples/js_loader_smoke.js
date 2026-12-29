const fs = require("fs");
const path = require("path");
const { DlpLogic } = require("../dlp_logic.js");

const CONFIG = `reverse_mask=21
keyword=alpha
keyword=bravo
keyword=charlie
keyword=delta
keyword=echo
keyword=foxtrot
`;

async function main() {
  const wasmPath = path.join(__dirname, "..", "dlp_logic.wasm");
  const engine = await DlpLogic.load(fs.readFileSync(wasmPath));
  engine.loadConfig(CONFIG);
  const input = Buffer.from("secret log line\nuser=alice", "utf8");
  const cipher = engine.obfuscate(input);
  const plain = engine.deobfuscate(cipher);
  if (Buffer.compare(Buffer.from(plain), input) !== 0) {
    throw new Error("loader round-trip mismatch");
  }
  if (!Buffer.from(cipher).includes(0x0a)) {
    throw new Error("newline was not preserved");
  }
  engine.free();
  console.log("js loader round-trip ok");
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
