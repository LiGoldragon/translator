//! A CLI's configuration read, or refused naming its file, and the one datom
//! a CLI takes, placed under the runtime root. Both read datom, so the file is
//! built with the `datom` feature alone.

#![cfg(feature = "datom")]

mod common;

use std::path::PathBuf;

use common::{Probe, fixture};
use shared_translator::placement::PlaceResolutionError;
use translator_client::{
    ClientConfiguration, ConfigurationFault, ConfigurationFile, ConfigurationLocating,
    ConfigurationPath, ConfigurationReading, ConfigurationRefusal, InvocationRefusal, Invoking,
    RefusalReporting, TextClient, TextInvocation, TextLane, TextRequesting,
};

/// A configuration home of the test's own, its `nexus` directory made.
fn configuration_home(name: &str) -> (PathBuf, ConfigurationFile) {
    let home = fixture(name);
    std::fs::create_dir_all(home.join("nexus")).expect("configuration directory");
    let file = ConfigurationFile::under::<Probe>(Some(home.as_os_str()), None).expect("located");
    (home, file)
}

#[test]
fn a_configuration_missing_unreadable_or_invalid_is_refused_naming_its_file() {
    let (home, file) = configuration_home("refusals");
    let path = ConfigurationPath(file.path.to_string_lossy().into_owned());
    assert_eq!(
        file.read(),
        Err(ConfigurationRefusal::Missing(path.clone()))
    );
    let printed = InvocationRefusal::Configuration(ConfigurationRefusal::Missing(path.clone()))
        .text::<Probe>();
    assert!(
        printed.starts_with("Missing.") && printed.contains(&path.0),
        "{printed}"
    );
    assert_eq!(InvocationRefusal::EXIT, 2);
    for invalid in ["{ next main }", "{ .. }", "{ }", ""] {
        std::fs::write(&file.path, invalid).expect("configuration");
        assert!(
            matches!(
                file.read(),
                Err(ConfigurationRefusal::Invalid(ConfigurationFault { configuration_path, .. }))
                    if configuration_path == path
            ),
            "{invalid:?}: {:?}",
            file.read()
        );
    }
    std::fs::remove_file(&file.path).expect("configuration removed");
    std::fs::create_dir(&file.path).expect("a directory in its place");
    let unreadable = file.read();
    assert!(
        matches!(
            &unreadable,
            Err(ConfigurationRefusal::Unreadable(ConfigurationFault { configuration_path, .. }))
                if *configuration_path == path
        ),
        "{unreadable:?}"
    );
    let printed =
        InvocationRefusal::Configuration(unreadable.expect_err("unreadable")).text::<Probe>();
    assert!(
        printed.starts_with("Unreadable.") && printed.contains(&path.0),
        "{printed}"
    );
    let refused = TextInvocation::from_arguments::<Probe>(
        TextLane::PublicText,
        ["Count.1".to_owned()].into_iter(),
        &file,
    )
    .expect_err("nothing is sent");
    assert!(matches!(
        refused,
        InvocationRefusal::Configuration(ConfigurationRefusal::Unreadable(_))
    ));
    std::fs::remove_dir_all(home).expect("fixture cleanup");
}

#[test]
fn a_place_that_does_not_resolve_and_a_translator_nobody_runs_are_told_as_datoms() {
    let unplaced = InvocationRefusal::Place(PlaceResolutionError::EmptyName).text::<Probe>();
    assert!(unplaced.starts_with("Unplaced.«"), "{unplaced}");
    let directory = fixture("unserved");
    let client = TextClient {
        socket: directory.join("probe-translator.sock"),
        lane: TextLane::PublicText,
        admission_limit: 1_000,
    };
    let unserved = client.request("Count.1").expect_err("nobody listens");
    let (told, socket) = (unserved.to_string(), client.socket.to_string_lossy());
    assert!(
        told.starts_with("Unserved.«") && told.contains(&*socket),
        "{told}"
    );
    std::fs::remove_dir_all(directory).expect("fixture cleanup");
}

#[test]
fn a_cli_takes_its_one_datom_alone() {
    let (home, file) = configuration_home("usage");
    std::fs::write(&file.path, "{ next }").expect("configuration");
    for arguments in [vec![], vec!["next", "Count.1"]] {
        let refused = TextInvocation::from_arguments::<Probe>(
            TextLane::PublicText,
            arguments.into_iter().map(str::to_owned),
            &file,
        )
        .expect_err("not one datom");
        assert!(matches!(refused, InvocationRefusal::Usage), "{refused:?}");
    }
    std::fs::remove_dir_all(home).expect("fixture cleanup");
}

/// The variable that marks this test binary run again as the child of
/// [`the_configured_place_resolves_under_the_runtime_root`].
const CHILD: &str = "TRANSLATOR_CLIENT_PLACE_CHILD";

#[test]
fn the_configured_place_resolves_under_the_runtime_root() {
    let (home, file) = configuration_home("place");
    std::fs::write(&file.path, "{ next }\n").expect("configuration");
    assert_eq!(
        file.read(),
        Ok(ClientConfiguration {
            place_name: shared_translator::PlaceName("next".into())
        })
    );
    // The runtime root is the process's environment, which a test sets
    // only for a process of its own: this binary again, running the child.
    let status = std::process::Command::new(std::env::current_exe().expect("test binary"))
        .args([
            "--exact",
            "the_configured_place_resolved_in_a_child",
            "--ignored",
        ])
        .env(CHILD, &file.path)
        .env("XDG_RUNTIME_DIR", "/run/user/1001")
        .env("XDG_STATE_HOME", "/state")
        .status()
        .expect("child");
    assert!(status.success(), "{status}");
    std::fs::remove_dir_all(home).expect("fixture cleanup");
}

#[test]
#[ignore = "run by the_configured_place_resolves_under_the_runtime_root"]
fn the_configured_place_resolved_in_a_child() {
    let path = std::env::var_os(CHILD).expect("run as the child");
    let invocation = TextInvocation::from_arguments::<Probe>(
        TextLane::MetaText,
        ["Configure.1".to_owned()].into_iter(),
        &ConfigurationFile { path: path.into() },
    )
    .expect("placed");
    assert_eq!(invocation.text, "Configure.1");
    assert_eq!(
        invocation.client.socket,
        std::path::Path::new("/run/user/1001/nexus/next/probe-meta-translator.sock")
    );
}
