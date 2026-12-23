import type { Client } from "./index.js";

/**
 * A client for the hub on this machine (Node only).
 *
 * @example
 * const client = await localClient();
 */
export declare function localClient(home?: string): Promise<Client>;
