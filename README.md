# The translator

The smallest that works, made in the night of 25 December 2026 from the four
Notions of his conversation on the Nexus.

| package | is |
|---|---|
| `contract` | what a Nexus and its translator share: a socket, an archive, how a call ends. No text. |
| `translator` | the library, the same for every translator: text, tuning, a program called. And `say`, the CLI of every Nexus. |
| `maker` | the Nexus that makes a Nexus, and its translator |
| `paste` | the paste of the Listener: its emission, its translator, and `paste-emit` in the Listener's stead |

## Its place

Every program runs in one directory and takes no argument and nothing from the
environment. The names in it are the same for every Nexus:

| name | whose | what comes |
|---|---|---|
| `nexus`, `nexus-meta` | the Nexus | signal, from the translator or another Nexus |
| `translator` | the translator | a datom from a CLI, or an emission, in signal, from the Nexus |
| `translator-meta` | the translator | a datom, for `nexus-meta` |
| `tuning` | the translator | a datom: the programs, said whole, answered with what is now held |
| `matrix.signal` | the Nexus | what it holds, read at its start |
| `programs.signal` | the translator | the path of each program, read at each call; where it is not there, or cannot be read, the call is `Untuned` |

Before the first start, `maker-compile` makes `matrix.signal` from
`matrix.datom`; where it is already there it is refused. `programs.signal` is
made by the tuning socket.

## A new translator

1. Its Signal, Matrix and Emission in `design/`, and a Library of its own:
   what its tuning sets, and its calls. `./generate <ethos-zero>` writes `code/`.
2. `emit` for its Emission, and `run` for each call: [maker's](maker/src/emit.rs),
   [the paste's](paste/src/emit.rs).
3. A `main` that opens the sockets: [maker's](maker/src/bin/maker-translator.rs).

## Tried

```sh
cargo build -p maker                                                     # the Nexus, no text in it
cargo build --workspace --features maker/datom,paste/datom
./try <ethos-zero> <listener-paste>                                      # what it said: tried.txt
./try-window <listener-paste> <niri> <sway> <foot> <mesa>                # into a real window: tried-window.txt
```
