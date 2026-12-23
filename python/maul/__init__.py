"""Python client for Rule of Two hubs.

Run ``scripts/build-python.sh`` first: it builds the native library and the
generated ``maul_ffi`` module.

Example::

    client = Client("My script")
    await client.pair(link)
    async for delta in client.respond([{"role": "user", "content": "Hi"}]):
        print(delta.content or "", end="")
"""

import json
import platform
from typing import AsyncIterator, Dict, List, Optional

from .maul_ffi import Client as _CoreClient
from .maul_ffi import DeviceKind, MaulError, ReplyDelta

__all__ = ["Client", "MaulError", "ReplyDelta"]

# The two generated types, documented here with examples.
MaulError.__doc__ = """Why a call failed. Each subclass says what to do.

Example::

    try:
        await client.pair(link)
    except MaulError.Unreachable as error:
        print("Is the hub running, and on this network?", error)
"""
ReplyDelta.__doc__ = """One piece of a reply: ``content``, ``reasoning`` or
``tool_calls_json``, each of which may be ``None``.

Example: ``print(delta.content or "", end="")``
"""

_KINDS = {"Darwin": DeviceKind.MACOS, "Windows": DeviceKind.WINDOWS}


class Client:
    """A device that can pair with a hub and ask it for replies.

    Example::

        client = Client("My script")
        saved = client.export_state()      # holds private keys
        client = Client.restore(saved)
    """

    def __init__(self, display_name: str = "Python client") -> None:
        """A client with a new identity, not yet paired.

        Example: ``Client("My script")``
        """
        kind = _KINDS.get(platform.system(), DeviceKind.LINUX)
        self._core = _CoreClient.create(display_name, kind)

    @classmethod
    def restore(cls, state: bytes) -> "Client":
        """A client restored from :meth:`export_state`.

        Example: ``Client.restore(path.read_bytes())``
        """
        client = cls.__new__(cls)
        client._core = _CoreClient.restore(state)
        return client

    def export_state(self) -> bytes:
        """Everything needed to restore this client. It holds private keys,
        so store it where only you can read it.

        Example: ``path.write_bytes(client.export_state())``
        """
        return self._core.export_state()

    @property
    def hub_name(self) -> Optional[str]:
        """The paired hub's name, if any.

        Example: ``print(client.hub_name)``
        """
        return self._core.hub_name()

    async def pair(self, link: str) -> None:
        """Pairs with the hub that showed ``link``, waiting for approval.

        Example: ``await client.pair("maul://pair?...")``
        """
        await self._core.pair(link)

    async def respond(
        self,
        messages: List[Dict[str, str]],
        tools: Optional[list] = None,
        max_output_tokens: int = 512,
    ) -> AsyncIterator[ReplyDelta]:
        """Streams the paired hub's reply. ``messages`` and ``tools`` are in
        the OpenAI chat format.

        Example::

            async for delta in client.respond(messages):
                print(delta.content or "", end="")
        """
        body = {"messages": messages, "max_tokens": max_output_tokens}
        if tools:
            body["tools"] = tools
        reply = await self._core.respond(json.dumps(body), max_output_tokens)
        while (delta := await reply.next()) is not None:
            yield delta
