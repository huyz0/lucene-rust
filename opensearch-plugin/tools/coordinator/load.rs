//! Separate load generator. Each connection has one outstanding request.
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::{Barrier, OnceLock};
use std::time::{Duration, Instant};

fn reference(socket: &mut TcpStream, root: &Path) -> Vec<u8> {
    socket.write_all(&[1]).unwrap();
    let mut input = BufReader::new(socket);
    let mut wire = Vec::new();
    loop {
        assert_ne!(input.read_until(b'\n', &mut wire).unwrap(), 0);
        assert!(wire.len() < 4096);
        if wire.ends_with(b"\r\n\r\n") {
            break;
        }
    }
    assert!(wire.starts_with(b"HTTP/1.1 200 OK\r\n"));
    assert!(std::str::from_utf8(&wire)
        .unwrap()
        .contains("transfer-encoding: chunked\r\n"));
    let mut body = Vec::new();
    loop {
        let offset = wire.len();
        assert_ne!(input.read_until(b'\n', &mut wire).unwrap(), 0);
        let n = usize::from_str_radix(std::str::from_utf8(&wire[offset..]).unwrap().trim(), 16)
            .unwrap();
        assert!(n <= 32768 && wire.len() < 8_000_000);
        let pos = wire.len();
        wire.resize(pos + n + 2, 0);
        input.read_exact(&mut wire[pos..]).unwrap();
        assert_eq!(&wire[pos + n..], b"\r\n");
        if n == 0 {
            break;
        }
        body.extend_from_slice(&wire[pos..pos + n]);
    }
    std::fs::write(root.join("reference.json"), body).unwrap();
    wire
}

pub fn run(root: &Path) {
    let args: Vec<_> = std::env::args().collect();
    let count = args[3].parse::<usize>().unwrap();
    let pause = Duration::from_millis(args[4].parse().unwrap());
    let duration = Duration::from_secs(args[5].parse().unwrap());
    let minimum = args[6].parse::<usize>().unwrap().div_ceil(count);
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    println!("{}", listener.local_addr().unwrap().port());
    std::io::stdout().flush().unwrap();
    let mut sockets: Vec<_> = (0..count)
        .map(|_| {
            let (s, _) = listener.accept().unwrap();
            s.set_nodelay(true).unwrap();
            s.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
            socket2::SockRef::from(&s)
                .set_recv_buffer_size(65536)
                .unwrap();
            s
        })
        .collect();
    let window = socket2::SockRef::from(&sockets[0])
        .recv_buffer_size()
        .unwrap();
    let expected = reference(&mut sockets[0], root);
    let ready = Barrier::new(count);
    let start = OnceLock::new();
    let results = std::thread::scope(|scope| {
        let workers: Vec<_> = sockets
            .iter_mut()
            .map(|s| {
                scope.spawn(|| {
                    let mut buf = vec![0; expected.len()];
                    let mut times = Vec::new();
                    let mut request = |measure: bool| {
                        let t = Instant::now();
                        s.write_all(&[if measure { 2 } else { 1 }]).unwrap();
                        s.read_exact(&mut buf[..32768]).unwrap();
                        if measure && !pause.is_zero() {
                            std::thread::sleep(pause);
                        }
                        s.read_exact(&mut buf[32768..]).unwrap();
                        let elapsed = t.elapsed().as_nanos();
                        assert!(buf == expected, "response differed");
                        elapsed
                    };
                    // Cross the startup spikes seen around 160 requests in
                    // the first JVM runs before recording tail latency.
                    for _ in 0..320usize.div_ceil(count) {
                        request(false);
                    }
                    ready.wait();
                    let epoch = *start.get_or_init(Instant::now);
                    while epoch.elapsed() < duration || times.len() < minimum {
                        times.push(request(true));
                    }
                    (epoch.elapsed().as_nanos(), times)
                })
            })
            .collect();
        workers
            .into_iter()
            .map(|w| w.join().unwrap())
            .collect::<Vec<_>>()
    });
    let elapsed = results.iter().map(|r| r.0).max().unwrap();
    let times: Vec<_> = results.into_iter().map(|r| r.1).collect();
    std::fs::write(root.join("times.json"), format!("{times:?}")).unwrap();
    println!("{elapsed} {window} {}", expected.len());
    std::io::stdout().flush().unwrap();
    // Keep the measured process live until its working set has been sampled.
    let mut ack = [0];
    std::io::stdin().read_exact(&mut ack).unwrap();
    for mut s in sockets {
        s.write_all(&[0]).unwrap();
    }
}
