use crate::net::phase4_service::GoiLenhPhu;
use crate::net::phase3_service::GoiLenhGame;
use crate::screen::game_screen::LoaiMenuGame;
use crate::clib::m_system::current_time_millis;
use crate::clib::rms::save_rms;
use crate::clib::session_me::GoiTin;
use crate::effect::HieuUngSo;
use crate::game_canvas::{YeuCauKhu, KhungGame};
use crate::game_objects::main_object::{CAT_MONSTER, CAT_PLAYER};
use crate::game_objects::pet_mount::HieuUngThoiTiet;
use crate::model::item::{DoRot, LoaiCuaHang};
use crate::model::social::{LoaiSuKien, BangHoi};
use crate::net::phase4_decoder::{
    decode_buy_sell, decode_clan, decode_friend, decode_hop_rac, decode_kham_ngoc,
    decode_list_server, decode_name_server, decode_other_player_info, decode_party,
    decode_own_store_items, decode_rebuild_item, decode_rebuild_wing, decode_replace_plus,
    make_shop_state, LoaiHopCuongHoa,
};
use crate::screen::tab_screen::ThaoTacTab;
use crate::ui::i_command::{NoiNhanLenh, LenhGiaoDien};
use crate::ui::input_dialog::MucDichNhap;

impl KhungGame {
    /// Dispatches all Phase 4 protocol opcodes. Returns `true` if handled.
    pub fn handle_phase4_message(&mut self, msg: &GoiTin) -> bool {
        match msg.command {
            // `FRIEND`
            35 => {
                let mut r = msg.reader();
                if let Some(toast) = decode_friend(&mut r, &mut self.game.social) {
                    self.game.msg_chat.add_java_chat("Tin đến", "Bạn bè: ", &toast, false, &self.fonts);
                }
                if self.game.social.server_list_open {
                    self.game.server_list_screen.is_show = true;
                    self.game.server_list_screen.id_select = 0;
                    self.game.server_list_screen.scroll_y = 0;
                    self.game.social.server_list_open = false;
                }
                true
            }
            // `BUY_SELL` player-to-player trade
            36 => {
                let mut r = msg.reader();
                let (open_ui, notice) = decode_buy_sell(&mut r, &self.game.inven, &mut self.game.social);
                if msg.data.first().is_some_and(|sub| matches!(sub, 1..=8)) {
                    self.game.buy_sell_screen.invalidate_confirmation();
                }
                if open_ui || !self.game.social.trade.active {
                    self.game.close_trade_input();
                }
                if open_ui {
                    self.game.buy_sell_screen.open();
                }
                if self.game.social.trade.active && msg.data.first() == Some(&9) {
                    self.game.buy_sell_screen.show_chat(true, &self.game.social.trade.chat_partner, &self.fonts);
                }
                if let Some(txt) = notice {
                    self.game.buy_sell_screen.is_show = false;
                    self.start_ok_dialog(&txt);
                }
                true
            }
            // `REGISTER` ack (`ReadMessenge.Register`: boolean + UTF)
            39 => {
                let mut r = msg.reader();
                let ok = r.read_boolean().unwrap_or(false);
                let txt = r.read_utf().unwrap_or_else(|| "Đăng ký tài khoản thành công!".into());
                if ok {
                    self.login.section = 0;
                    self.login.set_screen(self.h, self.is_touch);
                }
                self.start_ok_dialog(&txt);
                true
            }
            // `writeUserAccountInfoToRMS` (`ReadMessenge.writeUserAccountInfoToRMS` = opcode 31)
            31 => {
                let mut r = msg.reader();
                let user = r.read_utf().unwrap_or_default();
                let pass = r.read_utf().unwrap_or_default();
                if !user.is_empty() {
                    self.login.user_sv = user.clone();
                    self.login.username = user.clone();
                    self.login.password = pass.clone();
                    self.login.tf_username.set_text(&user);
                    self.login.tf_password.set_text(&pass);
                    self.login.save_user_pass();
                }
                true
            }
            // `UPDATE_PET_CONTAINER`
            44 => {
                let mut r = msg.reader();
                crate::net::phase3_decoder::decode_pet_container(&mut r, &mut self.game.inven.pet_container);
                if self.game.inven.active_shop.as_ref().is_some_and(|shop| shop.kind == LoaiCuaHang::InvenAndPetKeeper)
                    && self.game.tab_screen.select_tab == 1
                {
                    self.game.tab_screen.id_select = self.game.tab_screen.id_select
                        .min(self.game.inven.pet_container.len().saturating_sub(1));
                }
                true
            }
            // `PARTY`
            48 => {
                let mut r = msg.reader();
                if let Some(txt) = decode_party(&mut r, &self.game.player.main, self.load_map.id_map.into(), self.load_map.area, &mut self.game.social) {
                    self.start_ok_dialog(&txt);
                }
                true
            }
            // `OTHER_PLAYER_INFO`
            49 => {
                let mut r = msg.reader();
                if let Some((obj, equips, pet_info, kind)) = decode_other_player_info(&mut r) {
                    let inventory = &mut self.game.inven;
                    for attribute in equips.values().flat_map(|item| &item.minfo) {
                        let is_gem_slot = inventory.attr_meta.get(attribute.id).is_some_and(|meta| meta.is_percent == 4);
                        if !is_gem_slot {
                            continue;
                        }
                        if let Ok(id) = i16::try_from(attribute.value) {
                            if id >= 0 && !inventory.material_tem.contains_key(&id)
                                && !inventory.pending_material_requests.contains(&id)
                            {
                                inventory.pending_material_requests.push(id);
                            }
                        }
                    }
                    self.game.info_other.open(obj, equips, pet_info, kind, self.game.player.main.clazz);
                }
                true
            }
            // `EFF_PLUS_TIME` (overhead temporary buff timer)
            50 => {
                let mut r = msg.reader();
                if let (Some(category), Some(id), Some(effect), Some(seconds)) =
                    (r.read_byte(), r.read_short(), r.read_byte(), r.read_byte())
                {
                    self.apply_timed_buff(i32::from(id), category, crate::game_objects::main_object::BuffDangCo {
                        kind: 4, effect, expires_at: current_time_millis() + i64::from(seconds) * 1000,
                        icon: None, attributes: Vec::new(),
                    });
                }
                true
            }
            // `CHANGE_AREA`
            51 => {
                self.handle_change_area(msg);
                true
            }
            // `UPDATE_STATUS_AREA`
            54 => {
                let mut r = msg.reader();
                use crate::clib::diagnostics::record;

                let Some((until, request)) = self.area_request else {
                    record(format_args!("area list reply cmd=54 ignored: no pending request bytes={}", msg.data.len()));
                    return true;
                };
                let manual = request == YeuCauKhu::Manual;
                if std::time::Instant::now() >= until {
                    record(format_args!("area list reply cmd=54 late manual={manual}"));
                    return true;
                }
                let n = r.read_byte().unwrap_or(0).max(0) as usize;
                if n == 0 || r.available() < n * 2 {
                    record(format_args!("area list reply cmd=54 invalid count={n} bytes={} manual={manual}", msg.data.len()));
                    return true;
                }
                let mut statuses = Vec::with_capacity(n);
                for _ in 0..n {
                    let (Some(status), Some(override_status)) = (r.read_byte(), r.read_byte()) else { return true };
                    statuses.push(if override_status == 0 { status } else { override_status });
                }
                self.area_request = None;
                record(format_args!("area list reply cmd=54 count={n} manual={manual}"));
                if request == YeuCauKhu::Discarded {
                    return true;
                }
                if request == YeuCauKhu::Automatic {
                    self.farm_area_reply = Some(statuses);
                    return true;
                }
                if request == YeuCauKhu::Boss {
                    self.boss_area_reply = Some(statuses);
                    return true;
                }
                if request == YeuCauKhu::Battlefield {
                    self.battlefield_area_reply = Some(statuses);
                    return true;
                }
                let mut opts = Vec::with_capacity(n);
                self.game.areas.clear();
                for (i, status) in statuses.into_iter().enumerate() {
                    let lbl = r.read_utf().filter(|label| !label.is_empty()).unwrap_or_else(|| format!("Khu {}", i + 1));
                    self.game.areas.push((status, lbl.clone()));
                    opts.push(LenhGiaoDien::new(&lbl, 13, i as i32, NoiNhanLenh::GameScreen));
                }
                self.current_dialog = None;
                self.menu2.start_at(opts, "Khu vực", self.w, self.h, self.h_command, self.is_touch, &self.fonts, &self.text);
                record(format_args!("area list menu opened count={n}"));
                true
            }
            // `SAVE_RMS` (`ReadMessenge.Save_RMS_Server`: byte slot + short len + bytes)
            55 => {
                let mut r = msg.reader();
                let Some(slot) = r.read_byte() else { return true };
                let Some(len) = r.read_short() else { return true };
                if let Some(bytes) = r.read_bytes(len.max(0) as usize) {
                    if slot == 0 {
                        self.receive_server_hotkeys(&bytes);
                    } else if slot == 3 {
                        self.receive_server_auto_settings(&bytes);
                    } else if slot == 4 {
                        self.receive_server_auto_info_settings(&bytes);
                    } else if !bytes.is_empty() {
                        save_rms(&format!("sv_rms_{slot}"), &bytes);
                    }
                }
                true
            }
            // `LIST_SERVER`
            56 => {
                let mut r = msg.reader();
                if decode_list_server(&mut r, &mut self.game.social).is_some()
                    && self.game.social.server_list_kind == 6
                {
                    self.server_events.push(crate::net::server_events::SuKienMayChu::CompetitionList);
                }
                if self.game.social.server_list_open {
                    self.game.server_list_screen.is_show = true;
                    self.game.server_list_screen.h_item = if self.game.social.server_list_kind == 2 { 70 } else { 50 };
                    self.game.server_list_screen.id_select = 0;
                    self.game.server_list_screen.scroll_y = 0;
                    self.game.social.server_list_open = false;
                }
                true
            }
            // `LIST_PLAYER_PK`
            57 => {
                let mut r = msg.reader();
                let n = r.read_byte().unwrap_or(0).max(0) as usize;
                self.game.social.pk_targets.clear();
                for _ in 0..n {
                    if let Some(pid) = r.read_short() {
                        self.game.social.pk_targets.push(pid);
                    }
                }
                true
            }
            // `PLAYER_SUCKHOE`
            59 => {
                let mut r = msg.reader();
                self.game.player.suc_khoe = r.read_int().unwrap_or(self.game.player.suc_khoe);
                if let Some(points) = r.read_int() {
                    self.game.player.arena_points = points;
                }
                true
            }
            // `CHAT_NPC`
            60 => {
                let mut r = msg.reader();
                let nid = r.read_byte().unwrap_or(-1) as i32;
                let txt = r.read_utf().unwrap_or_default();
                let (obj_id, obj_ty) = self
                    .game
                    .vec_players
                    .iter()
                    .find(|o| o.is_npc_actor() && (o.id == nid || o.get_npc_wire_id() as i32 == nid))
                    .map(|o| (o.id, o.type_object))
                    .unwrap_or((nid, 2));
                self.game.add_player_chat_bubble(obj_id, obj_ty, &txt, &self.fonts);
                true
            }
            // `NAME_SERVER`
            61 => {
                let mut r = msg.reader();
                decode_name_server(&mut r, &mut self.game.world_map.name_pos,
                    &mut self.game.inven.quest_item_names, &mut self.game.rebuild);
                true
            }
            // `X2_XP`
            62 => {
                let mut r = msg.reader();
                if let (Some(kind), Some(minutes)) = (r.read_byte(), r.read_short()) {
                    self.game.social.x2_xp_type = kind;
                    self.game.social.x2_xp_until_ms =
                        current_time_millis() + i64::from(minutes.max(0)) * 60_000;
                }
                true
            }
            // `DELETE_RMS` (`ReadMessenge.delete_rms`)
            63 => {
                let mut r = msg.reader();
                if let Some(b) = r.read_byte() {
                    save_rms("isIndexRes", &[b as u8]);
                }
                true
            }
            // `HELP_FROM_SERVER` (`ReadMessenge.Help_From_Server`, `lines 4960-4978`)
            64 => {
                let mut r = msg.reader();
                let npc_id = r.read_byte().unwrap_or(-1) as i32;
                let txt = r.read_utf().unwrap_or_default();
                let steps: Vec<String> = txt
                    .split('\x08')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                if !steps.is_empty() {
                    self.game.server_help_steps = steps;
                    self.game.server_help_idx = 0;
                    self.game.server_help_npc = npc_id;
                    self.current_dialog = None;
                    self.advance_server_help_step();
                }
                true
            }
            // `UPDATE_CHAR_CHEST` (`ReadMessenge.charChest`: byte 0 = maxChest, byte 1 = op)
            65 => {
                let mut r = msg.reader();
                let peek_op = msg.data.get(1).copied().unwrap_or(0) as i8;
                if let Some((coin, gold)) =
                    crate::net::phase3_decoder::decode_update_inventory(&mut r, &mut self.game.inven, 9)
                {
                    self.game.player.coin = coin;
                    self.game.player.gold = gold;
                }
                if peek_op == 0 {
                    self.game.inven.active_shop = Some(crate::model::item::CuaHangNpc {
                        title: "Rương đồ".into(),
                        id_tab: 9,
                        raw_tab: 3,
                        kind: LoaiCuaHang::InvenAndChest,
                        id_seller: 0,
                        cmd_name: String::new(),
                        is_clan: false,
                        is_single_tab: false,
                        items: Vec::new(),
                    });
                    self.game.tab_screen.open_shop();
                    self.current_dialog = None;
                } else if self.game.tab_screen.is_chest_mode(&self.game.inven)
                    && self.game.tab_screen.is_shop_tab_active()
                {
                    self.game.tab_screen.id_select = self.game.tab_screen.id_select
                        .min(self.game.inven.chest.len().saturating_sub(1));
                }
                true
            }
            // `REBUILD_ITEM`
            67 => {
                let mut r = msg.reader();
                let previous = self.game.rebuild.server_result;
                if let Some(dialog_kind) = decode_rebuild_item(&mut r, &self.game.inven, &mut self.game.rebuild) {
                    if let LoaiHopCuongHoa::NpcInfo(txt) = dialog_kind {
                        if self.game.rebuild.managed_enhance {
                            self.game.rebuild.managed_error = Some(txt);
                        } else {
                            self.game.pending_menu_request = Some(crate::screen::game_screen::LoaiMenuGame::NpcInfoMessage { text: txt });
                        }
                    }
                } else if self.game.rebuild.managed_enhance {
                    if previous != self.game.rebuild.server_result {
                        self.mark_forge_result_popup();
                    }
                } else {
                    self.current_dialog = None;
                    self.game.rebuild.is_dap_nhanh = false;
                    if self.game.tab_screen.is_rebuild_mode {
                        self.game.rebuild_panel.is_show = false;
                    } else {
                        self.game.tab_screen.open_rebuild_tab();
                    }
                }
                true
            }
            // `THACH_DAU`
            68 => {
                let mut r = msg.reader();
                if r.read_byte() == Some(0) {
                    let name = r.read_utf().unwrap_or_default();
                    let fee = r.read_short().unwrap_or(0) as i32;
                    self.game.social.add_event(name, LoaiSuKien::ThachDau, format!("Mời thách đấu ({fee})"), fee);
                }
                true
            }
            // `CLAN`
            69 => {
                if msg.data.first() == Some(&19) { self.apply_clan_membership_update(msg); return true; }
                let mut r = msg.reader();
                let (open_clan, open_clan_inv, ok_msg) = decode_clan(&mut r, &self.game.inven, &mut self.game.social);
                if open_clan {
                    if self.game.social.viewed_clan_mode == 0 {
                        if let Some(clan) = self.game.social.my_clan.as_mut() {
                            if let Some(own) = self.game.player.main.my_clan.as_ref().filter(|own| own.id == clan.id_clan) {
                                clan.chuc_vu = own.chuc_vu;
                            }
                            self.game.player.main.my_clan = Some(crate::game_objects::main_object::BangCuaNhanVat {
                                id: clan.id_clan, id_icon: clan.id_icon, short_name: clan.short_name.clone(), chuc_vu: clan.chuc_vu,
                            });
                            self.game.social.viewed_clan = Some(clan.clone());
                        }
                    }
                    self.current_dialog = None;
                    self.game.clan_screen.open();
                }
                if open_clan_inv {
                    let items = self.game.social.clan_members_inventory.clone();
                    let mut shop = make_shop_state("Hành trang Bang".into(), items, LoaiCuaHang::ClanInventory, 0);
                    shop.raw_tab = 12;
                    shop.is_clan = false;
                    shop.is_single_tab = true;
                    self.game.inven.active_shop = Some(shop);
                    self.game.tab_screen.open_shop_with_kind(true);
                } else if let Some(ref mut shop) = self.game.inven.active_shop {
                    if shop.kind == LoaiCuaHang::ClanInventory {
                        shop.items = self.game.social.clan_members_inventory.clone();
                        if !shop.items.is_empty() {
                            self.game.tab_screen.id_select =
                                self.game.tab_screen.id_select.min(shop.items.len() - 1);
                        } else {
                            self.game.tab_screen.id_select = 0;
                        }
                    }
                }
                if let Some(txt) = ok_msg {
                    self.start_ok_dialog(&txt);
                }
                true
            }
            // `UPDATE_HP_NPC` (`ReadMessenge.updateHpNPC`: byte, short hp, short max_hp, byte npc_id)
            70 => {
                let mut r = msg.reader();
                let _sub = r.read_byte();
                let hp = r.read_short().unwrap_or(0) as i32;
                let max_hp = r.read_short().unwrap_or(1) as i32;
                let npc_id = r.read_byte().unwrap_or(-1) as i32;
                if let Some(o) = self.game.find_object_mut(npc_id, 2) {
                    o.hp = hp;
                    o.max_hp = max_hp.max(1);
                }
                true
            }
            // `REPLACE_PLUS_ITEM`
            73 => {
                let mut r = msg.reader();
                if let Some(kind) = decode_replace_plus(&mut r, &self.game.inven, &mut self.game.rebuild) {
                    match kind {
                        LoaiHopCuongHoa::ReplaceConfirm(prompt) => {
                            self.game.pending_menu_request =
                                Some(crate::screen::game_screen::LoaiMenuGame::ConfirmReplacePlus { prompt });
                        }
                        LoaiHopCuongHoa::NpcInfo(text) => {
                            self.game.pending_menu_request =
                                Some(crate::screen::game_screen::LoaiMenuGame::NpcInfoMessage { text });
                        }
                    }
                } else {
                    self.current_dialog = None;
                    if self.game.tab_screen.is_rebuild_mode {
                        self.game.rebuild_panel.is_show = false;
                    } else {
                        self.game.tab_screen.open_rebuild_tab();
                    }
                }
                true
            }
            // `SHOW_NUM_EFF`
            74 => {
                let mut r = msg.reader();
                let ty = r.read_byte().unwrap_or(0);
                let oid = r.read_short().unwrap_or(-1) as i32;
                let text = r.read_utf().unwrap_or_default();
                let _sub = r.read_byte();
                if let Some((ox, oy)) = self.game.find_object_mut(oid, ty).map(|o| (o.x, o.y - o.h_one / 2)) {
                    self.game.effects.add_num(text, ox, oy, HieuUngSo::COLOR_EFF_CRI);
                }
                true
            }
            // `EFF_SERVER`
            75 => {
                let mut r = msg.reader();
                if let (Some(kind), Some(category), Some(id), Some(seconds), Some(shake), Some(_extra)) =
                    (r.read_byte(), r.read_byte(), r.read_short(), r.read_short(), r.read_byte(), r.read_short())
                {
                    let id = i32::from(id);
                    let target = if (id, category) == (self.game.player.main.id, CAT_PLAYER) {
                        Some(&mut self.game.player.main)
                    } else {
                        self.game.find_object_mut(id, category)
                    };
                    if let Some(target) = target.filter(|target| !target.is_remove && !target.is_stop) {
                        let (x, y) = (target.x, target.y);
                        let middle = y - target.h_one / 2;
                        if kind == 9 && seconds > 0 && !target.is_die {
                            target.action = crate::game_objects::main_object::AC_FIRE;
                            target.f = 0;
                        }
                        match kind {
                            0 => self.game.effects.add_end_effect(38, x, y - 20),
                            3 => self.game.effects.add_end_effect(43, x, y),
                            1 | 2 | 4..=9 => {
                                self.game.effects.set_server_effect(kind, (id, category), seconds, x, middle);
                            }
                            10..=13 => {
                                let buff_kind = match kind { 10 => 12, 11 => 13, 12 => 11, _ => 14 };
                                self.apply_timed_buff(id, category, crate::game_objects::main_object::BuffDangCo {
                                    kind: buff_kind, effect: 0,
                                    expires_at: current_time_millis() + i64::from(seconds) * 1000,
                                    icon: None, attributes: Vec::new(),
                                });
                            }
                            _ => {}
                        }
                        if (3..=13).contains(&kind) {
                            self.game.screen_shake_ticks = self.game.screen_shake_ticks.max(i32::from(shake));
                        }
                    }
                }
                true
            }
            // `EFF_WEATHER`
            76 => {
                let mut r = msg.reader();
                let kind = r.read_byte().unwrap_or(-1);
                if kind == -1 {
                    for weather in &mut self.game.weathers {
                        if matches!(weather.kind, 0 | 1 | 2 | 4) { weather.stopped = true; }
                    }
                } else {
                    let count = r.read_short().unwrap_or(18) as i32;
                    let dur = r.read_short().unwrap_or(0) as i32;
                    if dur == 0 {
                        if let Some(weather) = self.game.weathers.iter_mut().find(|weather| weather.kind == kind) { weather.stopped = true; }
                    } else if matches!(kind, 0 | 1 | 2 | 4) {
                        if let Some(weather) = self.game.weathers.iter_mut().find(|weather| weather.kind == kind) { weather.stopped = true; }
                        self.game.weathers.push(HieuUngThoiTiet::new(kind, count, dur, self.w, self.h,
                            (self.game.camera_main.x_cam, self.game.camera_main.y_cam), current_time_millis()));
                    }
                }
                true
            }
            // `REBUILD_WING`
            77 => {
                let mut r = msg.reader();
                if let Some((open_ui, title)) = decode_rebuild_wing(&mut r, &self.game.inven, &mut self.game.rebuild) {
                    if open_ui {
                        self.current_dialog = None;
                        self.game.inven.active_shop = None;
                        let _ = title;
                        self.game.tab_screen.open_rebuild_tab();
                        self.game.rebuild_panel.is_show = false;
                    } else {
                        self.game.pending_menu_request =
                            Some(crate::screen::game_screen::LoaiMenuGame::NpcInfoMessage { text: title });
                    }
                }
                true
            }
            // `OPEN_BOX` (hộp quà / vòng quay / túi quà)
            78 => {
                let mut r = msg.reader();
                let decoded = (|| {
                    let title = r.read_utf()?; let count = r.read_unsigned_byte()?;
                    let mut items = Vec::new(); let mut quantities = Vec::new();
                    for _ in 0..count {
                        let item_name = r.read_utf()?; let image_id = r.read_short()?;
                        quantities.push(r.read_int()?);
                        items.push(crate::model::item::VatPham { item_name, image_id, num_potion: 1,
                            item_category: r.read_byte()?, tier: r.read_byte()?, color_name_item: r.read_byte()?, ..Default::default() });
                    }
                    Some((title, items, quantities, r.read_utf()?, r.read_byte()?, r.read_byte()?))
                })();
                if let Some((title, items, quantities, description, full_effect, lottery)) = decoded.filter(|(_, items, _, _, _, _)| !items.is_empty()) {
                    if self.consume_login_reward(&title, std::time::Instant::now()) {
                        crate::clib::diagnostics::record(format_args!(
                            "login reward dismissed cmd=78 items={} lottery={lottery}", items.len(),
                        ));
                        return true;
                    }
                    if self.managed_lottery_reward_popup(&title, &description, lottery) {
                        return true;
                    }
                    self.current_dialog = Some(crate::ui::msg_dialog::HopThongBao::new_open_box(&title, &description, items,
                        quantities, full_effect, lottery, self.w, self.h, self.h_command, &self.fonts));
                }
                true
            }
            // `PET_ATTACK`
            84 => {
                let mut r = msg.reader();
                let (Some(kind), Some(owner_id), Some(target_ty), Some(n)) =
                    (r.read_byte(), r.read_short(), r.read_byte(), r.read_unsigned_byte()) else { return true };
                let owner_id = i32::from(owner_id);
                let mut rows = Vec::new();
                for _ in 0..n {
                    let (Some(id), Some(show), Some(last)) = (r.read_short(), r.read_int(), r.read_int()) else { return true };
                    rows.push((i32::from(id), show, last));
                }
                let (Some(hp), Some(mp)) = (r.read_int(), r.read_int()) else { return true };
                let mut targets = Vec::new();
                for (id, show, last) in rows {
                    if let Some(target) = self.game.combat_actor(id, target_ty) {
                        self.game.apply_combat_hp(id, target_ty, last);
                        targets.push((target, show));
                    }
                }
                let owner = if owner_id == self.game.player.main.id { Some(&mut self.game.player.main) }
                    else { self.game.find_object_mut(owner_id, CAT_PLAYER) };
                if let Some(owner) = owner { owner.hp = hp; owner.mp = mp; }
                let pet = if owner_id == self.game.player.main.id { self.game.pet.as_mut() }
                    else { self.game.find_object_mut(owner_id, CAT_PLAYER).and_then(|owner| owner.companion.as_mut()) };
                if let Some(pet) = pet {
                    pet.movement_type = self.world_imgs.pet_move_types.get(pet.pet_type as usize).copied().unwrap_or(0);
                    pet.queue_attack(crate::game_objects::pet_mount::PetRaDon { kind, owner: owner_id, targets });
                } else {
                    for (target, show) in targets {
                        if show > 0 { self.game.effects.add_num(format!("-{show}"), target.x, target.y - target.height, HieuUngSo::COLOR_FIRE); }
                    }
                }
                true
            }
            85 => {
                self.handle_monster_detonation(msg);
                true
            }
            86 => {
                let mut r = msg.reader();
                if let Some(count) = r.read_unsigned_byte() {
                    let mut ranges = self.game.monster_skill_ranges;
                    for _ in 0..count {
                        let (Some(id), Some(_kind), Some(range)) =
                            (r.read_unsigned_byte(), r.read_byte(), r.read_short())
                        else { return true };
                        ranges[usize::from(id)] = range.max(1);
                    }
                    self.game.monster_skill_ranges = ranges;
                }
                true
            }
            87 => true,
            // `DIALOG_MORE_OPTION_SERVER` (`-31`, `ReadMessenge.Dialog_More_server`: short idDialog, byte typeDialog)
            -31 => {
                let mut r = msg.reader();
                let (Some(id_npc), Some(kind), Some(title), Some(n)) =
                    (r.read_short(), r.read_byte(), r.read_utf(), r.read_byte())
                else { return true };
                if n <= 0 { return true; }
                let n = n as usize;
                let mut prompts = Vec::with_capacity(n);
                for _ in 0..n {
                    let (Some(label), Some(_)) = (r.read_utf(), r.read_byte()) else { return true };
                    prompts.push(label);
                }
                let mut defaults = vec![String::new(); n];
                let mut show_hint = false;
                if r.available() > 0 {
                    for slot in &mut defaults {
                        let Some(value) = r.read_utf() else { break };
                        *slot = value;
                    }
                    show_hint = r.read_byte() == Some(0);
                }
                self.current_dialog = None;
                self.menu2.do_close_menu();
                self.game.tab_screen.is_show = false;
                let purpose = MucDichNhap::ServerMoreInfo { id_npc, kind: i16::from(kind) };
                if purpose.is_battlefield_verification() {
                    crate::clib::diagnostics::record(format_args!("ct verification dialog opened fields={n}"));
                }
                self.game.input_dialog.open_multi(
                    &title, prompts, defaults, show_hint, "OK", purpose,
                    self.w, self.h, self.h_command,
                );
                true
            }
            -53 => {
                let mut r = msg.reader();
                let (Some(kind), Some(count)) = (r.read_short(), r.read_byte()) else { return true };
                if count <= 0 { return true; }
                let mut prompts = Vec::with_capacity(count as usize);
                for _ in 0..count {
                    let Some(label) = r.read_utf() else { return true };
                    prompts.push(label);
                }
                let (Some(confirm), Some(title)) = (r.read_utf(), r.read_utf()) else { return true };
                self.current_dialog = None;
                self.menu2.do_close_menu();
                self.game.tab_screen.is_show = false;
                self.game.input_dialog.open_multi(
                    &title, prompts, Vec::new(), false, &confirm, MucDichNhap::NapThe { kind },
                    self.w, self.h, self.h_command,
                );
                true
            }
            // `MINI_GAME` (`-91` Lottery, `ReadMessenge.receiveLotteryReward`)
            -91 => {
                use crate::screen::social_screens::KetQuaMoLy;
                let mut r = msg.reader();
                let Some(sub) = r.read_byte() else { return true };
                match sub {
                    0 => {
                        let managed = self.game.lottery_screen.managed_reply;
                        if managed.is_some() && managed != Some(KetQuaMoLy::AwaitRewards) {
                            return true;
                        }
                        let Some(rewards) = crate::net::phase4_decoder::decode_lottery_rewards(
                            &mut r, &self.game.inven,
                        ) else { return true };
                        self.game.social.lottery_rewards = rewards;
                        if managed.is_some() {
                            self.game.lottery_screen.managed_reply = Some(KetQuaMoLy::RewardsReady);
                            return true;
                        }
                        self.current_dialog = None;
                        self.game.tab_screen.is_show = false;
                        self.game.lottery_screen.section = 0;
                        self.game.lottery_screen.reward_count = self.game.social.lottery_rewards.len();
                        self.game.lottery_screen.grid_scroll = 0;
                        self.game.lottery_screen.selected_reward_idx = 0;
                        self.game.lottery_screen.waiting_start = false;
                        self.game.lottery_screen.is_drawing = false;
                        self.game.lottery_screen.draw_started = false;
                        self.game.lottery_screen.result_ready = false;
                        self.game.lottery_screen.awaiting_result = false;
                        self.game.lottery_screen.selected_cup = None;
                        self.game.lottery_screen.reset_draw();
                        self.game.lottery_screen.is_show = true;
                    }
                    1 => {
                        let (Some(item), Some(cup)) = (r.read_byte(), r.read_byte()) else { return true };
                        let lottery = &mut self.game.lottery_screen;
                        if let Some(reply) = lottery.managed_reply {
                            if item >= 0 && (0..5).contains(&cup)
                                && reply == (KetQuaMoLy::AwaitStart { reward: item as usize })
                            {
                                lottery.managed_reply = Some(KetQuaMoLy::Started { cup: cup as usize });
                            }
                            return true;
                        }
                        if !lottery.is_show || !lottery.waiting_start || !(0..5).contains(&cup) { return true; }
                        if item >= 0 && (item as usize) < self.game.social.lottery_rewards.len() { lottery.selected_reward_idx = item as usize; }
                        lottery.section = 1; lottery.lucky_cup = cup as usize;
                        lottery.reset_draw(); lottery.is_drawing = false; lottery.waiting_start = false;
                        lottery.draw_started = false; lottery.selected_cup = None;
                        lottery.result_ready = false; lottery.awaiting_result = false;
                    }
                    2 => {
                        let (Some(win), Some(a), Some(b)) = (r.read_byte(), r.read_byte(), r.read_byte()) else { return true };
                        let cup = if win == 1 { b } else { a };
                        let lottery = &mut self.game.lottery_screen;
                        if let Some(reply) = lottery.managed_reply {
                            if reply == KetQuaMoLy::AwaitResult && matches!(win, 0 | 1)
                                && (0..5).contains(&cup)
                            {
                                lottery.managed_reply = Some(KetQuaMoLy::Finished { won: win == 1 });
                                self.mark_lottery_result_popup(win == 1);
                            }
                            return true;
                        }
                        if !lottery.is_show || !lottery.awaiting_result || !(0..5).contains(&cup) { return true; }
                        lottery.lucky_cup = cup as usize; lottery.is_win = win == 1;
                        lottery.result_ready = true; lottery.awaiting_result = false;
                    }
                    _ => {}
                }
                true
            }
            // `USE_ITEM_ARENA` (`-92`, `ReadMessenge.useItemArena`)
            -92 => {
                let mut r = msg.reader();
                match r.read_byte() {
                Some(0) => { self.game.effects.arena_buff_dame = r.read_byte() == Some(1); }
                Some(2) => {
                    if let (Some(enabled), Some(id)) = (r.read_byte(), r.read_short()) {
                        let actor = if i32::from(id) == self.game.player.main.id { Some(&mut self.game.player.main) }
                            else { self.game.find_object_mut(i32::from(id), CAT_PLAYER) };
                        if let Some(actor) = actor { actor.arena_no = enabled == 1; }
                    }
                }
                Some(1) => {
                    let henshin = r.read_short().unwrap_or(-1);
                    let oid = r.read_short().unwrap_or(-1) as i32;
                    if oid == self.game.player.main.id {
                        self.game.player.main.id_image_henshin = henshin;
                    } else if let Some(o) = self.game.find_object_mut(oid, CAT_PLAYER) {
                        o.id_image_henshin = henshin;
                    }
                }
                _ => {},
                }
                true
            }
            // `STATUS_ARENA` (`-94`)
            -94 => {
                let mut r = msg.reader();
                let Some(team) = r.read_byte() else { return true };
                let Some(houses) = r.read_byte() else { return true };
                let Some(players) = r.read_short() else { return true };
                if team >= 0 {
                    let idx = match team { 4 => 1, 5 => 2, 2 => 3, _ => 0 };
                    let (old_houses, old_players) = self.game.social.arena_teams[idx].unwrap_or_default();
                    self.game.social.arena_teams[idx] = Some((
                        if houses == -1 { old_houses } else { houses },
                        if players == -1 { old_players } else { players },
                    ));
                }
                if r.read_byte() == Some(0) {
                    if let Some(start) = r.read_long() {
                        self.game.social.arena_countdown = if start > 0 { start.saturating_add(3_600_000) } else { 0 };
                    }
                }
                true
            }
            -95 => {
                let mut r = msg.reader();
                match r.read_byte() {
                    Some(0) => {
                        if let (Some(id), Some(kills)) = (r.read_short(), r.read_short()) {
                            if i32::from(id) == self.game.player.main.id {
                                self.game.social.arena_kills = kills;
                            }
                        }
                    }
                    Some(1) => self.game.social.arena_structure_destroyed = true,
                    Some(2) => {
                        if let (Some(id), Some(effect)) = (r.read_short(), r.read_unsigned_byte()) {
                            if effect > 0 {
                                if let Some((x, y)) = self.game.find_object_mut(i32::from(id), CAT_MONSTER)
                                    .map(|actor| (actor.x, actor.y))
                                {
                                    self.game.effects.add_skill_effect(i32::from(effect), x, y, x, y);
                                }
                            }
                        }
                    }
                    _ => {}
                }
                true
            }
            // `NPC_SERVER` (`-96`, `ReadMessenge.npcServer` + `NPCserver.java`)
            -96 => {
                let mut r = msg.reader();
                let Some(x) = r.read_short() else { return true };
                let Some(y) = r.read_short() else { return true };
                let x_block = r.read_short().unwrap_or(0);
                let y_block = r.read_short().unwrap_or(0);
                let w_block = r.read_byte().unwrap_or(0);
                let h_block = r.read_byte().unwrap_or(0);
                let dx = r.read_byte().unwrap_or(0);
                let dy = r.read_byte().unwrap_or(0);
                let n_frame = r.read_byte().unwrap_or(1).max(1);
                let name_gt = r.read_utf().unwrap_or_default();
                let name = r.read_utf().unwrap_or_default();
                let id_image = r.read_byte().unwrap_or(127);
                let eq_len = r.read_byte().unwrap_or(0).max(0) as usize;
                let mut by_array = Vec::with_capacity(eq_len);
                for _ in 0..eq_len {
                    by_array.push(r.read_short().unwrap_or(-1) as i8);
                }
                let img_len = r.read_short().unwrap_or(0).max(0) as usize;
                let img_bytes = r.read_bytes(img_len).unwrap_or_default();
                let fr_len = r.read_byte().unwrap_or(0).max(0) as usize;
                let mut frame_array = Vec::with_capacity(fr_len);
                for _ in 0..fr_len {
                    frame_array.push(r.read_unsigned_byte().unwrap_or(0));
                }
                let npc_id = r.read_byte().unwrap_or(0) as i32;

                self.load_map.set_block_npc_server(
                    x_block as i32 - 12,
                    y_block as i32,
                    w_block as i32,
                    h_block as i32,
                );
                let sub_img = if !img_bytes.is_empty() {
                    crate::net::phase3_service::decode_png_mimage(&img_bytes)
                } else {
                    None
                };

                let mut npc = crate::game_objects::main_object::DoiTuongGame::new_npc(
                    name,
                    name_gt,
                    npc_id,
                    id_image as i16,
                    x,
                    y,
                    n_frame as i32,
                );
                npc.is_npc_server = true;
                npc.is_person = 0;
                npc.w_block = w_block as i32;
                npc.h_block = h_block as i32;
                npc.npc_server_dx = dx as i32;
                npc.npc_server_dy = dy as i32;
                npc.npc_server_frames = frame_array;
                if let Some(ref im) = sub_img {
                    if id_image != 127 {
                        npc.h_one = im.height + 52 - 10;
                    } else {
                        npc.h_one = (im.height / n_frame as i32).max(24);
                    }
                    npc.w_one = im.width.max(24);
                }
                npc.npc_server_sub_img = sub_img;
                if id_image != 127 && by_array.len() >= 15 {
                    npc.clazz = 1;
                    npc.direction = 0;
                    npc.set_info(
                        by_array[12] as i16,
                        by_array[13] as i16,
                        by_array[14] as i16,
                    );
                    npc.set_wearing_equip(&by_array);
                }
                if let Some(existing) = self
                    .game
                    .vec_players
                    .iter_mut()
                    .find(|o| o.is_npc_server && o.id == npc_id)
                {
                    *existing = npc;
                } else {
                    self.game.vec_players.push(npc);
                }
                true
            }
            // `USE_MOUNT` (`-97`)
            -97 => {
                let mut r = msg.reader();
                if r.read_byte() == Some(0) {
                    let mount_type = r.read_byte().unwrap_or(-1);
                    let oid = r.read_short().unwrap_or(-1) as i32;
                    if oid == self.game.player.main.id {
                        self.game.player.main.type_mount = mount_type;
                        if mount_type >= 0 {
                            self.game.tab_screen.is_show = false;
                        }
                    } else if let Some(o) = self.game.find_object_mut(oid, CAT_PLAYER) {
                        o.type_mount = mount_type;
                    }
                }
                true
            }
            // `LOAD_IMAGE_DATA_AUTO_EFF` (`-49`, `ReadMessenge.java:4143-4270`)
            -49 => {
                let mut r = msg.reader();
                let Some(by) = r.read_byte() else { return true };
                if by == 3 {
                    let oid = r.read_short().unwrap_or(-1) as i32;
                    let ocat = r.read_byte().unwrap_or(0);
                    let eff_id = r.read_unsigned_byte().unwrap_or(0) as i16;
                    if oid == self.game.player.main.id && ocat == CAT_PLAYER {
                        self.game.player.main.vec_data_eff.retain(|e| e.id_eff != eff_id);
                    } else if let Some(o) = self.game.find_object_mut(oid, ocat) {
                        o.vec_data_eff.retain(|e| e.id_eff != eff_id);
                    }
                } else if by == 0 || by == 2 {
                    let dlen = r.read_short().unwrap_or(0).max(0) as usize;
                    let eff_bytes = r.read_bytes(dlen).unwrap_or_default();
                    let dxx = r.read_byte().unwrap_or(0) as i32;
                    let dyy = r.read_byte().unwrap_or(0) as i32;
                    let id_eff = r.read_unsigned_byte().unwrap_or(0) as i16;
                    let oid = r.read_short().unwrap_or(-1) as i32;
                    let ocat = r.read_byte().unwrap_or(0);
                    if by == 0 {
                        let layer = r.read_byte().unwrap_or(0);
                        let dur_s = r.read_short().unwrap_or(0);
                        let tmove = r.read_byte().unwrap_or(0);
                        let tlive = if dur_s > 0 {
                            current_time_millis() + (dur_s as i64) * 1000
                        } else {
                            0
                        };
                        let inst = crate::effect::HieuUngTuDong::new(
                            id_eff,
                            dxx,
                            dyy,
                            &eff_bytes,
                            tlive,
                            tmove,
                        );
                        let target = if oid == self.game.player.main.id && ocat == CAT_PLAYER {
                            Some(&mut self.game.player.main)
                        } else {
                            self.game.find_object_mut(oid, ocat)
                        };
                        if let Some(o) = target {
                            if layer == 0 {
                                o.vec_eff_auto.retain(|e| e.id_item != id_eff);
                                o.vec_eff_auto.push(inst);
                            } else {
                                o.vec_low_eff_auto.retain(|e| e.id_item != id_eff);
                                o.vec_low_eff_auto.push(inst);
                            }
                        }
                    } else if let Some(mut de) = crate::effect::DuLieuHieuUngSkill::parse(id_eff, &eff_bytes) {
                        de.dx = dxx;
                        de.dy = dyy;
                        let target = if oid == self.game.player.main.id && ocat == CAT_PLAYER {
                            Some(&mut self.game.player.main)
                        } else {
                            self.game.find_object_mut(oid, ocat)
                        };
                        if let Some(o) = target {
                            o.vec_data_eff.retain(|e| e.id_eff != id_eff);
                            o.vec_data_eff.push(de);
                        }
                    }
                }
                true
            }
            // `KHAM_NGOC` (`-100`)
            -100 => {
                let mut r = msg.reader();
                decode_kham_ngoc(&mut r, &self.game.inven, &mut self.game.rebuild);
                self.current_dialog = None;
                if self.game.tab_screen.is_rebuild_mode {
                    self.game.rebuild_panel.is_show = false;
                } else {
                    self.game.tab_screen.open_rebuild_tab();
                }
                true
            }
            // `THACH_DAU_MP` (`-101`, `ReadMessenge.ThachDau`)
            -101 => {
                let mut r = msg.reader();
                let mode = r.read_byte();
                if mode == Some(0) {
                    let oid = r.read_short().unwrap_or(-1) as i32;
                    let mp = r.read_int().unwrap_or(0);
                    let max_mp = r.read_int().unwrap_or(1);
                    if oid == self.game.player.main.id {
                        self.game.player.main.mp = mp;
                        self.game.player.main.max_mp = max_mp.max(1);
                    } else if let Some(o) = self.game.find_object_mut(oid, CAT_PLAYER) {
                        o.mp = mp;
                        o.max_mp = max_mp.max(1);
                    }
                } else if mode == Some(1) {
                    if let Some(seconds) = r.read_unsigned_byte() {
                        self.game.social.duel_until_ms = current_time_millis() + i64::from(seconds) * 1000;
                    }
                }
                true
            }
            -103 => {
                let mut r = msg.reader();
                match r.read_byte() {
                    Some(0) => {
                        if let (Some(id), Some(owner)) = (r.read_short(), r.read_utf()) {
                            self.game.social.event_monster_owners.insert(id, owner);
                        }
                    }
                    Some(1) => {
                        if let (Some(left), Some(right)) = (r.read_short(), r.read_short()) {
                            self.game.social.duel_players = (left >= 0 || right >= 0).then_some((left, right));
                        }
                    }
                    Some(2) => {
                        let Some((from, _a, _b, _c, count)) = (|| Some((
                            r.read_short()?, r.read_short()?, r.read_short()?, r.read_short()?, r.read_unsigned_byte()?,
                        )))() else { return true };
                        let position = |id| self.game.vec_players.iter()
                            .find(|actor| actor.id == i32::from(id) && !actor.is_remove)
                            .map(|actor| (actor.x, actor.y - actor.h_one / 2));
                        let origin = position(from);
                        for _ in 0..count {
                            let (Some(to), Some(_value)) = (r.read_short(), r.read_int()) else { break };
                            if let (Some((x, y)), Some((tx, ty))) = (origin, position(to)) {
                                self.game.effects.add_skill_effect(15, x, y, tx, ty);
                            }
                        }
                    }
                    _ => {}
                }
                true
            }
            -104 => {
                let mut r = msg.reader();
                match r.read_byte() {
                    Some(0) => {
                        if let (Some(icon), Some(clan)) = (r.read_int(), r.read_utf()) {
                            self.game.social.castle_clan = (icon >= 0).then_some((icon, clan));
                        }
                    }
                    Some(1) => {
                        let count = r.read_unsigned_byte().unwrap_or(0);
                        let now = current_time_millis();
                        self.game.social.castle_timers = (0..count).map_while(|_| Some((r.read_short()?, r.read_utf()?)))
                            .filter(|(seconds, _)| *seconds > 0)
                            .map(|(seconds, label)| (label, now + i64::from(seconds) * 1000)).collect();
                    }
                    Some(2) => {
                        let count = r.read_unsigned_byte().unwrap_or(0);
                        self.game.social.castle_notice = (0..count).map_while(|_| r.read_utf()).collect();
                    }
                    _ => {}
                }
                true
            }
            // `MUA_BAN` (`-102`)
            -102 => {
                let mut r = msg.reader();
                match r.read_byte() {
                    Some(1) => {
                        if let (Some(seller), Some(slogan)) = (r.read_short(), r.read_utf()) {
                            if i32::from(seller) == self.game.player.main.id {
                                self.game.player.main.set_store_slogan(Some(slogan), &self.fonts);
                                self.game.player.stop_movement_for_store();
                                self.game.pending_attack = None;
                                self.game.pending_npc_walk = None;
                                self.game.inven.own_store_open = true;
                                self.game.inven.store_request_until = 0;
                                self.game.inven.store_draft.clear();
                                self.game.inven.refresh_own_store();
                            } else if let Some(actor) = self.game.find_object_mut(i32::from(seller), CAT_PLAYER) {
                                if !actor.is_remove && !actor.is_npc_actor() {
                                    actor.set_store_slogan(Some(slogan), &self.fonts);
                                }
                            }
                        }
                    }
                    Some(2) => {
                        if let Some(seller) = r.read_short().map(i32::from) {
                            if seller == self.game.player.main.id {
                                self.game.player.main.set_store_slogan(None, &self.fonts);
                                self.game.inven.own_store_items.clear();
                                self.game.inven.own_store_open = false;
                                self.game.inven.store_request_until = 0;
                                self.game.inven.refresh_own_store();
                            } else if let Some(actor) = self.game.find_object_mut(seller, CAT_PLAYER) {
                                actor.set_store_slogan(None, &self.fonts);
                            }
                        }
                    }
                    Some(3) => {
                        if let Some(items) = decode_own_store_items(&mut r, &self.game.inven) {
                            self.game.inven.store_reported_items = items.iter()
                                .filter_map(|item| Some((item.item_category, i16::try_from(item.id).ok()?)))
                                .collect();
                            self.game.inven.own_store_items = items;
                            self.game.inven.store_items_revision = self.game.inven.store_items_revision.wrapping_add(1);
                            self.game.inven.refresh_own_store();
                        }
                    }
                    _ => {}
                }
                true
            }
            // `HOP_RAC` (`-105`)
            -105 => {
                let mut r = msg.reader();
                decode_hop_rac(&mut r, &self.game.inven, &mut self.game.rebuild);
                self.current_dialog = None;
                if self.game.tab_screen.is_rebuild_mode {
                    self.game.rebuild_panel.is_show = false;
                } else {
                    self.game.tab_screen.open_rebuild_tab();
                }
                true
            }
            // `FILL_REC_UPDATE_TIME` (`-108`)
            -108 => {
                let mut r = msg.reader();
                match r.read_byte().unwrap_or(-1) {
                    0 => {
                        let col = r.read_int().unwrap_or(0);
                        let x = r.read_short().unwrap_or(0) as i32;
                        let y = r.read_short().unwrap_or(0) as i32;
                        let rw = r.read_short().unwrap_or(0) as i32;
                        let rh = r.read_short().unwrap_or(0) as i32;
                        self.game.flash_rect = Some((col, x, y, rw, rh, false));
                    }
                    1 => {
                        let col = r.read_int().unwrap_or(0);
                        self.game.flash_rect = Some((col, 0, 0, self.w, self.h, true));
                    }
                    2 => {
                        let cat = r.read_byte().unwrap_or(3);
                        let icon = r.read_short().unwrap_or(0);
                        let id = r.read_short().unwrap_or(0) as i32;
                        let name = r.read_utf().unwrap_or_default();
                        let cname = if matches!(cat, 3 | 4 | 7) { r.read_byte().unwrap_or(0) } else { 0 };
                        let dx = r.read_short().unwrap_or(0) as i32;
                        let dy = r.read_short().unwrap_or(0) as i32;
                        self.game.inven.register_server_drop(DoRot::new(
                            id,
                            cat,
                            name,
                            dx,
                            dy,
                            self.load_map.max_w_map,
                            self.load_map.max_h_map,
                            icon,
                            cname,
                        ));
                    }
                    3 => {
                        let count = r.read_int().unwrap_or(0).max(0) as usize;
                        self.game.combo_image = r.read_bytes(count).and_then(|bytes| crate::clib::m_image::Anh::from_png_bytes(&bytes));
                        if self.game.combo_image.is_none() { self.game.combo_time = -1; }
                    }
                    4 => {
                        for delay in &mut self.game.skills.delay_skill { if delay.is_skill_attack { delay.value = 0; } }
                        self.game.combo_time = r.read_int().unwrap_or(-1);
                    }
                    5 => {
                        if r.read_byte() == Some(1) {
                            self.game.obj_focus = None;
                            let player = &self.game.player.main;
                            self.game.obj_focus = self.game.vec_players.iter().filter(|o| o.type_object == CAT_MONSTER && o.hp > 0 && !o.is_remove && !o.is_stop)
                                .min_by_key(|o| crate::game_objects::main_object::distance(player.x, player.y, o.x, o.y)).map(|o| (o.id, o.type_object));
                            if self.game.obj_focus.is_some() { self.game.trigger_hotkey(2, Some(&self.session), &self.fonts); }
                        }
                    }
                    7 => {
                        if let (Some(id), Some(x), Some(y)) = (r.read_short(), r.read_short(), r.read_short()) {
                            self.game.world_data_effects.push((id, i32::from(x), i32::from(y), 0, -1));
                        }
                    }
                    8 => {
                        if let (Some(effect), Some(category), Some(id)) = (r.read_short(), r.read_byte(), r.read_short()) {
                            if let Some(actor) = self.game.combat_actor(i32::from(id), if category == 0 { CAT_PLAYER } else { CAT_MONSTER }) {
                                self.game.world_data_effects.push((effect, actor.x, actor.y, 0, -1));
                            }
                        }
                    }
                    6 => {
                        let sec = r.read_int().unwrap_or(0);
                        let lbl = r.read_utf().unwrap_or_default();
                        if sec > 0 {
                            self.game.countdown = Some((lbl, current_time_millis() + sec as i64 * 1000));
                        } else {
                            self.game.countdown = None;
                        }
                    }
                    _ => {}
                }
                true
            }
            // `UPDATE_DATA` (`-57`) & `CHECK_UPDATE_DATA` (`-54`)
            -57 | -54 => {
                let mut r = msg.reader();
                if let Some(idx_par) = r.read_short() {
                    self.index_char_par = idx_par;
                }
                if msg.command == -54 {
                    let count = r.read_short().unwrap_or(0).max(0) as usize;
                    for _ in 0..count {
                        let _by = r.read_byte();
                        let _s = r.read_short();
                        let _ver = r.read_int();
                    }
                }
                true
            }
            -99 => {
                if let Some(seconds) = msg.reader().read_unsigned_byte() {
                    self.wait_to_login_again(seconds);
                }
                true
            }
            -110 => {
                let mut r = msg.reader();
                if r.read_byte() != Some(0) {
                    return true;
                }
                let profile = (|| {
                    use crate::model::item::{ChiTietThuocTinh, VatPham};
                    let name = r.read_utf()?;
                    let level = r.read_short()?;
                    let experience = r.read_utf()?;
                    let slots = r.read_unsigned_byte()?;
                    let mut equipment = std::collections::BTreeMap::new();
                    for _ in 0..slots {
                        let slot = r.read_byte()?;
                        if slot < 0 {
                            continue;
                        }
                        let mut item = VatPham {
                            id: i32::from(slot), id_is_slot: true, item_category: 3,
                            item_name: r.read_utf()?, class_char_item: r.read_byte()?,
                            type_only_item: r.read_byte()?, image_id: r.read_short()?,
                            ..Default::default()
                        };
                        let _style = r.read_byte()?;
                        item.tier = r.read_byte()?;
                        item.lv_item = r.read_short()?;
                        item.color_name_item = r.read_byte()?;
                        for _ in 0..r.read_unsigned_byte()? {
                            item.minfo.push(ChiTietThuocTinh::new(r.read_unsigned_byte()? as usize, r.read_int()?));
                        }
                        item.can_sell = r.read_byte()?;
                        if slot < 12 {
                            equipment.insert(slot as u8, item);
                        }
                    }
                    let _mount_kind = r.read_byte()?;
                    let count = r.read_unsigned_byte()?;
                    let stats = (0..count).map(|_| r.read_utf()).collect::<Option<Vec<_>>>()?;
                    Some((name, level, experience, stats, equipment))
                })();
                if let Some((name, level, experience, stats, equipment)) = profile {
                    use crate::game_objects::main_object::DoiTuongGame;
                    use crate::screen::info_other_player::DuLieuThuCuoi;
                    let player = &self.game.player.main;
                    let target = DoiTuongGame {
                        name, lv: level, clazz: player.clazz, id_horse: player.id_horse,
                        type_mount: player.type_mount, ..Default::default()
                    };
                    self.game.info_other.open_mount(target, equipment, DuLieuThuCuoi { experience, stats });
                    self.menu2.do_close_menu();
                }
                true
            }
            -98 => {
                let mut r = msg.reader();
                if let (Some(mode), Some(seconds)) = (r.read_byte(), r.read_short()) {
                    self.handle_ship_status(mode, seconds);
                }
                true
            }
            // Clean silent acks for stripped/mobile-billing opcodes
            -76 | -75 | 22 => {
                let _ = (BangHoi::role_name, ThaoTacTab::None);
                true
            }
            _ => false,
        }
    }

    fn handle_monster_detonation(&mut self, msg: &GoiTin) {
        let mut r = msg.reader();
        let (Some(mode), Some(category), Some(id), Some(x), Some(y)) =
            (r.read_byte(), r.read_byte(), r.read_short(), r.read_short(), r.read_short())
        else { return };
        let id = i32::from(id);
        let (x, y) = (i32::from(x), i32::from(y));
        if category != CAT_MONSTER { return; }
        let (Some(before), Some(before_time), Some(after), Some(after_time), Some(_), Some(_)) =
            (r.read_byte(), r.read_byte(), r.read_byte(), r.read_byte(), r.read_byte(), r.read_byte())
        else { return };
        if mode == 0 {
            if let Some(monster) = self.game.find_object_mut(id, category).filter(|m| !m.is_remove && !m.is_stop) {
                monster.v_max = 8;
                monster.to_x = x;
                monster.to_y = y;
                monster.pending_monster_cast = None;
                monster.detonate_at_destination = true;
            }
            return;
        }
        if mode != 1 { return; }
        let Some(monster) = self.game.find_object_mut(id, category).filter(|m| !m.is_remove && !m.is_stop)
        else { return };
        let old_position = (monster.x, monster.y);
        monster.x = x;
        monster.y = y;
        monster.y_sort = y + monster.ysai;
        monster.reset_action();
        monster.pending_monster_cast = None;
        monster.detonate_at_destination = after == 3;
        for (index, (kind, duration, (fx, fy))) in [(before, before_time, old_position), (after, after_time, (x, y))].into_iter().enumerate() {
            match kind {
                0 => self.game.effects.add_end_effect(38, fx, fy - 20),
                1 => self.game.effects.set_server_effect(1, (id, category), i16::from(duration), fx, fy),
                2 => self.game.effects.set_server_effect(2, (id, category), i16::from(duration.max(1)), fx, fy),
                3 if index == 0 => self.game.effects.add_end_effect(36, fx, fy),
                _ => {}
            }
        }
    }

    pub fn handle_phase4_menu_command(&mut self, cmd: &LenhGiaoDien) -> bool {
        let index_menu = cmd.index_menu;
        let sub_index = cmd.sub_index;
        let player_target = cmd.player_target.as_deref();
        match index_menu {
            13 => {
                crate::clib::diagnostics::record(format_args!(
                    "area selected cmd=51 map={} from={} to={}",
                    self.load_map.id_map, self.load_map.area + 1, sub_index + 1,
                ));
                crate::net::phase4_service::GoiLenhPhu::send(
                    &self.session,
                    crate::net::phase4_service::GoiLenhPhu::build_change_area(sub_index as i8),
                );
                true
            }
            // Authentic J2ME `GameScreen.doMenu` / `MenuChucNang` / `doMenuAuto` / `PkMenu` / `PlayerContext` commands:
            22 => {
                // Hành trang - Nhân vật (`cmdMyseft`)
                self.game.tab_screen.open_hero_tabs(crate::screen::tab_screen::TAB_INVEN);
                crate::net::global_service::DichVuMang::send_cmd_server(&self.session, 59);
                true
            }
            23 => {
                // Bang hội
                self.game.handle_phase4_quick_menu(3, &self.load_map, self.w, self.h, Some(&self.session));
                true
            }
            24 => {
                // Danh sách Bạn bè
                self.game.handle_phase4_quick_menu(2, &self.load_map, self.w, self.h, Some(&self.session));
                true
            }
            25 => {
                // Bản đồ thế giới
                self.game.handle_phase4_quick_menu(7, &self.load_map, self.w, self.h, Some(&self.session));
                true
            }
            26 => {
                // Đổi Khu vực (`cmdChangeMap` -> opcode 54)
                self.game.handle_phase4_quick_menu(10, &self.load_map, self.w, self.h, Some(&self.session));
                true
            }
            27 => {
                // Sự kiện / Thư mời
                self.game.handle_phase4_quick_menu(1, &self.load_map, self.w, self.h, Some(&self.session));
                true
            }
            28 => {
                self.game.input_dialog.open_single(
                    "Nội dung chat Thế Giới:",
                    "Chat Thế Giới",
                    false,
                    MucDichNhap::ChatWorld,
                    self.w,
                    self.h,
                    self.h_command,
                );
                true
            }
            31 => {
                // Mở Menu Chức năng (`GameScreen.MenuChucNang`)
                self.game.pending_menu_request = Some(crate::screen::game_screen::LoaiMenuGame::ChucNangMenu);
                true
            }
            32 => {
                // Mở Menu Cờ PK (`GameScreen.cmdSetPk`)
                self.game.pending_menu_request = Some(crate::screen::game_screen::LoaiMenuGame::PkMenu);
                true
            }
            33 => {
                // Chọn Cờ PK (`sub_index` = -1 tháo cờ, 0 đồ sát, 1..=5 cờ màu)
                let pk_val = sub_index as i8;
                if self.session.is_connected() {
                    crate::net::phase3_service::GoiLenhGame::send(
                        &self.session,
                        crate::net::phase3_service::GoiLenhGame::build_set_pk(pk_val),
                    );
                } else {
                    self.game.player.type_pk = pk_val;
                    self.game.player.main.type_pk = pk_val;
                }
                true
            }
            34 => {
                // Bật / Tắt Tự động đánh (`Auto`)
                self.game.toggle_auto_fire();
                true
            }
            70..=80 => {
                match index_menu {
                    70 => {
                        if self.game.auto_get_item_enabled {
                            self.game.auto_get_item_enabled = false;
                            self.game.hud.auto_item_active = false;
                            self.save_auto_pickup_settings();
                        } else {
                            self.current_dialog = Some(crate::ui::msg_dialog::HopThongBao::new_auto_get_item(
                                self.game.auto_item_color_filter,
                                self.game.auto_potion_mode,
                                self.game.auto_money_mode,
                                self.w,
                                self.h,
                                self.h_command,
                            ));
                        }
                    }
                    71 => {
                        if self.game.auto_hpmp_enabled {
                            self.game.auto_hpmp_enabled = false;
                            self.game.hud.auto_hpmp_active = false;
                            self.save_auto_hpmp_settings();
                        } else {
                            self.current_dialog = Some(crate::ui::msg_dialog::HopThongBao::new_auto_hpmp(
                                self.game.auto_hp_pct,
                                self.game.auto_mp_pct,
                                self.game.auto_priority_large_first,
                                self.w,
                                self.h,
                                self.h_command,
                            ));
                        }
                    }
                    72 => {
                        let slots = self.game.collect_auto_buff_slots();
                        if slots.is_empty() {
                            self.start_ok_dialog("Nhân vật không có kỹ năng Buff.");
                        } else {
                            self.current_dialog = Some(crate::ui::msg_dialog::HopThongBao::new_auto_buff(
                                slots,
                                self.w,
                                self.h,
                                self.h_command,
                            ));
                        }
                    }
                    73 => {
                        self.game.hud.is_show_info_auto = !self.game.hud.is_show_info_auto;
                        self.save_auto_info_settings();
                    }
                    74 => {
                        let item_id = sub_index as i16;
                        if self.session.is_connected() {
                            crate::net::phase3_service::GoiLenhGame::send(
                                &self.session,
                                crate::net::phase3_service::GoiLenhGame::build_use_potion(item_id),
                            );
                        } else {
                            self.game.player.main.type_mount = (item_id - 62).clamp(0, 4) as i8;
                            self.game.player.main.id_horse = item_id - 62;
                        }
                    }
                    76 => {
                        // Confirmed event shop purchase (`cmdMua` after `diaHoiEvent`)
                        let idx = (sub_index & 0xFFFF) as usize;
                        self.current_dialog = None;
                        if let Some(ref shop) = self.game.inven.active_shop {
                            if let Some(it) = shop.items.get(idx) {
                                if self.session.is_connected() {
                                    crate::net::phase3_service::GoiLenhGame::send(
                                        &self.session,
                                        crate::net::phase3_service::GoiLenhGame::build_buy_item(
                                            shop.id_tab,
                                            it.id as i16,
                                            1,
                                        ),
                                    );
                                }
                            }
                        }
                    }
                    77 => {
                        // Party dialog secondary actions (`sub_index`: 1=Chat nhóm, 2=Giải tán nhóm)
                        match sub_index {
                            1 => {
                                self.game.msg_chat.open_channel("Nhóm");
                            }
                            2 => {
                                if self.session.is_connected() {
                                    crate::net::phase4_service::GoiLenhPhu::send(
                                        &self.session,
                                        crate::net::phase4_service::GoiLenhPhu::build_party(4, ""),
                                    );
                                }
                                self.game.social.party = None;
                            }
                            _ => {}
                        }
                    }
                    78 => {
                        // Confirmed Cường hóa (`Rebuild_Item(2, 0, payment)`: `0 = Xu`, `1 = Ngọc`, `TabRebuildItem.java:385`)
                        if self.session.is_connected() {
                            crate::net::phase4_service::GoiLenhPhu::send(
                                &self.session,
                                crate::net::phase4_service::GoiLenhPhu::build_rebuild_item(2, 0, sub_index as i8),
                            );
                        } else {
                            self.game.rebuild.is_begin_eff = 1;
                            self.game.rebuild.is_next_rebuild = 3;
                            if let Some(ref mut it) = self.game.rebuild.item_re {
                                it.tier = (it.tier + 1).min(15);
                            }
                            self.game.rebuild.content_show = "Chúc mừng cường hóa thành công!".into();
                        }
                    }
                    79 => {
                        // Confirmed Tạo/Nâng cấp Cánh (`Rebuild_Wing(1, is_chetao, 0)`, `TabRebuildItem.java:448`)
                        if self.session.is_connected() {
                            crate::net::phase4_service::GoiLenhPhu::send(
                                &self.session,
                                crate::net::phase4_service::GoiLenhPhu::build_rebuild_wing(1, sub_index, 0),
                            );
                        } else {
                            self.game.rebuild.is_begin_eff = 1;
                            self.game.rebuild.is_next_rebuild = 3;
                            self.game.rebuild.content_show = "Chế tạo Cánh thành công!".into();
                        }
                    }
                    80 => {
                        // Confirmed Chuyển hóa (`Replace_Item(2, 0)`, `ReadMessenge.java:167`)
                        if self.session.is_connected() {
                            crate::net::phase4_service::GoiLenhPhu::send(
                                &self.session,
                                crate::net::phase4_service::GoiLenhPhu::build_replace_item(2, 0),
                            );
                        }
                    }
                    _ => {}
                }
                true
            }
            35 => {
                // Mở Bản đồ nhỏ (`MiniMapFull`)
                self.game.mini_full.open(&self.load_map, self.w, self.h);
                true
            }
            36 => {
                // Mở hộp Tin nhắn (`MsgChat`)
                self.game.msg_chat.is_show = true;
                true
            }
            37 => {
                // Tổ đội (Nhóm): sub_index 0=Xem/Tạo, 5=Rời nhóm
                if sub_index == 5 {
                    if self.session.is_connected() {
                        crate::net::phase4_service::GoiLenhPhu::send(
                            &self.session,
                            crate::net::phase4_service::GoiLenhPhu::build_party(5, ""),
                        );
                    }
                    self.game.social.party = None;
                } else if let Some(ref party) = self.game.social.party {
                    self.current_dialog = Some(crate::ui::msg_dialog::HopThongBao::new_party(
                        party.name_main.clone(),
                        &party.members,
                        self.w,
                        self.h,
                        self.h_command,
                    ));
                } else if self.session.is_connected() {
                    crate::net::phase4_service::GoiLenhPhu::send(
                        &self.session,
                        crate::net::phase4_service::GoiLenhPhu::build_party(sub_index as i8, ""),
                    );
                }
                true
            }
            38 => {
                // Cường hóa / Khảm ngọc
                self.game.handle_phase4_quick_menu(11, &self.load_map, self.w, self.h, Some(&self.session));
                true
            }
            40 => {
                if let Some(target_name) = player_target {
                    match sub_index {
                        0 => {
                            // Xem thông tin trang bị (`cmd 49`)
                            crate::net::phase4_service::GoiLenhPhu::send(
                                &self.session,
                                crate::net::phase4_service::GoiLenhPhu::build_other_player_info(target_name, 0),
                            );
                        }
                        1 => {
                            // Giao dịch (`cmd 36 sub 0`)
                            crate::net::phase4_service::GoiLenhPhu::send(
                                &self.session,
                                crate::net::phase4_service::GoiLenhPhu::build_buy_sell(0, target_name, 0, 0, 0),
                            );
                        }
                        2 => {
                            // Kết bạn (`cmd 35 sub 0`)
                            crate::net::phase4_service::GoiLenhPhu::send(
                                &self.session,
                                crate::net::phase4_service::GoiLenhPhu::build_friend(0, target_name),
                            );
                        }
                        3 => {
                            // Mời vào nhóm (`cmd 48 sub 1`)
                            crate::net::phase4_service::GoiLenhPhu::send(
                                &self.session,
                                crate::net::phase4_service::GoiLenhPhu::build_party(1, target_name),
                            );
                        }
                        4 => {
                            // Trò chuyện riêng (`MsgChat` tab)
                            self.game.info_other.is_show = false;
                            self.game
                                .msg_chat
                                .add_new_chat(target_name, "", "", 0, true, &self.fonts);
                            self.game.msg_chat.is_show = true;
                        }
                        5 => {
                            // Thách đấu (`cmd 68`)
                            crate::net::phase4_service::GoiLenhPhu::send(
                                &self.session,
                                crate::net::phase4_service::GoiLenhPhu::build_thach_dau(0, target_name),
                            );
                        }
                        7 => {
                            if let Some(message) = cmd.store_seller_id.and_then(|seller| {
                                self.game.player_store_request(seller, target_name)
                            }) {
                                if self.session.is_connected() {
                                    GoiLenhPhu::send(&self.session, message);
                                }
                            }
                        }
                        6 if self.game.can_invite_to_clan() => {
                            // Mời vào Bang (`cmd 69 sub 10`)
                            let mut m = GoiTin::new_out(69);
                            m.write_byte(10);
                            m.write_utf(target_name);
                            crate::net::phase4_service::GoiLenhPhu::send(&self.session, m);
                        }
                        _ => {}
                    }
                }
                true
            }
            // NPC Dialogue & Quest commands (`NPC.java` + `MainQuest.java`)
            50 => {
                // NPC primary action (`nameGiaotiep` -> `cmd 23 getlist_from_npc`)
                if self.session.is_connected() {
                    crate::net::phase3_service::GoiLenhGame::send(
                        &self.session,
                        crate::net::phase3_service::GoiLenhGame::build_getlist_from_npc(sub_index as i8),
                    );
                }
                true
            }
            51 => {
                // NPC Quest submenu (`NPC.NhiemVu`): decode both `raw_id` (hi 16) and `wire_id` (lo 16)
                let raw_id = ((sub_index as u32 >> 16) as u16) as i16 as i32;
                let npc_id = (sub_index as u16) as i16 as i32;
                self.game.pending_menu_request = Some(
                    crate::screen::game_screen::LoaiMenuGame::NpcQuestList { npc_id, raw_id },
                );
                true
            }
            52..=55 => {
                let inventory = &self.game.inven;
                let quests = match index_menu {
                    52 => &inventory.quests_available,
                    53 => &inventory.quests_finish,
                    54 => &inventory.quests_doing_main,
                    _ => &inventory.quests_doing_sub,
                };
                let selected = cmd.quest_target.and_then(|target| {
                    quests.iter().find(|quest| (quest.id, quest.is_main) == target)
                });
                if let Some(q) = selected.cloned() {
                    if index_menu >= 54 {
                        let text = if q.str_detail_help.is_empty() { &q.str_short_detail } else { &q.str_detail_help };
                        self.game.add_player_chat_bubble(q.id_npc_to as i32, 2, text, &self.fonts);
                        return true;
                    }
                    let npc_id = if index_menu == 52 { q.id_npc_from as i32 } else { q.id_npc_to as i32 };
                    let steps: Vec<String> = q
                        .str_detail_talk
                        .split('>')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                    if steps.is_empty() {
                        let nhantra = if index_menu == 53 { 1 } else { 0 };
                        let main_sub = if q.is_main { 0 } else { 1 };
                        self.current_dialog = Some(crate::ui::msg_dialog::HopThongBao::new_quest(
                            &q.str_detail_help,
                            &q.name,
                            q.id,
                            nhantra,
                            main_sub,
                            self.w,
                            self.h,
                            self.h_command,
                            &self.fonts,
                            &self.text,
                        ));
                    } else {
                        self.game.active_quest = Some(crate::screen::game_screen::ChuoiNhiemVu {
                            quest: q,
                            npc_id,
                            steps,
                            step_idx: 0,
                        });
                        self.advance_quest_talk_step();
                    }
                } else {
                    self.start_ok_dialog("Nhiệm vụ đã thay đổi. Hãy mở lại danh sách nhiệm vụ của NPC.");
                }
                true
            }
            56 => {
                // Next step in active quest dialogue chain (`MainQuest.commandPointer`)
                self.advance_quest_talk_step();
                true
            }
            57 => {
                // Next step in `Help_From_Server` (`cmd 64`) dialogue chain
                self.advance_server_help_step();
                true
            }
            60 => {
                // Inventory item context menu actions (`(act << 16) | idx`, `TabShopNew.doMenu`)
                let act_code = (sub_index >> 16) & 0xFF;
                let idx = if let Some(target) = cmd.inventory_target {
                    let Some(idx) = self.game.inven.inventory.iter()
                        .position(|item| (item.item_category, item.id) == target)
                    else {
                        self.start_ok_dialog("Vật phẩm đã chọn không còn trong Hành Trang.");
                        return true;
                    };
                    idx
                } else {
                    (sub_index & 0xFFFF) as usize
                };
                let mut touch_flag = self.is_touch;
                match act_code {
                    0 => {
                        let _ = self.game.apply_tab_action(
                            ThaoTacTab::UseInventoryItem { idx },
                            Some(&self.session),
                            &mut touch_flag,
                        );
                    }
                    1 => {
                        if let Some(it) = self.game.inven.inventory.get(idx) {
                            self.game.pending_menu_request =
                                Some(crate::screen::game_screen::LoaiMenuGame::HotkeySlotMenu {
                                    is_skill: false,
                                    id: it.id as i16,
                                    type_potion: it.type_potion,
                                });
                        }
                    }
                    2 => self.open_confirm_sell_dialog(idx),
                    3 => {
                        let _ = self.game.apply_tab_action(
                            ThaoTacTab::DepositChestItem { idx },
                            Some(&self.session),
                            &mut touch_flag,
                        );
                    }
                    4 => {
                        if let Some(it) = self.game.inven.inventory.get(idx).cloned() {
                            self.game.tab_screen.is_show = false;
                            self.game.rebuild_panel.is_show = true;
                            if self.session.is_connected() {
                                crate::net::phase4_service::GoiLenhPhu::send(
                                    &self.session,
                                    crate::net::phase4_service::GoiLenhPhu::build_rebuild_item(
                                        0,
                                        it.id as i16,
                                        it.item_category,
                                    ),
                                );
                            }
                        }
                    }
                    5 => self.open_confirm_delete_dialog(idx),
                    6 | 7 => {
                        let target_col = if act_code == 6 { 0 } else { 1 };
                        let _ = self.game.apply_tab_action(
                            ThaoTacTab::SellMoreItems { color: target_col },
                            Some(&self.session),
                            &mut touch_flag,
                        );
                    }
                    8 => {
                        let _ = self.game.apply_tab_action(
                            ThaoTacTab::DoOtherInventoryItem { idx },
                            Some(&self.session),
                            &mut touch_flag,
                        );
                    }
                    9 => {
                        if let Some(item) = self.game.inven.inventory.get(idx).cloned() {
                            self.open_item_details(&item, Vec::new());
                        }
                    }
                    10 => {
                        self.game.apply_tab_action(
                            ThaoTacTab::DepositPetItem { idx }, Some(&self.session), &mut touch_flag,
                        );
                    }
                    _ => {}
                }
                self.is_touch = touch_flag;
                if let Some(txt) = self.game.pending_dialog_text.take() {
                    self.start_ok_dialog(&txt);
                }
                true
            }
            61 | 110 => {
                use crate::screen::game_screen::LoaiMenuGame;
                if index_menu == 61 {
                    self.current_dialog = None;
                }
                let Some((tab, category, id)) = cmd.shop_item_target else { return true };
                let Some(idx) = self.game.inven.active_shop.as_ref()
                    .filter(|shop| shop.id_tab == tab)
                    .and_then(|shop| shop.items.iter().position(|item| item.item_category == category && item.id == id))
                else {
                    self.start_ok_dialog("Vật phẩm đã chọn không còn trong cửa hàng.");
                    return true;
                };
                let Ok(qty) = i16::try_from(sub_index) else { return true };
                match (index_menu, qty) {
                    (110, 0) => self.open_game_menu(LoaiMenuGame::OpenBuyCustomQty { idx }),
                    (110, 1..=999) => self.open_game_menu(LoaiMenuGame::PromptConfirmBuyShop { idx, qty }),
                    (61, 1..=999) if self.session.is_connected() => {
                        GoiLenhGame::send(&self.session, GoiLenhGame::build_buy_item(tab, id as i16, qty));
                    }
                    _ => {}
                }
                true
            }
            111 => {
                let Some((tab, category, id)) = cmd.shop_item_target else { return true };
                let index = self.game.inven.active_shop.as_ref().filter(|shop| {
                    shop.kind == LoaiCuaHang::OtherPlayer && shop.id_tab == tab && i32::from(shop.id_seller) == sub_index
                }).and_then(|shop| shop.items.iter().position(|item| item.item_category == category && item.id == id));
                if let Some(idx) = index {
                    self.game.apply_tab_action(ThaoTacTab::BuyOtherPlayerShopItem { idx }, Some(&self.session), &mut self.is_touch);
                } else {
                    self.start_ok_dialog("Vật phẩm đã chọn không còn trong quầy.");
                }
                true
            }
            113 => {
                self.current_dialog = None;
                if self.game.is_selling() && !self.game.inven.store_request_pending() && self.session.is_connected() {
                    GoiLenhPhu::send(&self.session, GoiLenhPhu::build_store_close());
                    self.game.inven.begin_store_request();
                }
                true
            }
            112 => {
                if !self.game.tab_screen.is_shop_mode || !self.game.inven.is_own_store() {
                    return true;
                }
                if self.game.inven.store_request_pending() {
                    self.start_ok_dialog("Đang chờ máy chủ cập nhật gian hàng.");
                    return true;
                }
                match sub_index {
                    0 if self.game.inven.store_draft_editable() => {
                        let Some((category, id)) = cmd.inventory_target else { return true };
                        let Ok(item_id) = i16::try_from(id) else { return true };
                        let Some(item) = self.game.inven.store_item(category, item_id) else {
                            self.start_ok_dialog("Vật phẩm đã chọn không còn trong Hành Trang.");
                            return true;
                        };
                        let previous = self.game.inven.store_draft.iter()
                            .find(|offer| offer.category == category && offer.item_id == item_id);
                        let mut labels = vec!["Giá bán (Vàng)".into()];
                        let mut values = vec![previous.map_or_else(String::new, |offer| offer.price.to_string())];
                        if matches!(category, 4 | 7) {
                            labels.push(format!("Số lượng (tối đa {})", item.num_potion));
                            values.push(previous.map_or(1, |offer| offer.quantity).to_string());
                        }
                        self.game.input_dialog.open_multi(&item.display_name(), labels, values, true, "Xác nhận",
                            MucDichNhap::StoreSetPrice { category, item_id }, self.w, self.h, self.h_command);
                    }
                    1 if self.game.inven.store_draft_editable() && !self.game.inven.store_draft.is_empty() => {
                        self.game.input_dialog.open_single("Nhập lời rao bán", "Gian hàng", false,
                            MucDichNhap::StoreOpenShop, self.w, self.h, self.h_command);
                    }
                    2 if self.game.inven.store_draft_editable() => {
                        self.game.inven.store_draft.clear();
                        self.game.inven.refresh_own_store();
                    }
                    3 if self.game.inven.own_store_open => {
                        if self.session.is_connected() {
                            GoiLenhPhu::send(&self.session, GoiLenhPhu::build_store_close());
                            self.game.inven.begin_store_request();
                            self.game.add_info_char("Đang gửi yêu cầu nghỉ bán.");
                        } else {
                            self.start_ok_dialog("Cần kết nối máy chủ để đóng gian hàng.");
                        }
                    }
                    4 if self.game.inven.store_draft_editable() => {
                        self.current_dialog = None;
                        let Some(offer) = cmd.store_offer else { return true };
                        if !self.game.inven.store_offer_is_available(offer) {
                            self.start_ok_dialog("Vật phẩm hoặc số lượng đã thay đổi trong Hành Trang.");
                            return true;
                        }
                        let draft = &mut self.game.inven.store_draft;
                        if let Some(previous) = draft.iter_mut().find(|previous| {
                            previous.category == offer.category && previous.item_id == offer.item_id
                        }) {
                            *previous = offer;
                        } else if draft.len() < crate::model::item::MAX_STORE_OFFERS {
                            draft.push(offer);
                        } else {
                            self.start_ok_dialog("Gian hàng đã đạt giới hạn số món.");
                            return true;
                        }
                        self.game.inven.refresh_own_store();
                        self.game.add_info_char("Đã thêm vật phẩm vào gian hàng.");
                    }
                    5 => {
                        if let Some(item) = self.game.inven.active_shop.as_ref().and_then(|shop| {
                            shop.items.iter().find(|item| cmd.inventory_target == Some((item.item_category, item.id)))
                        }).cloned() {
                            self.open_item_details(&item, Vec::new());
                        }
                    }
                    _ => {}
                }
                true
            }
            62 | 63 | 65 => {
                if index_menu != 65 {
                    self.current_dialog = None;
                }
                let index = cmd.inventory_target.and_then(|target| {
                    self.game.inven.inventory.iter()
                        .position(|item| (item.item_category, item.id) == target)
                });
                if let Some(idx) = index {
                    let action = match index_menu {
                        62 => ThaoTacTab::SellInventoryItem { idx },
                        63 => ThaoTacTab::DeleteInventoryItem { idx },
                        65 => ThaoTacTab::EquipToSlot { inv_idx: idx, equip_slot: sub_index as u8 },
                        _ => unreachable!(),
                    };
                    self.game.apply_tab_action(action, Some(&self.session), &mut self.is_touch);
                } else {
                    self.start_ok_dialog("Vật phẩm đã chọn không còn trong Hành Trang.");
                }
                true
            }
            66 => {
                self.current_dialog = None;
                if self.game.clan_menu_role(sub_index).is_some_and(|role| role != 127) && self.session.is_connected() {
                    let leave = crate::net::phase4_service::GoiLenhPhu::build_clan_utf(18, &self.game.player.main.name);
                    crate::net::phase4_service::GoiLenhPhu::send(&self.session, leave);
                    self.game.clan_screen.is_show = false;
                }
                true
            }
            67 => {
                let pet = cmd.pet_food_target.as_ref().and_then(|target| target.wire_target(&self.game.inven));
                let food = cmd.inventory_target.filter(|&(category, id)| {
                    self.game.inven.find_inventory(category, id).is_some()
                });
                if let (Some(pet), Some((category, food_id))) = (pet, food) {
                    if self.session.is_connected() {
                        let message = GoiLenhPhu::build_pet_feed(pet, food_id as i16, category);
                        GoiLenhPhu::send(&self.session, message);
                    }
                } else {
                    self.start_ok_dialog("Thú cưng hoặc thức ăn đã chọn không còn trong danh sách.");
                }
                true
            }
            68 => {
                if let Some(target) = cmd.pet_food_target.as_ref().filter(|target| target.wire_target(&self.game.inven).is_some()) {
                    self.open_game_menu(LoaiMenuGame::PickPetFood(target.clone()));
                } else {
                    self.start_ok_dialog("Thú cưng đã chọn không còn trang bị.");
                }
                true
            }
            69 => {
                let idx = cmd.inventory_target.and_then(|target| {
                    self.game.inven.chest.iter().position(|item| (item.item_category, item.id) == target)
                });
                if let Some(idx) = idx {
                    if sub_index == 1 {
                        let item = self.game.inven.chest[idx].clone();
                        self.open_item_details(&item, Vec::new());
                    } else if sub_index == 0 {
                        self.game.apply_tab_action(
                            ThaoTacTab::WithdrawChestItem { idx },
                            Some(&self.session),
                            &mut self.is_touch,
                        );
                    }
                } else {
                    self.start_ok_dialog("Vật phẩm đã chọn không còn trong Rương đồ.");
                }
                true
            }
            101 | 102 => {
                if let Ok(id) = i16::try_from(sub_index) {
                    let action = if index_menu == 102 {
                        ThaoTacTab::OpenSkillHotkeyMenu { skill_id: id }
                    } else if let Ok(skill_id) = i8::try_from(id) {
                        ThaoTacTab::PromptSkillPoint { skill_id }
                    } else {
                        return true;
                    };
                    self.game.apply_tab_action(action, Some(&self.session), &mut self.is_touch);
                }
                true
            }
            103 => {
                if let Ok(id) = i8::try_from(sub_index) {
                    if id > 0 && self.game.skills.get_skill(sub_index).is_some() && self.session.is_connected() {
                        GoiLenhGame::send(&self.session, GoiLenhGame::build_add_base_skill_point(2, id, None));
                    }
                }
                true
            }
            104 => {
                if let Some(item) = self.game.inven.active_shop.as_ref()
                    .filter(|shop| i32::from(shop.id_tab) == sub_index)
                    .and_then(|shop| shop.items.iter().find(|item| {
                        cmd.inventory_target == Some((item.item_category, item.id))
                    })).cloned()
                {
                    self.open_item_details(&item, Vec::new());
                }
                true
            }
            105 => {
                if let Some(idx) = self.game.inven.pet_container.iter()
                    .position(|item| cmd.inventory_target == Some((item.item_category, item.id)))
                {
                    self.game.apply_tab_action(ThaoTacTab::WithdrawPetItem { idx }, Some(&self.session), &mut self.is_touch);
                }
                true
            }
            106 => {
                self.open_game_menu(crate::screen::game_screen::LoaiMenuGame::MapChart);
                true
            }
            116 => {
                let current = self.current_dialog.as_ref().is_some_and(|dialog| dialog.cmd_list.iter().any(|action| {
                    action.index_menu == 116 && action.sub_index == sub_index
                        && action.bulk_sale_targets == cmd.bulk_sale_targets
                }));
                if !current { return true; }
                self.current_dialog = None;
                if !self.game.tab_screen.is_shop_mode || self.game.inven.active_shop.is_none() { return true; }
                for target in cmd.bulk_sale_targets.iter().flatten() {
                    let index = self.game.inven.inventory.iter().position(|item| {
                        (item.item_category, item.id) == *target && item.item_category == 3
                            && i32::from(item.color_name_item) == sub_index && item.tier == 0
                    });
                    if let Some(idx) = index {
                        self.game.apply_tab_action(ThaoTacTab::SellInventoryItem { idx }, Some(&self.session), &mut self.is_touch);
                    }
                }
                true
            }
            114 => {
                if let Some((kind, id, count)) = cmd.point_target {
                    self.current_dialog = None;
                    self.game.spend_confirmed_points(kind, id, count, Some(&self.session));
                }
                true
            }
            115 => {
                use crate::screen::social_screens::ThaoTacBang;
                if let (Some(clan_id), Some(action)) = (cmd.clan_target, ThaoTacBang::from_menu_index(sub_index)) {
                    if self.game.clan_screen.is_show && self.game.clan_menu_role(clan_id)
                        .is_some_and(|role| action.allowed_for_role(role)) {
                        self.game.apply_clan_action(action, Some(&self.session), self.w, self.h);
                    }
                }
                true
            }
            107 | 108 => {
                let Some((id, is_main)) = cmd.quest_target else { return true };
                let Some(_quest) = self.game.inven.journal_quests(false).find(|quest| quest.id == id && quest.is_main == is_main)
                    else { return true };
                if index_menu == 107 {
                    self.open_game_menu(crate::screen::game_screen::LoaiMenuGame::ConfirmCancelQuest { id, is_main });
                } else {
                    self.current_dialog = None;
                    if self.session.is_connected() {
                        GoiLenhGame::send(&self.session, GoiLenhGame::build_quest(id, i8::from(!is_main), 2));
                    }
                }
                true
            }
            109 => {
                self.open_skill_readout(sub_index);
                true
            }
            64 => {
                // Hotkey slot picker (`"Ô số 1..5"`, `TabShopNew.java:812`)
                let slot = (sub_index.max(0) as usize).min(4);
                if let Some((is_skill, id, type_potion)) = self.game.pending_hotkey_assign.take() {
                    let mut touch_flag = self.is_touch;
                    if is_skill && self.game.skills.can_assign_skill(i32::from(id)) {
                        let _ = self.game.apply_tab_action(
                            ThaoTacTab::AssignSkillHotkey { skill_id: id, slot },
                            Some(&self.session),
                            &mut touch_flag,
                        );
                    } else if is_skill {
                        return true;
                    } else if slot == 2 {
                        // Exact J2ME rule: center slot 3 (`index 2`) is reserved for attack/interact skill!
                        self.start_ok_dialog("Không thể gán vật phẩm vào Ô số 3!");
                    } else {
                        let _ = self.game.apply_tab_action(
                            ThaoTacTab::AssignItemHotkey {
                                item_id: id,
                                type_potion,
                                slot,
                            },
                            Some(&self.session),
                            &mut touch_flag,
                        );
                        self.game
                            .add_info_char(format!("Đã gán vật phẩm vào Ô số {}", slot + 1));
                    }
                    self.is_touch = touch_flag;
                    self.save_hotkey_assignment();
                }
                true
            }
            _ => false,
        }
    }

    pub fn advance_quest_talk_step(&mut self) {
        let Some(mut chain) = self.game.active_quest.take() else {
            return;
        };
        if chain.step_idx >= chain.steps.len() {
            let q = chain.quest;
            let main_sub = if q.is_main { 0 } else { 1 };
            let nhantra = if q.kind_state == 1 { 1 } else { 0 };
            if q.type_quest == 3 && nhantra == 0 {
                if self.session.is_connected() {
                    crate::net::phase3_service::GoiLenhGame::send(
                        &self.session,
                        crate::net::phase3_service::GoiLenhGame::build_quest(q.id, main_sub, 1),
                    );
                }
            } else {
                let help = if q.str_detail_help.trim().is_empty() {
                    &q.name
                } else {
                    &q.str_detail_help
                };
                self.current_dialog = Some(crate::ui::msg_dialog::HopThongBao::new_quest(
                    help,
                    &q.name,
                    q.id,
                    nhantra,
                    main_sub,
                    self.w,
                    self.h,
                    self.h_command,
                    &self.fonts,
                    &self.text,
                ));
            }
            return;
        }

        let raw_step = chain.steps[chain.step_idx].clone();
        chain.step_idx += 1;
        let is_player_speaking = raw_step.starts_with('0');
        let clean_text = if raw_step.starts_with('0') || raw_step.starts_with('1') {
            raw_step[1..].trim().to_string()
        } else {
            raw_step
        };
        let (speaker_name, big_ava, type_obj, speaker_id) = if is_player_speaking {
            (
                self.game.player.main.name.clone(),
                -1,
                CAT_PLAYER,
                self.game.player.main.id,
            )
        } else {
            let npc_info = self
                .game
                .vec_players
                .iter()
                .find(|o| o.is_npc_actor() && (o.id == chain.npc_id || o.get_npc_wire_id() as i32 == chain.npc_id))
                .map(|o| (o.name.clone(), o.id_big_avatar))
                .unwrap_or_else(|| ("NPC".into(), -1));
            (npc_info.0, npc_info.1, 2, chain.npc_id)
        };
        self.game.active_quest = Some(chain);
        self.current_dialog = None;
        let next_cmd = LenhGiaoDien::new("Tiếp", 56, 0, NoiNhanLenh::GameScreen);
        self.menu2.start_at_npc(
            vec![next_cmd],
            &clean_text,
            &speaker_name,
            speaker_id,
            big_ava,
            type_obj,
            true,
            0,
            self.w,
            self.h,
            self.h_command,
            self.is_touch,
            &self.fonts,
            &self.text,
        );
    }

    pub fn advance_server_help_step(&mut self) {
        if self.game.server_help_idx >= self.game.server_help_steps.len() {
            self.game.server_help_steps.clear();
            self.game.server_help_idx = 0;
            self.menu2.do_close_menu();
            return;
        }
        let step_txt = self.game.server_help_steps[self.game.server_help_idx].clone();
        self.game.server_help_idx += 1;
        let npc_id = self.game.server_help_npc;
        let (speaker_name, big_ava, type_obj) = self
            .game
            .vec_players
            .iter()
            .find(|o| o.is_npc_actor() && (o.id == npc_id || o.get_npc_wire_id() as i32 == npc_id))
            .map(|o| {
                let spk = if !o.name.is_empty() {
                    o.name.clone()
                } else {
                    o.name_giaotiep.clone()
                };
                (spk, o.id_big_avatar, o.type_object)
            })
            .unwrap_or_else(|| ("Hướng dẫn".into(), -1, 2));
        let lbl = if self.game.server_help_idx >= self.game.server_help_steps.len() {
            self.text.close
        } else {
            "Tiếp"
        };
        let next_cmd = LenhGiaoDien::new(lbl, 57, npc_id, NoiNhanLenh::GameScreen);
        self.current_dialog = None;
        self.menu2.start_at_npc(
            vec![next_cmd],
            &step_txt,
            &speaker_name,
            npc_id,
            big_ava,
            type_obj,
            true,
            2,
            self.w,
            self.h,
            self.h_command,
            self.is_touch,
            &self.fonts,
            &self.text,
        );
    }
}
