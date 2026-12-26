# The translator

maker of `night/translator-chosen`, 1bfe083, set on the second Ethos. Its names are
changed, and one thing more: `Answering` and the `match` over each input, which the
first Ethos writes from a Signal and the second does not, stand in
[its Nexus](maker/src/bin/maker-nexus.rs).

| package | is |
|---|---|
| `contract` | what a Nexus and its translator share: a socket, an archive, how a call ends. No text. |
| `translator` | the library, the same for every translator: text, tuning, a program called. And `say`, the CLI of every Nexus. |
| `maker` | the Nexus that makes a Nexus, and its translator |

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

1. Its Signal, Matrix and Emission, and a module of its own: what its tuning
   sets, and its calls. maker's are in the page `contracts/used.md` of
   `night/ethos-used`, of ethos-zero, and `./generate` writes `code/` from there.
2. `emit` for its Emission, and `run` for each call: [maker's](maker/src/emit.rs).
3. A `main` that opens the sockets: [maker's](maker/src/bin/maker-translator.rs).

## Tried

```sh
cargo build -p maker                                     # maker-nexus, no text in it
cargo build -p maker -p translator --features maker/datom # maker-translator, maker-compile, say
./try <ethos-zero> <old> <new>                           # what it said, beside 1bfe083: tried.txt
```

`<old>` and `<new>` are directories that hold those four programs, built the same
way from 1bfe083 and from here.
