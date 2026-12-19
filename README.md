# translator

Fresh version 1 reusable translator library. Binary Signal framing and typed
rkyv transport are always available. Enable the `text` feature for Datom text
decoding and encoding; Nexus crates can depend on the binary API without a
Datom dependency.

All external endpoints and CLI vocabulary belong to component translators and
are supplied as typed configuration.

## Nexus places

`resolve_runtime(place_name)` and `resolve_place(place_name)` are pure path
resolution. Runtime sockets resolve below `$XDG_RUNTIME_DIR/nexus/<place-name>`;
state resolves below an absolute `$XDG_STATE_HOME/nexus/<place-name>`, or
`$HOME/.local/state/nexus/<place-name>` when the state variable is unset,
empty or relative.

At Nexus start, call `Preparable::prepare_for_start` once on the resolved
`Place`. It creates both place directories. When only the legacy state at
`metaflow/<place-name>` exists it moves that directory to `nexus/<place-name>`;
when both state directories exist it returns `PlacePreparationError::StateConflict`
with both paths. Legacy runtime directories are ephemeral and remain untouched.

## The place file

A Nexus reads its place before any socket opens from its place file,
`$XDG_CONFIG_HOME/nexus/<place-name>/<nexus-name>.signal`: one framed signal
holding the `Place`, the same type for every Nexus (`place_file`). A Nexus
and the client that speaks for it find the place by its name and the
configuration home, in that file alone (`FindsPlace`); with no file they are
refused, naming it. One tool compiles it from datom for all of them:

```sh
echo '{ main /run/user/1001/nexus/main /home/li/.local/state/nexus/main }' > place.datom
nexus-configure '{ «place.datom» «/home/li/.config/nexus/main/flow-nexus.signal» }'
```

It answers `Compiled.<signal file>` (exit 0) or `Refused.` with the file at
fault and why (exit 2). In Nix the file is its own derivation,
`lib.<system>.mkPlaceFile { placeName; runtime; state; }`.

# Translator

The optional `unix` feature supplies policy-free Unix transport mechanics:
absolute progress deadlines, idle-before-first-byte framing, complete-submit
witnesses, kernel peer credentials and pidfd liveness, validated admission,
and classified accept retry. Component socket names, lanes, query routing and
domain configuration remain in each Nexus.

## The text lanes and the pair launcher every translator shares

Three members of this workspace hold what every translator process does
alike, so a translator writes only its own bodies. The client and the serving
take this crate from git at the revision the nexus crates take, so a consumer
locks one revision of it; the contract takes nothing from it.

`translator-client` is the CLI's end. A CLI takes its one datom alone:
`TextInvocation::run::<Nexus>(lane, args)` reads the place from the CLI's
configuration, the one datom `$XDG_CONFIG_HOME/nexus/<nexus-name>.datom`
(`~/.config/nexus/<nexus-name>.datom` when the variable is unset), `{
<place-name> }` (`ConfigurationFile`, `ConfigurationReading`), resolves it
under `$XDG_RUNTIME_DIR/nexus/` to the translator socket of the text lane
(`TextLane::PublicText` or `TextLane::MetaText`) through
`nexus_exchange::SocketPaths`, and prints each answer until the translator
ends them. A configuration missing, unreadable or invalid is refused naming
the file, `Missing.<path>`, `Unreadable.{ <path> <reason> }` or `Invalid.{
<path> <reason> }`, with exit 2, and nothing is sent. `request_stream`
delivers every answer until `Ended`, and `Failed` is the error carrying its
text; `request` returns the first answer. The invocation reads Datom, under
the `datom` feature; it links no runtime.

`translator-serving` is the translator process's end; its `text` feature,
which the translator turns on, compiles in the lanes, the traits and the pair
launcher. `TranslatorBootstrap` is the frame the pair launcher writes on its
standard input (`BootstrapReading`), its text limits the budget all text is
read within, which the launcher takes from its configuration;
`TranslatorServing::serve` binds both translator sockets and serves each
connection on a thread, keeping nobody out: the caller from SO_PEERCRED.
The translator keeps nothing: every value a person sets is the Nexus's,
kept in its Matrix, and reaches the translator inside the emission that
needs it. Ordinary and meta text alike is read within the bootstrap's
budget, carried whole to the Nexus's socket as its call with the Caller, on
a connection of its own, for every exchange is one connection, dialed by
the side that begins it, and every answer of its exchange written back as
text until the Nexus ends
it, then `Ended`, or `Failed` with what ended it. Every exchange ends, a
one-answer exchange after its answer as a subscription after its last
frame, so the translator needs no knowledge of which answer is a frame. An
emission is answered with its outcome, or, refused before the call, `Failed`
with the Signal of its `Rejection`: `Undecodable` when it does not restore,
`Unadmitted` on the meta socket, which does not carry it. `Pairing` is the
pair launcher's argument list (`PairReading`), and `PairRunning::launch`
prepares the place, starts both processes, hands the Nexus its
`nexus_serving::Bootstrap` (place and the two admission times) and the
translator its own bootstrap with the text budget. The translator says
Listening on the Nexus's meta socket, receives Acknowledged, and keeps that
connection open while it serves. The launcher ends the other child when one
ends, and the kernel ends both children if the launcher is killed.

For a paired systemd unit, run the launcher as the main process with
`Type=notify` and `NotifyAccess=main`. The launcher alone reads
`NOTIFY_SOCKET`; its children do not inherit it. On each bootstrap channel
it attaches a return capability and expects one typed Signal frame:
`NexusListening` when the Nexus publishes public, and
`TranslatorAcknowledged` after both translator sockets bind and the Nexus
acknowledges Listening. The launcher sends `READY=1` once only after both
replies match. Missing or unusable manager addresses and bad member replies
are reported without stopping the pair. Without the explicit capability,
members send no bootstrap reply.

A dependent service can order itself after the notify unit and dial once.
The receiver that waits for the launcher datagram is a test fixture, not a
shipped client.

A translator implements `Translator`, `PublicTranslating`,
`MetaTranslating` and `EmissionAnswering` for its own type, or, where its
Nexus's contracts bear the traits of `translator-contract`, `Translator` and
`Translating` alone: it names its Nexus, then its two calls and its emission,
the serving implements the other three for it, and its `main` is
`TranslatorRunning::run`. `Translating` and `TranslatorRunning` are declared
in the serving's Ethos, as its other traits are; what a lane needs of a call
or an emission beyond what Ethos says, its input read from text, its output
written as text, its outcome sent as Signal, is asked where the serving
implements the lane.

`translator-contract` is what a Nexus's own contracts bear, so the serving
carries them and a translator writes each emission's own way of being
emitted and nothing else. It is light, since the Nexus links it too: it takes
nothing from this crate, and its traits are all declared in its Ethos. An
emission bears `Emittable`, `emit(&self) -> Result<Outcome, Unobserved>`:
its own outcome, or how it went unobserved (`Rejected.Unadmitted` when its
program could not be run, `Unanswered` when its return could not be read);
the serving answers a rejection as `Failed` and leaves an unanswered emission
unanswered, so the Nexus reads the same `Unobserved`. It takes no
translator, for every value its call is made with is the Nexus's and comes
inside it. The call a Nexus socket answers bears `Enveloping`, one input of
a contract with its Caller, whose type the call names itself, and what the
socket answers bears `Answered`, the contract's output or the
`NexusFailure`. `ProcessCall` is the one call
every translator can make, a `Program` with its `Arguments` and its
`StandardInput`, `Null` or one `Text` written to the program and then closed,
within its `Timeout` in milliseconds; what it returns on both output pipes is
kept to signal's own maximum, `MAXIMUM_SIGNAL_BYTES`, and a return that
outgrows it is `Unanswered`, with no more of it held; a Nexus puts the
program and the timeout in its own emission, and the translator makes the
call of them. Under the `process`
feature, which a translator turns on, a `ProcessCall` is `Emittable`, its
outcome the `Returned`, `Rejected.Unadmitted` when no program ran and
`Unanswered` when one ran and returned nothing. `ProcessCall::called` runs
the program as a process group of its own, waits on its input, its pipes,
its end and the deadline, and its `ProcessOutcome` tells by how far the call
got, `Returned` with the status and what both pipes wrote, `Unstarted` when
no program ran, `Unfinished` when one ran and returned nothing, killed with
its whole group and reaped. A program that ends or closes its input before
the text is written whole has failed nothing; the rest is dropped. The text
is not bounded: the Nexus writes it. Under `datom` its kinds read and write
as text, the text of a `StandardInput` among them.
