use std::collections::BTreeMap;

use crate::model::item::VatPham;

pub const CHUC_VU_CLAN: [&str; 7] = [
    "Thủ lĩnh",
    "Phó chỉ huy",
    "Đại hiệp sĩ",
    "Hiệp sĩ cao quý",
    "Hiệp sĩ danh dự",
    "Thành viên mới",
    "Đã rời bang",
];

#[derive(Clone, Debug, Default)]
pub struct ThanhTichBang {
    pub id: i8,
    pub num: i8,
    pub name_thanh_tich: String,
}

/// Guild state matching `GameObjects/MainClan.java`.
#[derive(Clone, Debug, Default)]
pub struct BangHoi {
    pub id_clan: i32,
    pub id_icon: i16,
    pub short_name: String,
    pub name: String,
    pub slogan: String,
    pub name_thu_linh: String,
    pub noi_quy: String,
    pub num_mem: i32,
    pub max_mem: i32,
    pub lv: i32,
    pub hang: i32,
    pub gold: i32,
    pub pt_lv: i32,
    pub coin: i64,
    pub chuc_vu: i8,
    pub type_x2: i8,
    pub time_x2: i16,
    pub thanh_tich: Vec<ThanhTichBang>,
    pub is_remove: bool,
}

impl BangHoi {
    pub fn new(id_clan: i32, id_icon: i16, short_name: &str, chuc_vu: i8) -> Self {
        Self {
            id_clan,
            id_icon,
            short_name: short_name.to_uppercase(),
            chuc_vu,
            ..Default::default()
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn set_info(
        &mut self,
        name: String,
        lv: i16,
        pt_lv: i16,
        hang: i16,
        num_mem: i16,
        max_mem: i16,
        slogan: String,
        noi_quy: String,
        name_thu_linh: String,
        coin: i64,
        gold: i32,
        thanh_tich: Vec<ThanhTichBang>,
    ) {
        self.name = name;
        self.lv = lv as i32;
        self.pt_lv = pt_lv as i32;
        self.hang = hang as i32;
        self.num_mem = num_mem as i32;
        self.max_mem = max_mem as i32;
        self.slogan = slogan;
        self.noi_quy = noi_quy;
        self.name_thu_linh = name_thu_linh;
        self.coin = coin;
        self.gold = gold;
        self.thanh_tich = thanh_tich;
    }

    pub fn can_add_mem(&self) -> bool {
        Self::role_can_invite(self.chuc_vu)
    }

    pub fn role_can_invite(role: i8) -> bool {
        matches!(role, 126 | 127)
    }

    pub fn has_manage_rights(&self) -> bool {
        matches!(self.chuc_vu, 125..=127)
    }

    pub fn role_name(chuc_vu: i8) -> &'static str {
        if (121..=127).contains(&chuc_vu) {
            CHUC_VU_CLAN[(127 - chuc_vu) as usize]
        } else {
            "Thành viên"
        }
    }
}

/// Party member descriptor matching `GameObjects/ObjectParty.java`.
#[derive(Clone, Debug, Default)]
pub struct ThanhVienNhom {
    pub lv: i16,
    pub name: String,
    pub id_area: i8,
    pub id_map: i32,
    pub position: Option<(i32, i32)>,
    pub hp: i32,
    pub max_hp: i32,
    pub is_remove: bool,
}

impl ThanhVienNhom {
    pub fn new(name: String, lv: i16, id_map: i32, id_area: i8) -> Self {
        Self {
            lv,
            name,
            id_area,
            id_map,
            position: None,
            hp: 0,
            max_hp: 0,
            is_remove: false,
        }
    }

    pub fn set_position(&mut self, x: i32, y: i32, hp: i32, max_hp: i32) {
        self.position = Some((x, y));
        self.max_hp = max_hp.max(0);
        self.hp = hp.clamp(0, self.max_hp);
    }
}

/// Active player party matching `GameObjects/MainParty.java`.
#[derive(Clone, Debug, Default)]
pub struct NhomChoi {
    pub name_main: String,
    pub members: Vec<ThanhVienNhom>,
    pub is_clear: bool,
}

impl NhomChoi {
    pub fn new(leader_name: String, lv: i16, id_map: i32, id_area: i8) -> Self {
        let mut p = Self {
            name_main: leader_name.clone(),
            members: Vec::new(),
            is_clear: false,
        };
        p.add_member(leader_name, lv, id_map, id_area);
        p
    }

    pub fn add_member(&mut self, name: String, lv: i16, id_map: i32, id_area: i8) {
        self.members.push(ThanhVienNhom::new(name, lv, id_map, id_area));
    }

    pub fn set_pos(&mut self, name: &str, x: i32, y: i32, hp: i32, max_hp: i32) {
        if let Some(member) = self.members.iter_mut().find(|member| member.name.eq_ignore_ascii_case(name)) {
            member.set_position(x, y, hp, max_hp);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum LoaiSuKien {
    Chat = 0,
    KetBan = 1,
    Party = 2,
    BuySell = 3,
    ThachDau = 4,
    MoiVaoClan = 5,
}

#[derive(Clone, Debug)]
pub enum MenuCongDong {
    TradeFunctions { revision: u64 },
    ConfirmTrade { revision: u64 },
    PartyMember(String),
    Invitation(SuKienGame),
    WorldChat(String),
    RemoveFriend(String),
    ChatTab(String),
    ListRow { kind: i8, row: DongMayChu },
    GuildRoles { clan_id: i32, name: String },
}

#[derive(Clone, Debug)]
pub enum ThaoTacCongDong {
    Trade { revision: u64, choice: i8 }, // 0 gold, 1 lock, 2 chat, 3 complete
    PartyMember { name: String, choice: i8 }, // 0 friend, 1 private chat, 2 remove
    Event { event: SuKienGame, choice: i8 },
    WorldChat(String),
    RemoveFriend { name: String, confirmed: bool },
    Inspect { name: String, kind: i8 },
    Chat(String),
    RefreshFriends,
    DeleteChatTab(String),
    CloseChat,
    ClanInfo(i32),
    ClanMembers(i32),
    GuildRoles { clan_id: i32, name: String },
    GuildRole { clan_id: i32, name: String, role: i8 },
    GuildKick { clan_id: i32, name: String },
    GuildMemberInfo { clan_id: i32, name: String },
    Challenge(String),
}

/// Interactive social/challenge event entry matching `GameObjects/MainEvent.java`.
#[derive(Clone, Debug)]
pub struct SuKienGame {
    pub id_obj: i32,
    pub kind: LoaiSuKien,
    pub is_new: bool,
    pub num_thach_dau: i32,
    pub name_event: String,
    pub content_event: String,
    pub is_remove: bool,
}

impl SuKienGame {
    pub fn new(id_obj: i32, kind: LoaiSuKien, name_event: String, content_event: String) -> Self {
        Self {
            id_obj,
            kind,
            is_new: true,
            num_thach_dau: 0,
            name_event,
            content_event,
            is_remove: false,
        }
    }
}

/// Entry displayed inside `List_Server` / Friend list / Top rankings.
#[derive(Clone, Debug, Default)]
pub struct DongMayChu {
    pub preview: Option<crate::game_objects::main_object::DoiTuongGame>,
    pub name: String,
    pub info: String,
    pub lv: i16,
    pub rank: i32,
    pub clan_short: String,
    pub clan_chuc_vu: i8,
    pub is_online: i8,
    pub clan_id: i32,
    pub clan_icon: i16,
    pub slogan: String,
    pub is_clan_row: bool,
}

/// Trade window state shared between protocol & `BuySellScreen` (`GameScreen/Buy_Sell_Screen.java`).
#[derive(Clone, Debug, Default)]
pub struct GiaoDich {
    pub active: bool,
    pub partner_name: String,
    pub my_items: [Option<VatPham>; 9],
    pub partner_items: [Option<VatPham>; 9],
    pub my_gold: i32,
    pub partner_gold: i32,
    pub type_lock: i8,       // -1 open, 0 partner locked, 1 self locked, 2 both locked
    pub type_action: i8,     // -1 none, 0 self ok, 1 partner ok
    pub chat_self: String,
    pub chat_partner: String,
}

impl GiaoDich {
    pub fn offered_slot(&self, item: &VatPham) -> Option<usize> {
        self.my_items.iter().position(|slot| {
            slot.as_ref().is_some_and(|offered| {
                (offered.item_category, offered.id) == (item.item_category, item.id)
            })
        })
    }
}

/// Holds global Phase 4 social/friend/party/clan/event/arena state cleanly in `GameScreen`.
#[derive(Clone, Debug, Default)]
pub struct CongDong {
    pub my_clan: Option<BangHoi>,
    pub viewed_clan: Option<BangHoi>,
    pub viewed_clan_mode: i8, // 0 MY_CLAN, 1 VIEW_CLAN
    pub clan_members_inventory: Vec<VatPham>,
    pub party: Option<NhomChoi>,
    pub friends: Vec<DongMayChu>,
    pub server_list_title: String,
    pub server_list_clan_id: Option<i32>,
    pub server_list_kind: i8, // 0 friend, 1 top hero, 3 top clan, 4 clan members, 6 pk
    pub server_list_page: i8,
    pub server_list_entries: Vec<DongMayChu>,
    pub server_list_open: bool,
    pub events: Vec<SuKienGame>,
    pub unread_events: i32,
    pub trade: GiaoDich,
    pub lottery_rewards: Vec<VatPham>,
    pub open_box_items: BTreeMap<usize, VatPham>,
    pub arena_teams: [Option<(i8, i16)>; 4],
    pub arena_countdown: i64,
    pub arena_kills: i16,
    pub arena_structure_destroyed: bool,
    pub duel_until_ms: i64,
    pub duel_players: Option<(i16, i16)>,
    pub castle_clan: Option<(i32, String)>,
    pub castle_timers: Vec<(String, i64)>,
    pub castle_notice: Vec<String>,
    pub event_monster_owners: BTreeMap<i16, String>,
    pub pk_targets: Vec<i16>,
    pub x2_xp_type: i8,
    pub x2_xp_until_ms: i64,
}

impl CongDong {
    // List_Server.commandPointer/doMenu: member and clan lists have no page commands.
    // 99 means unpaged; negative pages are terminal and can only go backwards.
    pub fn server_list_prev_page(&self) -> Option<i8> {
        (matches!(self.server_list_kind, 1 | 6) && !matches!(self.server_list_page, 0 | 99))
            .then(|| (i16::from(self.server_list_page).abs() - 1) as i8)
    }

    pub fn server_list_next_page(&self) -> Option<i8> {
        (matches!(self.server_list_kind, 1 | 6) && self.server_list_page >= 0 && self.server_list_page != 99)
            .then(|| (i16::from(self.server_list_page) + 1) as i8)
    }

    pub fn double_xp_remaining_minutes(&self, now_ms: i64) -> Option<i64> {
        let remaining = self.x2_xp_until_ms.saturating_sub(now_ms);
        (self.x2_xp_type == 1 && remaining > 0).then(|| (remaining - 1) / 60_000 + 1)
    }

    pub fn add_event(&mut self, name: String, kind: LoaiSuKien, content: String, id_obj: i32) {
        if let Some(ev) = self.events.iter_mut().find(|e| e.name_event == name && e.kind == kind) {
            ev.content_event = content;
            ev.id_obj = id_obj;
            ev.is_new = true;
            ev.is_remove = false;
        } else {
            self.events.insert(0, SuKienGame::new(id_obj, kind, name, content));
        }
        self.unread_events = self.events.iter().filter(|e| e.is_new && !e.is_remove).count() as i32;
    }

    pub fn seed_demo_social(&mut self) {
        let mut clan = BangHoi::new(101, 12, "VN", 127);
        clan.set_info(
            "Đại Việt Hiệp Sĩ".into(),
            8,
            640,
            2,
            24,
            30,
            "Đoàn kết săn boss & Công thành chiến!".into(),
            "1. Hòa đồng bang hội\n2. Đóng quỹ mỗi tuần\n3. Hỗ trợ tân thủ".into(),
            "knight_rust".into(),
            1_250_000,
            420,
            vec![
                ThanhTichBang { id: 1, num: 5, name_thanh_tich: "Vô địch Công Thành".into() },
                ThanhTichBang { id: 2, num: 12, name_thanh_tich: "Top Săn Boss".into() },
            ],
        );
        self.my_clan = Some(clan.clone());
        self.viewed_clan = Some(clan);
        let mut party = NhomChoi::new("knight_rust".into(), 40, 0, 0);
        party.add_member("phapsu".into(), 39, 0, 0);
        party.add_member("satthu".into(), 41, 0, 0);
        self.party = Some(party);
        self.friends = vec![
            DongMayChu {
                name: "phapsu".into(),
                info: "Lv.39 - Làng Sói".into(),
                lv: 39,
                clan_short: "VN".into(),
                is_online: 1,
                ..Default::default()
            },
            DongMayChu {
                name: "satthu".into(),
                info: "Lv.41 - Đấu Trường".into(),
                lv: 41,
                clan_short: "VN".into(),
                is_online: 1,
                ..Default::default()
            },
        ];
        self.events.clear();
        self.add_event("satthu".into(), LoaiSuKien::BuySell, "Mời bạn giao dịch!".into(), 202);
        self.add_event("phapsu".into(), LoaiSuKien::Party, "Mời bạn vào nhóm".into(), 201);
        self.add_event("ronglua".into(), LoaiSuKien::ThachDau, "Gửi lời mời thách đấu (10.000 Vàng)".into(), 203);
    }
}
