// Prints one reply from the hub on this machine.
import { localClient } from "maul/node";

const client = await localClient();
console.log("Models:", await client.models());
for await (const delta of client.respond([{ role: "user", content: "ping" }])) {
  process.stdout.write(delta.content ?? "");
}
console.log();
