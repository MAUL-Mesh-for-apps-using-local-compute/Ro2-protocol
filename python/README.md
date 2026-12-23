# maul (Python)

Client for Rule of Two hubs. Not on PyPI yet; build it from this repository.

```sh
cargo run -p maul -- init
cargo run -p maul -- hub start --yes          # prints a pairing link

# in another terminal
scripts/build-python.sh
pip install ./python
python python/examples/chat.py 'maul://pair?...'
```

Connections are direct by IP, so the hub must be on the same machine or
network. `export_state()` holds private keys: store it privately.
