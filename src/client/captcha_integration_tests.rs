use super::*;
use crate::clib::m_font::ALIGN_LEFT;
use std::sync::mpsc::Receiver;

fn active_ghost() -> (KhungGame, Receiver<GoiTin>) {
    let mut c = KhungGame::with_server_discovery(300, 300, false);
    c.load_demo_map();
    let (session, sent) = PhienMang::recording();
    c.session = session;
    c.game.add_or_update_object(DoiTuongGame::new_monster(
        309,
        1,
        3,
        "Ma".into(),
        100,
        100,
        10,
        1,
    ));
    let mut info = GoiTin::new_out(7);
    info.write_short(309);
    info.write_byte(1);
    info.write_short(100);
    info.write_short(100);
    info.write_int(10);
    info.write_int(10);
    info.write_byte(0);
    info.write_int(-3);
    info.write_utf("");
    info.write_short(-1);
    c.handle_server_message(info);
    assert!(c.captcha_active());
    (c, sent)
}

fn code_png(c: &KhungGame) -> Vec<u8> {
    let mut g = DoHoa::new(90, 24);
    let mut x = 5;
    for ch in "13579".chars() {
        c.fonts
            .tahoma_7b_yellow
            .draw_string(&mut g, &ch.to_string(), x, 4, ALIGN_LEFT, false);
        x += c.fonts.tahoma_7b_yellow.get_width(&ch.to_string()) + 3;
    }
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, 90, 24);
        encoder.set_color(png::ColorType::Rgba);
        let pixels: Vec<_> = g
            .buffer
            .iter()
            .flat_map(|p| {
                [
                    ((p >> 16) & 255) as u8,
                    ((p >> 8) & 255) as u8,
                    (p & 255) as u8,
                    255,
                ]
            })
            .collect();
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&pixels)
            .unwrap();
    }
    bytes
}

fn receive(c: &mut KhungGame, png: &[u8]) {
    let mut image = GoiTin::new_out(-51);
    image.write_short(9999);
    image.data.extend_from_slice(png);
    c.handle_server_message(image);
}

fn next_key(c: &mut KhungGame, sent: &Receiver<GoiTin>, now: Instant) -> GoiTin {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        c.update_ghost_captcha(now);
        if let Ok(message) = sent.try_recv() {
            return message;
        }
        assert!(
            Instant::now() < deadline,
            "Background recognition never produced a key"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn captcha_enabled_flow_requests_the_image_and_sends_java_numeric_hotkeys_once() {
    let (mut c, sent) = active_ghost();
    let now = Instant::now();
    c.update_ghost_captcha(now);
    assert!(sent.try_recv().is_err());
    c.auto_diet_ma_enabled = true;
    c.update_ghost_captcha(now);
    let request = sent.try_recv().unwrap();
    assert_eq!(
        (request.command, request.data),
        (-51, 9999_i16.to_be_bytes().to_vec())
    );
    let png = code_png(&c);
    receive(&mut c, &png);
    for (i, key) in [1_u8, 3, 5, 7, 9].into_iter().enumerate() {
        let time = now + Duration::from_millis(i as u64 * 180);
        let message = next_key(&mut c, &sent, time);
        assert_eq!((message.command, message.data), (-28, vec![key]));
        c.update_ghost_captcha(time + Duration::from_millis(179));
        assert!(sent.try_recv().is_err());
    }
    c.update_ghost_captcha(now + Duration::from_secs(60));
    assert!(sent.try_recv().is_err());
    assert!(
        c.captcha_active(),
        "Only the server can finish this challenge"
    );
    assert!(load_rms("image9999").is_none());
}

#[test]
fn captcha_disable_and_ghost_removal_cancel_remaining_keys_and_late_images() {
    let (mut c, sent) = active_ghost();
    let now = Instant::now();
    c.auto_diet_ma_enabled = true;
    c.update_ghost_captcha(now);
    assert_eq!(sent.try_recv().unwrap().command, -51);
    let png = code_png(&c);
    receive(&mut c, &png);
    assert_eq!(next_key(&mut c, &sent, now).data, vec![1]);
    c.auto_diet_ma_enabled = false;
    c.update_ghost_captcha(now + Duration::from_secs(1));
    assert!(sent.try_recv().is_err());
    receive(&mut c, &png);
    c.update_ghost_captcha(now + Duration::from_secs(2));
    assert!(sent.try_recv().is_err());
    c.auto_diet_ma_enabled = true;
    c.update_ghost_captcha(now + Duration::from_secs(3));
    assert_eq!(sent.try_recv().unwrap().command, -51);
    let mut remove = GoiTin::new_out(90);
    remove.write_byte(CAT_MONSTER);
    remove.write_short(309);
    c.handle_server_message(remove);
    c.update_ghost_captcha(now + Duration::from_secs(4));
    receive(&mut c, &png);
    c.update_ghost_captcha(now + Duration::from_secs(5));
    assert!(!c.captcha_active());
    assert!(sent.try_recv().is_err());
    c.show_login();
    receive(&mut c, &png);
    c.update_ghost_captcha(now + Duration::from_secs(6));
    assert!(sent.try_recv().is_err());
}

#[test]
fn ghost_protocol_accepts_only_java_hotkey_values() {
    for key in [0, 2, 4, 6, 8, b'1', 255] {
        assert!(GoiLenhGame::build_ghost_key(key).is_none());
    }
    for key in [1, 3, 5, 7, 9] {
        let packet = GoiLenhGame::build_ghost_key(key).unwrap();
        assert_eq!((packet.command, packet.data), (-28, vec![key]));
    }
}

/// Manual acceptance batch; all requests are captured by SessionME::recording().
#[test]
#[ignore = "manual 100-code offline acceptance batch"]
fn captcha_hundred_unique_codes_read_and_send_in_java_order() {
    use crate::clib::m_font::{PhongChu, VIETNAMESE_CHARS};
    use crate::ui::captcha::MaDietMa403;
    use std::collections::BTreeSet;

    let output = std::env::var_os("KNIGHT_CAPTCHA_100_DIR").map(std::path::PathBuf::from);
    if let Some(directory) = &output {
        std::fs::create_dir_all(directory.join("images")).unwrap();
    }
    let mut codes = Vec::new();
    let mut seen = BTreeSet::new();
    for code in [
        "11111", "33333", "55555", "77777", "99999", "13579", "97531",
    ] {
        seen.insert(code.to_owned());
        codes.push(code.to_owned());
    }
    for i in 0..3125 {
        let mut value = (i * 1669 + 1273) % 3125;
        let mut code = [b'1'; 5];
        for digit in code.iter_mut().rev() {
            *digit = b"13579"[value % 5];
            value /= 5;
        }
        let code = String::from_utf8(code.to_vec()).unwrap();
        if seen.insert(code.clone()) {
            codes.push(code);
        }
        if codes.len() == 100 {
            break;
        }
    }
    assert_eq!(seen.len(), 100);
    let styles = [
        ("tahoma_7b", "yellow", 0x102028),
        ("tahoma_7b", "white", 0x102028),
        ("tahoma_7", "yellow", 0x102028),
        ("tahoma_7", "white", 0x102028),
        ("tahoma_7b", "black", 0xD6D6D6),
    ];
    let mut rows = Vec::new();
    let mut correct = 0;
    let mut wrong = 0;
    let mut unreadable = 0;
    let mut protocol_ok = 0;
    let mut packets = 0;
    for (index, expected) in codes.iter().enumerate() {
        let (family, color, background) = styles[index % styles.len()];
        let font = PhongChu::load(
            VIETNAMESE_CHARS,
            &format!("/mfont/{family}_{color}.png"),
            &format!("/mfont/{family}"),
            0,
        );
        assert!(
            font.img_font.is_some(),
            "Fixture font {family}_{color} is missing"
        );
        let mut g = DoHoa::new(96, 28);
        g.set_color(background);
        g.fill_rect(0, 0, 96, 28, false);
        let mut x = 4 + (index % 5) as i32;
        let y = 3 + (index % 4) as i32;
        let gap = 2 + (index % 3) as i32;
        for digit in expected.chars() {
            let text = digit.to_string();
            font.draw_string(&mut g, &text, x, y, ALIGN_LEFT, false);
            x += font.get_width(&text) + gap;
        }
        let mut png = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut png, 96, 28);
            encoder.set_color(png::ColorType::Rgba);
            let pixels: Vec<_> = g
                .buffer
                .iter()
                .flat_map(|p| {
                    [
                        ((p >> 16) & 255) as u8,
                        ((p >> 8) & 255) as u8,
                        (p & 255) as u8,
                        255,
                    ]
                })
                .collect();
            encoder
                .write_header()
                .unwrap()
                .write_image_data(&pixels)
                .unwrap();
        }
        let filename = format!("{:03}-{expected}-{family}-{color}.png", index + 1);
        if let Some(directory) = &output {
            std::fs::write(directory.join("images").join(&filename), &png).unwrap();
        }
        let started = Instant::now();
        let recognized = MaDietMa403::read_png(&png);
        let recognition_micros = started.elapsed().as_micros() as u64;
        match recognized.as_deref() {
            Some(value) if value == expected => correct += 1,
            Some(_) => wrong += 1,
            None => unreadable += 1,
        }
        let mut actual_keys = Vec::new();
        let mut request_ok = false;
        let mut repeats = false;
        if recognized.is_some() {
            let (mut c, sent) = active_ghost();
            c.auto_diet_ma_enabled = true;
            let now = Instant::now();
            c.update_ghost_captcha(now);
            let request = sent.try_recv().unwrap();
            request_ok = request.command == -51 && request.data == 9999_i16.to_be_bytes();
            receive(&mut c, &png);
            for slot in 0..5 {
                let time = now + Duration::from_millis(slot * 180);
                let packet = next_key(&mut c, &sent, time);
                if packet.command == -28 && packet.data.len() == 1 {
                    actual_keys.push(packet.data[0]);
                    packets += 1;
                }
                c.update_ghost_captcha(time + Duration::from_millis(179));
                repeats |= sent.try_recv().is_ok();
            }
            c.update_ghost_captcha(now + Duration::from_secs(60));
            repeats |= sent.try_recv().is_ok();
        }
        let expected_keys: Vec<_> = expected.bytes().map(|digit| digit - b'0').collect();
        let passed = request_ok && actual_keys == expected_keys && !repeats;
        if passed {
            protocol_ok += 1;
        }
        println!(
            "{:03} expected={expected} read={} sent={actual_keys:?} passed={passed}",
            index + 1,
            recognized.as_deref().unwrap_or("NONE")
        );
        rows.push(serde_json::json!({
            "case": index + 1, "expected": expected, "recognized": recognized,
            "font": family, "color": color, "gap": gap,
            "image": format!("images/{filename}"), "recognitionMicros": recognition_micros,
            "keys": actual_keys, "requestOk": request_ok, "repeatedKeys": repeats,
            "protocolPassed": passed,
        }));
    }
    let summary = serde_json::json!({
        "total": 100, "uniqueCodes": seen.len(), "correct": correct, "wrong": wrong,
        "unreadable": unreadable, "protocolPassed": protocol_ok, "keyPackets": packets,
        "syntheticJavaFontImages": true, "fontStyles": 5,
        "recordingSessionOnly": true, "simulatedKeyClock": true, "liveServerTested": false,
    });
    println!("SUMMARY {summary}");
    if let Some(directory) = &output {
        std::fs::write(
            directory.join("results.json"),
            serde_json::to_vec_pretty(&serde_json::json!({"summary": summary, "cases": rows}))
                .unwrap(),
        )
        .unwrap();
        let mut csv = String::from("case,expected,recognized,font,color,keys,protocol_passed\n");
        for row in &rows {
            let keys = row["keys"]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.to_string())
                .collect::<Vec<_>>()
                .join(" ");
            csv.push_str(&format!(
                "{},{},{},{},{},{},{}\n",
                row["case"],
                row["expected"].as_str().unwrap(),
                row["recognized"].as_str().unwrap_or("NONE"),
                row["font"].as_str().unwrap(),
                row["color"].as_str().unwrap(),
                keys,
                row["protocolPassed"]
            ));
        }
        std::fs::write(directory.join("results.csv"), csv).unwrap();
    }
    assert_eq!(
        (correct, wrong, unreadable, protocol_ok, packets),
        (100, 0, 0, 100, 500)
    );
}
