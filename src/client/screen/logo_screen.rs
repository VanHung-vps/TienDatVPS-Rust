use std::io::Cursor;

use knight_client::server_catalog::{BACH_HO_HOST, BACH_HO_NAME, GAME_PORT};

use crate::clib::m_graphics::DoHoa;
use crate::clib::m_system::{connect_http, HeThong, MayChuGame};
use crate::clib::rms::{load_rms, save_rms};
use crate::model::text_vn::ChuGiaoDien;

pub struct ManLogo {
    pub dem: i32,
    pub str_list_server: String,
    pub server_list_source: String,
    pub saved_server_host: Option<String>,
}

impl ManLogo {
    pub fn new(
        sys: &mut HeThong,
        link_ip: &str,
        index_server: &mut i32,
        port_server: &mut Vec<i32>,
        lang_server: &mut Vec<i32>,
        is_vn: &mut bool,
        text: &mut ChuGiaoDien,
        discover_servers: bool,
    ) -> Self {
        let mut s = Self {
            dem: 0,
            str_list_server: String::new(),
            server_list_source: "DEFAULT".to_string(),
            saved_server_host: None,
        };
        let list_bytes = load_rms("listServer");
        let idx_bytes = load_rms("isIndexServer");
        if let Some(host_bytes) = load_rms("selectedServerHost") {
            if let Ok(h) = String::from_utf8(host_bytes) {
                s.saved_server_host = Some(h);
            }
        }
        let select_default = idx_bytes.is_none() && s.saved_server_host.is_none();

        if let Some(ref raw) = list_bytes {
            if let Some(utf) = read_java_utf(raw) {
                if s.apply_server_list(
                    &utf,
                    select_default,
                    sys,
                    index_server,
                    port_server,
                    lang_server,
                    is_vn,
                    text,
                ) {
                    s.server_list_source = "RMS".to_string();
                }
            }
        }
        if let Some(http_list) = discover_servers
            .then(|| connect_http(link_ip, 900))
            .flatten()
        {
            s.str_list_server = http_list.clone();
            if s.apply_server_list(
                &http_list,
                select_default,
                sys,
                index_server,
                port_server,
                lang_server,
                is_vn,
                text,
            ) {
                s.server_list_source = "HTTP".to_string();
            }
        }
        if s.server_list_source == "DEFAULT" {
            if let Some(index) = s.saved_server_host.as_deref().and_then(|host| {
                sys.list_server
                    .iter()
                    .position(|entry| entry.host.eq_ignore_ascii_case(host))
            }) {
                *index_server = index as i32;
            }
            if sys.list_server.get(*index_server as usize).is_none() {
                *index_server = 0;
            }
            *is_vn = lang_server[*index_server as usize] == 0;
            *text = if *is_vn {
                ChuGiaoDien::vietnamese()
            } else {
                ChuGiaoDien::english()
            };
        }
        s
    }

    #[allow(clippy::too_many_arguments)]
    pub fn apply_server_list(
        &mut self,
        raw: &str,
        select_first: bool,
        sys: &mut HeThong,
        index_server: &mut i32,
        port_server: &mut Vec<i32>,
        lang_server: &mut Vec<i32>,
        is_vn: &mut bool,
        text: &mut ChuGiaoDien,
    ) -> bool {
        let Some((servers, ports, langs)) = parse_server_list(raw) else {
            return false;
        };
        let mut target_host = self.saved_server_host.clone();
        if !select_first && target_host.is_none() {
            if let Some(entry) = sys.list_server.get(*index_server as usize) {
                target_host = Some(entry.host.clone());
            }
        }

        let mut found_idx = -1isize;
        if let Some(ref th) = target_host {
            for (i, sv) in servers.iter().enumerate() {
                if sv.host.eq_ignore_ascii_case(th) {
                    found_idx = i as isize;
                    break;
                }
            }
        }
        if found_idx < 0 {
            found_idx = 0;
        }
        *index_server = found_idx as i32;
        *is_vn = langs[*index_server as usize] == 0;
        *text = if *is_vn {
            ChuGiaoDien::vietnamese()
        } else {
            ChuGiaoDien::english()
        };
        sys.list_server = servers;
        *port_server = ports;
        *lang_server = langs;

        Self::save_list_server(raw);
        true
    }

    pub fn save_selected_server(&mut self, sys: &HeThong, index_server: i32) {
        if let Some(entry) = sys.list_server.get(index_server as usize) {
            self.saved_server_host = Some(entry.host.clone());
            save_rms("selectedServerHost", entry.host.as_bytes());
        }
    }

    pub fn save_list_server(raw: &str) {
        let bytes = raw.as_bytes();
        let mut out = Vec::with_capacity(2 + bytes.len());
        out.extend_from_slice(&(bytes.len() as u16).to_be_bytes());
        out.extend_from_slice(bytes);
        save_rms("listServer", &out);
    }

    pub fn paint(&self, g: &mut DoHoa, w: i32, h: i32) {
        g.set_color(0);
        g.fill_rect(0, 0, w, h, false);
    }

    /// Returns `true` when logo delay finishes and client should show `LoginScreen`.
    pub fn update(&mut self) -> bool {
        self.dem += 1;
        if self.dem > 60 {
            self.dem = 0;
            return true;
        }
        false
    }
}

fn parse_server_list(raw: &str) -> Option<(Vec<MayChuGame>, Vec<i32>, Vec<i32>)> {
    let mut servers = Vec::new();
    let mut ports = Vec::new();
    let mut langs = Vec::new();
    for part in raw.trim().split(',') {
        let fields: Vec<_> = part.trim().split(':').collect();
        if fields.len() < 4 {
            continue;
        }
        let port = fields[2].trim().parse().ok()?;
        let lang = fields[3].trim().parse().ok()?;
        let host = fields[1].trim();
        let name = if host.eq_ignore_ascii_case(BACH_HO_HOST) {
            BACH_HO_NAME
        } else {
            fields[0].trim()
        };
        servers.push(MayChuGame {
            name: name.into(),
            host: host.into(),
        });
        ports.push(port);
        langs.push(lang);
    }
    if servers.is_empty() {
        return None;
    }
    if !servers
        .iter()
        .any(|entry| entry.host.eq_ignore_ascii_case(BACH_HO_HOST))
    {
        servers.push(MayChuGame {
            name: BACH_HO_NAME.into(),
            host: BACH_HO_HOST.into(),
        });
        ports.push(GAME_PORT);
        langs.push(0);
    }
    Some((servers, ports, langs))
}

pub fn read_java_utf(raw: &[u8]) -> Option<String> {
    use std::io::Read;
    let mut cur = Cursor::new(raw);
    let mut lb = [0u8; 2];
    cur.read_exact(&mut lb).ok()?;
    let len = u16::from_be_bytes(lb) as usize;
    let mut buf = vec![0u8; len];
    cur.read_exact(&mut buf).ok()?;
    Some(String::from_utf8_lossy(&buf).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bach_ho_is_available_with_or_without_the_downloaded_entry() {
        let legacy =
            "Chiến Thần:hs1.teamobi.com:19129:0,Global Server:hsglobal.teamobi.com:19129:1";
        let (mut list, ports, langs) = parse_server_list(legacy).unwrap();
        let mut sys = HeThong::new();
        for request in ["BH", "Bạch Hổ", "Bạch Hổ New", BACH_HO_HOST] {
            assert_eq!(sys.find_server(request), Some(8));
        }
        assert_eq!(sys.list_server_vn.last().unwrap().host, BACH_HO_HOST);
        assert_eq!(list[2].name, BACH_HO_NAME);
        assert_eq!((ports[2], langs[2]), (GAME_PORT, 0));
        sys.list_server = std::mem::take(&mut list);
        assert_eq!(sys.find_server("BH"), Some(2));

        let refreshed = format!("Bạch Hổ New:HS8.TEAMOBI.COM:19130:0,{legacy}");
        let (list, ports, langs) = parse_server_list(&refreshed).unwrap();
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].name, BACH_HO_NAME);
        assert_eq!((ports[0], langs[0]), (19130, 0));
        sys.list_server = list;
        assert_eq!(sys.find_server("BH"), Some(0));
        assert_eq!(sys.find_server("Global Server"), Some(2));
    }
}
