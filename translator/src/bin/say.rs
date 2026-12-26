//! `say <socket> <datom>`: writes one datom to a socket, and prints the answer.

use std::io::{self, Write, copy, stdout};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;

fn main() -> io::Result<()> {
    let [_, socket, datom] = std::env::args()
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| io::Error::other("say <socket> <datom>"))?;
    let mut stream = UnixStream::connect(socket)?;
    stream.write_all(datom.as_bytes())?;
    stream.shutdown(Shutdown::Write)?;
    if copy(&mut stream, &mut stdout())? == 0 {
        return Err(io::Error::other("no answer came"));
    }
    println!();
    Ok(())
}
