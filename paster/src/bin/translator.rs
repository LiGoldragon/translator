//! The translator. Its one argument is the signal file of its tuning.

use std::os::unix::net::UnixListener;

use nexus::{Asking, Keeping};
use paster::emission::Emission;
use paster::translating::TUNING;
use paster::tuning::Answerable as _;
use paster::{meta, signal, tuning};
use translator::Translating;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let tuning = TUNING.read();
    let (own, nexus) = (tuning.translator_sockets, tuning.nexus_sockets);
    let socket = UnixListener::bind(&own.socket.0)?;
    let meta_socket = UnixListener::bind(&own.meta_socket.0.0)?;
    let tuning_socket = UnixListener::bind(&own.tuning_socket.0.0)?;
    std::thread::scope(|scope| {
        scope.spawn(|| tuning_socket.converse(|input: &tuning::Input| Ok(input.answer(&*TUNING))));
        scope.spawn(|| {
            meta_socket
                .converse::<meta::Input, meta::Output>(|input| input.ask(&nexus.meta_socket.0))
        });
        socket.translate::<signal::Input, signal::Output, Emission>(&nexus.socket)
    })
}
