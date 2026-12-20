# Upgrades

## 0.14.7, serving 0.15.11, client 0.10.8, contract 0.7.8 — rejoin on Signal 18.1.7

The complete workspace shares one Signal with Nexus serving 0.13.16.
The Nexus started by the pair removes an abandoned staged Matrix before
binding and reads only the final Matrix. A staged-only first write is
not a usable initial Matrix. Wire and Matrix formats are unchanged.

## 0.14.6 — root-only Signal 18.1.7 bootstrap

This temporary ref gives Nexus a Translator root on Signal 18.1.7. The
client, contract, and serving crates are out of the workspace until Nexus
repins; this is not a deployable pair. Wire and file formats are unchanged.

## serving 0.15.10, client 0.10.7, contract 0.7.7 — receive-only readiness

The launcher reads the shared bootstrap reply as a `BootstrapMember`
observation. It no longer takes an encodable reply value from Nexus serving.
The two wire replies and their role checks are unchanged. The pair fixture
uses libtest-style filters and options; its launcher and children are
selected by the executable name, not by the scenario argument.

## serving 0.15.9, client 0.10.6, contract 0.7.6 — terminal pair stop

When the launcher is told to stop or a member ends, it kills and reaps the
remaining children without depending on their handling of SIGTERM. A
`TranslatorRunning::run` main does not change. A direct call to
`TranslatorServing::serve` takes a concrete `TranslatorStartup`.
The translator's bootstrap and text-limit types are now re-exported from
Nexus serving 0.13.12; their wire representation is unchanged. Compile the
Nexus's initial Matrix before startup; both of its sockets bind after the
Matrix is restored. The client and contract move only to keep the shared
Nexus pin uniform.

## serving 0.15.8, client 0.10.5, contract 0.7.5 — markless Bootstrap

Build the pair against Nexus serving 0.13.9. The launcher sends the same
bootstrap frames, without passing an ancillary descriptor. Both members
answer on the connection that sent their frame. For direct calls to
`TranslatorServing::serve`, pass the startup obtained by reading the
bootstrap, not a constructed `TranslatorBootstrap`. The client and contract
move only to keep the shared Nexus pin uniform.

## serving 0.15.7, client 0.10.4, contract 0.7.4 — raw Signal and shared meta wire

Name each Signal's input and output in `Translating`, along with the emission.
Remove `Enveloping`, `Answered` and the old public/meta translator traits: the
public Signal crosses directly and a Nexus refusal stays its typed output.
The meta CLI only reads the Nexus's own input; the translator wraps it and
uses a separate exchange for readiness under the same greeting. Upgrade the
Nexus and translator together. Both generate with Ethos Zero 52.0.3; the
flake checks that its revision agrees with the one in the Cargo graph.

## serving 0.15.6, client 0.10.3, contract 0.7.3 — paired readiness

Build the launcher and both members together against Nexus serving 0.13.7.
The bootstrap values are unchanged, but readiness is now an explicit
one-shot Signal reply, not a raw byte. A translator using
`TranslatorRunning::run` needs no change to its main. The client and
contract revisions update the shared Nexus pin only.

## Translator workspace: 0.14.5, client 0.10.1, contract 0.7.1, serving 0.15.3

- The client, contract and serving crates return to the workspace and the Nix
  gate. The published Translator dependency is patched to the workspace root.
- The launcher gives the Nexus `Bootstrap.{ Place Admission }`; the
  translator additionally receives its text limits. Remove frame capacity from
  the pair arguments: Signal bounds frames, and admission is deadline and retry
  delay. The pair names neither an instance nor peer credentials. The kernel
  ends both children if the launcher is killed, including by SIGKILL.
- The translator announces Listening on an ordinary meta exchange and holds it
  open. A Nexus's meta Signal must import Listening and Acknowledged and its
  meta input and output must implement the corresponding Nexus traits. The pair
  and its meta CLI must be upgraded together; the meta greeting changes.

## 0.14.4 — Signal files must end at their frame

The root takes Signal 18.1.3 so Nexus and its translator share a single
Signal pin; no Translator interface or file format changes.

## translator 0.14.3 — the admission loses its frame capacity

`unix::Admission` is two times: the frame deadline and the retry delay. Every
frame a Nexus or its translator admits is bounded by signal's own
`MAXIMUM_SIGNAL_BYTES` (Notion nexus 1.8.0, "The bounds of serving"), so the
Admission no longer carries a capacity of its own. A revision: no Matrix
format changes. Ethos Zero stays at 52.0.1 (ffd49c2); signal stays at 18.1.1.

- Gone: `Admission::frame_capacity` (a field) and `AdmissionAccess::frame_capacity`
  (a trait method, removed from `unix.ethos` and from `generated/unix.rs`, which
  is regenerated), with the capacity check that refused a capacity outside
  `HEADER_BYTES..=MAXIMUM_SIGNAL_BYTES`. The root's own code never read the
  capacity; the frame functions keep their `limit` argument, checked against
  signal's maximum as before.
- `unix::Admission::new(deadline, retry_delay)` takes two arguments, where it
  took `(deadline, frame_capacity, retry_delay)`; it still refuses a zero or
  unrepresentable time.
- Digests: none moves. `AdmissionAccess` is a trait, and `unix.ethos`
  declares no type, so the generation holds no digest.

Which commit a consumer pins: the commit that carries this entry, for the root
crate `translator` 0.14.3.

To upgrade, repin translator 0.14.3; drop the capacity argument from each
`unix::Admission::new` call, and read frames within
`signal::MAXIMUM_SIGNAL_BYTES` where `frame_capacity()` was read.

## translator 0.14.2 — the root on Signal 18.1.1

The root crate `translator` takes signal 18.1.1 (646e2a6, branch
notion-nexus) in place of 18.0.0 (1ba7c85). Nothing else moves: its source,
API and generation are 0.14.1's, and Ethos Zero stays at 52.0.1 (ffd49c2).

- translator-client, translator-contract and translator-serving are out of
  the workspace again (`exclude`), and the patch that made `translator` at
  6c878ba this crate within it is removed, as at 0.14.0: they pin the nexus
  crates (b066d9d), which pin signal 1ba7c85, and signal links one native
  name, so Signal 18.0.0 and 18.1.1 cannot share a graph. They are unchanged
  at this release and unchecked here; they rejoin, with the patch, when they
  move onto this root once the nexus library is on it. The flake's checks for
  them are out until then.

Which commit a consumer pins: the commit that carries this entry, for the root
crate `translator` 0.14.2.

To upgrade, repin translator 0.14.2 with signal 18.1.1 (646e2a6).

## translator-serving 0.15.2 — its crate doc says how the pair waits

The crate doc said the launcher waits on a pidfd for each child; it says
tokio's wait on each child, as the code does since 0.15.1. The launcher test
now checks that a member killed with SIGKILL is reported with that status, not
only the message's start. No API or behaviour changes.

Which commit a consumer pins: translator-client, translator-contract and
translator-serving together, at the commit that carries this entry. The root
crate `translator` stays at 6c878ba, as 0.14.0.

## translator-serving 0.15.1 — the pair waits on its children through tokio::process

The pair launcher spawns the Nexus and its translator with
`tokio::process::Command` and waits on each with `Child::wait`, where it held
a pidfd for each in an `AsyncFd`. Every `AsyncFd` constructor is deprecated
or `unsafe` from tokio 1.53.3, and this crate forbids `unsafe`; the move keeps
the gate green on the newest tokio. A paired process that ends is now
reported with its exit status in place of its process id; the message still
begins `paired process ended: the Nexus` or `the translator`. No API changes.

Which commit a consumer pins: translator-client, translator-contract and
translator-serving together, at a889e54 for 0.15.1 or at the commit of the
entry above; never one of them at another commit, since serving takes contract
and client by path from its own checkout. The root crate `translator` stays at
6c878ba, as 0.14.0.

## translator 0.14.1, translator-client 0.10.0, translator-contract 0.7.0, translator-serving 0.15.0 — the sub-crates rejoin the workspace on Signal 18.0.0

The three sub-crates move onto signal 18.0.0 (1ba7c85), translator 0.14.0
(6c878ba) as `shared-translator`, nexus 0.18.0 and nexus-exchange,
nexus-querying 0.12.0, nexus-serving 0.13.0 (b066d9d), and are regenerated at
Ethos Zero 52.0.1 (ffd49c2). They are members of the workspace again, with the
patch that makes `translator` at 6c878ba this crate within it, so the graph
holds one signal, one translator and one of each nexus crate. The flake's
member checks, feature-set checks, generated checks and documentation checks
for them return. The root crate's manifest alone changes (members, patch,
version 0.14.1); its source and API are 0.14.0's.

- **Breaking, in Rust:** `translator_client::DIGEST`,
  `translator_contract::DIGEST` and `translator_serving::DIGEST` are removed.
  Each generated type bears its own `::signal::Contracted`, read as
  `Contracted::CONTRACT_DIGEST`.
- **Breaking, in Rust:** `translator_serving::NexusCalling` is bounded by
  `signal::Greeting`, where it was bounded by `Contracted`: a call that greets
  writes `impl Greeting` beside its `impl Contracted`, with `GREETING` the
  digest it greeted with.
- The dependencies of translator-contract 0.7.0 and translator-client 0.10.0
  move with signal and nexus; translator-serving 0.15.0 takes both.

Which commit a consumer pins: translator-client 0.10.0, translator-contract
0.7.0 and translator-serving 0.15.0 at e4daca9; the root crate `translator`
still at 6c878ba, as 0.14.0. The root's 0.14.1 is this workspace's own
manifest and no consumer pins it.

To upgrade: repin these crates together with signal 18.0.0, translator 0.14.0
at 6c878ba, the nexus crates at b066d9d and Ethos Zero 52.0.1 at ffd49c2;
replace every read of their `DIGEST` with `Contracted::CONTRACT_DIGEST`; write
`impl Greeting` for each call passed to `NexusCalling`.

## translator 0.14.0 — on Signal 18.0.0 and Ethos Zero 52.0.1

The root crate takes signal 18.0.0 (1ba7c85) and is regenerated at Ethos Zero
52.0.1 (ffd49c2).

- **Breaking, in Rust:** `translator::DIGEST`, `translator::identity::DIGEST`,
  `translator::placement::DIGEST` and `translator::unix::DIGEST` are removed.
  Each generated type bears its own `::signal::Contracted`, read as
  `Contracted::CONTRACT_DIGEST`.
- The patch that made `translator` at ec49803 this crate within the workspace
  is removed for this release, and translator-client, translator-contract and
  translator-serving are out of the workspace (`exclude`): they keep their pins
  (signal f8483cd, nexus 7708f8f, translator ec49803) and their generation at
  Ethos Zero 41.0.0, and Signal 16 cannot share a graph with Signal 18, since
  signal links one native name. They are unchanged at this release and
  unchecked here; they rejoin, with the patch, when they move onto this root.

To upgrade, repin translator 0.14.0 with signal 18.0.0, and replace every read
of a translator `DIGEST` with the type's `Contracted::CONTRACT_DIGEST`.

## translator-contract 0.6.0 — a call's return is read to signal's own maximum

From vision nexus 1.4.0, The bounds of serving.

- **`ProcessCall` is `{ Program Arguments StandardInput Timeout }`.**
  `Bounds` and `OutputLimit` are gone from the contract and its re-exports.
- **The bytes of a return that are read are signal's own maximum,
  `signal::MAXIMUM_SIGNAL_BYTES`.** A return that outgrows it ends
  `Unfinished::OutputLimit`, which `emit` maps to `Unanswered`, and no more
  of it is held. `Unstarted::Bounds` is `Unstarted::Timeout`, for a timeout
  that is not positive.
- translator-serving 0.14.0 takes translator-contract 0.6.0; nothing else in
  it changes.

To upgrade, repin translator-contract and translator-serving together at
this release; a consumer drops its `OutputLimit` and `Bounds`, and puts its
`Timeout` in the `ProcessCall` itself.

## translator-contract 0.5.0 and translator-serving 0.13.0 — emit returns Result

From vision translator 0.2.0, The gate and How a call ends.

- **`Emittable::emit` returns `Result<Outcome, Unobserved>`**, `Unobserved`
  being the nexus crate's. A program that could not be run is
  `Err(Rejected(Unadmitted))`; a program that exited 0 and whose return
  could not be read is `Err(Unanswered)`. translator-contract now takes the
  nexus crate, at 7708f8f.
- **`EmissionAnswering::emitted` returns the same `Result`.** The serving
  answers `Err(Rejected(rejection))` as a `Failed` frame carrying the
  rejection, as it answers an undecodable emission, and answers
  `Err(Unanswered)` with nothing, so the Nexus's emission lane reads the
  same `Unobserved` it was given. No frame and no lane changes, so a Nexus
  needs no new nexus-serving.
- **`ProcessCall`'s outcome is `Returned`.** `Unstarted` is
  `Rejected.Unadmitted` and `Unfinished` is `Unanswered`; `ProcessCall::called`
  keeps the whole `ProcessOutcome` for a translator that reports what
  stopped it.

To upgrade, repin translator-contract and translator-serving together at
this release; every `impl Emittable` and `impl EmissionAnswering` returns
`Ok` of its outcome, or the `Unobserved`, in place of a panic or a
stand-in outcome.

## translator-serving 0.12.0 and translator-client 0.9.0 — on signal 16.0.0

Both crates take signal 16.0.0 (f8483cd) and translator 0.13.0 at ec49803
as `shared-translator`; translator-serving takes nexus-exchange and
nexus-querying 0.11.0 and nexus-serving 0.12.0, and translator-client takes
nexus-exchange 0.11.0, all at nexus 7708f8f. Nothing else changes: no
source, no generated file.

Each `DIGEST` moves with `signal::DIGEST`, through the crates it composes:

- `translator_serving::DIGEST`: -496129234480243519 to 5525169342489977900;
- `translator_client::DIGEST`: 2958868197733073891 to 916684788021788021.

No greeting changes: these are Libraries, and no contract greets with them
yet.

To upgrade, repin these together:

- translator, the root crate, at ec49803, the revision translator-serving
  and translator-client name as `shared-translator`;
- translator-contract, translator-serving and translator-client at one
  revision of this release;
- the nexus crates at 7708f8f, and signal 16.0.0 (f8483cd), with datom-codec
  f95ddde and protos e1d7e966.

## translator 0.13.0 and translator-contract 0.4.0 — on signal 16.0.0

Both crates take signal 16.0.0 (f8483cd), whose `DIGEST` is generated, and
nothing else changes: no source, no generated file. Signal's major moves, so
a graph that holds these crates holds signal 16.0.0.

`translator::DIGEST` composes `signal::DIGEST`, so it moves with it, from
2646260264842738759 to 6618725831781828789. `translator::identity`,
`placement` and `unix`, and `translator_contract::DIGEST`, import nothing
from Signal and keep their values. No greeting changes: these are
Libraries, and no contract greets with them yet.

To upgrade: repin these crates together with signal 16.0.0, and with nexus
and translator-serving and translator-client, which follow.

## translator-serving 0.11.0 and translator-client 0.8.0 — on the nexus that exports DIGEST

translator-serving takes nexus-exchange 0.10.0, nexus-querying 0.10.0 and
nexus-serving 0.11.0, and translator-client takes nexus-exchange 0.10.0
alone, all at nexus f0b7ad6. Both take signal 15.0.0 (8f608d2),
datom-codec 0.41.0 (f95ddde) under `datom`, and translator 0.12.0 at
79043b0 as `shared-translator`. Their generated files
are regenerated with ethos-zero 41.0.0 (ab7a180), and each exports
`DIGEST`:

- `translator_serving::DIGEST` composes `shared_translator`, `nexus_exchange`,
  `nexus_serving`, `signal` and `translator_contract`;
- `translator_client::DIGEST` composes `shared_translator`.

Both are Libraries, so no greeting changes. Ethos-zero reports the
`:crate:` imports of hand-written Rust as omissions: `:crate:translating`,
`:crate:calling` and `:crate:error` in serving, and `:crate:client` in
client.

Breaking, in Rust: Signal's major and the codec move. A hand-written
`Contracted` impl writes
`const CONTRACT_DIGEST: ContractDigest = Handshake::of_source(ETHOS).contract_digest;`
where it wrote `CONTRACT_SOURCE`, and greets as before.

To upgrade, repin these together:

- translator, the root crate, at 79043b0, the revision translator-serving
  and translator-client name as `shared-translator`. Pinned at this
  release's revision instead, the root is a second translator in the
  graph, and its `Place` is not the one serving's `TranslatorBootstrap`
  takes;
- translator-contract, translator-serving and translator-client at one
  revision of this release. Serving takes the contract and the client by
  path, so a contract pinned apart from serving gives a second
  `NexusFailure`;
- the nexus crates at f0b7ad6, signal 15.0.0, datom-codec f95ddde and
  protos e1d7e966.

## translator 0.12.0 and translator-contract 0.3.0 — each namespace exports its DIGEST

Both crates take signal 15.0.0 (8f608d2) and datom-codec 0.41.0 (f95ddde),
the codec ethos-zero 41 depends on, and their generated files are
regenerated with ethos-zero 41.0.0 (ab7a180). Every generated
namespace exports `pub const DIGEST: signal::ContractDigest`, so a
contract that imports from it composes its digest:

- `translator::DIGEST`, the crate root, which a contract imports as
  `:shared_translator:`. The root re-exports the types of placement,
  identity and Signal, so its digest composes `placement::DIGEST`, then
  `identity::DIGEST`, then `signal::DIGEST`.
- `translator::identity::DIGEST`, `translator::placement::DIGEST` and,
  under `unix`, `translator::unix::DIGEST`.
- `translator_contract::DIGEST`, which translator-contract now takes signal
  for.

These namespaces are Libraries, so no `Contracted` impl is generated and
no greeting changes until a contract regenerates against them.

`PlaceResolutionError` and `PlacePreparationError` moved into a module of
their own. They keep their paths: both stay under `translator::placement`,
and `PlacePreparationError` stays at the crate root as well, where
`PlaceResolutionError` never was. `placement.ethos` imports
`PlacePreparationError` from
`:crate:place_error:`. That import is hand-written Rust and has no Ethos
digest, so ethos-zero reports it as an omission and composes no edge
for it.

Breaking, in Rust: Signal's major moves, and under `datom` the codec
traits are 0.41.0's, where the generated kinds now implement
`datom_codec::Keying`. To upgrade, repin signal 15.0.0, datom-codec
f95ddde and protos e1d7e966 together with this revision. A Nexus moves
this pin with nexus and translator-serving and translator-client, which
follow; the entry above names the revision at which each translator crate
is pinned.

## translator-serving 0.10.0 — a pair told to end stops cleanly, and exits 0

`PairRunning::launch` now returns `Result<PairStopped, LaunchFailure>`.
When the launcher is told to end, by SIGTERM or SIGINT, it stops both
children and returns `PairStopped::Terminated` or `PairStopped::Interrupted`,
so a pair binary exits 0 and systemd records a stop as clean, not as failed.
A child that ends first is still a `LaunchFailure`, and the binary exits 1.
A signal read in the same moment as a child's end, or on the driver's next
turn after it, is the reason: a stop of the whole process group, systemd's
default `KillMode=control-group`, reaches the children with the launcher.
Such a stop during the bootstrap, which ends a child before its frame is
written, is a clean stop too.

To upgrade, in each pair binary's `main`, which returns
`Result<(), Box<dyn std::error::Error>>`, write

```rust
Pairing::launch(Pairing::from_arguments(std::env::args().skip(1).collect())?)?;
Ok(())
```

where it matched the old `Infallible` with `match Pairing::launch(...)? {}`.
A clean stop prints nothing; the old `launcher told to end: SIGTERM` line is
gone. The wire, the place file and stored data are unchanged.

## translator-serving 0.9.6 and translator-client 0.7.2 — restart at the same translator sockets

Both the public and meta translator sockets now use nexus-serving 0.10.1
(nexus `aaf1949`). After TERM or KILL leaves socket files behind, the
restarted translator can bind both paths again without manual cleanup.
A socket still accepting connections is left in place.

The client moves to the same nexus revision so that a Nexus component can
implement `nexus_exchange::Named` once for both its CLI and its translator.
Leaving the client on `2cfaf66` would make Rust treat the two copies of
`Named` as different traits, even though their definitions are identical.

To upgrade: rebuild with serving 0.9.6 and client 0.7.2. Consumers that
name nexus crates directly should pin them to `aaf1949` as well. The
translator root remains 0.11.0; the wire, place file and stored data are
unchanged.

## translator-serving 0.9.5 — the failure test accepts peer closure

After a Nexus answers with a typed failure, the translator closes that call
and sends the client one `Failed` frame. The simulated Nexus used to panic
if this close beat its write of `End(Completed)`. It now accepts a broken
pipe on that final write after a failure. The failure response itself must
still be written, and the test still checks the client's exact failure.

To upgrade: nothing. Serving code, wire frames and stored data are unchanged.

## translator-serving 0.9.4 — its documentation builds without `text`

The crate's documentation linked four traits that exist only under `text`
(`Translating`, `MetaTranslating`, `PublicTranslating` and
`TranslatorRunning`), so `cargo doc` without `text` warned of four
unresolved links, and failed under `-D warnings`. The paragraph that names
them now joins the documentation under `text` alone, where they exist. The
new `doc-serving-without-text` check proves the documentation without
`text`, as `doc-translator-serving` does with it. The code is unchanged.

To upgrade: nothing.

## translator-client 0.7.1 — translator main joins d827: its tests build without datom

Translator main is merged into d827, so the line carries main's ds8c (client
0.6.1): the client's tests are split, so that those reading datom build with
`datom` alone, and the `client-without-datom` check builds and runs them
without it. Its library is 0.7.0's, unchanged.

To upgrade: nothing. Every published hash of d827 is kept, so a consumer
pinned at c0bc2a8, 834a40c or nexus 2cfaf66 stays valid.

## translator-contract 0.2.0 and translator-serving 0.9.3 — a process call carries its standard input

`ProcessCall` is `{ Program Arguments StandardInput Bounds }`, and
`StandardInput` is `Null`, the program reads nothing, or `Text`, one text
written to the program's standard input and then closed. A request too long
or too private for an argument, which other processes on the host read by
default, goes there. The text is written as the program takes it, within the
one wait that reads both output pipes, so a program that fills its output
before it reads its input is not left waiting. A program that ends or closes its input
before the text is written whole has failed nothing: the rest is dropped, and
its outcome is what it would be otherwise. `OutputLimit` bounds output
alone, and the text has no bound of its own, since the Nexus writes it.

A `ProcessCall` prints and reads as text whole, its `StandardInput` among
it: what a text holds is in every rendering of the call.

`translator-serving` changes nothing but the contract it takes.

To upgrade: a `ProcessCall` that gave the program no input writes
`standard_input: StandardInput::Null`, as before in effect. Its Datom gains
the field, third, after the arguments and before the bounds.

## translator-contract 0.1.0 and translator-serving 0.9.2 — a translator that names its parts and writes its emissions

A new member, `translator-contract`, holds what a Nexus's own contracts bear,
every trait of it declared in `ethos/contract.ethos`: `Emittable` on an
emission, `emit(&self)` with its `Outcome` and no translator argument;
`Enveloping` on the call a socket answers, which names its `Caller`, its
`Input` and its `Response`; `Answered` on that answer; and `ProcessCall`, a
`Program` with its `Arguments` within its `Bounds`, which under the `process`
feature is itself `Emittable`, its `ProcessOutcome` telling `Returned` from
`Unstarted`, where no program ran, and `Unfinished`, where one ran and
returned nothing. It takes nothing from the root crate: a call names its
Caller's type itself, since Ethos reads an imported kind in a capability's
input as a trait.

`translator-serving` gains `Translating` and `TranslatorRunning`, declared in
`ethos/serving.ethos` and implemented under `text`. A `Translator` names its
two calls and its emission in `Translating`, and the serving implements
`PublicTranslating`, `MetaTranslating` and `EmissionAnswering` for it.
`Translating` bounds each call `Enveloping` and the emission
`EmissionRestoring` and `Emittable`, which is what Ethos says. Each lane's
implementation asks the rest: a call carries `translator::Caller` and is a
`NexusCalling` of its response, its input is `Composing` and its output
`Datomizable`, and an emission's outcome is `Signalizable`. A translator
whose call or emission lacks one of them is refused by the compiler where it
is served or run, naming the bound. `TranslatorRunning::run(translator)` is
the body of a translator's `main`, the bootstrap read from standard input and
then `serve`; like `serve` it takes the translator as its input and ends in
`Result<Infallible, TranslatorError>`. No signature of an existing trait
changed, so a translator written on the four traits still compiles.

`NexusFailure` is declared in `translator-contract` now, since `Answered`
names it; `translator_serving::NexusFailure` is the same type, at the same
path.

To upgrade: nothing is required. To take the adapter: in the wire crate,
implement `Enveloping` for the two calls, with `type Caller =
translator::Caller`, and `Answered` for their answers; implement `Emittable`
for the emission where it is declared, behind a feature of that crate which
turns on `translator-contract/process` if it calls a program; and replace the
impls of `PublicTranslating`, `MetaTranslating` and `EmissionAnswering` with
one `impl Translating`, keeping `impl Translator`. A `main` returning
`Result<(), TranslatorError>` writes
`match TranslatorRunning::run(translator)? {}`.

## translator-serving 0.9.1 — LaunchFailure is an error in every feature set

`LaunchFailure`'s `Display`, `std::error::Error` and `From<Box<dyn Error>>`
lived in the pair module, which only `text` builds, so without `text` the
exported type was no error. They are now in the error module, which every
feature set builds, and the `failure` test proves it without `text`. Found by
Code NexusCoreAstra's audit of 0.9.0.

To upgrade: nothing.

## translator-client 0.7.0 and translator-serving 0.9.0 — the hand-written traits declared in Ethos

Eight hand-written traits of the client and serving crates, the ones the
survey found Ethos could say only by changing them, are declared in their crate's Library Ethos and generated by ethos-zero 36.0.0
(e6081fcc), as every trait a Nexus uses is (vision:long-nexus:0). Ethos can
say each of them only with its signature changed, as below. The crates take
translator 0.11.0 (834a40c) and nexus 0.15.0 (2cfaf66), the same change.

- translator-client (`ethos/client.ethos`): `AnswerPrinting::print_answers`
  returns `Result<Printed, ClientError>`. Ethos has no unit inside a
  `Result`, so `Printed` is a declared empty struct.
- translator-serving (`ethos/serving.ethos`):
  - `BootstrapReading::read_standard_input` and `FreshInstance::fresh`
    return their `TranslatorError` in place of `Box<dyn Error>`.
  - `Budgeting` names its `Budget` as an associated type; under `text` it is
    `datom_codec::Budget`, as before. The trait is now exported in every
    feature set.
  - `PairReading::from_arguments` takes a `Vec<String>`, and refuses with
    `LaunchFailure`, a declared text with `Display` and
    `From<Box<dyn Error>>`, and a `std::error::Error` under `text` (in every
    feature set from 0.9.1). It keeps its cause in words: the cause's own
    error is not kept, so it cannot be downcast and its `source` is `None`.
  - `PairRunning::launch` takes the pairing as its input (a static function
    with `Self`) and ends in `Result<Infallible, LaunchFailure>`.
  - `TranslatorServing::serve` takes the translator as its input and any
    `Borrow<TranslatorBootstrap>`, and returns
    `Result<Infallible, TranslatorError>`: it ends only when the ordinary
    listener fails.
  - The private `IntegerArguments` takes `AsRef<str>` and stays unexported.

To upgrade:

- A pair launcher: `Pairing::from_arguments(std::env::args().skip(1).collect())`
  and `Pairing::launch(pairing)`; its error is a `LaunchFailure`, which `?`
  turns into a `Box<dyn Error>` displaying the same words as before. A caller
  that downcast the launch's boxed error reads its text instead.
- A translator binary: `TranslatorServing::serve(translator, &bootstrap)`,
  whose `Ok` cannot happen; a `main` returning `Result<(), _>` writes
  `match TranslatorServing::serve(translator, &bootstrap)? {}`, or maps the
  error and ends.
- An implementation of `AnswerPrinting` returns `Ok(Printed {})`.
- A caller of `read_standard_input` or `fresh` that boxed its error keeps
  `?` into a `Box<dyn Error>`; one that named `Box<dyn Error>` names
  `TranslatorError`.

## translator 0.11.0 — Preparable and AdmissionAccess declared in Ethos

The root crate's two hand-written traits are declared in Ethos and generated
by ethos-zero 36.0.0 (e6081fcc), as every trait a Nexus uses is
(vision:long-nexus:0).

- `Preparable` (placement.ethos): `prepare_for_start` returns
  `Result<Prepared, PlacePreparationError>`. Ethos has no unit inside a
  `Result`, so `Prepared` is a declared empty struct, exported beside
  `Preparable` (`translator::Prepared`).
- `AdmissionAccess` (unix.ethos, the crate's first for the `unix` feature,
  generated into generated/unix.rs): its signature is unchanged and its path
  stays `translator::unix::AdmissionAccess`. The `unix-generated` check proves
  the committed generation.

To upgrade: a caller writing `place.prepare_for_start()?;` changes nothing;
one matching `Ok(())` matches `Ok(Prepared {})`. An implementation of
`Preparable` returns `Ok(Prepared {})`.

## translator-client 0.6.1 — its tests build without datom

The client's tests are two files. tests/client.rs holds the text lane and
where a configuration lies, and builds with the crate's default features;
tests/invocation.rs holds the configuration read and the invocation, which
read datom, and builds with `datom` alone. What both share is
tests/common/mod.rs. The `client-without-datom` check builds and runs the
crate's tests without `datom`. The library is unchanged.

To upgrade: nothing.

## translator 0.10.0 — the place file and nexus-configure, folded in from pko0-90d453

The place file and `nexus-configure` come from the branch pko0-90d453 (translator
0.6.1, Flow's 0e51dd8, built on the single-crate layout e7cd5bc) and are folded
into main, on signal 13.0.0, datom-codec 0.40.0, protos 0.37.0 and the workspace.
Nothing else of main changes; `translator-client` keeps its own configuration
file, `$XDG_CONFIG_HOME/nexus/<nexus-name>.datom`, and is not unified with this.

A Nexus's place, the shared `Place` of placement.ethos, is read at start from
its place file, `$XDG_CONFIG_HOME/nexus/<place-name>/<nexus-name>.signal`
(`$HOME/.config` when the variable is unset or empty): one framed signal
holding the Place, the same file for every Nexus.

- `translator::place_file`: `ConfigurationHome` (`LocatesConfigurationHome`) and
  `LocatesPlaceFile` say where a Nexus's place file lies; `ReadsPlaceFile`
  reads it (a place file is required: where there is none, or the file is not
  one framed Place, or holds another place or a relative directory, the read is
  refused naming the file, `Missing` for the first; no default place is
  resolved); `FindsPlace`, on `PlaceName`, finds the place by the place name and
  the configuration home, in the place file alone; `WritesPlaceFile` replaces it
  whole; `CompilesPlace` (feature `text`) compiles a `Compilation`.
- placement.ethos gains `NexusName`, `FilePath`, `Reason`, `FileFault`,
  `PlaceFileRefusal`, `DatomFile`, `SignalFile`, `Compilation` and
  `Configured.[ Compiled.SignalFile Refused.PlaceFileRefusal ]`.
- The binary `nexus-configure` (feature `text`) compiles a place written in
  datom into its place file. `packages.<system>.nexus-configure` builds it;
  `lib.<system>.mkPlaceFile { placeName; runtime; state; }` is a place file as
  its own derivation, and the `place-file` check builds one.

`Configure` is collapsed. On 0e51dd8 nexus-configure took
`Configure.[ Compile.Compilation ]`; Ethos Zero 36 refuses a one-variant enum,
so it takes the `Compilation` itself, written without a head:

```sh
nexus-configure 'Compile.{ «place.datom» «out.signal» }'   # 0e51dd8
nexus-configure '{ «place.datom» «out.signal» }'        # 0.10.0
```

The answer is unchanged: `Compiled.<signal file>` (exit 0), or
`Refused.<PlaceFileRefusal>` (exit 2). `mkPlaceFile` is called with the same
arguments and makes the same file.

To move Flow from 0e51dd8 to main: depend on this translator (0.10.0) with the
rest of the train (signal 13.0.0, datom-codec 0.40.0, protos 0.37.0, the derive
`datom_codec::Compositional`); `translator::place_file::…`, `nexus-configure`,
`packages.<system>.nexus-configure` and `lib.<system>.mkPlaceFile` keep their
paths and arguments. Change only where a script or test spells the old
`Compile.{ … }` argument of nexus-configure, or matches `Configure`.

## translator 0.9.0, translator-client 0.6.0 and translator-serving 0.8.0 — one codec for the whole train

The translator crates take the datom-codec, protos and signal every crate
of the train takes: signal 13.0.0, datom-codec 0.40.0 (740e59ca) and protos
0.37.0 (e1d7e966), with the nexus crates of the same change (nexus 0.14.0,
nexus-exchange and nexus-querying 0.8.0, nexus-serving 0.9.0). Before, the
text lanes held datom-codec 0.33.1 while signal 12.0.0 held 0.35.0, so a
contract holding a signal kind, as `signal::Frame`, could not be served as
text. The graph now holds one of each.

- The generated files are regenerated with ethos-zero 36.0.0 (e6081fcc); crate
  imports in the Ethos take the leading colon (`:shared_translator:[ … ]`).
- The derive is `datom_codec::Compositional`; the trait `Composing` stays.
- translator-serving builds without `text`, as its manifest says: its kinds,
  errors, calls and `Translator` stand alone, and the text lanes, the pair
  launcher and the server (`PublicTranslating`, `MetaTranslating`,
  `Budgeting`, `Connection`, `ConnectionServing`, `PairReading`,
  `PairRunning`, `TranslatorServing`) are under `text`. Nothing changes
  with `text` on.
- The root crate is rustfmt-clean, and the gate's `fmt` check keeps it so.

To upgrade: take this signal, nexus and translator together, with the same
datom-codec and protos, match `HandshakeReceipt::ContractMismatch` where you
matched the old refusal, derive `Compositional`, and give your own Ethos
crate imports the leading colon.

## translator-client 0.5.1 and translator-serving 0.7.1 — two traits declared in Ethos

Every trait a Nexus uses is declared in Ethos (vision:long-nexus:0).
`ConfigurationReading` (translator-client, `ethos/client.ethos`) and
`EmissionAnswering` (translator-serving, `ethos/serving.ethos`) are now
declared in their crate's Library Ethos and generated by ethos-zero, each
with its signature and its path unchanged. Both crates move to the nexus
crates of the same change (nexus 0.13.1, nexus-exchange and nexus-querying
0.7.1, nexus-serving 0.8.1), where four more traits moved the same way.

A text lane that a socket does not carry is refused `Failed` with the
refusal's kind, `LaneUnavailable`, as every other failure is, and no longer
with an English sentence.

To upgrade: repin both crates with the nexus crates. A client that matched
the old sentence matches `LaneUnavailable`.

## translator 0.8.0, translator-client 0.5.0 and translator-serving 0.7.0 — every exchange is one connection

All three crates move to signal 12.0.0 and the nexus crates on it (nexus
0.13.0, nexus-exchange and nexus-querying 0.7.0, nexus-serving 0.8.0), whose
exchange layer carries one exchange on each connection, dialed by the side
that begins it (vision:nexus:1). The translator already dialed one connection
for each call it carries to its Nexus; `NexusCalling::call` now opens that
connection's one exchange and follows it, and nothing a translator writes
changes. The version numbers skip 0.6.0 and 0.7.0 of `translator`, which
unmerged branches carry.

To upgrade: repin the three crates, the nexus crates and signal together.

## translator-serving 0.6.0 — the translator keeps no settings of its own

A value a person sets is the Nexus's: it is kept in the Nexus's Matrix and
reaches the translator inside the emission that needs it. The translator
keeps nothing.

**The translator's settings are gone.** `Translator` loses `Ready` and
`ready()`; it names its Nexus alone. `TextBudgeting` is gone: all text,
ordinary and meta, is read within the bootstrap's budget, and
`Connection`'s `bootstrap_budget` is now `budget`. Ordinary text is never
refused for want of settings, and `Refusal`, left with one variant, is gone:
a text request on a socket that does not carry its lane ends `Failed` with
`TranslatorError::LaneUnavailable`, whose text is as before.

**Meta text is carried whole.** `MetaTranslating` loses `settle`,
`announced` and `NexusMetaInput`, and `Settling` and `MetaSubscriptions` are
gone, with `Connection`'s `subscriptions` field. `meta_call` takes the
`MetaInput` itself, and `meta_answered` takes no translator, as
`public_answered`. Every meta query is carried to the Nexus's meta socket and
followed as an ordinary query is, each answer written back as it comes,
until the Nexus ends the exchange.

**An emission carries its values.** `EmissionAnswering::emitted` takes the
emission alone. An emission is rejected `Unadmitted` only on the meta socket,
which does not carry it.

To upgrade a translator: move every setting it kept into the Nexus's Matrix,
set over the Nexus's meta contract, and put each value a call needs into the
emission that makes it; drop the meta contract's owner split (an `Owner` or
`Keeper` of `Translator`); write `meta_call` and `meta_answered` as their
public pair; drop `Ready` and its `TextBudgeting`.

## translator-client 0.4.0 and translator-serving 0.5.0 — an emission is rejected in Signal, and the translator keeps nobody out

Both take the nexus crates at `4a7eb8de534880629dc165a1a467f271009c79aa`:
nexus-exchange and nexus-querying 0.6.0, nexus-serving 0.7.0 (nexus 0.12.0).
The flake moves onto build-base `4c0fca6`, its main, which builds every crate
as its `Cargo.nix` resolves it and keeps no list of revisions to match.

**An emission ends in its outcome or a rejection.** An emission refused
before the call is answered `Failed` with the Signal of its
`nexus_serving::Rejection`, which this crate re-exports: `Undecodable` when
it does not restore, `Unadmitted` while the translator awaits its settings
or on a socket that does not carry the emission lane. An outcome that does
not archive is not answered, since the call was made; the Nexus reads it
`Unanswered`. A Nexus on nexus-serving 0.6.0 or later reads these as
`Unobserved::Rejected` and `Unobserved::Unanswered`.

**The translator keeps nobody out.** `Refusal` loses `ForeignLogin` and
`UnpairedEmitter`: a caller of another login is not refused, and an emission
is taken from any process. `TranslatorBootstrap` no longer names the Nexus
(`PeerIdentity` is gone from it), `Connection` has no `nexus` field, and the
crate no longer re-exports `PairedPeer` and `PeerMatching`. The launcher
still hands the Nexus the translator's identity, by which the Nexus tells
its translator's connections from others'.

**A test no longer races.** translator-client's fixture translator stops
writing once the client has closed, so `a_meta_request_returns_its_first_answer`
no longer fails on a broken pipe; it failed the gate of
`cc0cfd44eaeb933d98b56f25322b900eb6b496ae`.

To adopt: repin `translator-client` and `translator-serving` from this
revision with the nexus crates above, build a `TranslatorBootstrap` without
`peer_identity` where one is built by hand, and drop any match on the two
removed refusals.

## translator-serving 0.4.0 — a codec error is kept whole

`TranslatorError` gains three variants, each carrying the error it names
instead of a string made from it. `Unreadable(datom_codec::Error)` is the
request text that did not decode, on the public and the meta lane alike,
under the `datom` feature. `Unarchivable(rkyv::rancor::Error)` is a Signal
value that did not archive or restore: the emission the Nexus sent and the
outcome the translator answers it with. `Exchange(ExchangeError)` is an
exchange with the Nexus that failed other than in its framing. A client
still reads the failure as text, the variant's debug form:
`Unreadable(…)` where it read `Signal("…")` before. `Signal(String)`
remains for a translator's own words.

To adopt: repin `translator-serving` to this revision. A translator that
matches `TranslatorError` exhaustively adds the three arms; one that only
builds `TranslatorError::Signal` changes nothing.

## translator-client 0.3.0 and translator-serving 0.3.0 — a meta subscription stays open, the launcher ends its pair when told to

Both take the nexus crates at 0.3.0 (`a4bc0113c10c34ec9d92cde2d650eca9324144db`),
whose meta socket serves a stream: a meta Subscribe of the configuration
stays open after its `Opened` frame and carries each change the Nexus makes.
`Settling::Subscribed` follows it as before, and the translator's own setting
changes, announced through `MetaSubscriptions`, now reach an open
subscription. `translator` stays 0.5.3 here, and a consumer keeps 0.5.2
(`29601a3`). The flake moves onto build-base `dc7c8e7`, which registers the
nexus crates at 0.3.0. `translator-client` changes no code; it moves with the
nexus crates.

**Readiness is the pair's.** `MetaTranslating::meta_answered` names the
translator's settings still awaited first in the Nexus's readiness, then the
Nexus's, ready only when both are, as Capsule's translator does. The pair
test (`crates/serving/tests/pair.rs`) serves a Nexus on `nexus-serving`'s
meta socket and a translator on this crate in one process, and shows a
change by either reaching an open meta subscription.

**The launcher ends its pair when told to.** `PairRunning::launch` catches
SIGTERM and SIGINT with tokio's signal streams, on a current-thread runtime
of its own, before it starts either child, and holds a pidfd for each child,
read through tokio's `AsyncFd`; it waits for the first of the four events,
with no timer. Told to end, it stops both children, waits for each and ends
in an error naming the signal, `launcher told to end: SIGTERM`; when either
child ends, it stops the other, as before, `paired process ended: the Nexus
<pid>` or `… the translator <pid>`. A caught signal is reset at exec, so each
child starts with SIGTERM and SIGINT at their defaults and unblocked.
`translator-serving` takes tokio (`macros`, `net`, `rt`, `signal`).
`tests/launcher.rs` is its own launcher and checks each case.

To adopt: repin both crates and the nexus crates to 0.3.0 together; move a
Nexus's meta socket onto `accept_meta` and `MetaConnection::serve` (see the
nexus crates' 0.3.0); merge readiness as above.

## translator-client 0.2.0 and translator-serving 0.2.0 — every exchange ends, a CLI takes its datom alone, one Nexus bootstrap

Both take the nexus crates at 0.2.0 (`fb3441f952ecba19dd3e9f288a39e7275f8ae700`),
where every exchange ends with `Delivery::End` and the lane `Kind` gains
`Ended`. `translator` stays 0.5.3 here, and a consumer keeps 0.5.2
(`29601a3`). The flake moves onto build-base `bab0819`, which registers the
nexus crates at 0.2.0.

**Every exchange ends.** `NexusCalling::ask` and `NexusCalling::follow`
become one `NexusCalling::call(socket, patience, capacity, answered)`, which
hands each answer on until the Nexus ends the exchange
(`nexus_querying::ExchangeFollowing`). The translator writes each text
answer back and then `Ended`, or `Failed` with the refusal or failure that
ended it; a Nexus that closes before the end is a failure. `Answers` and
`PublicTranslating::answers` are gone: the translator no longer knows which
answer is a frame. `translator-client` reads until `Ended` or `Failed`, and a
connection closed before either is a broken lane, not the end.

**A CLI takes its datom alone.** `TextInvocation::from_arguments::<Nexus>(lane,
args, &configuration)` reads `'<datom>'` alone and places the lane in the
place the configuration names; `TextCommand::run::<Nexus>(lane, args)` is a
CLI's whole `main`, an `ExitCode`. The configuration is
`ConfigurationFile::of_process::<Nexus>()`,
`<configuration home>/nexus/<nexus-name>.datom`, holding
`ClientConfiguration.{ PlaceName }` (`crates/client/ethos/client.ethos`), `{
<place-name> }`; `ConfigurationRefusal.[ Unlocated Missing Unreadable Invalid
]`, printed as its datom naming the file, exits 2 (`RefusalReporting::EXIT`),
as a usage refusal does, and nothing is sent. The invocation is compiled in
under `datom`, which now turns on `shared-translator/datom`.

**One Nexus bootstrap.** `PairLaunching` is gone: `PairRunning::launch`
takes no type parameter and writes the Nexus `nexus_serving::NexusBootstrap`
(re-exported, with `InstanceId`), its place, admission, the translator's
identity and a fresh `InstanceId` (`FreshInstance`, sixteen bytes of the
kernel's randomness as thirty-two hexadecimal digits). The translator's
`TranslatorBootstrap` carries the text limits its own text budget starts at.

**The translator's settings in forwarded readouts.**
`MetaTranslating::meta_answered` takes `&self`, so the translator merges its
own settings into a forwarded readout; `MetaTranslating::announced(&self,
answered)` names the frame its own answer is carried into every open
subscription as. `Settling` gains `Subscribed(Forwarded)`: forwarded as a
subscription of the Nexus's, followed while the Nexus keeps it open, each
answer of it written under one lock with the translator's announcements
(`MetaSubscriptions`, a new field of `Connection`). `TranslatorError` gains
`Refused(Refusal)`, whose text is the refusal's.

To adopt: repin both crates and the nexus crates to 0.2.0 together; drop
`answers`; give `meta_answered` `&self` and write `announced`; settle a
subscription as `Settling::Subscribed`; drop `PairLaunching` and read the
Nexus's bootstrap as `NexusBootstrap`; give `Connection` its
`subscriptions`; make a CLI's `main` `TextInvocation::run`, turning on
`translator-client/datom`, and write each CLI's place into its configuration.

## translator-client 0.1.1 and translator-serving 0.1.1 — the socket path is the exchange's

`TranslatorPlacing::at` takes the translator's socket path from
`nexus_exchange::SocketPaths` (`translator` for the public text lane,
`meta_translator` for the meta) and no longer computes it from the socket
names and the place's runtime directory itself. The path is the same, and
nothing a consumer calls changes. `translator-serving` changes no code: it
names `SocketPaths` through `nexus-serving`'s re-export as before.

Both take the nexus crates at 0.1.1 (`63a2d477ca194913c847d15f227637d84fbe9aeb`),
so a consumer locks one revision of them. `translator` stays 0.5.3 here, and
a consumer keeps 0.5.2 (`29601a3`). The flake moves onto build-base
`88fec4b`, which registers the nexus crates at 0.1.1.

To adopt: repin `translator-client` and `translator-serving` to this
repository's revision and the nexus crates to `63a2d47`, together.

## 0.5.3, translator-client 0.1.0 and translator-serving 0.1.0 — what every translator does alike

The repository becomes a workspace. `translator` moves to 0.5.3 with no change
to its code, its features or its dependencies; its manifest gains only the
`[workspace]` table. The version moves because the new members take
`translator` 0.5.2 from git: the workspace then holds this crate and that
revision of it, and two packages of one name and one version give crate2nix
package identities that carry the checkout's absolute path, so the committed
`Cargo.nix` would differ from the one the build base's check generates. A
consumer keeps 0.5.2; there is nothing to do for 0.5.3.

Two new members hold what every translator process did by hand:

- `translator-client` 0.1.0: `TextClient` with `TextLane`, `TranslatorPlacing`
  (a text lane's socket in a place, named after the Nexus), `TextRequesting`
  (`request`, `request_stream`), `ClientError`, and `TextInvocation` with
  `Invoking` and `AnswerPrinting` for a CLI's whole invocation. Feature
  `datom` derives Datom on `TextLane`; nothing else needs it.
- `translator-serving` 0.1.0: the traits a translator implements, `Translator`,
  `PublicTranslating`, `MetaTranslating` (with `Settling`),
  `EmissionAnswering` and `PairLaunching`; the serving, `TranslatorServing`,
  `Connection` with `ConnectionServing`, `NexusCalling` and
  `EmissionRestoring`; the text budget, `ValidTextBudget` with `Budgeting` and
  `TextBudgeting`; the bootstrap, `TranslatorBootstrap` with
  `BootstrapReading`; and the pair launcher, `Pairing` with `PairReading` and
  `PairRunning`. Its kinds are declared in `crates/serving/ethos/serving.ethos`.
  Reading text is per consumer: its `text` feature, which a translator turns
  on, compiles in the lanes, the traits and the pair launcher and turns on
  this crate's `text`; without it the crate holds its kinds, its errors and
  its calls and links no Datom. Its `datom` feature derives Datom on its
  kinds.

Both take this crate as `translator` at 29601a3 from git, and the nexus
crates at 8976179, the revisions a consumer already locks. A client-facing
failure names no component: an exchange error a translator answers with reads
`Nexus exchange error`, and a CLI's reads `translator client error`.

The flake moves onto build-base 6514496 and ethos-zero 30.0.1 (`2999292`),
which generates `identity.rs` and `placement.rs` unchanged.

How to adopt: depend on `translator-client` from the CLI and on
`translator-serving` from the translator process, at this repository's
revision, and implement the five traits for the translator's own type.

## 0.5.2 — signal 11.2.0

Only the signal pin moves: signal 11.2.0 (4f5cbb9), which adds `signal::Following` and changes nothing this crate uses. A consumer repins signal with it, so `links = "signal"` finds one package in its graph.

## 0.5.1 — signal 11.1.0

Only the signal pin moves: signal 11.1.0 (b145ddb), which adds the subscription Frame and Stream and changes nothing this crate uses. A consumer repins signal with it, so `links = "signal"` finds one package in its graph.

## 0.5.0 — signal 11.0.0

Only the signal pin moves: signal 11.0.0 (6d4eb74), which carries no transport feature and no tokio. A consumer repins signal with it, so `links = "signal"` finds one package in its graph.

## 0.4.2 — the datom feature carries signal/datom

The `datom` feature now also turns on signal's `datom` feature, the edge the build base's feature set asks of a repository that builds signal with it. The pins stay: signal 10.4.1 (d77169d), datom-codec 09a0526, protos c93b598. No other change.

## 0.4.1 — datom-codec 09a0526, protos c93b598, signal 10.4.1

Only the pins move: datom-codec 0.33.1 (09a0526), protos 0.33.0 (c93b598) and signal 10.4.1 (d77169d), with the build-dependency ethos-zero 22.0.0 (1976e45). The generator input follows this repository's build-base. A consumer repins signal with them, so `links = "signal"` finds one package in its graph.

## 0.4.0 — datom-codec 0bbeb11, protos 4024614, signal 10.4.0

Only the pins move: datom-codec 0.33.1 (0bbeb11), protos 0.33.0 (4024614) and
signal 10.4.0 (7e6dfe5). A consumer repins signal with them, so `links = "signal"`
resolves to one package, and runs its tests. The generated identity and placement
contracts are checked with ethos-zero daa22ee.

## 0.3.2 — one operation on a prepared place

`ScopedPreparation::with_prepared_place` runs a caller's operation on a prepared place.
It is a separate trait, so `Preparable` and its implementors are unchanged, and
`prepare_for_start` is now exactly `with_prepared_place` over an empty operation.

- **Standard place**: the operation runs while the same exclusion `prepare_for_start`
  takes, the lock `nexus-place-locks/<name>` of the same two-plan preparation, is still
  held. The guard is released when the call returns, on success, on an operation error
  and on unwind, before the caller starts anything of its own lifetime. Cooperating
  callers that do their own filename work inside the operation therefore serialize with
  each other and with the legacy move.
- **Explicit place**: the operation runs after directories are created, with no lock.
  Concurrent operations on one explicit destination are not serialized, and
  `PreparedPlace::mode` says so: `MigrationExclusive` for a standard place, `CreateOnly`
  for an explicit one.
- `PreparedPlace` lends the runtime and state paths and the mode for the call, is built only
  by this module and owns neither the place nor the lock. The operation returns an owned
  result; a preparation failure is `Held::Preparation`, an operation failure is
  `Held::Operation`, and a failed preparation never runs the operation.

The exclusion is not ownership of the place for its lifetime, it does not stop other
writers, and an alias the process cannot observe is outside it. No text, archive or
wire layout changes.

The placement code and its tests depend on the Unix target, not on a Cargo feature, and the flake runs `scoped` and `preparation` under the default feature set as well as the whole suite under all features.

How to deploy: repin translator 0.3.2 in the consumer; no new directory appears.

## 0.3.1 — shared exclusion for place preparation

`Preparable::prepare_for_start` keeps its signature and its public error type. It now runs one of two plans, told apart by the place itself.

- **Standard place**: the state path is `<root>/nexus/<name>`, an absolute path of normal components whose last component is the place name. On Unix the root is opened once by pathname, following symlinks as before, and verified: a directory owned by the effective user with no group or other write bit. A missing root is created beneath its deepest existing ancestor, which is verified the same way or is a sticky shared directory such as a temporary parent whose child the process then owns, one component at a time, at mode 0700. Every later step is relative to a retained descriptor with no-follow: `nexus`, the lock directory `nexus-place-locks` and the lock file `<name>` (both 0700 and 0600, close-on-exec, one link, never unlinked), the legacy and current leaves. Existing directories and leaves are verified by descriptor: real directories, owned by the user, not writable by group or others; `0755` directories the old preparation created under a common umask stay valid. A creation that finds the entry already present is treated as present and verified. The preparer takes an exclusive advisory lock (`File::lock`) on `nexus-place-locks/<name>` and holds it through the existence checks, the move and the directory creations; it is released when the guard drops, before the function returns, and by process death. Two cooperating preparers of one destination therefore serialize: one moves a sole legacy store, the other finds it moved. When both the legacy and the current store exist it returns `StateConflict` and changes nothing. A move that succeeds followed by a failure creating the runtime leaves the destination state intact; a retry moves nothing and completes. The runtime directory of a standard place is created the same anchored way.
- **Explicit place**: any other state path. It only creates the runtime and state directories, never looks for or moves legacy state, and takes no lock. It refuses with `Io` of kind `InvalidInput` when its state path, or the first existing directory on the way to it, is the same directory (device and inode) as the standard destination or legacy store of the same place name, or the `nexus` or `metaflow` namespace directory, under the environment state root: an actual identity conflict between the two plans.

Guarantee and limits. The exclusion serializes cooperating preparers of one configured destination. It is not ownership of the place for its lifetime, it does not stop other writers, and an alias the process cannot observe, for example a bind mount or an explicit path that reaches a standard tree without either being resolvable from the environment, is outside it. A configuration that assigns one directory to both plans is unsupported. On a target without Unix descriptors a standard place keeps the previous unlocked preparation. New refusals on Unix, as `Io` errors: a symlink, a non-directory, a foreign owner or a group- or other-writable directory where a place directory is expected, and an explicit place that is an actual identity conflict. The crate now declares `rust-version = "1.89"` for `File::lock`, and `rustix` with the `fs` feature is a Unix-target dependency. No text, archive or wire layout changes.

How to deploy: repin translator 0.3.1 in the consumer. The lock directory `nexus-place-locks` appears under the state root of a standard place, once, and stays.

## 0.3.0 — Signal 10.3.0, Datom 0.33.0, Protos 0.33.0, ethos-zero 19.2.0

This is the first upgrade of the text format from 0.2.0, so it takes a minor
version. The 0.2.1 revision (`5b80`) carried the same source; 0.3.0 changes the
version only, and consumers select 0.3.0.

The dependencies on signal, datom-codec and protos are repinned to Signal 10.3.0
(`7afb`), datom-codec 0.33.0 (`eabe`) and protos 0.33.0 (`3c7a`), and the flake
generator to ethos-zero 19.2.0 (`5a5d`). The committed generated Rust is
regenerated: the `i64` identity wrappers additionally derive `Copy`, `PartialOrd`
and `Ord`, and the `String` wrappers additionally derive `PartialOrd` and `Ord`.

`decode` takes the datom-codec 0.33.0 `Budget`, built over a protos 0.33.0
`ReaderBudget`, which is constructed by `ReaderBudget::try_from(limit)` because
its field is private. A consumer repins datom-codec and protos with translator.
