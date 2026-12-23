// Type-checked, never run.
import { Client, MaulError, type Message } from "maul";
import { localClient, meshClient } from "maul/node";

export async function use(messages: Message[]): Promise<string> {
  const local: Client = await localClient();
  const mesh = await meshClient({ command: "maul" });
  let out = (await local.models()).join();
  for await (const delta of mesh.respond(messages, { maxTokens: 8 })) out += delta.content ?? "";
  await mesh.close();
  // @ts-expect-error a role the hub does not know
  messages.push({ role: "narrator", content: "" });
  return out + new MaulError("x", "y").code;
}
