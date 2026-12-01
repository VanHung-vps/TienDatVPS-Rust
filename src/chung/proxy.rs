use std::io::{self, ErrorKind, Read, Write};
use std::net::{IpAddr, TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct MayChuProxy {
    host: String,
    port: u16,
    credentials: Option<(String, String)>,
}

#[derive(Debug)]
pub enum LoiKetNoiProxy {
    Handshake(io::Error),
    Destination(io::Error),
}

impl MayChuProxy {
    pub fn parse(input: &str) -> Result<Self, &'static str> {
        let input = input.trim();
        let (host, rest) = match input.strip_prefix('[') {
            Some(ip) => ip.split_once("]:"),
            None => input.split_once(':'),
        }
        .ok_or("Dùng dạng host:cổng hoặc host:cổng:user:mật_khẩu.")?;
        if host.is_empty()
            || host.len() > 253
            || host.contains(|c: char| c.is_whitespace() || c.is_control())
            || host.contains(['/', '[', ']', '@'])
        {
            return Err("Địa chỉ SOCKS5 không hợp lệ.");
        }
        let mut fields = rest.splitn(3, ':');
        let port = fields
            .next()
            .and_then(|value| value.parse::<u16>().ok())
            .filter(|port| *port != 0)
            .ok_or("Cổng SOCKS5 phải từ 1 đến 65535.")?;
        let credentials = match (fields.next(), fields.next()) {
            (None, None) => None,
            (Some(user), Some(pass))
                if !user.is_empty()
                    && !pass.is_empty()
                    && user.len() <= 255
                    && pass.len() <= 255
                    && !user.contains(['\n', '\r'])
                    && !pass.contains(['\n', '\r']) =>
            {
                Some((user.to_owned(), pass.to_owned()))
            }
            _ => return Err("Điền cả tên và mật khẩu SOCKS5, tối đa 255 byte mỗi ô."),
        };
        Ok(Self {
            host: host.to_ascii_lowercase(),
            port,
            credentials,
        })
    }

    pub fn endpoint(&self) -> String {
        if self.host.contains(':') {
            format!("[{}]:{}", self.host, self.port)
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }

    pub fn input_line(&self) -> String {
        let endpoint = self.endpoint();
        match &self.credentials {
            Some((user, pass)) => format!("{endpoint}:{user}:{pass}"),
            None => endpoint,
        }
    }

    fn handshake(&self, timeout: Duration) -> io::Result<TcpStream> {
        let mut stream = connect_direct(&self.host, self.port, timeout)?;
        stream.set_read_timeout(Some(timeout))?;
        stream.set_write_timeout(Some(timeout))?;
        let method = if self.credentials.is_some() { 2 } else { 0 };
        stream.write_all(&[5, 1, method])?;
        let mut reply = [0; 2];
        stream.read_exact(&mut reply)?;
        if reply != [5, method] {
            return Err(io::Error::new(
                ErrorKind::PermissionDenied,
                "SOCKS5 từ chối phương thức xác thực",
            ));
        }
        if let Some((user, pass)) = &self.credentials {
            let user_len = u8::try_from(user.len()).map_err(io::Error::other)?;
            let pass_len = u8::try_from(pass.len()).map_err(io::Error::other)?;
            let mut auth = vec![1, user_len];
            auth.extend_from_slice(user.as_bytes());
            auth.push(pass_len);
            auth.extend_from_slice(pass.as_bytes());
            stream.write_all(&auth)?;
            stream.read_exact(&mut reply)?;
            if reply != [1, 0] {
                return Err(io::Error::new(
                    ErrorKind::PermissionDenied,
                    "Sai xác thực SOCKS5",
                ));
            }
        }
        Ok(stream)
    }

    pub fn check(&self, timeout: Duration) -> io::Result<()> {
        self.handshake(timeout).map(drop)
    }

    pub fn connect(&self, host: &str, port: u16, timeout: Duration) -> Result<TcpStream, LoiKetNoiProxy> {
        let stream = self.handshake(timeout).map_err(LoiKetNoiProxy::Handshake)?;
        connect_destination(stream, host, port).map_err(LoiKetNoiProxy::Destination)
    }
}

fn connect_destination(mut stream: TcpStream, host: &str, port: u16) -> io::Result<TcpStream> {
    let mut request = vec![5, 1, 0];
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => {
            request.push(1);
            request.extend_from_slice(&ip.octets());
        }
        Ok(IpAddr::V6(ip)) => {
            request.push(4);
            request.extend_from_slice(&ip.octets());
        }
        Err(_) => {
            let length = u8::try_from(host.len()).map_err(io::Error::other)?;
            request.extend_from_slice(&[3, length]);
            request.extend_from_slice(host.as_bytes());
        }
    }
    request.extend_from_slice(&port.to_be_bytes());
    stream.write_all(&request)?;
    let mut reply = [0; 4];
    stream.read_exact(&mut reply)?;
    if reply[0] != 5 || reply[1] != 0 || reply[2] != 0 {
        return Err(io::Error::other(format!(
            "SOCKS5: kết nối máy chủ bị từ chối ({})",
            reply[1]
        )));
    }
    let mut bound = [0; 257];
    let length = match reply[3] {
        1 => 4,
        4 => 16,
        3 => {
            stream.read_exact(&mut bound[..1])?;
            usize::from(bound[0])
        }
        _ => {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                "Phản hồi SOCKS5 sai định dạng",
            ))
        }
    };
    stream.read_exact(&mut bound[..length + 2])?;
    stream.set_read_timeout(None)?;
    stream.set_write_timeout(None)?;
    Ok(stream)
}

pub fn connect_direct(host: &str, port: u16, timeout: Duration) -> io::Result<TcpStream> {
    let addresses = (host, port).to_socket_addrs()?;
    let until = Instant::now() + timeout;
    let mut last_error = io::Error::new(
        ErrorKind::AddrNotAvailable,
        "Không tìm thấy địa chỉ máy chủ",
    );
    for address in addresses {
        let remaining = until.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(io::Error::new(ErrorKind::TimedOut, "Hết thời gian kết nối"));
        }
        match TcpStream::connect_timeout(&address, remaining) {
            Ok(stream) => return Ok(stream),
            Err(error) => last_error = error,
        }
    }
    Err(last_error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn socks5_auth_connect_and_server_dns_work_over_loopback() {
        let fake = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = fake.local_addr().unwrap().port();
        let task = std::thread::spawn(move || {
            let (mut client, _) = fake.accept().unwrap();
            let mut greeting = [0; 3];
            client.read_exact(&mut greeting).unwrap();
            assert_eq!(greeting, [5, 1, 2]);
            client.write_all(&[5, 2]).unwrap();
            let mut auth = [0; 8];
            client.read_exact(&mut auth).unwrap();
            assert_eq!(&auth, b"\x01\x01u\x04p:42");
            client.write_all(&[1, 0]).unwrap();
            let mut request = [0; 18];
            client.read_exact(&mut request).unwrap();
            assert_eq!(&request[..5], &[5, 1, 0, 3, 11]);
            assert_eq!(&request[5..16], b"example.org");
            assert_eq!(&request[16..], &19129u16.to_be_bytes());
            client.write_all(&[5, 0, 0, 1, 127, 0, 0, 1, 0, 1]).unwrap();
        });
        let proxy = MayChuProxy::parse(&format!("127.0.0.1:{port}:u:p:42")).unwrap();
        proxy
            .connect("example.org", 19129, Duration::from_secs(3))
            .unwrap();
        task.join().unwrap();
    }
}
