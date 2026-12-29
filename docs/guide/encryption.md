# Encryption

[← Guide](../guide.md)

Everything between PCs is encrypted: copies, browsing, offers and requests to trust. This
is on by default, and you don't have to set up anything.

The **Encryption** switch is in **Devices**. In the [settings
file](settings.md#the-settings-file), it is `encrypt = false` or `true`.

## When is a copy encrypted?

| This PC | The other PC | The copy |
| --- | --- | --- |
| On | On | Encrypted |
| On | Off | Encrypted |
| Off | Off, or gannet 0.8.0 or older | Not encrypted |
| On | gannet 0.8.0 or older | Not possible; the error says which PC to update |

- The transfer's log says "The connection is encrypted".
- `gannet info` shows whether encryption is on for this PC.
- A copy on one PC is not encrypted, as it crosses no network.
- Copies that already run carry on as they are when you flip the switch.

## What it protects

| The other PC | Encryption keeps out |
| --- | --- |
| is one you [trust](between-pcs.md#trust-a-pc) | Everyone on the way. Nobody can read, change or take over the copy. |
| is not trusted, or is an address you typed | Anyone who only listens. Someone who puts their own PC in between can still get in. |

Others on the network can still see which PCs copy, when and how much, and the names that
PCs announce.

## Should I turn it off?

Only on wired networks you fully trust. Without encryption, anyone who can see the
traffic, such as on a shared Wi-Fi or an office network, can read the files. Someone who
can change the traffic can change them on the way.

You gain processor time, and speed only where the network is faster than the processors
can encrypt:

| Test | Encrypted | Not encrypted |
| --- | --- | --- |
| Simulated 10 Gbit/s network | 1,145 MB/s | 1,160 MB/s |
| No limit from the network | 1,400 MB/s | 1,900 MB/s |

Encryption takes about half as much processor time again per GB, on both PCs together. To
compare the two on your own PCs, run `cargo run --release -p gannet-bench -- pull` in a
checkout of the source code.

## Technical details

- Connections use TLS 1.3, with a new key for each. The PCs' signatures cover that very
  connection.
- Without encryption, only the start of a connection is signed: each PC still proves its
  key.
- Before 0.10.2, encryption was off by default. After an update from an older version it
  is on, unless the settings file says `encrypt = false`.
