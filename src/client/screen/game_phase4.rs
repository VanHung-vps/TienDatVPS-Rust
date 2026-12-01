use crate::clib::m_font::{BoPhongChu, ALIGN_CENTER, ALIGN_LEFT, ALIGN_RIGHT};
use crate::clib::m_graphics::{DoHoa, HCENTER, LEFT, TOP, VCENTER};
use crate::clib::m_system::current_time_millis;
use crate::clib::session_me::PhienMang;
use crate::game_objects::char_part_info::KhoAnhBoPhan;
use crate::game_objects::main_object::{KhoAnhGame, CAT_PLAYER};
use crate::map::load_map::BanDo;
use crate::model::av_main::{GiaoDienNen, TaiNguyenGiaoDien};
use crate::model::item::LoaiCuaHang;
use crate::model::social::LoaiSuKien;
use crate::net::phase3_service::GoiLenhGame;
use crate::net::phase4_service::GoiLenhPhu;
use crate::screen::game_screen::{LoaiMenuGame, ManChoi};
use crate::screen::info_other_player::{ThaoTacXemNick, XemTruocPet, VIEW_OTHER};
use crate::screen::rebuild::ThaoTacRen;
use crate::screen::social_screens::{
    ThaoTacMuaBan, ThaoTacBang, ThaoTacSuKien, ThaoTacMoLy, ThaoTacMayChu,
};
use crate::ui::input_dialog::{parse_buy_quantity, ThaoTacNhap, MucDichNhap};

impl ManChoi {
    /// `PaintInfoGameScreen.loadPaintInfo/loadImagePointer`: below the HP/MP bar.
    fn mailbox_position(&self) -> (i32, i32) {
        (if self.hud.is_touch_controls { 45 } else { 70 }, 45)
    }

    pub fn any_phase4_overlay_open(&self) -> bool {
        self.input_dialog.is_show
            || self.world_map.is_show
            || self.mini_full.is_show
            || self.info_other.is_show
            || self.rebuild_panel.is_show
            || self.clan_screen.is_show
            || self.buy_sell_screen.is_show
            || self.event_screen.is_show
            || self.lottery_screen.is_show
            || self.server_list_screen.is_show
    }

    pub fn resize_phase4(&mut self, w: i32, h: i32) {
        self.mini_full.resize(w, h);
        self.world_map.resize(w, h);
        self.info_other.resize(w, h, self.hud.is_touch_controls);
        self.rebuild_panel.resize(w, h);
        self.clan_screen.resize(w, h);
        self.buy_sell_screen.resize(w, h);
        self.event_screen.resize(w, h);
        self.lottery_screen.resize(w, h);
        self.server_list_screen.resize(w, h);
    }

    pub fn update_phase4(&mut self, map: &BanDo, w: i32, h: i32, fonts: &BoPhongChu, game_tick: i32) {
        self.clan_screen.update_content(&self.social, fonts);
        self.event_screen.scroll_by(0, self.social.events.len());
        self.event_screen.id_select = self.event_screen.id_select.min(self.social.events.len());
        let list_len = if self.social.server_list_kind == 0 && self.social.server_list_entries.is_empty() {
            self.social.friends.len()
        } else { self.social.server_list_entries.len() };
        self.server_list_screen.scroll_by(0, list_len);
        self.server_list_screen.id_select = self.server_list_screen.id_select.min(list_len.saturating_sub(1));
        if !self.rebuild.data_wing.is_empty() {
            self.rebuild.num_wing_material_inven = self.rebuild.data_wing.iter().map(|row| {
                self.inven.inventory.iter().filter(|item| item.item_category == 7 && item.id == i32::from(row.id))
                    .map(|item| i32::from(item.num_potion).max(0)).sum()
            }).collect();
        }
        self.rebuild.update();
        self.mini_full.update(map);
        self.world_map.update(game_tick);
        self.lottery_screen.update();
        self.lottery_screen.reward_count = self.social.lottery_rewards.len();
        self.input_dialog.update(fonts);
        let live_actors: Vec<crate::effect::AnhNhanVat> = std::iter::once(&self.player.main).chain(self.vec_players.iter()).map(Into::into).collect();
        for pet in self.pet.iter_mut().chain(self.vec_players.iter_mut().filter_map(|o| o.companion.as_mut())) {
            pet.refresh_attack_targets(&live_actors);
        }
        if let Some(ref mut p) = self.pet {
            p.update(self.player.main.x, self.player.main.y, self.player.main.v_max, map);
        }
        let attacks: Vec<_> = self.pet.iter_mut().chain(self.vec_players.iter_mut().filter_map(|o| o.companion.as_mut()))
            .filter_map(|pet| pet.take_attack_effect()).collect();
        for (attack, pet) in attacks {
            let Some(owner) = self.combat_actor(attack.owner, CAT_PLAYER) else { continue };
            let targets: Vec<_> = attack.targets.iter().filter_map(|(target, _)| self.combat_actor(target.id, target.category)).collect();
            for (target, show) in &attack.targets {
                if *show > 0 && self.combat_actor(target.id, target.category).is_some() {
                    self.effects.add_num(format!("-{show}"), target.x, target.y - target.height, 2);
                }
            }
            match attack.kind {
                0 | 1 => {
                    self.effects.add_end_effect(if attack.kind == 0 { 10 } else { 51 }, pet.x, pet.y - if attack.kind == 1 { 8 } else { 0 });
                    for target in targets { self.effects.add_attack_cast(if attack.kind == 0 { 89 } else { 92 }, owner, &[target], (w, h)); }
                }
                2 => self.effects.add_attack_cast(50, pet, &targets, (w, h)),
                3 | 4 => self.effects.add_attack_cast(if attack.kind == 3 { 91 } else { 90 }, pet, &targets, (w, h)),
                5 => { let center = crate::effect::AnhNhanVat { y: pet.y - 20, ..pet }; self.effects.add_attack_cast(81, center, &[center], (w, h)); }
                _ => {},
            }
        }
        self.weather_wind.update(game_tick);
        let camera = (self.camera_main.x_cam, self.camera_main.y_cam);
        for weather in &mut self.weathers {
            let count = weather.update(w, h, camera, &self.weather_wind, current_time_millis());
            if count > 0 {
                let caster: crate::effect::AnhNhanVat = (&self.player.main).into();
                let targets: Vec<_> = (0..count).map(|_| crate::effect::AnhNhanVat {
                    x: camera.0 + 20 + crate::model::cres::random_int(w * 5 / 4),
                    y: camera.1 + 20 + crate::model::cres::random_int(h * 5 / 4),
                    height: 0, ..caster
                }).collect();
                self.effects.add_attack_cast(86, caster, &targets, (w, h));
            }
        }
        self.weathers.retain(|weather| !weather.finished());
        self.screen_shake_ticks = self.screen_shake_ticks.max(std::mem::take(&mut self.effects.screen_shake_request));
        if self.screen_shake_ticks > 0 {
            self.screen_shake_ticks -= 1;
        }
        if let Some((_, end_ms)) = self.countdown {
            if current_time_millis() >= end_ms {
                self.countdown = None;
            }
        }
        if self.social.trade.active && !self.buy_sell_screen.is_show {
            self.buy_sell_screen.is_show = true;
        } else if !self.social.trade.active && self.buy_sell_screen.is_show {
            self.buy_sell_screen.is_show = false;
        }
        if self.social.trade.active {
            self.buy_sell_screen.update(&self.social.trade, &self.inven);
        } else {
            self.close_trade_input();
        }
    }

    pub(crate) fn close_trade_input(&mut self) {
        if matches!(self.input_dialog.purpose, MucDichNhap::TradeChat { .. } | MucDichNhap::TradeGold) {
            self.input_dialog.is_show = false;
            self.input_dialog.fields.clear();
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn paint_phase4_overlays(
        &mut self,
        g: &mut DoHoa,
        map: &BanDo,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        parts: &mut KhoAnhBoPhan,
        world_imgs: &mut KhoAnhGame,
        session: Option<&PhienMang>,
        w: i32,
        h: i32,
        game_tick: i32,
        low_graphic: bool,
        show_item_details: bool,
    ) {
        if !self.tab_screen.is_show && !self.msg_chat.is_show {
            for wf in &self.weathers {
                wf.paint(g, (self.camera_main.x_cam, self.camera_main.y_cam), w);
            }
            g.reset_trans();
            if let Some((col, fx, fy, fw, fh, full)) = self.flash_rect {
                g.set_color(col);
                if full {
                    g.fill_rect(0, 0, w, h, false);
                } else {
                    g.fill_rect(fx, fy, fw, fh, false);
                }
            }

            // Top-left compact party strip below MENU & chat icons (`y = 104`)
            if let Some(ref party) = self.social.party {
                let mut py = 104;
                for mem in party.members.iter().take(4) {
                    if mem.name == self.player.main.name {
                        continue;
                    }
                    g.fill_rect_alpha(4, py, 86, 15, 0x8800_0000);
                    fonts.tahoma_7_white.draw_string(g, &mem.name, 7, py + 1, ALIGN_LEFT, false);
                    let bw = ((mem.hp as i64 * 40) / mem.max_hp.max(1) as i64).clamp(1, 40) as i32;
                    g.set_color(-2994885);
                    g.fill_rect(46, py + 5, bw, 4, false);
                    py += 16;
                }
            }

            // Server arena/dungeon countdown badge below target focus card
            if let Some((ref label, end_ms)) = self.countdown {
                let rem = ((end_ms - current_time_millis()) / 1000).max(0);
                let txt = format!("{label}: {}:{:02}", rem / 60, rem % 60);
                g.fill_rect_alpha(w / 2 - 58, 36, 116, 15, 0xA000_0000);
                fonts.tahoma_7b_yellow.draw_string(g, &txt, w / 2, 38, ALIGN_CENTER, false);
            }
            let now = current_time_millis();
            if self.social.arena_teams.iter().any(Option::is_some) {
                let title = format!("Đấu trường  ·  Hạ gục {}", self.social.arena_kills);
                fonts.tahoma_7b_yellow.draw_string(g, &title, w / 2, 54, ALIGN_CENTER, false);
                let teams = self.social.arena_teams.iter().enumerate().filter_map(|(i, state)| {
                    state.map(|(houses, players)| format!("{}  {houses}/{players}", i + 1))
                }).collect::<Vec<_>>().join("   ");
                fonts.tahoma_7_white.draw_string(g, &teams, w / 2, 67, ALIGN_CENTER, false);
                if self.social.arena_structure_destroyed {
                    fonts.tahoma_7_orange.draw_string(g, "Công trình đã bị phá", w / 2, 80, ALIGN_CENTER, false);
                }
                if let Some(seconds) = self.social.arena_countdown.checked_sub(now).filter(|ms| *ms > 0) {
                    let seconds = seconds / 1000;
                    fonts.tahoma_7_white.draw_string(g, &format!("{}:{:02}", seconds / 60, seconds % 60), w / 2, 93, ALIGN_CENTER, false);
                }
            }
            if self.social.duel_until_ms > now {
                let remain = (self.social.duel_until_ms - now + 999) / 1000;
                fonts.tahoma_7b_yellow.draw_string(g, &format!("Thách đấu {remain}s"), w / 2, 53, ALIGN_CENTER, false);
            }
            if let Some((left, right)) = self.social.duel_players {
                for (side, id) in [left, right].into_iter().enumerate().filter(|(_, id)| *id >= 0) {
                    let actor = if i32::from(id) == self.player.main.id {
                        Some(&self.player.main)
                    } else {
                        self.vec_players.iter().find(|actor| actor.id == i32::from(id) && actor.type_object == CAT_PLAYER)
                    };
                    if let Some(actor) = actor {
                        let x = if side == 0 { w / 4 } else { w * 3 / 4 };
                        let label = format!("{}  {}/{}", actor.name, actor.hp, actor.max_hp);
                        let label = fonts.tahoma_7_white.fit_width(&label, w / 2 - 6);
                        fonts.tahoma_7_white.draw_string(g, &label, x, 69, ALIGN_CENTER, false);
                    }
                }
            }
            if (83..=87).contains(&map.id_map) {
                let mut y = 51;
                if let Some((icon, name)) = &self.social.castle_clan {
                    let name = fonts.tahoma_7b_yellow.fit_width(name, w - 36);
                    fonts.tahoma_7b_yellow.draw_string(g, &name, w / 2, y, ALIGN_CENTER, false);
                    if let Some(icon) = i16::try_from(*icon).ok().and_then(|id| world_imgs.get_clan_icon(id, session)) {
                        let name_half_width = fonts.tahoma_7b_yellow.get_width(&name) / 2;
                        g.draw_image(icon, w / 2 + name_half_width + 12, y + 6, HCENTER | VCENTER, false);
                    }
                    y += 14;
                }
                for (label, end) in self.social.castle_timers.iter().filter(|(_, end)| *end > now).take(4) {
                    let sec = (end - now + 999) / 1000;
                    let text = format!("{label} {}:{:02}", sec / 60, sec % 60);
                    let text = fonts.tahoma_7_white.fit_width(&text, w - 8);
                    fonts.tahoma_7_white.draw_string(g, &text, w / 2, y, ALIGN_CENTER, false);
                    y += 13;
                }
                for line in self.social.castle_notice.iter().take(4) {
                    let line = fonts.tahoma_7_white.fit_width(line, w - 8);
                    fonts.tahoma_7_white.draw_string(g, &line, w / 2, y, ALIGN_CENTER, false);
                    y += 13;
                }
            }

            // GameScreen.paint uses imgMess here; fraEvent belongs to the event list.
            if self.social.unread_events > 0 {
                let (x, y) = self.mailbox_position();
                if let Some(envelope) = &assets.img_mess {
                    g.draw_image(envelope, x, y, LEFT | TOP, false);
                }
                let count = if self.social.unread_events > 20 { "20+".into() } else { self.social.unread_events.to_string() };
                GiaoDienNen::font_3d_white(g, fonts, &count, x + 17, y - 1, ALIGN_LEFT);
            }
        }
        g.reset_trans();

        // Modal / overlay windows rendered strictly in foreground z-order
        self.mini_full.paint(
            g,
            map,
            assets,
            fonts,
            &self.player.main,
            &self.vec_players,
            self.social.party.as_ref(),
            w,
            game_tick,
        );
        self.world_map.paint(g, assets, fonts, game_tick);
        self.rebuild_panel.paint(g, assets, fonts, &self.rebuild, &mut self.inven, game_tick, low_graphic);
        self.clan_screen.paint(g, assets, fonts, &self.social, low_graphic, world_imgs, session, game_tick);
        self.buy_sell_screen.paint(
            g,
            assets,
            fonts,
            &self.player.main.name,
            &mut self.inven,
            &self.social.trade,
            game_tick,
            low_graphic,
        );
        self.buy_sell_screen.paint_chat(g, fonts, self.effects.popup_corner.as_ref(), self.effects.popup_tail.as_ref());
        self.event_screen.paint(g, assets, fonts, &self.social, &self.msg_chat.inbox_preview, game_tick, low_graphic);
        self.lottery_screen.paint(g, assets, fonts, &mut self.inven, &self.social, game_tick, low_graphic);
        self.server_list_screen.paint(g, assets, fonts, &self.social, low_graphic, parts, world_imgs, session, game_tick);
        self.info_other.paint(
            g,
            assets,
            fonts,
            parts,
            world_imgs,
            &mut self.inven,
            session,
            game_tick,
            low_graphic,
            show_item_details && !self.input_dialog.is_show,
        );
        self.input_dialog.paint(g, assets, fonts, low_graphic, w, h);
        let _ = ALIGN_RIGHT;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn handle_phase4_pointer(
        &mut self,
        px: i32,
        py: i32,
        map: &BanDo,
        w: i32,
        h: i32,
        session: Option<&PhienMang>,
        fonts: &BoPhongChu,
    ) -> bool {
        if self.input_dialog.is_show {
            if let ThaoTacNhap::Submitted { purpose, values } = self.input_dialog.handle_click(px, py) {
                self.submit_input_dialog(purpose, values, session, fonts);
            }
            return true;
        }
        if self.info_other.is_show {
            let act = self.info_other.handle_click(px, py, fonts, &self.inven);
            self.apply_info_other_action(act, session);
            return true;
        }
        if self.server_list_screen.is_show {
            let act = self.server_list_screen.handle_click(px, py, &self.social);
            self.apply_server_list_action(act, session);
            return true;
        }
        if self.lottery_screen.is_show {
            let act = self.lottery_screen.handle_click(px, py);
            self.apply_lottery_action(act, session);
            return true;
        }
        if self.event_screen.is_show {
            let action = self.event_screen.handle_click(px, py, self.social.events.len());
            self.apply_event_list_action(action);
            return true;
        }
        if self.buy_sell_screen.is_show {
            let act = self.buy_sell_screen.handle_click(px, py, &self.social.trade, &self.inven, fonts, self.player.main.clazz);
            self.apply_buy_sell_action(act, session, w, h);
            return true;
        }
        if self.clan_screen.is_show {
            let mode = self.social.viewed_clan_mode;
            let act = self.clan_screen.handle_click(px, py, mode);
            self.apply_clan_action(act, session, w, h);
            return true;
        }
        if self.rebuild_panel.is_show {
            let act = self.rebuild_panel.handle_click(px, py, &self.rebuild);
            self.apply_rebuild_action(act, session);
            return true;
        }
        if self.world_map.is_show {
            self.world_map.handle_pointer_down(px, py);
            return true;
        }
        if self.mini_full.is_show {
            self.mini_full.handle_key_or_click();
            return true;
        }

        // In-game top HUD badges ONLY when no full-screen tab / chat modal is covering them!
        if !self.tab_screen.is_show && !self.msg_chat.is_show && !self.chat_bar.is_show {
            // Same 24x20 envelope hit area as PaintInfoGameScreen.updatePointer.
            let (x, y) = self.mailbox_position();
            if self.social.unread_events > 0 && px >= x - 4 && px <= x + 20 && py >= y - 4 && py <= y + 16 {
                self.event_screen.is_show = true;
                return true;
            }

            // Top-right MiniMap box tap -> animate open MiniMapFullState
            if px >= w - 82 && py <= 68 {
                self.mini_full.open(map, w, h);
                return true;
            }
        }

        false
    }

    pub fn handle_phase4_key(&mut self, code: u32, session: Option<&PhienMang>, fonts: &BoPhongChu, w: i32, h: i32) -> bool {
        if self.input_dialog.is_show {
            if let ThaoTacNhap::Submitted { purpose, values } = self.input_dialog.handle_key(code, fonts) {
                self.submit_input_dialog(purpose, values, session, fonts);
            }
            return true;
        }
        if self.info_other.is_show {
            let act = self.info_other.handle_key(code);
            self.apply_info_other_action(act, session);
            return true;
        }
        if self.server_list_screen.is_show {
            let act = self.server_list_screen.handle_key(code, &self.social);
            self.apply_server_list_action(act, session);
            return true;
        }
        if self.lottery_screen.is_show {
            let action = self.lottery_screen.handle_key(code);
            self.apply_lottery_action(action, session);
            return true;
        }
        if self.event_screen.is_show {
            let action = self.event_screen.handle_key(code, self.social.events.len());
            self.apply_event_list_action(action);
            return true;
        }
        if self.buy_sell_screen.is_show {
            let act = self.buy_sell_screen.handle_key(code, &self.social.trade, self.inven.inventory.len());
            self.apply_buy_sell_action(act, session, w, h);
            return true;
        }
        if self.clan_screen.is_show {
            let act = self.clan_screen.handle_key(code);
            self.apply_clan_action(act, session, w, h);
            return true;
        }
        if self.rebuild_panel.is_show {
            let act = self.rebuild_panel.handle_key(code);
            self.apply_rebuild_action(act, session);
            return true;
        }
        if self.world_map.is_show {
            return self.world_map.handle_key(code);
        }
        if self.mini_full.is_show {
            return self.mini_full.handle_key_or_click();
        }
        false
    }

    pub fn handle_phase4_quick_menu(&mut self, idx: usize, map: &BanDo, w: i32, h: i32, session: Option<&PhienMang>) {
        // Indices match `HudState::quick_bar_geometry` (`Menu2.setAt_Quick`):
        // 0: Ngựa, 1: SựKiện, 2: BạnBè, 3: Bang, 4: Nhóm, 5: Auto, 6: Cờ PK, 7: BảnĐồ, 8: Thoát, 9: Chạm/Phím, 13: Đồ sát
        let live = session.filter(|s| s.is_connected());
        match idx {
            0 => {
                // Ngựa / Thú cưỡi (`Menu2.java:964-982` + `GameScreen.doMenuUseNgua`):
                if self.player.main.type_mount != -1 || self.player.main.id_horse != -1 {
                    if let Some(s) = live {
                        let mut m = crate::clib::session_me::GoiTin::new_out(-97);
                        m.write_byte(-1);
                        GoiLenhPhu::send(s, m);
                    } else {
                        self.player.main.type_mount = -1;
                        self.player.main.id_horse = -1;
                    }
                } else {
                    let mounts: Vec<(i16, String)> = self
                        .inven
                        .inventory
                        .iter()
                        .filter(|it| it.item_category == 4 && matches!(it.id, 62..=66))
                        .map(|it| (it.id as i16, it.display_name()))
                        .collect();
                    if mounts.is_empty() {
                        self.pending_dialog_text = Some("Bạn không có ngựa trong hành trang.".into());
                    } else {
                        self.pending_menu_request = Some(crate::screen::game_screen::LoaiMenuGame::MountPicker { mounts });
                    }
                }
            }
            1 => {
                // Sự kiện
                if self.social.events.is_empty() && live.is_none() {
                    self.social.seed_demo_social();
                }
                self.event_screen.is_show = true;
            }
            2 => {
                // Bạn bè
                if let Some(s) = live {
                    self.social.server_list_open = true;
                    GoiLenhPhu::send(s, GoiLenhPhu::build_friend(4, ""));
                } else {
                    self.social.seed_demo_social();
                    self.social.server_list_kind = 0;
                    self.social.server_list_title = "Danh sách Bạn bè".into();
                    self.social.server_list_entries = self.social.friends.clone();
                    self.server_list_screen.is_show = true;
                }
            }
            3 => self.open_own_clan(session),
            4 => {
                // Nhóm (Tổ đội): Java opens `MsgDialog.setinfoParty()` directly when already in a party
                if let Some(s) = live {
                    GoiLenhPhu::send(s, GoiLenhPhu::build_party(0, ""));
                }
                if self.social.party.is_some() {
                    self.pending_menu_request = Some(crate::screen::game_screen::LoaiMenuGame::PartyDialog);
                } else {
                    self.pending_menu_request = Some(crate::screen::game_screen::LoaiMenuGame::PartyMenu);
                }
            }
            5 => {
                // Auto
                self.pending_menu_request = Some(crate::screen::game_screen::LoaiMenuGame::AutoMenu);
            }
            6 => {
                // Cờ PK
                self.pending_menu_request = Some(crate::screen::game_screen::LoaiMenuGame::PkMenu);
            }
            7 => {
                // Bản đồ thế giới
                self.world_map.open(map.id_map.into());
            }
            10 => {
                // Đổi Khu vực
                if live.is_some() {
                    self.pending_menu_request = Some(crate::screen::game_screen::LoaiMenuGame::AreaList);
                } else {
                    self.hud.server_banner = format!("Đang ở {} - Khu {}", map.name_map, map.area + 1);
                }
            }
            11 => {
                // Cường hóa / Khảm ngọc
                if live.is_none() {
                    self.inven.seed_demo_items();
                    self.rebuild.seed_demo_rebuild(&self.inven);
                }
                self.rebuild_panel.is_show = true;
            }
            12 => {
                // Vòng quay may mắn
                if live.is_none() {
                    self.inven.seed_demo_items();
                    if self.social.lottery_rewards.is_empty() {
                        self.social.lottery_rewards = self.inven.inventory.clone();
                    }
                }
                self.lottery_screen.is_show = true;
            }
            13 => {
                // Đồ sát (`GameScreen.cmdSetDoSat` `GameScreen.java:436-441`)
                if self.player.main.type_pk == 0 {
                    self.player.main.type_pk = -1;
                    self.player.type_pk = -1;
                    if let Some(s) = live {
                        crate::net::phase3_service::GoiLenhGame::send(
                            s,
                            crate::net::phase3_service::GoiLenhGame::build_set_pk(-1),
                        );
                    } else {
                        self.add_info_char("Tắt Đồ sát");
                    }
                } else {
                    self.pending_menu_request = Some(crate::screen::game_screen::LoaiMenuGame::ConfirmDoSat);
                }
            }
            _ => {
                let _ = (w, h);
            }
        }
    }

    fn apply_info_other_action(&mut self, act: ThaoTacXemNick, session: Option<&PhienMang>) {
        match act {
            ThaoTacXemNick::OpenInteractionMenu => {
                self.pending_menu_request = Some(LoaiMenuGame::InspectPlayerContext {
                    name: self.info_other.target.name.clone(),
                    can_challenge: self.info_other.kind == VIEW_OTHER,
                });
            }
            ThaoTacXemNick::Challenge { target, accept } => {
                if let Some(s) = session.filter(|s| s.is_connected()) {
                    GoiLenhPhu::send(s, GoiLenhPhu::build_thach_dau(if accept { 1 } else { 0 }, &target));
                }
            }
            ThaoTacXemNick::BuyFashionItem { seller_id, item_id } => {
                if let Some(s) = session.filter(|s| s.is_connected()) {
                    let mut m = crate::clib::session_me::GoiTin::new_out(-102);
                    m.write_byte(5);
                    m.write_short(seller_id);
                    m.write_short(item_id);
                    GoiLenhPhu::send(s, m);
                }
            }
            ThaoTacXemNick::Closed | ThaoTacXemNick::None => {}
        }
    }

    pub(crate) fn apply_server_list_action(&mut self, act: ThaoTacMayChu, session: Option<&PhienMang>) {
        match act {
            ThaoTacMayChu::InspectClan(id) => {
                if let Some(s) = session.filter(|s| s.is_connected()) {
                    GoiLenhPhu::send(s, GoiLenhPhu::build_clan_int(15, id));
                }
            }
            ThaoTacMayChu::PrivateChat(name) => {
                self.server_list_screen.is_show = false;
                self.open_chat_channel(&name);
            }
            ThaoTacMayChu::InspectPlayer(name) => {
                if let Some(s) = session.filter(|s| s.is_connected()) {
                    GoiLenhPhu::send(s, GoiLenhPhu::build_other_player_info(&name, VIEW_OTHER));
                }
            }
            ThaoTacMayChu::OpenRow(index) => {
                let rows = if self.social.server_list_kind == 0 && self.social.server_list_entries.is_empty() { &self.social.friends } else { &self.social.server_list_entries };
                if let Some(row) = rows.get(index).filter(|row| row.rank >= 0) {
                    self.pending_menu_request = Some(LoaiMenuGame::Social(crate::model::social::MenuCongDong::ListRow { kind: self.social.server_list_kind, row: row.clone() }));
                }
            }
            ThaoTacMayChu::RemoveFriend(name) => {
                self.pending_menu_request = Some(LoaiMenuGame::Social(crate::model::social::MenuCongDong::RemoveFriend(name)));
            }
            ThaoTacMayChu::PrevPage => {
                if let (Some(p), Some(s)) = (self.social.server_list_prev_page(), session.filter(|s| s.is_connected())) {
                    GoiLenhPhu::send(s, GoiLenhPhu::build_set_page(p));
                }
            }
            ThaoTacMayChu::NextPage => {
                if let (Some(p), Some(s)) = (self.social.server_list_next_page(), session.filter(|s| s.is_connected())) {
                    GoiLenhPhu::send(s, GoiLenhPhu::build_set_page(p));
                }
            }
            ThaoTacMayChu::RefreshFriends => {
                if let Some(s) = session.filter(|s| s.is_connected()) {
                    GoiLenhPhu::send(s, GoiLenhPhu::build_friend(4, ""));
                }
            }
            _ => {}
        }
    }

    pub(crate) fn apply_lottery_action(&self, action: ThaoTacMoLy, session: Option<&PhienMang>) {
        let (sub, arg) = match action {
            ThaoTacMoLy::RequestStartDraw { reward_idx } => (1, reward_idx as i8),
            ThaoTacMoLy::PickCup { cup_idx } => (2, cup_idx as i8),
            ThaoTacMoLy::RequestRewards => (0, 0),
            _ => return,
        };
        if let Some(session) = session.filter(|session| session.is_connected()) {
            GoiLenhPhu::send(session, GoiLenhPhu::build_lottery_action(sub, arg));
        }
    }

    pub(crate) fn trade_command_is_current(&self, revision: u64) -> bool {
        self.social.trade.active && self.buy_sell_screen.is_show && self.buy_sell_screen.revision == revision
    }

    pub(crate) fn apply_buy_sell_action(&mut self, act: ThaoTacMuaBan, session: Option<&PhienMang>, w: i32, h: i32) {
        if !self.social.trade.active {
            self.buy_sell_screen.is_show = false;
            self.close_trade_input();
            return;
        }
        match act {
            ThaoTacMuaBan::OpenMenu => {
                if self.social.trade.type_lock == 2 && self.social.trade.type_action != 0 {
                    self.apply_buy_sell_action(ThaoTacMuaBan::ConfirmTrade, session, w, h);
                } else {
                    self.pending_menu_request = Some(LoaiMenuGame::Social(crate::model::social::MenuCongDong::TradeFunctions {
                        revision: self.buy_sell_screen.revision,
                    }));
                }
            }
            ThaoTacMuaBan::CloseCancel => {
                self.buy_sell_screen.invalidate_confirmation();
                if let Some(s) = session.filter(|s| s.is_connected()) {
                    GoiLenhPhu::send(s, GoiLenhPhu::build_buy_sell(6, "", 0, 0, 0));
                }
                self.social.trade.active = false;
                self.buy_sell_screen.is_show = false;
                self.close_trade_input();
            }
            ThaoTacMuaBan::ToggleOfferInventoryIdx(idx) if self.social.trade.type_lock < 1 => {
                if let Some(item) = self.inven.inventory.get(idx).cloned() {
                    self.buy_sell_screen.invalidate_confirmation();
                    if let Some(slot) = self.social.trade.offered_slot(&item) {
                        self.social.trade.my_items[slot] = None;
                        if let Some(s) = session.filter(|s| s.is_connected()) {
                            GoiLenhPhu::send(s, GoiLenhPhu::build_buy_sell(3, "", item.item_category, item.id as i16, 0));
                        }
                    } else if let Some(free_slot) = self.social.trade.my_items.iter_mut().find(|o| o.is_none()) {
                        *free_slot = Some(item.clone());
                        if let Some(s) = session.filter(|s| s.is_connected()) {
                            GoiLenhPhu::send(s, GoiLenhPhu::build_buy_sell(2, "", item.item_category, item.id as i16, 0));
                        }
                    }
                }
            }
            ThaoTacMuaBan::LockTrade if self.social.trade.type_lock < 1 => {
                self.buy_sell_screen.invalidate_confirmation();
                self.social.trade.type_lock = if self.social.trade.type_lock == 0 { 2 } else { 1 };
                if let Some(s) = session.filter(|s| s.is_connected()) {
                    GoiLenhPhu::send(s, GoiLenhPhu::build_buy_sell(4, "", 0, 0, 0));
                }
            }
            ThaoTacMuaBan::ConfirmTrade if self.social.trade.type_lock == 2 && self.social.trade.type_action != 0 => {
                self.pending_menu_request = Some(LoaiMenuGame::Social(crate::model::social::MenuCongDong::ConfirmTrade {
                    revision: self.buy_sell_screen.revision,
                }));
            }
            ThaoTacMuaBan::CompleteTrade if self.social.trade.type_lock == 2 && self.social.trade.type_action != 0 => {
                self.buy_sell_screen.invalidate_confirmation();
                self.social.trade.type_action = 0;
                if let Some(s) = session.filter(|s| s.is_connected()) {
                    GoiLenhPhu::send(s, GoiLenhPhu::build_buy_sell(5, "", 0, 0, 0));
                } else {
                    self.social.trade.active = false;
                    self.buy_sell_screen.is_show = false;
                    self.close_trade_input();
                }
            }
            ThaoTacMuaBan::OpenSetGold if self.social.trade.type_lock < 1 => {
                self.input_dialog.open_single("Nhập số Vàng giao dịch:", "Giao dịch", true, MucDichNhap::TradeGold, w, h, 24);
            }
            ThaoTacMuaBan::OpenChatInput => {
                let partner = self.social.trade.partner_name.clone();
                self.input_dialog.open_single("Tin nhắn giao dịch:", "Chat giao dịch", false,
                    MucDichNhap::TradeChat { partner }, w, h, 24);
            }
            _ => {}
        }
    }

    pub(crate) fn open_own_clan(&mut self, session: Option<&PhienMang>) {
        if let Some(session) = session.filter(|s| s.is_connected()) {
            if let Some(id) = self.current_clan_id() {
                // TabConfig.commandPointer -> ChucNang_Clan(15, IdClan).
                GoiLenhPhu::send(session, GoiLenhPhu::build_clan_int(15, id));
            } else { self.pending_dialog_text = Some("Bạn chưa có bang hội.".into()); }
        } else { self.clan_screen.open(); }
    }

    pub fn current_clan_id(&self) -> Option<i32> {
        self.social.my_clan.as_ref().map(|clan| clan.id_clan)
            .or_else(|| self.player.main.my_clan.as_ref().map(|clan| clan.id))
    }

    pub(crate) fn clan_menu_role(&self, clan_id: i32) -> Option<i8> {
        if self.social.viewed_clan_mode != 0 || self.current_clan_id() != Some(clan_id)
            || self.social.viewed_clan.as_ref().is_some_and(|clan| clan.id_clan != clan_id) {
            return None;
        }
        self.social.my_clan.as_ref().map(|clan| clan.chuc_vu)
            .or_else(|| self.player.main.my_clan.as_ref().map(|clan| clan.chuc_vu))
    }

    pub(crate) fn apply_clan_action(&mut self, act: ThaoTacBang, session: Option<&PhienMang>, w: i32, h: i32) {
        if !matches!(act, ThaoTacBang::None | ThaoTacBang::Close | ThaoTacBang::RequestMemberList | ThaoTacBang::OpenMenu) {
            let Some(role) = self.current_clan_id().and_then(|id| self.clan_menu_role(id)) else { return };
            if !act.allowed_for_role(role) { return; }
        }
        match act {
            ThaoTacBang::OpenMenu => {
                if self.social.viewed_clan_mode == 1 {
                    self.apply_clan_action(ThaoTacBang::RequestMemberList, session, w, h);
                } else if let Some(clan_id) = self.current_clan_id().filter(|&id| self.clan_menu_role(id).is_some()) {
                    self.pending_menu_request = Some(LoaiMenuGame::ClanMenu { clan_id, functions: false });
                }
            }
            ThaoTacBang::OpenFunctions => {
                if let Some(clan_id) = self.current_clan_id() {
                    if self.clan_menu_role(clan_id) == Some(127) {
                        self.pending_menu_request = Some(LoaiMenuGame::ClanMenu { clan_id, functions: true });
                    } else {
                        self.apply_clan_action(ThaoTacBang::RequestMemberList, session, w, h);
                    }
                }
            }
            ThaoTacBang::RequestMemberList => {
                if let Some(s) = session.filter(|s| s.is_connected()) {
                    if let Some(id) = self.social.viewed_clan.as_ref().map(|clan| clan.id_clan).or_else(|| self.current_clan_id()) {
                        self.social.server_list_clan_id = Some(id);
                        GoiLenhPhu::send(s, GoiLenhPhu::build_clan_int(13, id));
                    }
                } else {
                    self.social.server_list_kind = if self.social.viewed_clan_mode == 1 { 5 } else { 4 };
                    self.social.server_list_page = 99;
                    self.social.server_list_title = "Thành viên Bang".into();
                    self.social.server_list_entries = self.social.friends.clone();
                    self.server_list_screen.is_show = true;
                }
            }
            ThaoTacBang::ShowMyInfo => {
                if let Some(s) = session.filter(|s| s.is_connected()) {
                    GoiLenhPhu::send(s, GoiLenhPhu::build_clan_utf(14, &self.player.main.name));
                }
            }
            ThaoTacBang::RequestClanInventory => {
                if let Some(s) = session.filter(|s| s.is_connected()) {
                    GoiLenhPhu::send(s, GoiLenhPhu::build_clan_sub(21));
                } else {
                    self.clan_screen.is_show = false;
                    self.inven.seed_demo_items();
                    let mut items: Vec<crate::model::item::VatPham> = self
                        .inven
                        .inventory
                        .iter()
                        .filter(|i| i.item_category == 4)
                        .cloned()
                        .map(|mut it| {
                            it.price_item = 0;
                            it
                        })
                        .collect();
                    if items.is_empty() {
                        items.push(crate::model::item::VatPham::new_potion(
                            62, 62, "Ngựa Nâu Bang".into(), "Vật phẩm bang hội".into(), 1, 4, 0, 2, 0, 0, 0,
                        ));
                    }
                    self.social.clan_members_inventory = items.clone();
                    let shop = crate::model::item::CuaHangNpc {
                        title: "Hành trang Bang".into(),
                        id_tab: 0,
                        raw_tab: 12,
                        kind: LoaiCuaHang::ClanInventory,
                        id_seller: 0,
                        cmd_name: String::new(),
                        is_clan: false,
                        is_single_tab: true,
                        items,
                    };
                    self.inven.active_shop = Some(shop);
                    self.tab_screen.open_shop_with_kind(true);
                }
            }
            ThaoTacBang::OpenChatBang => {
                self.clan_screen.is_show = false;
                self.open_chat_channel("Bang hội");
            }
            ThaoTacBang::OpenGopXu => {
                self.input_dialog.open_single("Nhập số vàng muốn góp:", "Góp vàng", true, MucDichNhap::ClanGopXu, w, h, 24);
            }
            ThaoTacBang::OpenGopGem => {
                self.input_dialog.open_single("Nhập số ngọc muốn góp:", "Góp ngọc", true, MucDichNhap::ClanGopGem, w, h, 24);
            }
            ThaoTacBang::OpenChangeSlogan => {
                self.input_dialog.open_single("Khẩu hiệu mới:", "Đổi Khẩu Hiệu", false, MucDichNhap::ClanSlogan, w, h, 24);
            }
            ThaoTacBang::OpenChangeNoiQuy => {
                self.input_dialog.open_single("Nội quy bang mới:", "Đổi Nội Quy", false, MucDichNhap::ClanNoiQuy, w, h, 24);
            }
            ThaoTacBang::OpenChangeNotice => {
                self.input_dialog.open_single("Thông báo bang mới", "Đổi thông báo", false, MucDichNhap::ClanRenameNotice, w, h, 24);
            }
            ThaoTacBang::LeaveClan => {
                if let Some(clan_id) = self.current_clan_id() {
                    self.pending_menu_request = Some(LoaiMenuGame::ConfirmLeaveClan { clan_id });
                }
            }
            ThaoTacBang::Close | ThaoTacBang::None => {}
        }
        if matches!(act, ThaoTacBang::OpenGopXu | ThaoTacBang::OpenGopGem | ThaoTacBang::OpenChangeSlogan
            | ThaoTacBang::OpenChangeNoiQuy | ThaoTacBang::OpenChangeNotice) {
            self.input_dialog.clan_target = self.current_clan_id();
        }
    }

    pub(crate) fn apply_rebuild_action(&mut self, act: ThaoTacRen, session: Option<&PhienMang>) {
        use crate::model::rebuild::{LoaiVatLieuRen, CheDoRen};
        use crate::screen::game_screen::LoaiMenuGame;
        match act {
            ThaoTacRen::ShowInfo => self.pending_menu_request = Some(LoaiMenuGame::RebuildInfo),
            ThaoTacRen::StartUpgrade { fast } => {
                match self.rebuild.mode {
                    CheDoRen::Rebuild => {
                        self.rebuild.is_dap_nhanh = fast;
                        if self.rebuild.item_re.is_none() {
                            self.pending_dialog_text = Some("Bạn chưa bỏ trang bị vào!".into());
                        } else {
                            self.pending_menu_request = Some(LoaiMenuGame::ConfirmRebuildPay { fast });
                        }
                    }
                    CheDoRen::RebuildWing => {
                        self.pending_menu_request = Some(LoaiMenuGame::ConfirmRebuildWing);
                    }
                    CheDoRen::DucLo => {
                        if let (Some(it), Some(drill)) = (&self.rebuild.item_re, self.rebuild.vec_gem.first()) {
                            if let Some(s) = session.filter(|s| s.is_connected()) {
                                GoiLenhPhu::send(
                                    s,
                                    GoiLenhPhu::build_kham_ngoc(2, it.id as i16, drill.id as i16, -1, -1),
                                );
                            }
                        } else {
                            self.pending_dialog_text = Some("Bạn chưa bỏ đục lỗ và trang bị!".into());
                        }
                    }
                    CheDoRen::GhepNgoc => {
                        if let Some(gem) = self.rebuild.vec_gem.first() {
                            if let Some(s) = session.filter(|s| s.is_connected()) {
                                GoiLenhPhu::send(
                                    s,
                                    GoiLenhPhu::build_kham_ngoc(1, gem.id as i16, -1, -1, -1),
                                );
                            }
                        } else {
                            self.pending_dialog_text = Some("Bạn hãy bỏ ngọc vào!".into());
                        }
                    }
                    CheDoRen::KhamNgoc => {
                        if let Some(it) = &self.rebuild.item_re {
                            if !self.rebuild.vec_gem.is_empty() {
                                let g0 = self.rebuild.vec_gem.first().map(|g| g.id as i16).unwrap_or(-1);
                                let g1 = self.rebuild.vec_gem.get(1).map(|g| g.id as i16).unwrap_or(-1);
                                let g2 = self.rebuild.vec_gem.get(2).map(|g| g.id as i16).unwrap_or(-1);
                                if let Some(s) = session.filter(|s| s.is_connected()) {
                                    GoiLenhPhu::send(
                                        s,
                                        GoiLenhPhu::build_kham_ngoc(0, it.id as i16, g0, g1, g2),
                                    );
                                }
                            } else {
                                self.pending_dialog_text = Some("Bạn chưa bỏ trang bị và ngọc vào!".into());
                            }
                        } else {
                            self.pending_dialog_text = Some("Bạn chưa bỏ trang bị và ngọc vào!".into());
                        }
                    }
                    CheDoRen::ReplacePlus => {
                        if self.rebuild.item_plus.is_some() && self.rebuild.item_free.is_some() {
                            if let Some(s) = session.filter(|s| s.is_connected()) {
                                GoiLenhPhu::send(s, GoiLenhPhu::build_replace_item(1, 0));
                            }
                        } else {
                            self.pending_dialog_text = Some("Bạn chưa bỏ đủ 2 trang bị!".into());
                        }
                    }
                    CheDoRen::Any => {
                        let live = session.filter(|s| s.is_connected());
                        match self.rebuild.any_sub {
                            LoaiVatLieuRen::UpgradeMedal => {
                                if let Some(it) = &self.rebuild.item_re {
                                    if let Some(s) = live {
                                        GoiLenhPhu::send(
                                            s,
                                            GoiLenhPhu::build_hop_rac_item(4, it.id as i16, it.item_category),
                                        );
                                    }
                                    self.rebuild.vec_gem.clear();
                                } else {
                                    self.pending_dialog_text = Some("Hãy bỏ mề đay vào!".into());
                                }
                            }
                            LoaiVatLieuRen::CreateMedal => {
                                if let Some(s) = live {
                                    GoiLenhPhu::send(s, GoiLenhPhu::build_hop_rac_exec(3));
                                }
                                self.rebuild.vec_gem.clear();
                            }
                            LoaiVatLieuRen::HopNguyenLieu | LoaiVatLieuRen::HopRac => {
                                if let Some(mat) = self.rebuild.vec_gem.first().cloned() {
                                    if let Some(s) = live {
                                        GoiLenhPhu::send(
                                            s,
                                            GoiLenhPhu::build_hop_rac_item(2, mat.id as i16, mat.item_category),
                                        );
                                    }
                                    self.rebuild.vec_gem.clear();
                                } else {
                                    self.pending_dialog_text = Some("Hãy bỏ nguyên liệu vào!".into());
                                }
                            }
                        }
                    }
                }
            }
            ThaoTacRen::ClearSlot => {
                self.rebuild.item_re = None;
                self.rebuild.vec_gem.clear();
            }
            ThaoTacRen::RequestReplaceConfirm => {
                if let Some(s) = session.filter(|s| s.is_connected()) {
                    GoiLenhPhu::send(s, GoiLenhPhu::build_replace_item(1, 0));
                }
            }
            ThaoTacRen::Close | ThaoTacRen::None => {}
        }
    }

    pub(crate) fn open_chat_channel(&mut self, name: &str) {
        self.msg_chat.open_channel(name);
        for event in &mut self.social.events {
            if event.kind == LoaiSuKien::Chat && event.name_event == name { event.is_new = false; }
        }
        self.social.unread_events = self.social.events.iter().filter(|event| event.is_new && !event.is_remove).count() as i32;
    }

    pub(crate) fn receive_tab_chat(&mut self, name: &str, prefix: &str, text: &str, fonts: &BoPhongChu) {
        if text.trim().is_empty() { return; }
        let wire_channel = name;
        let name = crate::ui::chat::chat_channel_name(wire_channel);
        let existing = self.msg_chat.tabs.iter().any(|tab| tab.name == name);
        self.msg_chat.add_java_chat(wire_channel, prefix, text, false, fonts);
        if name != "Tin đến" {
            let width = if existing { self.event_screen.w / 5 * 2 } else { self.event_screen.w / 2 };
            let preview = fonts.tahoma_7_white.split_font_array(text, width.max(1)).into_iter().next().unwrap_or_default();
            self.social.add_event(name.into(), LoaiSuKien::Chat, preview, 0);
        }
    }

    fn apply_event_list_action(&mut self, action: ThaoTacSuKien) {
        match action {
            ThaoTacSuKien::OpenInbox => {
                self.event_screen.is_show = false;
                self.open_chat_channel("Tin đến");
            }
            ThaoTacSuKien::SelectEvent(i) => self.activate_event_index(i),
            ThaoTacSuKien::DeleteEvent(i) if i < self.social.events.len() => {
                self.social.events.remove(i);
                self.social.unread_events = self.social.events.iter().filter(|e| e.is_new && !e.is_remove).count() as i32;
            }
            _ => {}
        }
    }

    fn activate_event_index(&mut self, i: usize) {
        let Some(event) = self.social.events.get_mut(i) else { return };
        event.is_new = false;
        let event = event.clone();
        self.social.unread_events = self.social.events.iter().filter(|event| event.is_new).count() as i32;
        self.event_screen.is_show = false;
        if event.kind == LoaiSuKien::Chat {
            self.open_chat_channel(&event.name_event);
        } else {
            self.pending_menu_request = Some(LoaiMenuGame::Social(crate::model::social::MenuCongDong::Invitation(event)));
        }
    }

    pub(crate) fn move_chest_item(&mut self, take: bool, category: i8, id: i32, qty: i16, session: Option<&PhienMang>) {
        let (source, destination) = if take {
            (&mut self.inven.chest, &mut self.inven.inventory)
        } else {
            (&mut self.inven.inventory, &mut self.inven.chest)
        };
        let Some(idx) = source.iter().position(|item| (item.item_category, item.id) == (category, id)) else {
            self.pending_dialog_text = Some("Vật phẩm đã chọn không còn ở vị trí cũ.".into());
            return;
        };
        let is_stack = matches!(category, 4 | 7);
        let available = if is_stack { source[idx].num_potion } else { 1 };
        if qty < 1 || qty > available {
            self.pending_dialog_text = Some(format!("Số lượng phải từ 1 đến {available}."));
            return;
        }
        if let Some(session) = session.filter(|session| session.is_connected()) {
            GoiLenhPhu::send(session, GoiLenhPhu::build_update_char_chest(i8::from(!take), id as i16, category, qty));
            return;
        }
        let moved = if is_stack && qty < available {
            let mut moved = source[idx].clone();
            moved.num_potion = qty;
            source[idx].num_potion -= qty;
            moved
        } else {
            source.remove(idx)
        };
        if let Some(stack) = destination.iter_mut().find(|item| is_stack && (item.item_category, item.id) == (category, id)) {
            stack.num_potion = stack.num_potion.saturating_add(moved.num_potion);
        } else {
            destination.push(moved);
        }
    }

    pub fn submit_input_dialog(&mut self, purpose: MucDichNhap, values: Vec<String>, session: Option<&PhienMang>, fonts: &BoPhongChu) {
        let first = values.first().map(|s| s.trim()).unwrap_or("");
        let clan_action = match purpose {
            MucDichNhap::ClanGopXu => Some(ThaoTacBang::OpenGopXu),
            MucDichNhap::ClanGopGem => Some(ThaoTacBang::OpenGopGem),
            MucDichNhap::ClanSlogan => Some(ThaoTacBang::OpenChangeSlogan),
            MucDichNhap::ClanNoiQuy => Some(ThaoTacBang::OpenChangeNoiQuy),
            MucDichNhap::ClanRenameNotice => Some(ThaoTacBang::OpenChangeNotice),
            _ => None,
        };
        if let Some(action) = clan_action {
            let Some(role) = self.input_dialog.clan_target.and_then(|id| self.clan_menu_role(id)) else { return };
            if !action.allowed_for_role(role) { return; }
        }
        match purpose {
            MucDichNhap::TradeGold => {
                if !self.social.trade.active || self.social.trade.type_lock >= 1 {
                    return;
                }
                let gold: i32 = first.parse().unwrap_or(0);
                if gold < 0 || i64::from(gold) > self.player.coin {
                    self.pending_dialog_text = Some("Giá trị nhập sai.".into());
                    return;
                }
                self.buy_sell_screen.invalidate_confirmation();
                self.social.trade.my_gold = gold;
                if let Some(s) = session.filter(|s| s.is_connected()) {
                    GoiLenhPhu::send(s, GoiLenhPhu::build_buy_sell(7, "", 0, 0, gold));
                }
            }
            MucDichNhap::ClanGopXu => {
                let xu: i32 = first.parse().unwrap_or(0).max(0);
                if let Some(s) = session.filter(|s| s.is_connected()) {
                    GoiLenhPhu::send(s, GoiLenhPhu::build_clan_int(6, xu));
                }
            }
            MucDichNhap::ClanGopGem => {
                let gem: i32 = first.parse().unwrap_or(0).max(0);
                if let Some(s) = session.filter(|s| s.is_connected()) {
                    GoiLenhPhu::send(s, GoiLenhPhu::build_clan_int(7, gem));
                }
            }
            MucDichNhap::ClanSlogan => {
                if let Some(s) = session.filter(|s| s.is_connected()) {
                    GoiLenhPhu::send(s, GoiLenhPhu::build_clan_utf(16, first));
                }
            }
            MucDichNhap::ClanNoiQuy => {
                if let Some(s) = session.filter(|s| s.is_connected()) {
                    GoiLenhPhu::send(s, GoiLenhPhu::build_clan_utf(17, first));
                }
            }
            MucDichNhap::TradeChat { partner } => {
                if self.social.trade.active && self.social.trade.partner_name == partner && !first.is_empty() {
                    self.social.trade.chat_self = first.to_string();
                    self.buy_sell_screen.show_chat(false, first, fonts);
                    if let Some(s) = session.filter(|s| s.is_connected()) {
                        GoiLenhPhu::send(s, GoiLenhPhu::build_buy_sell(9, first, 0, 0, 0));
                    }
                }
            }
            MucDichNhap::ClanChat => {
                if !first.is_empty() {
                    if let Some(s) = session.filter(|s| s.is_connected()) {
                        GoiLenhGame::send(s, GoiLenhGame::build_chat_tab("Bang hội", first));
                    }
                }
            }
            MucDichNhap::ChatWorld => {
                if !first.is_empty() {
                    self.pending_menu_request = Some(LoaiMenuGame::Social(crate::model::social::MenuCongDong::WorldChat(first.into())));
                }
            }
            MucDichNhap::AddFriendByName => {
                if !first.is_empty() {
                    if let Some(s) = session.filter(|s| s.is_connected()) {
                        GoiLenhPhu::send(s, GoiLenhPhu::build_friend(0, first));
                    }
                }
            }
            MucDichNhap::ServerMoreInfo { id_npc, kind } => {
                if let Some(s) = session.filter(|s| s.is_connected()) {
                    let queued = s.try_send_message(GoiLenhPhu::build_more_server_info(id_npc, kind, &values));
                    if purpose.is_battlefield_verification() {
                        self.battlefield_code_submitted |= queued;
                        crate::clib::diagnostics::record(format_args!("ct verification submit queued={queued}"));
                    }
                }
            }
            MucDichNhap::NapThe { kind } => {
                if let Some(s) = session.filter(|s| s.is_connected()) {
                    GoiLenhPhu::send(s, GoiLenhPhu::build_nap_tien(kind, &values));
                }
            }
            MucDichNhap::AddStatPoints { stat_id } => {
                let pts: i16 = first.parse().unwrap_or(0);
                if pts > self.player.diem_tiem_nang.max(0) {
                    self.pending_dialog_text = Some(format!("Không thể cộng quá {} điểm.", self.player.diem_tiem_nang.max(0)));
                } else if pts > 0 && (0..4).contains(&stat_id) {
                    self.pending_menu_request = Some(crate::screen::game_screen::LoaiMenuGame::ConfirmPoints {
                        kind: 0, id: stat_id, points: pts,
                    });
                }
            }
            MucDichNhap::UpgradeSkillPoints { skill_id } => {
                let pts: i16 = first.parse().unwrap_or(0);
                if pts > 0 {
                    let capped = pts.min(self.skill_point_limit(i32::from(skill_id)));
                    if capped > 0 {
                        if let Some(s) = session.filter(|s| s.is_connected()) {
                            GoiLenhGame::send(
                                s,
                                GoiLenhGame::build_add_base_skill_point(1, skill_id, Some(capped)),
                            );
                        } else if let Some(lv) = self.skills.cur_lv_skill.get_mut(skill_id.max(0) as usize) {
                            self.player.diem_ky_nang -= capped;
                            *lv += capped as i32;
                        }
                    }
                }
            }
            MucDichNhap::BuyCustomQty { id_tab, item_id, .. } => {
                if let (Some(qty), Some(s)) = (parse_buy_quantity(first), session.filter(|s| s.is_connected())) {
                    GoiLenhGame::send(s, GoiLenhGame::build_buy_item(id_tab, item_id, qty));
                }
            }
            MucDichNhap::MoveChestStack { take, category, id } => {
                self.move_chest_item(take, category, id, first.trim().parse().unwrap_or(0), session);
            }
            MucDichNhap::ClanRenameNotice => {
                let is_chief = self.social.my_clan.as_ref().map(|clan| clan.chuc_vu)
                    .or_else(|| self.player.main.my_clan.as_ref().map(|clan| clan.chuc_vu)) == Some(127);
                if is_chief {
                    if let Some(s) = session.filter(|s| s.is_connected()) {
                        GoiLenhPhu::send(s, GoiLenhPhu::build_clan_utf(2, first));
                    }
                }
            }
            MucDichNhap::StoreSetPrice { category, item_id } => {
                if !self.inven.store_draft_editable() {
                    return;
                }
                let price = first.parse::<i32>().ok().filter(|price| *price > 0);
                let quantity = if matches!(category, 4 | 7) {
                    values.get(1).and_then(|value| value.trim().parse::<i16>().ok()).filter(|qty| *qty > 0)
                } else {
                    Some(1)
                };
                let (Some(price), Some(quantity)) = (price, quantity) else {
                    self.pending_dialog_text = Some("Giá và số lượng phải là số nguyên dương.".into());
                    return;
                };
                let offer = crate::model::item::MonBan { item_id, category, price, quantity };
                if self.inven.store_offer_is_available(offer) {
                    self.pending_menu_request = Some(LoaiMenuGame::ConfirmStoreOffer(offer));
                } else {
                    self.pending_dialog_text = Some("Vật phẩm hoặc số lượng đã thay đổi trong Hành Trang.".into());
                }
            }
            MucDichNhap::StoreOpenShop => {
                if !self.inven.store_draft_editable() {
                    return;
                }
                let offers = &self.inven.store_draft;
                if offers.is_empty() || offers.len() > crate::model::item::MAX_STORE_OFFERS
                    || offers.iter().any(|offer| !self.inven.store_offer_is_available(*offer))
                {
                    self.pending_dialog_text = Some("Kiểm tra lại các món và số lượng trong gian hàng.".into());
                    return;
                }
                if let Some(session) = session.filter(|s| s.is_connected()) {
                    GoiLenhPhu::send(session, GoiLenhPhu::build_store_open(offers, first));
                    self.inven.begin_store_request();
                    self.add_info_char("Đang gửi yêu cầu mở gian hàng.");
                } else {
                    self.pending_dialog_text = Some("Cần kết nối máy chủ để mở gian hàng.".into());
                }
            }
        }
    }

    pub fn seed_phase4_demo(&mut self, fonts: &BoPhongChu, mode: &str) {
        self.social.seed_demo_social();
        match mode {
            "rebuild" => {
                self.rebuild.seed_demo_rebuild(&self.inven);
                self.rebuild_panel.is_show = true;
            }
            "clan" => {
                self.clan_screen.open();
            }
            "buy_sell" => {
                self.social.trade.active = true;
                self.social.trade.partner_name = "satthu".into();
                self.social.trade.my_gold = 12_500;
                self.social.trade.partner_gold = 50_000;
                self.social.trade.type_lock = 0;
                self.social.trade.type_action = -1;
                if let Some(it) = self.inven.inventory.first().cloned() {
                    self.social.trade.my_items[0] = Some(it.clone());
                }
                if let Some(it2) = self.inven.inventory.get(2).cloned() {
                    self.social.trade.partner_items[0] = Some(it2);
                }
                self.buy_sell_screen.open();
                self.buy_sell_screen.show_chat(true, "Món này bạn xem thử nhé.", fonts);
            }
            "world_map" => {
                self.world_map.open(5);
            }
            "lottery" => {
                self.social.lottery_rewards = self.inven.inventory.clone();
                self.lottery_screen.section = 1;
                self.lottery_screen.is_show = true;
            }
            "info_other" => {
                if let Some(other) = self.vec_players.iter().find(|o| o.type_object == 0).cloned() {
                    let mut eq = std::collections::BTreeMap::new();
                    if let Some(it) = self.inven.inventory.get(2).cloned() {
                        eq.insert(0, it);
                    }
                    self.info_other.open(
                        other,
                        eq,
                        Some(XemTruocPet {
                            image_id: 0,
                            kind: 4,
                            frame_rows: 3,
                        }),
                        crate::screen::info_other_player::THACH_DAU_OTHER,
                        self.player.main.clazz,
                    );
                }
            }
            "minimap_full" => {
                self.mini_full.is_show = true;
                self.mini_full.w_mini = 3;
                self.mini_full.max_x = 24;
                self.mini_full.max_y = 18;
                self.mini_full.limit_x = 24;
                self.mini_full.limit_y = 18;
                self.mini_full.type_end = 0;
            }
            "events" => {
                self.event_screen.is_show = true;
            }
            _ => {}
        }
    }
}
