//! A CLI's text lane: found in its place by the Nexus's name, every answer
//! delivered in order until the translator ends them, and a failure answered
//! as the error. A CLI's configuration lies under the configuration home.
//! Reading it, and the invocation it places, are datom (tests/invocation.rs).

mod common;

use std::os::unix::net::UnixListener;

use common::{Probe, fixture};
use nexus_exchange::lane::{Frame, Kind, Lane, LaneReading, LaneWriting};
use shared_translator::placement::{Place, PlaceName, Runtime, State};
use translator_client::{
    ClientError, ConfigurationFile, ConfigurationLocating, ConfigurationRefusal, TextClient,
    TextLane, TextRequesting, TranslatorPlacing,
};

const LIMIT: usize = 4096;

fn place(runtime: &std::path::Path) -> Place {
    Place {
        place_name: PlaceName("probe".into()),
        runtime: Runtime(runtime.to_string_lossy().into_owned()),
        state: State(runtime.to_string_lossy().into_owned()),
    }
}

fn answer(lane: Lane, kind: Kind, text: &str) -> Frame {
    Frame {
        lane,
        kind,
        payload: text.as_bytes().to_vec(),
    }
}

/// A translator that reads one request on `lane` and writes `answers`, as
/// many as the client still reads: a client that has its answer may close
/// before the rest are written.
fn translator(
    client: &TextClient,
    lane: Lane,
    answers: Vec<Frame>,
) -> std::thread::JoinHandle<String> {
    let listener = UnixListener::bind(&client.socket).expect("translator socket");
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("client connection");
        let request = stream.read_lane_frame(LIMIT).expect("request frame");
        assert_eq!(request.lane, lane);
        assert_eq!(request.kind, Kind::Request);
        for frame in answers {
            if stream.write_lane_frame(&frame, LIMIT).is_err() {
                break;
            }
        }
        String::from_utf8(request.payload).expect("request text")
    })
}

#[test]
fn a_lane_is_found_in_its_place_by_the_nexus_name() {
    let runtime = std::path::Path::new("/run/user/1000/nexus/probe");
    let public = TextClient::at::<Probe>(&place(runtime), TextLane::PublicText, LIMIT);
    let meta = TextClient::at::<Probe>(&place(runtime), TextLane::MetaText, LIMIT);
    assert_eq!(public.socket, runtime.join("probe-translator.sock"));
    assert_eq!(meta.socket, runtime.join("probe-meta-translator.sock"));
}

#[test]
fn every_answer_is_delivered_in_order_until_the_translator_ends_them() {
    let directory = fixture("stream");
    let client = TextClient::at::<Probe>(&place(&directory), TextLane::PublicText, LIMIT);
    let served = translator(
        &client,
        Lane::PublicText,
        vec![
            answer(Lane::PublicText, Kind::Answered, "Opened.0"),
            answer(Lane::PublicText, Kind::Answered, "Changed.1"),
            answer(Lane::PublicText, Kind::Ended, ""),
        ],
    );
    let mut answers = Vec::new();
    client
        .request_stream("Follow", |answer| {
            answers.push(answer.to_owned());
            true
        })
        .expect("followed");
    assert_eq!(served.join().expect("translator"), "Follow");
    assert_eq!(answers, ["Opened.0", "Changed.1"]);
    std::fs::remove_dir_all(directory).expect("fixture cleanup");
}

#[test]
fn a_meta_request_returns_its_first_answer() {
    let directory = fixture("meta");
    let client = TextClient::at::<Probe>(&place(&directory), TextLane::MetaText, LIMIT);
    let served = translator(
        &client,
        Lane::MetaText,
        vec![
            answer(Lane::MetaText, Kind::Answered, "Configured"),
            answer(Lane::MetaText, Kind::Ended, ""),
        ],
    );
    assert_eq!(
        client.request("Configure.1").expect("answered"),
        "Configured"
    );
    served.join().expect("translator");
    std::fs::remove_dir_all(directory).expect("fixture cleanup");
}

#[test]
fn a_failed_answer_is_the_error_and_carries_its_text() {
    let directory = fixture("failed");
    let client = TextClient::at::<Probe>(&place(&directory), TextLane::PublicText, LIMIT);
    let served = translator(
        &client,
        Lane::PublicText,
        vec![answer(
            Lane::PublicText,
            Kind::Failed,
            "translator is awaiting settings",
        )],
    );
    let failure = client.request("Count.1").expect_err("failed");
    assert!(
        matches!(&failure, ClientError::Protocol(text) if text == "translator is awaiting settings"),
        "{failure}"
    );
    served.join().expect("translator");
    std::fs::remove_dir_all(directory).expect("fixture cleanup");
}

#[test]
fn a_lane_closed_before_its_end_is_broken() {
    let directory = fixture("unended");
    let client = TextClient::at::<Probe>(&place(&directory), TextLane::PublicText, LIMIT);
    let served = translator(
        &client,
        Lane::PublicText,
        vec![answer(Lane::PublicText, Kind::Answered, "Opened.0")],
    );
    let mut answers = Vec::new();
    let broken = client
        .request_stream("Follow", |answer| {
            answers.push(answer.to_owned());
            true
        })
        .expect_err("no end was read");
    assert!(matches!(broken, ClientError::Transport(_)), "{broken}");
    assert_eq!(answers, ["Opened.0"]);
    served.join().expect("translator");
    std::fs::remove_dir_all(directory).expect("fixture cleanup");
}

#[test]
fn the_configuration_lies_under_the_configuration_home_else_under_home() {
    use std::ffi::OsStr;
    use std::path::Path;
    assert_eq!(
        ConfigurationFile::under::<Probe>(Some(OsStr::new("/c")), Some(OsStr::new("/home/li")))
            .expect("located")
            .path,
        Path::new("/c/nexus/probe.datom")
    );
    for unset in [None, Some(OsStr::new(""))] {
        assert_eq!(
            ConfigurationFile::under::<Probe>(unset, Some(OsStr::new("/home/li")))
                .expect("located")
                .path,
            Path::new("/home/li/.config/nexus/probe.datom")
        );
    }
    for (configuration_home, home) in [
        (None, None),
        (Some(OsStr::new("c")), Some(OsStr::new("/home/li"))),
        (None, Some(OsStr::new("home/li"))),
    ] {
        assert!(matches!(
            ConfigurationFile::under::<Probe>(configuration_home, home),
            Err(ConfigurationRefusal::Unlocated(_))
        ));
    }
}
