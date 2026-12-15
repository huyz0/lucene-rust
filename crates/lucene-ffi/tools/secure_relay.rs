//! sbx-only encrypted TCP relay. Disposable one-start JVM.
use std::io;
use std::net::{Ipv4Addr, Shutdown, TcpListener, TcpStream};
use std::panic::catch_unwind;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{atomic::AtomicBool, Mutex};
use std::thread;
use std::time::Duration;

static ACTIVE: AtomicUsize = AtomicUsize::new(0);

fn forward(mut from: &TcpStream, mut to: &TcpStream) {
    let _ = io::copy(&mut from, &mut to);
    let _ = to.shutdown(Shutdown::Write);
}

fn serve(listener: TcpListener, target: u16) {
    for incoming in listener.incoming() {
        if STOP.load(Ordering::Acquire) {
            break;
        }
        let Ok(client) = incoming else { break };
        if ACTIVE.fetch_add(1, Ordering::Relaxed) >= 96 {
            ACTIVE.fetch_sub(1, Ordering::Relaxed);
            continue;
        }
        thread::spawn(move || {
            if let Ok(server) = TcpStream::connect((Ipv4Addr::LOCALHOST, target)) {
                for stream in [&client, &server] {
                    let _ = stream.set_nodelay(true);
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(90)));
                    let _ = stream.set_write_timeout(Some(Duration::from_secs(90)));
                }
                thread::scope(|scope| {
                    scope.spawn(|| forward(&client, &server));
                    forward(&server, &client);
                });
            }
            ACTIVE.fetch_sub(1, Ordering::Relaxed);
        });
    }
}

static STOP: AtomicBool = AtomicBool::new(false);
static WORKERS: Mutex<Vec<thread::JoinHandle<()>>> = Mutex::new(Vec::new());

// SAFETY: private benchmark library, unique symbol, no caller pointers.
#[unsafe(no_mangle)]
pub extern "C" fn bench_relay_start() -> i32 {
    catch_unwind(|| {
        let mut workers = WORKERS.lock().unwrap();
        if !workers.is_empty() || STOP.load(Ordering::Acquire) {
            return -1;
        }
        let Ok(http) = TcpListener::bind((Ipv4Addr::LOCALHOST, 19640)) else {
            return -2;
        };
        let Ok(grpc) = TcpListener::bind((Ipv4Addr::LOCALHOST, 19641)) else {
            return -3;
        };
        workers.push(thread::spawn(move || serve(http, 19840)));
        workers.push(thread::spawn(move || serve(grpc, 19741)));
        0
    })
    .unwrap_or(-4)
}

// SAFETY: no arguments or caller memory. JVM keeps the library loaded until exit.
#[unsafe(no_mangle)]
pub extern "C" fn bench_relay_stop() -> i32 {
    catch_unwind(|| {
        let mut workers = WORKERS.lock().unwrap();
        STOP.store(true, Ordering::Release);
        if !workers.is_empty() {
            for port in [19640, 19641] {
                let _ = TcpStream::connect((Ipv4Addr::LOCALHOST, port));
            }
            for worker in workers.drain(..) {
                let _ = worker.join();
            }
        }
        0
    })
    .unwrap_or(-1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    #[test]
    fn loopback_lifecycle() {
        let bind = |port| TcpListener::bind((Ipv4Addr::LOCALHOST, port)).unwrap();
        let http = bind(19640);
        assert_eq!(bench_relay_start(), -2);
        drop(http);
        let grpc = bind(19641);
        assert_eq!(bench_relay_start(), -3);
        drop(grpc);
        let backends = [(19640, bind(19840)), (19641, bind(19741))];
        assert_eq!(bench_relay_start(), 0);
        assert_eq!(bench_relay_start(), -1);
        for (port, backend) in backends {
            let mut client = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
            let (mut server, _) = backend.accept().unwrap();
            let bytes = [0, 1, 0xff, 0, 19];
            let mut received = Vec::new();
            client.write_all(&bytes).unwrap();
            client.shutdown(Shutdown::Write).unwrap();
            server.read_to_end(&mut received).unwrap();
            assert_eq!(received, bytes);
            server.write_all(&bytes).unwrap();
            server.shutdown(Shutdown::Write).unwrap();
            received.clear();
            client.read_to_end(&mut received).unwrap();
            assert_eq!(received, bytes);
        }
        assert_eq!(bench_relay_stop(), 0);
        assert_eq!(bench_relay_stop(), 0);
        assert_eq!(bench_relay_start(), -1);
        for port in [19640, 19641] {
            assert!(TcpStream::connect((Ipv4Addr::LOCALHOST, port)).is_err());
        }
    }
}
