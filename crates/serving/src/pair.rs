//! The pair launcher: a Nexus and its translator, started together, each
//! naming the other, and ended together.
//!
//! The launcher waits on events alone, on a runtime of its own: tokio's
//! signal streams carry SIGTERM and SIGINT, read through handlers that every
//! child loses at exec, and tokio's wait on each child ends when that child
//! ends. The waiting is hand-written: it holds signal streams and child
//! processes, which Ethos cannot name.
//!
//! Under systemd the launcher is the unit's main process (`Type=notify`,
//! `NotifyAccess=main`). Its children do not inherit the manager's address.
//! The launcher announces readiness once, after both private bootstrap
//! replies: the Nexus's listeners are published, and the translator's
//! listeners are bound and its Listening exchange has been acknowledged.

use std::ffi::OsStr;
use std::future::{Future, pending};
use std::io::{self, Write};
use std::net::Shutdown;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::process::Stdio;

use nexus_exchange::{Admission, FrameDeadline, RetryDelay, UnixAdmission};
use nexus_serving::Bootstrap;
use nix::sys::prctl::set_pdeathsig;
use nix::sys::signal::{Signal as ProcessSignal, kill};
use nix::unistd::{Pid, getpid, getppid};
use shared_translator::placement::{
    Place, Preparable, runtime_path, state_path, validate_place_name,
};
use shared_translator::{FrameCapacity, FrameWriting, Signalizable};
use tokio::process::{Child, Command};
use tokio::runtime::Runtime;
use tokio::signal::unix::{Signal as SignalStream, SignalKind, signal};

use crate::budget::ValidTextBudget;
use crate::generated::{
    Budgeting, DepthLimit, IntegerArguments, LaunchFailure, NexusExecutable, NodeLimit,
    PairStopped, Pairing, TextLimits, TranslatorBootstrap, TranslatorExecutable,
};
pub use crate::generated::{PairReading, PairRunning};
use crate::readiness::{
    ManagerNotification, ManagerNotifying, NOTIFY_SOCKET, PairReadiness, PairReplies,
};

/// What goes wrong inside a launch, said in words once it reaches the
/// launcher's caller as a [`LaunchFailure`].
type Failure = Box<dyn std::error::Error>;

/// The launcher's whole argument list: `<Place> <nexus-executable>
/// <translator-executable> <frame-deadline-milliseconds>
/// <retry-delay-milliseconds> <text-node-limit>
/// <text-depth-limit>`, the place as its datom. The admission is checked here;
/// the text limits are the translator's to check.
impl PairReading for Pairing {
    fn from_arguments(arguments: Vec<String>) -> Result<Self, LaunchFailure> {
        Self::read(arguments.into_iter()).map_err(LaunchFailure::from)
    }
}

impl Pairing {
    fn read(mut arguments: impl Iterator<Item = String>) -> Result<Self, Failure> {
        let place_text = arguments.next().ok_or("PLACE")?;
        let nexus_executable = NexusExecutable(arguments.next().ok_or("NEXUS_EXECUTABLE")?);
        let translator_executable =
            TranslatorExecutable(arguments.next().ok_or("TRANSLATOR_EXECUTABLE")?);
        let admission = Admission {
            frame_deadline: FrameDeadline(arguments.integer("FRAME_DEADLINE_MILLISECONDS")?),
            retry_delay: RetryDelay(arguments.integer("RETRY_DELAY_MILLISECONDS")?),
        };
        UnixAdmission::try_from(&admission)
            .map_err(|message| format!("invalid admission: {message}"))?;
        let text_limits = TextLimits {
            node_limit: NodeLimit(arguments.integer("TEXT_NODE_LIMIT")?),
            depth_limit: DepthLimit(arguments.integer("TEXT_DEPTH_LIMIT")?),
        };
        if arguments.next().is_some() {
            return Err("unexpected launcher argument".into());
        }
        let place =
            shared_translator::decode::<Place>(&place_text, &mut ValidTextBudget::MAXIMUM.budget())
                .map_err(|error| format!("{error:?}"))?;
        Ok(Self {
            place,
            nexus_executable,
            translator_executable,
            admission,
            text_limits,
        })
    }
}

/// An argument list is read one integer at a time; the name names the next
/// argument when it is missing.
impl<A: Iterator<Item = String>> IntegerArguments for A {
    fn integer<Name: AsRef<str>>(&mut self, name: Name) -> Result<i64, LaunchFailure> {
        let name = name.as_ref();
        let argument = self.next().ok_or_else(|| LaunchFailure(name.to_owned()))?;
        argument
            .parse()
            .map_err(|error: std::num::ParseIntError| LaunchFailure(error.to_string()))
    }
}

/// The place is prepared, the Nexus and the translator started, and each
/// written its bootstrap. The Nexus's [`Bootstrap`] holds the place and
/// admission. The translator also starts with its text limits. The launch then
/// waits: when either process ends, the other is stopped, and the launch ends
/// in a failure naming the one that ended; when the launcher is told to end,
/// by SIGTERM or SIGINT, both are stopped, and the launch ends in a clean
/// stop naming the signal, so a pair binary exits 0. It never returns
/// otherwise.
///
/// SIGTERM and SIGINT are caught from before either child starts, so a
/// signal at any moment after is read; each child starts with neither caught
/// nor blocked, since exec resets a caught signal. A signal read in the same
/// moment as a child's end, or on the turn after it, is the reason, since a
/// stop of the whole process group, as systemd's, reaches the children with
/// it. Such a stop during the
/// bootstrap ends a child before its frame is written, so a bootstrap that
/// fails is a clean stop when the launcher was told to end, and a failure
/// otherwise.
impl PairRunning for Pairing {
    fn launch(pairing: Self) -> Result<PairStopped, LaunchFailure> {
        pairing.run().map_err(LaunchFailure::from)
    }
}

impl Pairing {
    fn run(self) -> Result<PairStopped, Failure> {
        let place = &self.place;
        validate_place_name(&place.place_name.0)?;
        place.prepare_for_start()?;
        if !runtime_path(place).is_dir() {
            return Err(format!("metaflow runtime does not exist: {}", place.runtime.0).into());
        }
        if !state_path(place).is_dir() {
            return Err(format!("metaflow state does not exist: {}", place.state.0).into());
        }

        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_io()
            .build()?;
        let told = Told::listen(&runtime)?;
        let address = std::env::var_os(NOTIFY_SOCKET);
        let notification = match ManagerNotification::from_address(address.as_deref()) {
            Ok(notification) => notification,
            Err(error) => {
                eprintln!("Pair launcher invalid {NOTIFY_SOCKET} {address:?}: {error}");
                None
            }
        };
        let _entered = runtime.enter();
        let (mut nexus, mut nexus_channel) = spawn_pair_member(self.nexus_executable.0.as_ref())?;
        let (mut translator, mut translator_channel) =
            match spawn_pair_member(self.translator_executable.0.as_ref()) {
                Ok(member) => member,
                Err(error) => {
                    nexus.stop(&runtime);
                    return Err(error.into());
                }
            };
        let bootstrapped = (|| -> Result<(), Failure> {
            nexus_channel.bootstrap(&Bootstrap {
                place: self.place.clone(),
                admission: self.admission.clone(),
            })?;
            translator_channel.bootstrap(&TranslatorBootstrap {
                place: self.place.clone(),
                admission: self.admission.clone(),
                text_limits: self.text_limits.clone(),
            })
        })();
        if let Err(error) = bootstrapped {
            nexus.stop(&runtime);
            translator.stop(&runtime);
            return match runtime.block_on(told.awaited(&mut nexus, &mut translator, pending()))? {
                Ending::Told(stopped) => Ok(stopped),
                Ending::Nexus(_) | Ending::Translator(_) => Err(error),
            };
        }

        let replies = PairReplies {
            nexus: nexus_channel,
            translator: translator_channel,
        };
        let ending = runtime.block_on(told.awaited(
            &mut nexus,
            &mut translator,
            replies.notify_when_ready(notification),
        ));
        nexus.stop(&runtime);
        translator.stop(&runtime);
        match ending? {
            Ending::Told(stopped) => Ok(stopped),
            Ending::Nexus(status) => {
                Err(format!("paired process ended: the Nexus, {status}").into())
            }
            Ending::Translator(status) => {
                Err(format!("paired process ended: the translator, {status}").into())
            }
        }
    }
}

/// Tie the process to the launcher before it can read a Bootstrap or open
/// a Matrix. A pipe would depend on the child being running and watching it;
/// this also ends a blocked or stopped child if the launcher is killed.
fn spawn_pair_member(executable: &OsStr) -> io::Result<(Child, UnixStream)> {
    let (launcher_channel, bootstrap_channel) = UnixStream::pair()?;
    let launcher = getpid();
    let mut command = Command::new(executable);
    command
        .stdin(Stdio::from(OwnedFd::from(bootstrap_channel)))
        .env_remove(NOTIFY_SOCKET);
    // SAFETY: the post-fork closure calls only the Linux parent-death prctl
    // and getppid via nix, and converts errno without allocating. It takes
    // no lock, borrows no parent state, and fails before exec if the launcher
    // died before the signal could be armed.
    #[allow(unsafe_code)]
    unsafe {
        command.pre_exec(move || {
            set_pdeathsig(ProcessSignal::SIGKILL).map_err(io::Error::from)?;
            if getppid() != launcher {
                return Err(io::ErrorKind::Interrupted.into());
            }
            Ok(())
        });
    }
    let child = command.spawn()?;
    Ok((child, launcher_channel))
}

/// What ended the pair's run.
enum Ending {
    /// The launcher was told to end, by the signal it names.
    Told(PairStopped),
    /// The Nexus ended, with the status it ended with.
    Nexus(std::process::ExitStatus),
    /// The translator ended, with the status it ended with.
    Translator(std::process::ExitStatus),
}

/// The signals that tell the launcher to end, read as events.
struct Told {
    terminate: SignalStream,
    interrupt: SignalStream,
}

impl Told {
    /// Catches SIGTERM and SIGINT on the launcher's runtime, before any child
    /// starts.
    fn listen(runtime: &tokio::runtime::Runtime) -> Result<Self, Failure> {
        let _entered = runtime.enter();
        Ok(Self {
            terminate: signal(SignalKind::terminate())?,
            interrupt: signal(SignalKind::interrupt())?,
        })
    }

    /// Waits for the first event: a signal caught, or a child's end, as
    /// tokio's wait on it returns. A signal is read first of what is ready, and a
    /// child's end is read as the reason only once the driver has turned
    /// again with no signal caught: a signal to the whole group is pending at
    /// the launcher before any child can end of it, but its handler runs as
    /// the poll that returned the child's end returns, so what the handler
    /// writes reaches the driver on its next turn.
    async fn awaited(
        mut self,
        nexus: &mut Child,
        translator: &mut Child,
        readiness: impl Future<Output = ()>,
    ) -> Result<Ending, Failure> {
        let ended = tokio::select! {
            biased;
            ended = self.next_ending(nexus, translator) => ended?,
            () = readiness => self.next_ending(nexus, translator).await?,
        };
        match ended {
            Ending::Told(_) => Ok(ended),
            _ => Ok(self.caught().await.map_or(ended, Ending::Told)),
        }
    }

    /// Observe a stop before the readiness future can announce; the extra
    /// turn used to classify a child's end is taken only after that choice.
    async fn next_ending(
        &mut self,
        nexus: &mut Child,
        translator: &mut Child,
    ) -> Result<Ending, Failure> {
        tokio::select! {
            biased;
            stopped = self.told() => Ok(Ending::Told(stopped)),
            ended = nexus.wait() => Ok(Ending::Nexus(ended?)),
            ended = translator.wait() => Ok(Ending::Translator(ended?)),
        }
    }

    /// Waits for a signal, SIGTERM read first.
    async fn told(&mut self) -> PairStopped {
        tokio::select! {
            biased;
            _ = self.terminate.recv() => PairStopped::Terminated,
            _ = self.interrupt.recv() => PairStopped::Interrupted,
        }
    }

    /// A signal caught by the driver's next turn, if one is: `yield_now`
    /// wakes the launch only after the driver has turned.
    async fn caught(&mut self) -> Option<PairStopped> {
        tokio::select! {
            biased;
            stopped = self.told() => Some(stopped),
            () = tokio::task::yield_now() => None,
        }
    }
}

/// Sends the one bootstrap frame, then leaves the return direction open.
trait Bootstrapping {
    fn bootstrap(&mut self, value: &impl Signalizable) -> Result<(), Failure>;
}

impl Bootstrapping for UnixStream {
    fn bootstrap(&mut self, value: &impl Signalizable) -> Result<(), Failure> {
        self.write_frame(
            &value.signalize()?,
            FrameCapacity::from(signal::MAXIMUM_SIGNAL_BYTES),
        )?;
        self.flush()?;
        self.shutdown(Shutdown::Write)?;
        Ok(())
    }
}

/// One process of the pair.
trait Paired {
    /// Asks the process to end, unless it has, and waits for it on the
    /// launcher's runtime.
    fn stop(&mut self, runtime: &Runtime);
}

impl Paired for Child {
    fn stop(&mut self, runtime: &Runtime) {
        if let Ok(Some(_)) = self.try_wait() {
            return;
        }
        if let Some(pid) = self.id() {
            let pid = Pid::from_raw(i32::try_from(pid).expect("child pid fits i32"));
            let _ = kill(pid, ProcessSignal::SIGTERM);
        }
        let _ = runtime.block_on(self.wait());
    }
}
