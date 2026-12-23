"""Talks to the hub on this machine with the official `openai` package."""

import os
import pathlib

from openai import OpenAI

home = pathlib.Path(os.environ.get("MAUL_HOME", pathlib.Path.home() / ".maul"))
url, token = (home / "local-endpoint").read_text().split()
client = OpenAI(base_url=url, api_key=token)
messages = [{"role": "user", "content": "ping"}]

print([model.id for model in client.models.list()])
whole = client.chat.completions.create(model="auto", messages=messages)
print(whole.choices[0].message.content)
for chunk in client.chat.completions.create(model="auto", messages=messages, stream=True):
    print(chunk.choices[0].delta.content or "", end="")
print()
