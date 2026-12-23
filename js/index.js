// Client for a hub's local OpenAI-compatible endpoint. No dependencies.

/** A refusal from the hub, with the protocol's error code. */
export class MaulError extends Error {
  constructor(code, message) {
    super(`${code}: ${message}`);
    this.name = "MaulError";
    this.code = code;
  }
}

export class Client {
  #url;
  #token;

  constructor({ url, token }) {
    this.#url = url.replace(/\/$/, "");
    this.#token = token;
  }

  async #request(path, init = {}) {
    let response;
    try {
      response = await fetch(this.#url + path, {
        ...init,
        headers: { authorization: `Bearer ${this.#token}`, "content-type": "application/json" },
      });
    } catch (cause) {
      throw new MaulError("unreachable", `no hub at ${this.#url} (${cause.message})`);
    }
    if (!response.ok) {
      const { error } = await response.json().catch(() => ({}));
      throw new MaulError(error?.code ?? "http_error", error?.message ?? `status ${response.status}`);
    }
    return response;
  }

  /** The ids of the models the hub serves. */
  async models() {
    const { data } = await (await this.#request("/models")).json();
    return data.map((model) => model.id);
  }

  /** Streams the reply to `messages` as OpenAI `delta` objects. */
  async *respond(messages, { tools, maxTokens, signal } = {}) {
    const response = await this.#request("/chat/completions", {
      method: "POST",
      signal,
      body: JSON.stringify({ messages, tools, max_tokens: maxTokens, stream: true }),
    });
    const decoder = new TextDecoder();
    let pending = "";
    for await (const bytes of response.body) {
      pending += decoder.decode(bytes, { stream: true });
      const lines = pending.split("\n");
      pending = lines.pop();
      for (const line of lines) {
        if (!line.startsWith("data: ")) continue;
        const data = line.slice(6);
        if (data === "[DONE]") return;
        const chunk = JSON.parse(data);
        if (chunk.error) throw new MaulError("failed", chunk.error.message);
        const delta = chunk.choices?.[0]?.delta;
        if (delta && Object.keys(delta).length > 0) yield delta;
      }
    }
    throw new MaulError("disconnected", "the reply ended early");
  }
}
