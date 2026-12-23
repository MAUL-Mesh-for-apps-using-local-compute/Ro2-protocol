"""Pairs with a hub and prints one reply: ``python chat.py <pairing link>``."""

import asyncio
import sys

import maul


async def main(link: str) -> None:
    client = maul.Client("Python example")
    await client.pair(link)
    print(f"Paired with {client.hub_name}")
    async for delta in client.respond([{"role": "user", "content": "ping"}]):
        print(delta.content or "", end="", flush=True)
    print()


if __name__ == "__main__":
    asyncio.run(main(sys.argv[1]))
