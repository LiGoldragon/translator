# Classic Translator 0.1.5

This branch is the classic Unix socket implementation for the existing classic
Nexuses. It does not change the newer Translator on main. The classic Signal
frame and EOF-delimited Datom wire formats are unchanged.

- The program supplies a typed `Limits` snapshot to `Socket::with_limits` or
  `Connection::connect`. The [stock bootstrap choice](contract/src/classic_stock.rs)
  is named `CLASSIC_STOCK_LIMITS`. The socket implementation never selects it
  itself and reads no limits file, Datom, or environment variable.
- Capacity counts the requests still being read, across the process. A whole
  Signal frame or text request releases its slot before dispatch. Work,
  subscription waits and stream pauses do not hold a slot. A partial request
  still holds a slot up to its elapsed read deadline.
- The ceiling presently closes an excess connection rather than queueing it.
  If an unread connection breaks or resets before its first answer byte,
  `ask_with` reports `Unsubmitted`. EOF, a deadline, and failure of a begun
  answer do not prove that nothing ran.
- The frame capacity and Datom node/depth budgets are distinct. Connect,
  read, and write phases have elapsed transfer deadlines. Ordinary `ask`
  waits without a first-answer deadline; callers may set one explicitly.

The next step is to take the initial limits from the respective bootstrap and
make them live settings, with their own meta and tuning operations. The held
admission policy is not implemented on this branch.

The [contract](contract/) is used by the Nexus without Datom text. The
[translator](translator/) handles that text. [Maker](maker/) and [Paste](paste/)
are examples. To check the workspace, run its Cargo tests and the Nix
`checks.x86_64-linux.default` gate.
