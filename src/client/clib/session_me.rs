use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crate::clib::m_system::current_time_millis;
use knight_client::managed::LoiKetNoi;
use knight_client::proxy::{connect_direct, MayChuProxy, LoiKetNoiProxy};

#[derive(Clone, Debug)]
pub struct GoiTin {
    pub command: i8,
    pub data: Vec<u8>,
}

impl GoiTin {
    pub fn new_out(command: i8) -> Self {
        Self {
            command,
            data: Vec::new(),
        }
    }

    pub fn new_in(command: i8, data: Vec<u8>) -> Self {
        Self { command, data }
    }

    pub fn write_byte(&mut self, v: i8) {
        self.data.push(v as u8);
    }

    pub fn write_boolean(&mut self, v: bool) {
        self.data.push(if v { 1 } else { 0 });
    }

    pub fn write_short(&mut self, v: i16) {
        self.data.extend_from_slice(&v.to_be_bytes());
    }

    pub fn write_int(&mut self, v: i32) {
        self.data.extend_from_slice(&v.to_be_bytes());
    }

    pub fn write_long(&mut self, v: i64) {
        self.data.extend_from_slice(&v.to_be_bytes());
    }

    pub fn write_utf(&mut self, s: &str) {
        let bytes = s.as_bytes();
        let len = bytes.len().min(u16::MAX as usize) as u16;
        self.data.extend_from_slice(&len.to_be_bytes());
        self.data.extend_from_slice(&bytes[..len as usize]);
    }

    pub fn reader(&self) -> DocGoiTin<'_> {
        DocGoiTin {
            buf: &self.data,
            pos: 0,
        }
    }
}

pub struct DocGoiTin<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> DocGoiTin<'a> {
    pub fn read_byte(&mut self) -> Option<i8> {
        if self.pos >= self.buf.len() {
            return None;
        }
        let v = self.buf[self.pos] as i8;
        self.pos += 1;
        Some(v)
    }

    pub fn read_unsigned_byte(&mut self) -> Option<u8> {
        if self.pos >= self.buf.len() {
            return None;
        }
        let v = self.buf[self.pos];
        self.pos += 1;
        Some(v)
    }

    pub fn read_boolean(&mut self) -> Option<bool> {
        Some(self.read_unsigned_byte()? != 0)
    }

    pub fn read_short(&mut self) -> Option<i16> {
        if self.pos + 2 > self.buf.len() {
            return None;
        }
        let v = i16::from_be_bytes([self.buf[self.pos], self.buf[self.pos + 1]]);
        self.pos += 2;
        Some(v)
    }

    pub fn read_int(&mut self) -> Option<i32> {
        if self.pos + 4 > self.buf.len() {
            return None;
        }
        let v = i32::from_be_bytes(self.buf[self.pos..self.pos + 4].try_into().ok()?);
        self.pos += 4;
        Some(v)
    }

    pub fn read_bytes(&mut self, len: usize) -> Option<Vec<u8>> {
        if self.pos + len > self.buf.len() {
            return None;
        }
        let out = self.buf[self.pos..self.pos + len].to_vec();
        self.pos += len;
        Some(out)
    }

    pub fn read_utf(&mut self) -> Option<String> {
        if self.pos + 2 > self.buf.len() {
            return None;
        }
        let len = u16::from_be_bytes([self.buf[self.pos], self.buf[self.pos + 1]]) as usize;
        self.pos += 2;
        if self.pos + len > self.buf.len() {
            return None;
        }
        let s = String::from_utf8_lossy(&self.buf[self.pos..self.pos + len]).into_owned();
        self.pos += len;
        Some(s)
    }

    pub fn available(&self) -> usize {
        self.buf.len().saturating_sub(self.pos)
    }

    pub fn read_long(&mut self) -> Option<i64> {
        if self.pos + 8 > self.buf.len() {
            return None;
        }
        let v = i64::from_be_bytes(self.buf[self.pos..self.pos + 8].try_into().ok()?);
        self.pos += 8;
        Some(v)
    }
}

#[derive(Debug)]
pub enum SuKienMang {
    Connected,
    ConnectionFail(LoiKetNoi, String),
    Disconnected,
    Message(GoiTin),
}

struct MaHoaGoiTin {
    get_key_complete: bool,
    key: Vec<u8>,
    cur_r: usize,
    cur_w: usize,
}

impl MaHoaGoiTin {
    fn new() -> Self {
        Self {
            get_key_complete: false,
            key: Vec::new(),
            cur_r: 0,
            cur_w: 0,
        }
    }

    fn read_key(&mut self, b: i8) -> i8 {
        if self.key.is_empty() {
            return b;
        }
        let idx = self.cur_r % self.key.len();
        self.cur_r = (idx + 1) % self.key.len();
        ((self.key[idx] as i32 & 0xFF) ^ (b as i32 & 0xFF)) as i8
    }

    fn write_key(&mut self, b: i8) -> i8 {
        if self.key.is_empty() {
            return b;
        }
        let idx = self.cur_w % self.key.len();
        self.cur_w = (idx + 1) % self.key.len();
        ((self.key[idx] as i32 & 0xFF) ^ (b as i32 & 0xFF)) as i8
    }
}

pub struct PhienMang {
    proxy: Option<MayChuProxy>,
    conn_active: Arc<AtomicBool>,
    connecting: Arc<AtomicBool>,
    active_stream: Arc<Mutex<Option<TcpStream>>>,
    out_tx: Option<Sender<GoiTin>>,
    event_rx: Receiver<SuKienMang>,
    event_tx: Sender<SuKienMang>,
}

impl PhienMang {
    pub fn new() -> Self {
        let (event_tx, event_rx) = mpsc::channel();
        Self {
            proxy: None,
            conn_active: Arc::new(AtomicBool::new(false)),
            connecting: Arc::new(AtomicBool::new(false)),
            active_stream: Arc::new(Mutex::new(None)),
            out_tx: None,
            event_rx,
            event_tx,
        }
    }

    pub fn set_proxy(&mut self, proxy: Option<MayChuProxy>) {
        self.proxy = proxy;
    }

    pub fn fresh_connection(&self) -> Self {
        Self { proxy: self.proxy.clone(), ..Self::new() }
    }

    pub fn is_connected(&self) -> bool {
        self.conn_active.load(Ordering::SeqCst)
    }

    #[cfg(test)]
    pub(crate) fn recording() -> (Self, Receiver<GoiTin>) {
        let mut session = Self::new();
        let (tx, rx) = mpsc::channel();
        session.out_tx = Some(tx);
        session.conn_active.store(true, Ordering::SeqCst);
        (session, rx)
    }

    pub fn poll_events(&self) -> Vec<SuKienMang> {
        let mut out = Vec::new();
        while let Ok(ev) = self.event_rx.try_recv() {
            out.push(ev);
        }
        out
    }

    pub fn send_message(&self, msg: GoiTin) {
        let _ = self.try_send_message(msg);
    }

    pub(crate) fn try_send_message(&self, msg: GoiTin) -> bool {
        self.out_tx.as_ref().is_some_and(|tx| tx.send(msg).is_ok())
    }

    pub fn close(&mut self) {
        self.conn_active.store(false, Ordering::SeqCst);
        self.connecting.store(false, Ordering::SeqCst);
        self.out_tx = None;
        if let Ok(mut guard) = self.active_stream.lock() {
            if let Some(stream) = guard.take() {
                let _ = stream.shutdown(Shutdown::Both);
            }
        }
    }

    pub fn connect(&mut self, host: &str, port: i32) {
        if self.conn_active.load(Ordering::SeqCst) || self.connecting.load(Ordering::SeqCst) {
            return;
        }
        println!("------------IP host:{host}--port:{port}");

        // Fresh per-connection state so any closing thread from an older socket cannot clobber us.
        let conn_flag = Arc::new(AtomicBool::new(false));
        let connecting_flag = Arc::new(AtomicBool::new(true));
        self.conn_active = Arc::clone(&conn_flag);
        self.connecting = Arc::clone(&connecting_flag);

        let (out_tx, out_rx) = mpsc::channel::<GoiTin>();
        self.out_tx = Some(out_tx);

        let stream_holder = Arc::clone(&self.active_stream);
        let ev_tx = self.event_tx.clone();
        let host = host.to_owned();
        let proxy = self.proxy.clone();

        thread::spawn(move || {
            let timeout = Duration::from_secs(8);
            use LoiKetNoi::*;
            let stream = u16::try_from(port).map_err(|error| (ServerConnection, io::Error::other(error)))
                .and_then(|port| match &proxy {
                    Some(proxy) => proxy.connect(&host, port, timeout).map_err(|error| match error {
                        LoiKetNoiProxy::Handshake(error) if error.kind() == io::ErrorKind::PermissionDenied => {
                            (ProxyAuthentication, error)
                        }
                        LoiKetNoiProxy::Handshake(error) => (ProxyUnavailable, error),
                        LoiKetNoiProxy::Destination(error) => (ProxyDestination, error),
                    }),
                    None => connect_direct(&host, port, timeout).map_err(|error| (ServerConnection, error)),
                });
            let stream = match stream {
                Ok(s) => s,
                Err((problem, error)) => {
                    if connecting_flag.swap(false, Ordering::SeqCst) {
                        let _ = ev_tx.send(SuKienMang::ConnectionFail(problem, error.to_string()));
                    }
                    return;
                }
            };
            if !connecting_flag.swap(false, Ordering::SeqCst) {
                let _ = stream.shutdown(Shutdown::Both);
                return;
            }
            let _ = stream.set_nodelay(true);
            let time_connected = current_time_millis();
            conn_flag.store(true, Ordering::SeqCst);
            if let Ok(mut guard) = stream_holder.lock() {
                *guard = stream.try_clone().ok();
            }
            let _ = ev_tx.send(SuKienMang::Connected);

            let cipher = Arc::new(Mutex::new(MaHoaGoiTin::new()));
            let mut reader_stream = match stream.try_clone() {
                Ok(s) => s,
                Err(error) => {
                    if conn_flag.swap(false, Ordering::SeqCst) {
                        let _ = ev_tx.send(SuKienMang::ConnectionFail(ServerConnection, error.to_string()));
                    }
                    return;
                }
            };
            let mut writer_stream = stream;

            // Client immediately sends command -40 to initiate XOR key exchange (Session_ME$NetworkInit.doConnect).
            if let Err(error) = send_packet(&mut writer_stream, &cipher, GoiTin::new_out(-40)) {
                if conn_flag.swap(false, Ordering::SeqCst) {
                    let _ = ev_tx.send(SuKienMang::ConnectionFail(ServerConnection, error.to_string()));
                }
                return;
            }

            // Writer thread: waits until XOR key handshake completes, identical to Session_ME$Sender.run.
            let w_connected = Arc::clone(&conn_flag);
            let w_cipher = Arc::clone(&cipher);
            thread::spawn(move || {
                while w_connected.load(Ordering::SeqCst) {
                    let key_ready = w_cipher.lock().map(|c| c.get_key_complete).unwrap_or(false);
                    if key_ready {
                        while let Ok(msg) = out_rx.try_recv() {
                            if send_packet(&mut writer_stream, &w_cipher, msg).is_err() {
                                return;
                            }
                        }
                    }
                    thread::sleep(Duration::from_millis(10));
                }
            });

            while conn_flag.load(Ordering::SeqCst) {
                match read_packet(&mut reader_stream, &cipher) {
                    Ok(msg) => {
                        if msg.command == -40 {
                            if let Ok(mut c) = cipher.lock() {
                                let mut r = msg.reader();
                                if let Some(n2) = r.read_byte() {
                                     let len = (n2 as u8) as usize;
                                    if let Some(mut key) = r.read_bytes(len) {
                                        for i in 0..key.len().saturating_sub(1) {
                                            key[i + 1] ^= key[i];
                                        }
                                        c.key = key;
                                        c.cur_r = 0;
                                        c.cur_w = 0;
                                        c.get_key_complete = true;
                                    }
                                }
                            }
                            continue;
                        }
                        let _ = ev_tx.send(SuKienMang::Message(msg));
                    }
                    Err(_) => break,
                }
            }

            if conn_flag.swap(false, Ordering::SeqCst) {
                if current_time_millis() - time_connected > 500 {
                    let _ = ev_tx.send(SuKienMang::Disconnected);
                } else {
                    let _ = ev_tx.send(SuKienMang::ConnectionFail(ServerConnection, "Kết nối game bị đóng ngay sau khi mở.".into()));
                }
            }
        });
    }
}

fn encode_packet_bytes(c: &mut MaHoaGoiTin, msg: GoiTin) -> Vec<u8> {
    let mut payload = msg.data;
    let len = payload.len();
    let mut out = Vec::with_capacity(3 + len);
    if c.get_key_complete {
        out.push(c.write_key(msg.command) as u8);
        // Exact match for Session_ME.doSendMessage: Message.getData() is always non-null (byte[0..N]),
        // so the 2-byte big-endian length header MUST be XOR-encrypted even when payload is empty!
        let b_hi = c.write_key(((len >> 8) & 0xFF) as i8) as u8;
        let b_lo = c.write_key((len & 0xFF) as i8) as u8;
        out.push(b_hi);
        out.push(b_lo);
        for b in &mut payload {
            *b = c.write_key(*b as i8) as u8;
        }
        out.extend_from_slice(&payload);
    } else {
        out.push(msg.command as u8);
        out.extend_from_slice(&(len as u16).to_be_bytes());
        out.extend_from_slice(&payload);
    }
    out
}

fn send_packet(
    stream: &mut TcpStream,
    cipher: &Arc<Mutex<MaHoaGoiTin>>,
    msg: GoiTin,
) -> std::io::Result<()> {
    let out = {
        let mut c = cipher.lock().unwrap();
        encode_packet_bytes(&mut c, msg)
    };
    stream.write_all(&out)?;
    stream.flush()
}

fn read_exact_byte(stream: &mut TcpStream) -> std::io::Result<i8> {
    let mut b = [0u8; 1];
    stream.read_exact(&mut b)?;
    Ok(b[0] as i8)
}

fn read_packet(stream: &mut TcpStream, cipher: &Arc<Mutex<MaHoaGoiTin>>) -> std::io::Result<GoiTin> {
    let mut cmd = read_exact_byte(stream)?;
    let key_ready = cipher.lock().unwrap().get_key_complete;
    if key_ready {
        cmd = cipher.lock().unwrap().read_key(cmd);
    }
    let len: usize = if key_ready {
        if cmd == -51 || cmd == -52 || cmd == -54 || cmd == 126 {
            if cmd == 126 {
                let raw_cmd = read_exact_byte(stream)?;
                cmd = cipher.lock().unwrap().read_key(raw_cmd);
            }
            let mut b4 = [0u8; 4];
            stream.read_exact(&mut b4)?;
            let mut c = cipher.lock().unwrap();
            let d3 = (c.read_key(b4[3] as i8) as i32) & 0xFF;
            let d2 = (c.read_key(b4[2] as i8) as i32) & 0xFF;
            let d1 = (c.read_key(b4[1] as i8) as i32) & 0xFF;
            let d0 = (c.read_key(b4[0] as i8) as i32) & 0xFF;
            (d3 | (d2 << 8) | (d1 << 16) | (d0 << 24)) as usize
        } else {
            let b1 = read_exact_byte(stream)?;
            let b2 = read_exact_byte(stream)?;
            let mut c = cipher.lock().unwrap();
            let hi = (c.read_key(b1) as i32) & 0xFF;
            let lo = (c.read_key(b2) as i32) & 0xFF;
            ((hi << 8) | lo) as usize
        }
    } else {
        let mut b2 = [0u8; 2];
        stream.read_exact(&mut b2)?;
        u16::from_be_bytes(b2) as usize
    };

    let mut data = vec![0u8; len];
    stream.read_exact(&mut data)?;
    if key_ready {
        let mut c = cipher.lock().unwrap();
        for b in &mut data {
            *b = c.read_key(*b as i8) as u8;
        }
    }
    Ok(GoiTin::new_in(cmd, data))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connection_failures_distinguish_socks_proxy_and_game_destination() {
        use std::net::TcpListener;
        use LoiKetNoi::*;

        for problem in [ProxyUnavailable, ProxyAuthentication, ProxyDestination] {
            let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
            let endpoint = listener.local_addr().unwrap().to_string();
            let peer = thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                stream.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
                let mut greeting = [0; 3];
                stream.read_exact(&mut greeting).unwrap();
                assert_eq!(greeting, [5, 1, 0]);
                match problem {
                    ProxyUnavailable => {}
                    ProxyAuthentication => stream.write_all(&[5, 255]).unwrap(),
                    ProxyDestination => {
                        stream.write_all(&[5, 0]).unwrap();
                        let mut request = [0; 10];
                        stream.read_exact(&mut request).unwrap();
                        stream.write_all(&[5, 4, 0, 1]).unwrap();
                    }
                    _ => unreachable!(),
                }
            });
            let mut session = PhienMang::new();
            session.set_proxy(Some(MayChuProxy::parse(&endpoint).unwrap()));
            session.connect("127.0.0.1", 19129);
            let event = session.event_rx.recv_timeout(Duration::from_secs(4)).unwrap();
            assert!(matches!(event, SuKienMang::ConnectionFail(actual, ref detail)
                if actual == problem && !detail.is_empty()), "{event:?}");
            peer.join().unwrap();
        }
    }

    #[test]
    fn test_message_roundtrip_big_endian() {
        let mut m = GoiTin::new_out(1);
        m.write_utf("hiepsi");
        m.write_byte(-40);
        m.write_short(19129);
        m.write_int(-1);
        m.write_boolean(true);

        let mut r = m.reader();
        assert_eq!(r.read_utf().as_deref(), Some("hiepsi"));
        assert_eq!(r.read_byte(), Some(-40));
        assert_eq!(r.read_short(), Some(19129));
        assert_eq!(r.read_int(), Some(-1));
        assert_eq!(r.read_boolean(), Some(true));
    }

    #[test]
    fn test_xor_key_cipher_roundtrip() {
        let mut raw_key = vec![0x12u8, 0x34, 0x56, 0x78];
        for i in 0..raw_key.len() - 1 {
            raw_key[i + 1] ^= raw_key[i];
        }
        let mut sender = MaHoaGoiTin::new();
        sender.key = raw_key.clone();
        sender.get_key_complete = true;

        let mut receiver = MaHoaGoiTin::new();
        receiver.key = raw_key;
        receiver.get_key_complete = true;

        let plain: Vec<i8> = vec![1, 0, 12, -51, 127, -128];
        let enc: Vec<i8> = plain.iter().map(|&b| sender.write_key(b)).collect();
        let dec: Vec<i8> = enc.iter().map(|&b| receiver.read_key(b)).collect();
        assert_eq!(dec, plain);
    }

    #[test]
    fn test_empty_payload_encrypts_length_header_when_key_ready() {
        let mut sender = MaHoaGoiTin::new();
        sender.key = vec![0x5Au8, 0xA5];
        sender.get_key_complete = true;

        // Pre-handshake -40 would be raw, but post-handshake cmd 61 (empty payload) MUST encrypt all 3 bytes.
        let wire = encode_packet_bytes(&mut sender, GoiTin::new_out(61));
        assert_eq!(wire.len(), 3);
        assert_eq!(wire[0], (61u8 ^ 0x5A));
        assert_eq!(wire[1], (0u8 ^ 0xA5));
        assert_eq!(wire[2], (0u8 ^ 0x5A));

        // Verify next packet stays synchronized on cur_w == 1.
        let wire2 = encode_packet_bytes(&mut sender, GoiTin::new_out(12));
        assert_eq!(wire2[0], (12u8 ^ 0xA5));
        assert_eq!(wire2[1], (0u8 ^ 0x5A));
        assert_eq!(wire2[2], (0u8 ^ 0xA5));
    }
}
