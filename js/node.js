import { readFile } from "node:fs/promises";
import { homedir } from "node:os";
import { join } from "node:path";

import { Client } from "./index.js";

/** A client for the hub on this machine, from its `local-endpoint` file. */
export async function localClient(home = process.env.MAUL_HOME ?? join(homedir(), ".maul")) {
  const [url, token] = (await readFile(join(home, "local-endpoint"), "utf8")).split("\n");
  return new Client({ url, token });
}
