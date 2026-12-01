use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use knight_client::server_catalog::{is_bach_ho, BACH_HO_HOST, BACH_HO_NAME};

#[derive(Clone, Debug)]
pub struct MayChuGame {
    pub name: String,
    pub host: String,
}

pub struct HeThong {
    pub android: bool,
    pub is_j2me: bool,
    pub is_ip_truc_tiep: bool,
    pub is_iphone: bool,
    pub is_ip_gdx: bool,
    pub is_indo_sv: bool,
    pub is_usa_server: bool,
    pub id_region: i32,
    pub link_region: String,
    pub list_server: Vec<MayChuGame>,
    pub list_server_vn: Vec<MayChuGame>,
    pub list_server_indo: Vec<MayChuGame>,
    pub list_server_usa: Vec<MayChuGame>,
}

impl HeThong {
    pub fn new() -> Self {
        let vn = vec![
            ("Chiến Thần", "hs1.teamobi.com"),
            ("Rồng Lửa", "hs2.teamobi.com"),
            ("Global Server", "hsglobal.teamobi.com"),
            ("Phượng Hoàng", "hs3.teamobi.com"),
            ("Nhân Mã", "hs5.teamobi.com"),
            ("Kì Lân", "hs6.teamobi.com"),
            ("Thiên Hà (New)", "hs7.teamobi.com"),
            ("Thách Đấu", "hs4.teamobi.com"),
            (BACH_HO_NAME, BACH_HO_HOST),
        ]
        .into_iter()
        .map(|(n, h)| MayChuGame {
            name: n.to_string(),
            host: h.to_string(),
        })
        .collect::<Vec<_>>();

        let vn_alt = vec![
            ("Chiến Thần", "hs1.teamobi.com"),
            ("Rồng Lửa", "hs2.teamobi.com"),
            ("Global Server", "hsglobal.teamobi.com"),
            ("Phượng Hoàng", "hs3.teamobi.com"),
            ("Nhân Mã", "hs5.teamobi.com"),
            ("Kì Lân (New)", "hs6.teamobi.com"),
            ("Thách Đấu", "hs4.teamobi.com"),
            (BACH_HO_NAME, BACH_HO_HOST),
        ]
        .into_iter()
        .map(|(n, h)| MayChuGame {
            name: n.to_string(),
            host: h.to_string(),
        })
        .collect();

        let indo = vec![
            ("Indo Naga", "hsindo.teamobi.com"),
            ("Indo Garuda(new)", "hsindo.teamobi.com"),
            ("Knight Age (ENG)", "hsglobal.teamobi.com"),
        ]
        .into_iter()
        .map(|(n, h)| MayChuGame {
            name: n.to_string(),
            host: h.to_string(),
        })
        .collect();

        let usa = vec![
            ("Fire Dragon (ENG)", "46.137.254.172"),
            ("Sky Dragon (SPN)", "54.254.156.202"),
            ("Knight Age (ENG)", "hsglobal.teamobi.com"),
        ]
        .into_iter()
        .map(|(n, h)| MayChuGame {
            name: n.to_string(),
            host: h.to_string(),
        })
        .collect();

        Self {
            android: false,
            is_j2me: true,
            is_ip_truc_tiep: false,
            is_iphone: false,
            is_ip_gdx: false,
            is_indo_sv: false,
            is_usa_server: false,
            id_region: 0,
            link_region: "http://dl.teamobi.com/geo/kn.php?ip=".to_string(),
            list_server: vn,
            list_server_vn: vn_alt,
            list_server_indo: indo,
            list_server_usa: usa,
        }
    }

    pub(crate) fn find_server(&self, requested: &str) -> Option<usize> {
        let requested = requested.trim();
        if is_bach_ho(requested) {
            return self
                .list_server
                .iter()
                .position(|entry| entry.host.eq_ignore_ascii_case(BACH_HO_HOST));
        }
        let base_name = |name: &str| {
            name.trim()
                .split(" (")
                .next()
                .unwrap_or_default()
                .to_lowercase()
        };
        let wanted = base_name(requested);
        self.list_server.iter().position(|entry| {
            entry.host.eq_ignore_ascii_case(requested) || base_name(&entry.name) == wanted
        })
    }
}

pub fn current_time_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Minimal HTTP/1.1 GET matching `TemMidlet.connectHTTP(String)` for `http://` endpoints.
pub fn connect_http(url: &str, timeout_ms: u64) -> Option<String> {
    let rest = url.strip_prefix("http://")?;
    let (host_port, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    let (host, port) = match host_port.find(':') {
        Some(idx) => (&host_port[..idx], host_port[idx + 1..].parse::<u16>().ok()?),
        None => (host_port, 80),
    };
    let mut addrs = format!("{host}:{port}").to_socket_addrs().ok()?;
    let addr = addrs.next()?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(timeout_ms)).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(timeout_ms)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(timeout_ms)));

    let req = format!(
        "GET {path} HTTP/1.1\r\nHost: {host_port}\r\nContent-Type: //text plain\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(req.as_bytes()).ok()?;

    let mut raw = Vec::new();
    let _ = stream.read_to_end(&mut raw);
    let text = String::from_utf8_lossy(&raw);
    let (head, body) = text.split_once("\r\n\r\n")?;
    let status_line = head.lines().next()?;
    if !status_line.contains(" 200 ") {
        return None;
    }
    let clean = body.strip_prefix('\u{FEFF}').unwrap_or(body);
    Some(clean.to_string())
}
