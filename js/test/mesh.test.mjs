// A second device, paired with the hub scripts/js-test.sh started, reaching
// it over the mesh.
import assert from "node:assert/strict";
import { test } from "node:test";

import { MaulError } from "maul";
import { meshClient } from "maul/node";

const options = { home: process.env.MAUL_APPRENTICE_HOME, command: process.env.MAUL_BIN };

test("a paired device streams a reply from the hub", async () => {
  const client = await meshClient(options);
  try {
    let reply = "";
    for await (const delta of client.respond([{ role: "user", content: "far" }])) {
      reply += delta.content ?? "";
    }
    assert.equal(reply, "echo: far");
  } finally {
    await client.close();
  }
});

test("an unpaired device is a typed error", async () => {
  await assert.rejects(
    meshClient({ ...options, home: "/nonexistent" }),
    (e) => e instanceof MaulError && e.code === "unreachable",
  );
});
