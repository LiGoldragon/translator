# The translator, T3

A night branch: the translator in one coder's way, from the Notions of 25
December, with the two things it was asked to carry: **maker**, the Nexus that
makes a Nexus, and **the paste of the Listener**.

## What is where

| | |
|---|---|
| `translator/` | the library, the same for every Nexus: the names in a place, signal at rest, the sockets; and with the feature `datom` the text, the tuning, and the running of a process call |
| `maker/` | the Nexus `maker-nexus`, its translator `maker-translator`, the CLIs `maker`, `maker-meta`, `maker-tuning`, and the two compilers of a Matrix |
| `paste/` | the paste of the Listener as a call of its own type, and the translator that runs it |
| `generator/` | the program maker's translator calls: Ethos in a design directory, Rust in the code directory beside it |
| `*/design/` | the Ethos of each |
| `*/code/` | the Rust the generator made of it, kept as made |
| `try/` | the trials |

## How it stands

A Nexus and its translator are two programs started in one directory, the
place. Each socket there carries one kind of thing, and each connection one
question and its answer.

| in the place | who dials it | what it carries |
|---|---|---|
| `maker.sock` | the translator, another Nexus | signal: an input, its output |
| `maker-meta.sock` | the translator, another Nexus | signal: a meta input, its output |
| `maker-translator.sock` | the CLI `maker` | a datom in, a datom out |
| `maker-meta-translator.sock` | the CLI `maker-meta` | a datom in, a datom out |
| `maker-tuning.sock` | the CLI `maker-tuning` | a datom in, a datom out: the translator's own |
| `maker-emission.sock` | the Nexus | signal: an emission, its outcome |
| `maker-matrix.signal` | | the Nexus's Matrix |
| `maker-translator-matrix.signal` | | the translator's own Matrix: its programs, its limits |

The Nexus speaks signal and nothing else: it is built without the feature
`datom` and links no text. A CLI writes its one argument to a socket and prints
what comes back. The emission names no program: the translator holds the path
in its own Matrix, set on its own socket, and a call picks its program out of
it when it runs. Each call to a program is a type of its own that bears
`ProcessCallable`; each of its ends has a name, and no number of a program
reaches the Nexus.

Each program starts from one signal file, compiled from a datom before the
first start, and does not start without it. A path that is taken is an error:
a socket left by a program that ended is removed by whoever starts it again.

## How it is tried

On the builder, in a clone of its own, never where a system runs:

```sh
cargo build -j 8 -p generator
cargo build -j 8 -p maker -p listener-paste --features maker/datom,listener-paste/datom
cargo build -j 8 -p maker --bin maker-nexus      # the Nexus, without text
sh try/maker.sh place-maker
sh try/paste.sh place-paste
cargo test -j 8 -p listener-paste --features datom
```

Each trial prints every call and what it answered, and ends with 1 if one
answered otherwise than written.
