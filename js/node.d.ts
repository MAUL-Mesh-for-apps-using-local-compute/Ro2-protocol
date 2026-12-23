import type { Client } from "./index.js";

/**
 * A client for the hub on this machine (Node only).
 *
 * @example
 * const client = await localClient();
 */
export declare function localClient(home?: string): Promise<Client>;

/**
 * A client for the hub this machine is paired with, reached over the mesh
 * (Node only). Needs the `maul` program, already paired with `maul pair`.
 *
 * @example
 * const client = await meshClient();
 * // ... client.respond(messages)
 * await client.close();
 */
export declare function meshClient(options?: {
  home?: string;
  command?: string;
}): Promise<Client & { close(): Promise<void> }>;
