const BASE = process.env.DLP_API || "http://127.0.0.1:8787";
const PAYLOAD = "secret log line\nuser=alice";

async function post(path, payload) {
  const response = await fetch(BASE + path, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ payload }),
  });
  const body = await response.json();
  if (!response.ok) {
    throw new Error(body.error || "request failed");
  }
  return body.result;
}

async function main() {
  const health = await fetch(BASE + "/health");
  if (!health.ok) {
    throw new Error("server is not healthy");
  }
  const cipher = await post("/v1/obfuscate", PAYLOAD);
  if (!cipher.includes("\n")) {
    throw new Error("newline was not preserved");
  }
  const plain = await post("/v1/deobfuscate", cipher);
  if (plain !== PAYLOAD) {
    throw new Error("round-trip mismatch");
  }
  console.log("round-trip ok");
}

main().catch((err) => {
  console.error(err.message || err);
  process.exit(1);
});
