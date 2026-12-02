#![cfg(feature = "unix")]

use std::io::{Cursor, Write};
use std::time::Duration;
use translator::unix::*;

#[test]
fn frame_limit_is_checked_before_body_allocation() {
    let mut bytes = Cursor::new((129_u32).to_be_bytes().to_vec());
    assert!(matches!(read_frame(&mut bytes, 128), Err(Error::TooLarge)));
}

#[test]
fn ready_and_idle_readers_apply_the_same_frame_bounds() {
    use std::os::unix::net::UnixStream;

    fn idle(bytes: &[u8]) -> Result<Option<Frame>, Error> {
        let (reader, mut writer) = UnixStream::pair().unwrap();
        writer.write_all(bytes).unwrap();
        drop(writer);
        read_frame_after_idle(reader, Duration::from_secs(1), 5)
    }

    for (prefix, too_large) in [(0_u32, false), (1, false), (6, true)] {
        let bytes = prefix.to_be_bytes();
        let ready = read_frame(&mut bytes.as_slice(), 5).unwrap_err();
        let idle = idle(&bytes).unwrap_err();
        for error in [ready, idle] {
            match (too_large, error) {
                (false, Error::InvalidLength) | (true, Error::TooLarge) => {}
                (_, other) => panic!("unexpected result for length {prefix}: {other:?}"),
            }
        }
    }

    for payload in [vec![], vec![9, 8, 7]] {
        let frame = Frame { lane: 3, kind: 1, payload };
        let mut bytes = Vec::new();
        write_frame(&mut bytes, &frame, 5).unwrap();
        assert_eq!(read_frame(&mut bytes.as_slice(), 5).unwrap(), frame);
        assert_eq!(idle(&bytes).unwrap(), Some(frame));
    }
    assert_eq!(idle(&[]).unwrap(), None);
}

#[test]
fn idle_is_unbounded_and_progress_is_bounded() {
    let (reader, mut writer) = std::os::unix::net::UnixStream::pair().unwrap();
    let peer = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(50));
        write_frame(&mut writer, &Frame { lane: 3, kind: 1, payload: vec![1] }, 64).unwrap();
    });
    let began = std::time::Instant::now();
    assert!(read_frame_after_idle(reader, Duration::from_millis(10), 64).unwrap().is_some());
    assert!(began.elapsed() >= Duration::from_millis(40));
    peer.join().unwrap();

    let (reader, mut writer) = std::os::unix::net::UnixStream::pair().unwrap();
    let (stalled, released) = std::sync::mpsc::channel::<()>();
    let peer = std::thread::spawn(move || {
        writer.write_all(&[0]).unwrap();
        released.recv().unwrap();
        drop(writer);
    });
    assert!(matches!(read_frame_after_idle(reader, Duration::from_millis(10), 64), Err(Error::Io(_))));
    stalled.send(()).unwrap();
    peer.join().unwrap();
}

#[test]
fn incomplete_submission_reports_written_bytes() {
    struct Stops { limit: usize, bytes: Vec<u8> }
    impl Write for Stops {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            if self.bytes.len() == self.limit { return Err(std::io::ErrorKind::BrokenPipe.into()); }
            let count = bytes.len().min(self.limit - self.bytes.len());
            self.bytes.extend_from_slice(&bytes[..count]);
            Ok(count)
        }
        fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
    }
    let mut output = Stops { limit: 5, bytes: Vec::new() };
    let error = write_frame_witness(&mut output, &Frame { lane: 3, kind: 0, payload: vec![1] }, 64).unwrap_err();
    assert_eq!(error.written, 5);
}

#[test]
fn a_failed_buffer_flush_reports_bytes_accepted_by_the_writer_not_delivery() {
    struct RefusesWrites;
    impl Write for RefusesWrites {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::from_raw_os_error(libc::EPIPE))
        }
        fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
    }

    let frame = Frame { lane: 3, kind: 0, payload: vec![1] };
    let mut encoded = Vec::new();
    write_frame(&mut encoded, &frame, 64).unwrap();
    let mut buffered = std::io::BufWriter::with_capacity(encoded.len() + 1, RefusesWrites);
    let failure = write_frame_witness(&mut buffered, &frame, 64).unwrap_err();
    assert_eq!(buffered.buffer(), encoded.as_slice());
    assert_eq!(failure.written, encoded.len());
    assert!(matches!(failure.error, Error::Io(ref e) if e.raw_os_error() == Some(libc::EPIPE)));
}

#[test]
fn witnessed_submission_retries_an_interrupted_write() {
    struct InterruptedOnce {
        interrupted: bool,
        bytes: Vec<u8>,
    }
    impl Write for InterruptedOnce {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            if !self.interrupted {
                self.interrupted = true;
                return Err(std::io::ErrorKind::Interrupted.into());
            }
            self.bytes.extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
    }

    let frame = Frame { lane: 3, kind: 0, payload: vec![1] };
    let mut expected = Vec::new();
    write_frame(&mut expected, &frame, 64).unwrap();
    let mut output = InterruptedOnce { interrupted: false, bytes: Vec::new() };
    write_frame_witness(&mut output, &frame, 64).unwrap();
    assert_eq!(output.bytes, expected);
}

#[test]
fn accept_retries_only_recoverable_failures() {
    let mut attempts = 0;
    let mut waits = Vec::new();
    let value = accept_with_retry_using(
        || { attempts += 1; if attempts == 1 { Err(std::io::Error::from_raw_os_error(libc::EMFILE)) } else { Ok(7) } },
        |delay| waits.push(delay),
        Duration::from_millis(3),
    ).unwrap();
    assert_eq!(value, 7);
    assert_eq!(waits, [Duration::from_millis(3)]);
    assert_eq!(accept_with_retry_using(|| Err::<(), _>(std::io::Error::from_raw_os_error(libc::EBADF)), |_| {}, Duration::from_millis(3)).unwrap_err().raw_os_error(), Some(libc::EBADF));
}

#[test]
fn admission_is_constructed_once_and_read_through_its_access_kind() {
    let admission = Admission::new(Duration::from_millis(7), 64, Duration::from_millis(3)).unwrap();
    assert_eq!(admission.deadline(), Duration::from_millis(7));
    assert_eq!(admission.frame_capacity(), 64);
    assert_eq!(admission.retry_delay(), Duration::from_millis(3));

    assert!(Admission::new(Duration::ZERO, 64, Duration::from_millis(3)).is_err());
    assert!(Admission::new(Duration::from_millis(7), 1, Duration::from_millis(3)).is_err());
    assert!(Admission::new(Duration::from_millis(7), 64, Duration::ZERO).is_err());
}

#[test]
fn current_process_peer_is_live_and_matches_kernel_credentials() {
    let (left, right) = std::os::unix::net::UnixStream::pair().unwrap();
    let credentials = peer_credentials(&left).unwrap();
    let peer = LivePeer::capture(crate_identity(&credentials)).unwrap();
    assert!(peer.matches(&credentials));
    assert!(peer.matches_caller(&translator::Caller {
        process_id: credentials.process_id,
        user_id: credentials.user_id,
    }));
    drop(right);
}

fn crate_identity(credentials: &PeerCredentials) -> translator::PeerIdentity {
    translator::PeerIdentity {
        user_id: credentials.user_id,
        process_id: credentials.process_id,
    }
}
