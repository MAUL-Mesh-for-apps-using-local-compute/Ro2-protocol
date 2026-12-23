// Run by scripts/js-test.sh, which starts a real hub in echo mode.
import assert from "node:assert/strict";
import { test } from "node:test";

import { Client, MaulError } from "maul";
import { localClient } from "maul/node";

const messages = [{ role: "user", content: "ping" }];

test("lists models and streams a reply", async () => {
  const client = await localClient();
  assert.deepEqual(await client.models(), ["reference-model"]);
  let reply = "";
  for await (const delta of client.respond(messages)) reply += delta.content ?? "";
  assert.equal(reply, "echo: ping");
});

test("a wrong token is a typed error", async () => {
  const [url] = (await import("node:fs")).readFileSync(`${process.env.MAUL_HOME}/local-endpoint`, "utf8").split("\n");
  const client = new Client({ url, token: "wrong" });
  await assert.rejects(client.models(), (e) => e instanceof MaulError && e.code === "unauthorized");
});

test("no hub is a typed error", async () => {
  const client = new Client({ url: "http://127.0.0.1:9/v1", token: "x" });
  await assert.rejects(client.models(), (e) => e instanceof MaulError && e.code === "unreachable");
});
