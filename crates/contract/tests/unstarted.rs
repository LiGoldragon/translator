//! Run this fixture in its own test process: no other test can fork
//! while one of its executable files is still open for writing.

use std::os::unix::fs::PermissionsExt;

use translator_contract::{
    Arguments, Milliseconds, ProcessCall, ProcessCallEnd, Program, StandardInput, Timeout,
    Unstarted,
};

#[test]
fn a_program_that_does_not_start_says_why() {
    let called = |program: &str| {
        ProcessCall {
            program: Program(program.into()),
            arguments: Arguments(Vec::new()),
            standard_input: StandardInput::Null,
            timeout: Timeout(Milliseconds(1000)),
        }
        .called()
    };
    let directory = std::env::temp_dir().join(format!("process-call-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("test directory");
    let file = |name: &str, mode: u32| {
        let path = directory.join(name);
        std::fs::write(&path, "\0 no program").expect("test file");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).expect("test mode");
        path.to_str().expect("test path").to_owned()
    };
    assert_eq!(
        called("/definitely/not/a/program"),
        ProcessCallEnd::Unstarted(Unstarted::NotFound)
    );
    assert_eq!(
        called(&file("unpermitted", 0o644)),
        ProcessCallEnd::Unstarted(Unstarted::NotPermitted)
    );
    assert_eq!(
        called(&file("unrunnable", 0o755)),
        ProcessCallEnd::Unstarted(Unstarted::NotRunnable)
    );
    assert!(matches!(
        called(&"long/".repeat(4096)),
        ProcessCallEnd::Unstarted(Unstarted::SystemRefused(_))
    ));
    std::fs::remove_dir_all(&directory).expect("test directory removed");
}
