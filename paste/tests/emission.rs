//! The Listener's Nexus, played by a test: a Paste emitted in signal to the
//! translator's emission socket, in a place of its own, and each end of the
//! paste program told by its name.

use listener_paste::{
    NAME,
    emission::{Emission, Outcome, Paste_Data, Pasting_Data, Unpasted},
};
use std::{
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::{Child, Command},
    time::{Duration, Instant},
};
use translator::{
    Emitting, Milliseconds, Placing, ProcessSignal, Socket, Stopped, Text, Timeout, Unstarted,
};

/// A place of its own, with the translator running in it.
struct Place {
    directory: PathBuf,
    translator: Child,
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = self.translator.kill();
        let _ = self.translator.wait();
    }
}

trait Trying {
    /// Compiles the translator's Matrix in a new place and starts it there.
    fn start(name: &str) -> Self;
    /// Tunes the paste program, by the tuning CLI.
    fn tune(&self, program: &str);
    /// Writes a paste program that stands in for the true one, and tunes it.
    fn stand_in(&self, name: &str, script: &str);
    /// The Nexus's part: a Paste emitted, and what came back.
    fn paste(&self, text: &str, milliseconds: i64) -> Pasting_Data;
}

impl Trying for Place {
    fn start(name: &str) -> Self {
        let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).expect("the place is made");
        let compiled = Command::new(env!("CARGO_BIN_EXE_listener-translator-matrix"))
            .arg("{ None 1048576 { 4096 64 } }")
            .current_dir(&directory)
            .status()
            .expect("the compiler runs");
        assert!(compiled.success());
        let translator = Command::new(env!("CARGO_BIN_EXE_listener-translator"))
            .current_dir(&directory)
            .spawn()
            .expect("the translator starts");
        let place = Self {
            directory,
            translator,
        };
        while !(place.directory.join(NAME.tuning_socket().0).exists()
            && place.directory.join(NAME.emission_socket().0).exists())
        {
            std::thread::sleep(Duration::from_millis(20));
        }
        place
    }

    fn tune(&self, program: &str) {
        let program = self.directory.join(program);
        let tuned = Command::new(env!("CARGO_BIN_EXE_listener-tuning"))
            .arg(format!("Tune.PasteProgram.{}", program.display()))
            .current_dir(&self.directory)
            .output()
            .expect("the tuning CLI runs");
        assert_eq!(
            String::from_utf8_lossy(&tuned.stdout),
            format!("Tuned.PasteProgram.{}\n", program.display())
        );
    }

    fn stand_in(&self, name: &str, script: &str) {
        let program = self.directory.join(name);
        std::fs::write(&program, format!("#!/bin/sh\n{script}\n")).expect("it is written");
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755))
            .expect("it is made runnable");
        self.tune(name);
    }

    fn paste(&self, text: &str, milliseconds: i64) -> Pasting_Data {
        let paste = Emission::Paste(Paste_Data {
            text: Text(text.to_owned()),
            timeout: Timeout(Milliseconds(milliseconds)),
        });
        let socket = Socket(self.directory.join(NAME.emission_socket().0));
        match socket.emit::<Emission, Outcome>(&paste) {
            Ok(Outcome::Pasting(pasting)) => pasting,
            Err(unobserved) => panic!("{unobserved:?}"),
        }
    }
}

#[test]
fn each_end_of_the_paste_program_is_told_by_its_name() {
    let place = Place::start("place-paste");
    let unpasted = Pasting_Data::Unpasted;

    assert_eq!(place.paste("hello", 5000), unpasted(Unpasted::Untuned));

    place.stand_in("delivers", "cat > pasted");
    assert_eq!(
        place.paste("hello, focused window", 5000),
        Pasting_Data::Pasted
    );
    let pasted = std::fs::read_to_string(place.directory.join("pasted")).expect("it was pasted");
    assert_eq!(pasted, "hello, focused window");

    place.stand_in("wrong-arguments", "cat > /dev/null; exit 2");
    assert_eq!(
        place.paste("hello", 5000),
        unpasted(Unpasted::WrongArguments)
    );
    place.stand_in("no-focused-window", "cat > /dev/null; exit 3");
    assert_eq!(
        place.paste("hello", 5000),
        unpasted(Unpasted::NoFocusedWindow)
    );
    place.stand_in("focus-unknown", "cat > /dev/null; exit 4");
    assert_eq!(place.paste("hello", 5000), unpasted(Unpasted::FocusUnknown));
    place.stand_in("focus-moved", "cat > /dev/null; exit 5");
    assert_eq!(place.paste("hello", 5000), unpasted(Unpasted::FocusMoved));
    place.stand_in("failed-tool", "cat > /dev/null; exit 7");
    assert_eq!(place.paste("hello", 5000), unpasted(Unpasted::FailedTool));

    // The text is larger than a pipe holds, and the program reads none of it.
    place.stand_in("takes-nothing", "exit 0");
    assert_eq!(
        place.paste(&"a".repeat(200_000), 5000),
        unpasted(Unpasted::TextNotTakenWhole)
    );

    // As the true one does: it ends, and what it started holds the text on.
    place.stand_in("leaves-one-behind", "cat > pasted; sleep 3 & exit 0");
    let begun = Instant::now();
    assert_eq!(place.paste("hello", 5000), Pasting_Data::Pasted);
    assert!(begun.elapsed() < Duration::from_secs(2));

    place.stand_in("sleeps", "exec sleep 5");
    assert_eq!(
        place.paste("hello", 200),
        unpasted(Unpasted::Stopped(Stopped::TimedOut))
    );
    place.stand_in(
        "says-too-much",
        "cat > /dev/null; head -c 2000000 /dev/zero",
    );
    assert_eq!(
        place.paste("hello", 5000),
        unpasted(Unpasted::Stopped(Stopped::OutputTooLarge))
    );
    place.stand_in("terminated", "kill -TERM $$");
    assert_eq!(
        place.paste("hello", 5000),
        unpasted(Unpasted::ProcessSignal(ProcessSignal::Terminate))
    );

    place.tune("absent");
    assert_eq!(
        place.paste("hello", 5000),
        unpasted(Unpasted::Unstarted(Unstarted::NotFound))
    );
    std::fs::write(place.directory.join("not-runnable"), "#!/bin/sh\n").expect("it is written");
    place.tune("not-runnable");
    assert_eq!(
        place.paste("hello", 5000),
        unpasted(Unpasted::Unstarted(Unstarted::NotPermitted))
    );
}
