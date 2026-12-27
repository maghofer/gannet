// A file of its own: another test counts the connections of its process.

use std::io::Read;
use std::net::TcpStream;
use std::time::{Duration, Instant};

use gannet_sys::net::hang_up;

#[test]
fn hanging_up_ends_a_read_that_waits() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let near = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    // It neither sends nor closes.
    let _far = listener.accept().unwrap();
    near.set_read_timeout(Some(Duration::from_secs(30)))
        .unwrap();
    std::thread::scope(|s| {
        let reader = s.spawn(|| {
            let begun = Instant::now();
            let _ = (&near).read(&mut [0; 8]);
            // From here on it fails at once.
            let _ = (&near).read(&mut [0; 8]);
            begun.elapsed()
        });
        std::thread::sleep(Duration::from_millis(300));
        hang_up(&near);
        let took = reader.join().unwrap();
        assert!(took < Duration::from_secs(5), "{took:?}");
    });
}
