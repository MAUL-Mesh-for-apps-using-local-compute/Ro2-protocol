import { spawn } from "node:child_process";
import { once } from "node:events";
import { readFile } from "node:fs/promises";
import { homedir } from "node:os";
import { join } from "node:path";
import { createInterface } from "node:readline";

import { Client, MaulError } from "./index.js";

const defaultHome = () => process.env.MAUL_HOME ?? join(homedir(), ".maul");

/** A client for the hub on this machine, from its `local-endpoint` file. */
export async function localClient(home = defaultHome()) {
  const [url, token] = (await readFile(join(home, "local-endpoint"), "utf8")).split("\n");
  return new Client({ url, token });
}

/**
 * A client for the hub this machine is paired with, reached over the mesh.
 * It runs `maul serve` as a child process; call `close()` when done.
 */
export async function meshClient({ home = defaultHome(), command = "maul" } = {}) {
  const child = spawn(command, ["--home", home, "serve", "--until-stdin-closes"], {
    stdio: ["pipe", "pipe", "pipe"],
  });
  let errors = "";
  child.stderr.on("data", (bytes) => (errors += bytes));
  const lines = createInterface({ input: child.stdout });
  const started = await Promise.race([
    once(lines, "line").then(() => true),
    once(child, "close").then(() => false),
    once(child, "error").then(([cause]) => {
      errors = cause.message;
      return false;
    }),
  ]);
  if (!started) {
    throw new MaulError("unreachable", `could not start ${command} serve: ${errors.trim()}`);
  }
  const client = await localClient(home);
  client.close = async () => {
    if (child.exitCode !== null) return;
    child.stdin.end();
    await once(child, "exit");
  };
  return client;
}
