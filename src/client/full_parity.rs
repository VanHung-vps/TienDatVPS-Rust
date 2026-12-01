//! Java v403 social commands retain the selected event/member through confirmation.
use crate::game_canvas::KhungGame;
use crate::clib::session_me::GoiTin;
use crate::game_objects::main_object::{BangCuaNhanVat, CAT_PLAYER};
use crate::model::social::{LoaiSuKien, BangHoi, ThaoTacCongDong, MenuCongDong};
use crate::net::phase4_service::GoiLenhPhu as Service;
use crate::screen::game_screen::LoaiMenuGame;
use crate::ui::i_command::{NoiNhanLenh, LenhGiaoDien};
use crate::ui::msg_dialog::HopThongBao;

fn command(caption: &str, action: ThaoTacCongDong) -> LenhGiaoDien {
    let mut command = LenhGiaoDien::new(caption, 20000, 0, NoiNhanLenh::GameScreen);
    command.social_action = Some(action);
    command
}

impl KhungGame {
    pub(crate) fn social_dialog(&mut self, text: &str, commands: Vec<LenhGiaoDien>) {
        let mut dialog = HopThongBao::new_ok(text, LenhGiaoDien::new("Đóng", -1, 0, NoiNhanLenh::MsgDialog),
            self.w, self.h, self.h_command, &self.fonts);
        dialog.w_dia = dialog.w_dia.max(190).min(self.w);
        dialog.x_dia = (self.w - dialog.w_dia) / 2;
        dialog.str_info = self.fonts.tahoma_7_white.split_font_array(text, dialog.w_dia - 20);
        dialog.h_dia = dialog.str_info.len() as i32 * 15 + 52 + if commands.len() > 2 { 35 } else { 0 };
        dialog.y_dia = ((self.h - dialog.h_dia) / 2).max(0);
        dialog.cmd_list = commands;
        dialog.set_pos_cmd_new(0);
        self.current_dialog = Some(dialog);
    }

    pub(crate) fn open_social_menu(&mut self, request: MenuCongDong) {
        use ThaoTacCongDong as A;
        let close = || LenhGiaoDien::new("Đóng", -1, 0, NoiNhanLenh::MsgDialog);
        let (title, items): (String, Vec<LenhGiaoDien>) = match request {
            MenuCongDong::TradeFunctions { revision } => {
                if !self.game.trade_command_is_current(revision) { return; }
                let trade = &self.game.social.trade;
                let mut choices = Vec::new();
                for (caption, choice) in if trade.type_lock < 1 {
                    vec![("Đặt vàng", 0), ("Khóa", 1), ("Chat", 2)]
                } else if trade.type_lock == 1 { vec![("Chat", 2)] } else { Vec::new() } {
                    choices.push(command(caption, A::Trade { revision, choice }));
                }
                ("Chọn".into(), choices)
            }
            MenuCongDong::ConfirmTrade { revision } => {
                if !self.game.trade_command_is_current(revision)
                    || self.game.social.trade.type_lock != 2 || self.game.social.trade.type_action == 0 { return; }
                self.social_dialog("Bạn muốn giao dịch?", vec![
                    command("Giao dịch", A::Trade { revision, choice: 3 }), close(),
                ]);
                return;
            }
            MenuCongDong::PartyMember(name) => {
                let Some(party) = self.game.social.party.as_ref() else { return };
                if name == self.game.player.main.name || !party.members.iter().any(|member| !member.is_remove && member.name == name) { return; }
                let mut choices = vec![
                    command("Kết bạn", A::PartyMember { name: name.clone(), choice: 0 }),
                    command("Trò chuyện", A::PartyMember { name: name.clone(), choice: 1 }),
                ];
                if party.name_main == self.game.player.main.name {
                    choices.push(command(&format!("Yêu cầu {name} rời nhóm"), A::PartyMember { name: name.clone(), choice: 2 }));
                }
                (name, choices)
            }
            MenuCongDong::ChatTab(name) => {
                let mut choices = Vec::new();
                if self.game.msg_chat.tabs.iter().position(|tab| tab.name == name).is_some_and(|index| index > 0) {
                    choices.push(command("Xóa tab chat", A::DeleteChatTab(name)));
                }
                choices.push(command("Trở lại", A::CloseChat));
                ("Trò chuyện".into(), choices)
            }
            MenuCongDong::Invitation(event) => {
                let prompt = match event.kind {
                    LoaiSuKien::KetBan => format!("{} yêu cầu kết bạn.", event.name_event),
                    LoaiSuKien::Party => format!("{} mời bạn vào nhóm.", event.name_event),
                    LoaiSuKien::BuySell => format!("{} mời bạn giao dịch.", event.name_event),
                    LoaiSuKien::ThachDau => format!("{} mời thách đấu {} Vàng.", event.name_event, event.num_thach_dau),
                    LoaiSuKien::MoiVaoClan => format!("{} mời bạn vào Bang hội.", event.name_event),
                    LoaiSuKien::Chat => return,
                };
                let mut choices = vec![command("Chấp nhận", A::Event { event: event.clone(), choice: 1 })];
                if event.kind == LoaiSuKien::ThachDau {
                    choices.push(command("Thông tin", A::Event { event: event.clone(), choice: 2 }));
                    choices.push(command("Hủy", A::Event { event, choice: 0 }));
                } else {
                    if event.kind != LoaiSuKien::MoiVaoClan {
                        choices.push(command("Từ chối", A::Event { event, choice: 0 }));
                    }
                    choices.push(close());
                }
                self.social_dialog(&prompt, choices); return;
            }
            MenuCongDong::WorldChat(message) => {
                self.social_dialog(&format!("Kênh thế giới (Phí {} Ngọc)\nNội dung như sau:\n{message}", self.game.inven.price_chat_world),
                    vec![command("Chat", A::WorldChat(message)), close()]); return;
            }
            MenuCongDong::RemoveFriend(name) => {
                self.social_dialog(&format!("Bạn muốn xóa {name} khỏi danh sách bạn bè?"),
                    vec![command("Xóa", A::RemoveFriend { name, confirmed: true }), close()]); return;
            }
            MenuCongDong::GuildRoles { clan_id, name } => {
                let Some(role) = self.guild_member_role(clan_id, &name) else { return };
                let choices = (122..=126).rev().filter(|target| role > *target && role >= 125)
                    .map(|target| command(BangHoi::role_name(target), A::GuildRole { clan_id, name: name.clone(), role: target })).collect();
                (name, choices)
            }
            MenuCongDong::ListRow { kind, row } => {
                if row.rank < 0 || row.name == self.game.player.main.name { return; }
                let name = row.name;
                let mut choices = Vec::new();
                if kind == 3 || row.is_clan_row {
                    choices.push(command("Thông tin", A::ClanInfo(row.clan_id)));
                    choices.push(command("Thành viên", A::ClanMembers(row.clan_id)));
                } else {
                    if kind == 0 {
                        choices.push(command("Trò chuyện", A::Chat(name.clone())));
                        choices.push(command("Xóa", A::RemoveFriend { name: name.clone(), confirmed: false }));
                        choices.push(command("Cập nhật", A::RefreshFriends));
                    }
                    if kind == 4 {
                        if let Some(clan_id) = self.game.current_clan_id() {
                            if let Some(role) = self.guild_member_role(clan_id, &name) {
                                if role >= 125 { choices.push(command("Phong/Hạ cấp", A::GuildRoles { clan_id, name: name.clone() })); }
                                if role >= 126 { choices.push(command("Đuổi thành viên", A::GuildKick { clan_id, name: name.clone() })); }
                                choices.push(command("Đóng góp", A::GuildMemberInfo { clan_id, name: name.clone() }));
                            }
                        }
                    }
                    if row.is_online == 1 || kind == 6 {
                        choices.push(command("Thông tin", A::Inspect { name: name.clone(), kind: if kind == 6 { 100 } else { 0 } }));
                        if kind != 0 && kind != 6 { choices.push(command("Trò chuyện", A::Chat(name.clone()))); }
                    }
                    if kind == 6 { choices.push(command("Thách đấu", A::Challenge(name.clone()))); }
                }
                (if kind == 3 { "Bang hội".into() } else { "Chức năng".into() }, choices)
            }
        };
        if !items.is_empty() {
            self.menu2.start_at(items, &title, self.w, self.h, self.h_command, self.is_touch, &self.fonts, &self.text);
        }
    }

    fn guild_member_role(&self, clan_id: i32, name: &str) -> Option<i8> {
        if name == self.game.player.main.name || self.game.current_clan_id() != Some(clan_id)
            || self.game.social.server_list_kind != 4
            || self.game.social.server_list_clan_id.or_else(|| self.game.social.viewed_clan.as_ref().map(|c| c.id_clan)).is_some_and(|id| id != clan_id)
            || !self.game.social.server_list_entries.iter().any(|row| row.name == name && row.clan_chuc_vu >= 122) { return None; }
        self.game.social.my_clan.as_ref().map(|clan| clan.chuc_vu)
            .or_else(|| self.game.player.main.my_clan.as_ref().map(|clan| clan.chuc_vu))
    }

    pub(crate) fn perform_social_action(&mut self, action: ThaoTacCongDong) {
        use ThaoTacCongDong as A;
        let packet = match action {
            A::Trade { revision, choice } => {
                self.menu2.do_close_menu();
                self.current_dialog = None;
                if !self.game.trade_command_is_current(revision) { return; }
                use crate::screen::social_screens::ThaoTacMuaBan;
                let action = match choice {
                    0 => ThaoTacMuaBan::OpenSetGold,
                    1 => ThaoTacMuaBan::LockTrade,
                    2 => ThaoTacMuaBan::OpenChatInput,
                    3 => ThaoTacMuaBan::CompleteTrade,
                    _ => return,
                };
                self.game.apply_buy_sell_action(action, Some(&self.session), self.w, self.h);
                None
            }
            A::PartyMember { name, choice } => {
                let Some(party) = self.game.social.party.as_ref() else { return };
                if name == self.game.player.main.name || !party.members.iter().any(|member| !member.is_remove && member.name == name) { return; }
                let packet = match choice {
                    0 => Some(Service::build_friend(0, &name)),
                    1 => { self.game.open_chat_channel(&name); None },
                    2 if party.name_main == self.game.player.main.name => Some(Service::build_party(3, &name)),
                    _ => return,
                };
                self.menu2.do_close_menu();
                packet
            }
            A::Event { event, choice } => {
                let Some(index) = self.game.social.events.iter().position(|entry| !entry.is_remove && entry.kind == event.kind
                    && entry.name_event == event.name_event && entry.id_obj == event.id_obj) else { return };
                let packet = match (event.kind, choice) {
                    (LoaiSuKien::KetBan, 0 | 1) => Some(Service::build_friend(if choice == 1 { 1 } else { 2 }, &event.name_event)),
                    (LoaiSuKien::Party, 1) => Some(Service::build_party(2, &event.name_event)),
                    (LoaiSuKien::BuySell, 1) => Some(Service::build_buy_sell(1, &event.name_event, 0, 0, 0)),
                    (LoaiSuKien::ThachDau, 1) => Some(Service::build_thach_dau(1, &event.name_event)),
                    (LoaiSuKien::ThachDau, 2) => Some(Service::build_other_player_info(&event.name_event, 1)),
                    (LoaiSuKien::MoiVaoClan, 1) => Some(Service::build_clan_utf(11, &event.name_event)),
                    (_, 0) => None,
                    _ => return,
                };
                self.game.social.events.remove(index);
                self.game.social.unread_events = self.game.social.events.iter().filter(|e| e.is_new).count() as i32;
                packet
            }
            A::WorldChat(message) => Some(Service::build_chat_world(&message)),
            A::RemoveFriend { name, confirmed } => {
                if !confirmed { self.open_game_menu(LoaiMenuGame::Social(MenuCongDong::RemoveFriend(name))); return; }
                if !self.game.social.friends.iter().chain(self.game.social.server_list_entries.iter()).any(|row| row.name == name) { return; }
                self.game.social.friends.retain(|row| row.name != name);
                self.game.social.server_list_entries.retain(|row| row.name != name);
                Some(Service::build_friend(3, &name))
            }
            A::Inspect { name, kind } => Some(Service::build_other_player_info(&name, kind)),
            A::Chat(name) => {
                self.game.apply_server_list_action(crate::screen::social_screens::ThaoTacMayChu::PrivateChat(name), Some(&self.session)); None
            }
            A::DeleteChatTab(name) => {
                self.menu2.do_close_menu();
                if self.game.msg_chat.delete_tab(&name) {
                    self.game.social.events.retain(|event| event.kind != LoaiSuKien::Chat || event.name_event != name);
                    self.game.social.unread_events = self.game.social.events.iter().filter(|event| event.is_new).count() as i32;
                }
                None
            }
            A::CloseChat => { self.menu2.do_close_menu(); self.game.msg_chat.is_show = false; None }
            A::RefreshFriends => Some(Service::build_friend(4, "")),
            A::ClanInfo(id) => Some(Service::build_clan_int(15, id)),
            A::ClanMembers(id) => { self.game.social.server_list_clan_id = Some(id); Some(Service::build_clan_int(13, id)) },
            A::GuildRoles { clan_id, name } => { self.open_game_menu(LoaiMenuGame::Social(MenuCongDong::GuildRoles { clan_id, name })); return; }
            A::GuildRole { clan_id, name, role } => {
                if !self.guild_member_role(clan_id, &name).is_some_and(|own| own >= 125 && role >= 122 && role <= 126 && own > role) { return; }
                Some(Service::build_clan_promote(4, role, &name))
            }
            A::GuildKick { clan_id, name } => {
                if !self.guild_member_role(clan_id, &name).is_some_and(|own| own >= 126) { return; }
                Some(Service::build_clan_utf(18, &name))
            }
            A::GuildMemberInfo { clan_id, name } => {
                if self.guild_member_role(clan_id, &name).is_none() { return; }
                Some(Service::build_clan_utf(14, &name))
            }
            A::Challenge(name) => { let mut packet = GoiTin::new_out(-101); packet.write_byte(0); packet.write_utf(&name); Some(packet) },
        };
        self.current_dialog = None;
        if let Some(packet) = packet.filter(|_| self.session.is_connected()) { Service::send(&self.session, packet); }
    }

    pub(crate) fn apply_clan_membership_update(&mut self, message: &GoiTin) {
        let mut r = message.reader();
        let Some((id, name, clan)) = (|| { r.read_byte()?; Some((r.read_short()?, r.read_utf()?, r.read_int()?)) })() else { return };
        let next = if clan == -1 { None } else {
            let Some((_full, short, icon, role)) = (|| Some((r.read_utf()?, r.read_utf()?, r.read_short()?, r.read_byte()?)))() else { return };
            Some(BangCuaNhanVat { id: clan, id_icon: icon, short_name: short.to_uppercase(), chuc_vu: role })
        };
        let own = i32::from(id) == self.game.player.main.id;
        if id != 32000 {
            let actor = if own { Some(&mut self.game.player.main) } else { self.game.find_object_mut(i32::from(id), CAT_PLAYER) };
            if let Some(actor) = actor { actor.my_clan = next.clone(); }
        }
        if own {
            if let Some(ref next) = next {
                let mut clan = self.game.social.my_clan.take().filter(|old| old.id_clan == next.id)
                    .unwrap_or_else(|| BangHoi::new(next.id, next.id_icon, &next.short_name, next.chuc_vu));
                clan.chuc_vu = next.chuc_vu; clan.id_icon = next.id_icon; clan.short_name = next.short_name.clone();
                self.game.social.my_clan = Some(clan.clone());
                if self.game.social.viewed_clan_mode == 0 { self.game.social.viewed_clan = Some(clan); }
            } else {
                self.game.social.my_clan = None;
                if self.game.social.viewed_clan_mode == 0 { self.game.social.viewed_clan = None; self.game.clan_screen.is_show = false; }
            }
            self.menu2.do_close_menu();
        }
        for row in &mut self.game.social.server_list_entries {
            if row.name == name {
                row.clan_chuc_vu = next.as_ref().map_or(121, |clan| clan.chuc_vu);
                if let Some(next) = &next { row.clan_icon = next.id_icon; row.clan_short = next.short_name.clone(); }
            }
        }
    }
}
