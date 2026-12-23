/**
 * A refusal from the hub, with the protocol's error code.
 *
 * @example
 * if (error instanceof MaulError && error.code === "quota_exceeded") await wait();
 */
export declare class MaulError extends Error {
  readonly code: string;
  constructor(code: string, message: string);
}

/**
 * One chat message.
 *
 * @example
 * const message: Message = { role: "user", content: "Hello" };
 */
export interface Message {
  role: "system" | "user" | "assistant" | "tool";
  content: string;
  tool_call_id?: string;
}

/**
 * One streamed piece of a reply, in the OpenAI `delta` shape.
 *
 * @example
 * process.stdout.write(delta.content ?? "");
 */
export interface Delta {
  content?: string;
  reasoning_content?: string;
  tool_calls?: unknown[];
}

/**
 * Settings for one reply.
 *
 * @example
 * const options: RespondOptions = { maxTokens: 256 };
 */
export interface RespondOptions {
  tools?: unknown[];
  maxTokens?: number;
  signal?: AbortSignal;
}

/**
 * A client for a hub's local endpoint.
 *
 * @example
 * const client = new Client({ url: "http://127.0.0.1:8080/v1", token });
 * for await (const delta of client.respond([{ role: "user", content: "Hi" }])) {
 *   process.stdout.write(delta.content ?? "");
 * }
 */
export declare class Client {
  constructor(options: { url: string; token: string });
  /** @example const ids = await client.models(); */
  models(): Promise<string[]>;
  /** @example for await (const delta of client.respond(messages)) { } */
  respond(messages: Message[], options?: RespondOptions): AsyncGenerator<Delta, void>;
}
