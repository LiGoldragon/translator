# The translator, T1

A Nexus speaks signal alone. Its translator is a program beside it: it holds
all the text, and the path of every program it calls. Two Nexuses are made
with it here: `maker`, the one that makes a Nexus, and `paster`, the paste of
the Listener.

| Directory | Is |
|---|---|
| `process-call-library` | the types every process call shares, and the trait that makes a type a call: Ethos alone |
| `nexus` | what a Nexus and its translator share: asking on a socket, serving one, keeping a signal file |
| `translator` | the translator, for every Nexus: its sockets, datom to signal and back, a process call run, and the CLIs |
| `maker`, `paster` | a Nexus each: its Ethos, `src/bin/nexus.rs`, and `src/translating.rs` |

## What one translator writes by hand

All of it is in its `src/translating.rs`:

- `emit` for each emission, and `emit` for `Emission`;
- each call, a type of its own in Ethos that bears `ProcessCallable`: `call`,
  handed its program, makes the `ProcessCall`; `end` reads what came back;
- `program`, which finds that program in the tuning.

The sockets, the two CLIs and the tuning CLI are the same few lines in each.

## Its programs

| Program | Is given |
|---|---|
| `maker-nexus-compile` | the datom of the Matrix on its standard input; gives its signal file |
| `maker-nexus-compile-tuning` | the datom of the tuning, the same way |
| `maker-nexus` | the path of its signal file |
| `maker-nexus-translator` | the path of its signal file |
| `maker`, `maker-meta`, `maker-nexus-tune` | one datom; the socket is in `MAKER_SOCKET`, `MAKER_META_SOCKET`, `MAKER_TUNING_SOCKET` |

The Nexus alone is built without datom, and has none in it:
`cargo build -p maker --bin maker-nexus --no-default-features`.

A socket that is still there from before is not removed: the program ends and
says so.

## How it is tried

With `ethos-zero` 52.0.3 on `PATH`, and its own configuration:

```sh
./generate                                   # src/generated, from the Ethos
cargo build --workspace && cargo test --workspace
export PATH=$PWD/target/debug:$PATH
tries/maker.sh  NEW_DIRECTORY
tries/paster.sh NEW_DIRECTORY …/listener/paste/listener-paste.bash
```

Each try starts a Nexus and its translator with their own state and sockets,
brings about each answer, and prints the datom sent and the datom that came.
`paster.sh` puts stand-ins before niri, wl-copy and wtype: nothing is sent to
a window.
