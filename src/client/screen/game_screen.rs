use std::collections::VecDeque;

use crate::clib::m_font::{BoPhongChu, ALIGN_CENTER, ALIGN_LEFT, ALIGN_RIGHT};
use crate::clib::m_graphics::{DoHoa, HCENTER, LEFT, TOP, VCENTER};
use crate::clib::m_system::current_time_millis;
use crate::clib::session_me::PhienMang;
use crate::effect::{QuanLyHieuUng, HieuUngSo, BongChat};
use crate::game_objects::char_part_info::KhoAnhBoPhan;
use crate::game_objects::main_object::{
    distance, update_find_road, DoiTuongGame, TrangThaiNhanVat, KhoAnhGame, AC_DIE, AC_FIRE,
    AC_MOVE, CAT_MONSTER, CAT_NPC, CAT_PLAYER,
};
use crate::map::load_map::{BanDo, T_MAP_NORMAL, T_MAP_SLOW, T_MAP_STAND, W_TILE};
use crate::map::map_background::NenBanDo;
use crate::model::av_main::{GiaoDienNen, TaiNguyenGiaoDien};
use crate::model::camera::MayQuay;
use crate::model::item::{HanhTrang, DoRot, LoaiCuaHang};
use crate::net::phase3_decoder::MenuDongNhan;
use crate::net::phase3_service::GoiLenhGame;
use crate::screen::hud::{ThaoTacHud, BangDieuKhien};
use crate::screen::tab_screen::{ThaoTacTab, BangTabGame, TAB_INVEN, TAB_SKILL};
use crate::skill::{m_effect_kill, BoKyNang, HOTKEY_POTION, HOTKEY_SKILL, M_PLASH, SKILL_ACTIVE, SKILL_BUFF, BUFF_ME, BUFF_TEAM, BUFF_ENEMY};
use crate::ui::chat::{BamBongChat, ONhapChat, KhungChat, ThaoTacChat};
use crate::ui::i_command::{NoiNhanLenh, LenhGiaoDien};
use crate::ui::input_dialog::HopNhap;
use crate::game_objects::pet_mount::{ThuDongHanh, HieuUngThoiTiet};
use crate::model::rebuild::TrangThaiRen;
use crate::model::social::CongDong;
use crate::screen::info_other_player::ManXemNick;
use crate::screen::rebuild::BangRen;
use crate::screen::social_screens::{
    ManMuaBan, ManBangHoi, ManSuKien, ManMoLy, ManChonMayChu,
};
use crate::screen::world_map::{paint_minimap, BanDoNhoMoRong, BanDoTheGioi};

const BOSS_ATTACK_LIMIT: i32 = 220;

pub(crate) enum MucTieuNhiemVu {
    Guild(&'static str),
    Main { catalog_ids: Vec<i16>, name: &'static str },
    Boss { index: usize, id: i32 },
}

impl MucTieuNhiemVu {
    pub(crate) fn matches(&self, actor: &DoiTuongGame) -> bool {
        match self {
            Self::Guild(name) => crate::managed_client::folded(&actor.name) == *name,
            Self::Main { catalog_ids, name } if catalog_ids.is_empty() => {
                crate::managed_client::folded(&actor.name).contains(name)
            }
            Self::Main { catalog_ids, .. } => catalog_ids.contains(&actor.catalogy_monster),
            Self::Boss { index, id } => actor.id == *id && actor.hp > 0 && !actor.is_stop
                && knight_client::boss::name_index(&actor.name) == Some(*index),
        }
    }
}

/// In-game world view, combat engine, overlays & HUD (`GameScreen` + `PaintInfoGameScreen`).
#[derive(Clone)]
pub enum LoaiMenuGame {
    Social(crate::model::social::MenuCongDong),
    MapChart,
    AreaList,
    ConfirmPoints { kind: i8, id: i8, points: i16 },
    ConfirmCancelQuest { id: i16, is_main: bool },
    MainMenu,
    QuickChat,
    ClanMenu { clan_id: i32, functions: bool },
    ChucNangMenu,
    AutoMenu,
    PkMenu,
    PartyMenu,
    PlayerContext {
        id: i32,
        name: String,
    },
    NpcTalk {
        npc_id: i32,
        speaker_name: String,
        big_avatar: i16,
        type_obj: i8,
        talk_text: String,
        items: Vec<LenhGiaoDien>,
        disable_close: bool,
    },
    SimpleNpcMenu {
        title: String,
        items: Vec<LenhGiaoDien>,
    },
    NpcQuestList {
        npc_id: i32,
        raw_id: i32,
    },
    ReadQuest { completed: bool, id: i16, is_main: bool },
    NpcInfoMessage {
        text: String,
    },
    ConfirmRebuildPay {
        fast: bool,
    },
    ConfirmRebuildWing,
    RebuildInfo,
    ConfirmReplacePlus {
        prompt: String,
    },
    PromptConfirmBuyShop {
        idx: usize,
        qty: i16,
    },
    OpenBuyCustomQty {
        idx: usize,
    },
    OwnStoreMenu {
        idx: usize,
    },
    ConfirmStoreOffer(crate::model::item::MonBan),
    ConfirmStoreMove,
    ItemContextMenu {
        idx: usize,
    },
    ChestItemContextMenu {
        idx: usize,
    },
    EquipmentDetails {
        slot: u8,
    },
    PetKeeperDetails { idx: usize },
    ConfirmDeleteItem {
        idx: usize,
    },
    ConfirmSellItem {
        idx: usize,
    },
    ConfirmSellMoreItems { color: i8 },
    ShopBuyMenu {
        idx: usize,
    },
    MountPicker {
        mounts: Vec<(i16, String)>,
    },
    PartyDialog,
    ConfirmDoSat,
    ConfirmLogout,
    ConfirmLeaveClan { clan_id: i32 },
    PickPetFood(crate::model::item::MonChoPetAn),
    ConfirmPetFood {
        target: crate::model::item::MonChoPetAn,
        item: (i8, i32),
    },
    ConfirmEventBuy {
        idx: usize,
        prompt: String,
    },
    HotkeySlotMenu {
        is_skill: bool,
        id: i16,
        type_potion: i8,
    },
    SkillDetails { skill_id: i32 },
    RingSlotMenu {
        item_target: (i8, i32),
    },
    InspectPlayerContext {
        name: String,
        can_challenge: bool,
    },
}

#[derive(Clone, Debug)]
pub struct ChoRaKyNang {
    pub target_id: i32,
    pub target_type: i8,
    pub skill_id: usize,
    pub x_fire: i32,
    pub y_fire: i32,
    pub hit_frame: i32,
    pub swing_started: bool,
    pub packet_sent: bool,
    pub retry_ticks: i32,
    pub managed_auto: bool,
}

#[derive(Clone, Debug)]
pub struct KyNangTuXa {
    pub caster_id: i32,
    pub caster_type: i8,
    pub skill_class: i32,
    pub hit_frame: i32,
    pub targets: Vec<(i32, i8)>,
}

#[derive(Clone, Debug)]
pub struct ChuoiNhiemVu {
    pub quest: crate::model::item::DuLieuNhiemVu,
    pub npc_id: i32,
    pub steps: Vec<String>,
    pub step_idx: usize,
}

pub struct ManChoi {
    pub combo_image: Option<crate::clib::m_image::Anh>,
    pub combo_time: i32,
    pub world_data_effects: Vec<(i16, i32, i32, usize, i32)>,
    pub player: TrangThaiNhanVat,
    pub vec_players: Vec<DoiTuongGame>,
    pub obj_focus: Option<(i32, i8)>,
    pub camera_main: MayQuay,
    pub is_map_lang: bool,
    pub map_back: Option<NenBanDo>,
    pub cmd_menu: LenhGiaoDien,
    pub name_map_banner_timer: i32,
    pub info_char_banner: Option<(String, i32)>,
    pub pending_menu_request: Option<LoaiMenuGame>,
    pub(crate) battlefield_code_submitted: bool,
    pub pending_dialog_text: Option<String>,
    pub pending_hotkey_assign: Option<(bool, i16, i8)>,
    pub pending_npc_walk: Option<(i32, i8)>,
    pub last_npc_id: i32,
    pub pending_attack: Option<ChoRaKyNang>,
    pub pending_remote_skills: Vec<KyNangTuXa>,
    pub active_quest: Option<ChuoiNhiemVu>,
    pub server_help_steps: Vec<String>,
    pub server_help_idx: usize,
    pub server_help_npc: i32,
    pub auto_anchor: Option<(i32, i32)>,
    pub managed_hide_name: bool,
    pub managed_farm_anchor: Option<(i32, i32)>,
    pub(crate) managed_ranged_attack: bool,
    managed_rotate_targets: bool,
    last_managed_target: Option<(bool, i32)>,
    pub managed_route_pending: bool,
    pub managed_farm_paused: bool,
    pub(crate) managed_boss_reading: bool,
    pub(crate) last_boss_attack_logged: Option<i32>,
    pub(crate) last_boss_reply_logged: Option<i32>,
    pub(crate) managed_boss_loot: Option<(i32, i32)>,
    pub(crate) managed_auto_fire: bool,
    pub auto_combat_engaged: bool,
    pub managed_attack_range: Option<i32>,
    pub managed_preferred_monsters: Vec<String>,
    pub managed_ignored_monsters: Vec<String>,
    pub(crate) managed_quest_target: Option<MucTieuNhiemVu>,
    pub(crate) managed_quest_items: Vec<i16>,
    pub managed_preferred_drops: Vec<String>,
    pub auto_skill_cursor: usize,
    managed_attack_recovery: bool,
    pub(crate) managed_skill_hotkeys: bool,
    pub auto_hpmp_enabled: bool,
    pub auto_hp_pct: i32,
    pub auto_mp_pct: i32,
    pub auto_priority_large_first: bool,
    pub auto_get_item_enabled: bool,
    pub(crate) managed_pull_drops: bool,
    pub auto_item_color_filter: i8,
    pub auto_potion_mode: i8,
    pub auto_money_mode: i8,
    pub auto_buff_enabled: [bool; 3],
    pub auto_buff_ids: Vec<i16>,
    pub last_auto_buff_ms: i64,
    manual_movement_requested: bool,
    pub(crate) manual_movement_revision: u64,
    pub(crate) disciple_ticket_use_revision: u64,
    // Phase 3 subsystems
    pub hud: BangDieuKhien,
    pub effects: QuanLyHieuUng,
    pub monster_skill_ranges: [i16; 256],
    pub inven: HanhTrang,
    pub skills: BoKyNang,
    pub tab_screen: BangTabGame,
    pub chat_bar: ONhapChat,
    pub msg_chat: KhungChat,
    pub pending_dynamic_menu: Option<MenuDongNhan>,
    pub(crate) npc_interaction_revision: u64,
    auto_fire_cooldown: i32,
    // Phase 4 subsystems
    pub social: CongDong,
    pub rebuild: TrangThaiRen,
    pub pet: Option<ThuDongHanh>,
    pub weathers: Vec<HieuUngThoiTiet>,
    pub weather_wind: crate::game_objects::weather::GioThoiTiet,
    pub screen_shake_ticks: i32,
    pub flash_rect: Option<(i32, i32, i32, i32, i32, bool)>,
    pub countdown: Option<(String, i64)>,
    pub world_map: BanDoTheGioi,
    pub mini_full: BanDoNhoMoRong,
    pub info_other: ManXemNick,
    pub rebuild_panel: BangRen,
    pub clan_screen: ManBangHoi,
    pub buy_sell_screen: ManMuaBan,
    pub event_screen: ManSuKien,
    pub lottery_screen: ManMoLy,
    pub server_list_screen: ManChonMayChu,
    pub input_dialog: HopNhap,
    pub areas: Vec<(i8, String)>,
}

impl ManChoi {
    pub fn new(w: i32, h: i32, is_touch: bool) -> Self {
        let mut cmd_menu = LenhGiaoDien::new("", 10, 0, NoiNhanLenh::GameScreen);
        if is_touch {
            cmd_menu.set_pos(20, 56, false, "");
            cmd_menu.w_img_cmd = 30;
            cmd_menu.h_img_cmd = 30;
        }
        let skills = BoKyNang::default();
        let mut hud = BangDieuKhien::new(w, h, is_touch);
        hud.recompute_layout(w, h);
        let tab_screen = BangTabGame::new(w, h, is_touch);
        let mut chat_bar = ONhapChat::default();
        chat_bar.update_layout(w, h);
        let mut msg_chat = KhungChat::default();
        msg_chat.update_layout(w, h, is_touch);
        Self {
            player: TrangThaiNhanVat::new(),
            vec_players: Vec::new(),
            obj_focus: None,
            camera_main: MayQuay::new(),
            is_map_lang: false,
            map_back: None,
            cmd_menu,
            name_map_banner_timer: 80,
            info_char_banner: None,
            pending_menu_request: None,
            battlefield_code_submitted: false,
            pending_dialog_text: None,
            pending_hotkey_assign: None,
            pending_npc_walk: None,
            last_npc_id: -1,
            pending_attack: None,
            pending_remote_skills: Vec::new(),
            combo_image: None, combo_time: -1, world_data_effects: Vec::new(),
            active_quest: None,
            server_help_steps: Vec::new(),
            server_help_idx: 0,
            server_help_npc: -1,
            auto_anchor: None,
            managed_hide_name: false,
            managed_farm_anchor: None,
            managed_ranged_attack: false,
            managed_rotate_targets: false,
            last_managed_target: None,
            managed_route_pending: false,
            managed_farm_paused: false,
            managed_boss_reading: false,
            last_boss_attack_logged: None,
            last_boss_reply_logged: None,
            managed_boss_loot: None,
            managed_auto_fire: false,
            auto_combat_engaged: false,
            managed_attack_range: None,
            managed_preferred_monsters: Vec::new(),
            managed_ignored_monsters: Vec::new(),
            managed_quest_target: None,
            managed_quest_items: Vec::new(),
            managed_preferred_drops: Vec::new(),
            auto_skill_cursor: 0,
            managed_attack_recovery: false,
            managed_skill_hotkeys: false,
            auto_hpmp_enabled: false,
            auto_hp_pct: 50,
            auto_mp_pct: 50,
            auto_priority_large_first: false,
            auto_get_item_enabled: false,
            managed_pull_drops: false,
            auto_item_color_filter: 0,
            auto_potion_mode: 0,
            auto_money_mode: 0,
            auto_buff_enabled: [false; 3],
            auto_buff_ids: Vec::new(),
            last_auto_buff_ms: 0,
            manual_movement_requested: false,
            manual_movement_revision: 0,
            disciple_ticket_use_revision: 0,
            hud,
            effects: QuanLyHieuUng::default(),
            monster_skill_ranges: [0; 256],
            inven: HanhTrang::default(),
            skills,
            tab_screen,
            chat_bar,
            msg_chat,
            pending_dynamic_menu: None,
            npc_interaction_revision: 0,
            auto_fire_cooldown: 0,
            social: CongDong::default(),
            rebuild: TrangThaiRen::new(),
            pet: None,
            weathers: Vec::new(),
            weather_wind: crate::game_objects::weather::GioThoiTiet::new(),
            screen_shake_ticks: 0,
            flash_rect: None,
            countdown: None,
            world_map: BanDoTheGioi::new(w, h),
            mini_full: BanDoNhoMoRong::new(),
            info_other: ManXemNick::new(w, h, is_touch),
            rebuild_panel: BangRen::new(w, h),
            clan_screen: ManBangHoi::new(w, h),
            buy_sell_screen: ManMuaBan::new(w, h),
            event_screen: ManSuKien::new(w, h),
            lottery_screen: ManMoLy::new(w, h),
            server_list_screen: ManChonMayChu::new(w, h),
            input_dialog: HopNhap::new(),
            areas: Vec::new(),
        }
    }

    pub fn resize(&mut self, w: i32, h: i32) {
        self.hud.recompute_layout(w, h);
        if self.tab_screen.tai_tho {
            self.hud.set_tai_tho(true);
        }
        self.tab_screen.recompute_layout(w, h, self.hud.is_touch_controls);
        self.chat_bar.update_layout(w, h);
        self.msg_chat.update_layout(w, h, self.hud.is_touch_controls);
        self.resize_phase4(w, h);
    }

    /// Resets per-character world/inventory state on `listChar` (`cmd 13`) while preserving `cmd 25` templates!
    pub fn reset_for_char_select(&mut self, w: i32, h: i32, is_touch: bool) {
        self.player = TrangThaiNhanVat::new();
        self.vec_players.clear();
        self.obj_focus = None;
        self.pending_menu_request = None;
        self.pending_dialog_text = None;
        self.pending_hotkey_assign = None;
        let defaults = BoKyNang::default();
        self.skills.hotkeys = defaults.hotkeys;
        self.skills.skills.clear();
        self.skills.level_tab = 0;
        self.skills.cur_lv_skill = defaults.cur_lv_skill;
        self.skills.plus_lv_skill = defaults.plus_lv_skill;
        self.skills.delay_skill = defaults.delay_skill;
        self.skills.delay_potion = defaults.delay_potion;
        self.skills.global_cooldown = defaults.global_cooldown;
        self.skills.last_time_ms = defaults.last_time_ms;
        self.skills.last_time_attack_ms = defaults.last_time_attack_ms;
        self.pending_npc_walk = None;
        self.pending_attack = None;
        self.pending_remote_skills.clear();
        self.active_quest = None;
        self.server_help_steps.clear();
        self.server_help_idx = 0;
        self.auto_anchor = None;
        self.managed_skill_hotkeys = false;
        self.auto_hpmp_enabled = false;
        self.auto_hp_pct = 50;
        self.auto_mp_pct = 50;
        self.auto_priority_large_first = false;
        self.auto_get_item_enabled = false;
        self.managed_pull_drops = false;
        self.auto_item_color_filter = 0;
        self.auto_potion_mode = 0;
        self.auto_money_mode = 0;
        self.auto_buff_enabled = [false; 3];
        self.auto_buff_ids.clear();
        self.last_auto_buff_ms = 0;
        self.manual_movement_requested = false;
        self.hud.auto_hpmp_active = false;
        self.hud.is_auto_fire = false;
        self.managed_auto_fire = false;
        self.auto_combat_engaged = false;
        self.managed_rotate_targets = false;
        self.last_managed_target = None;
        self.managed_quest_target = None;
        self.managed_quest_items.clear();
        self.auto_skill_cursor = 0;
        self.managed_attack_recovery = false;
        self.hud.auto_item_active = false;
        self.hud.auto_buff_active = false;
        self.inven.reset_character_items();
        self.social = CongDong::default();
        self.effects.clear_scene();
        self.effects.preloaded_clazz = None;
        self.tab_screen.close_pet_food_inventory();
        self.tab_screen.is_show = false;
        self.msg_chat.is_show = false;
        self.chat_bar.is_show = false;
        self.pet = None;
        self.weathers.clear();
        self.hud.is_touch_controls = is_touch;
        self.resize(w, h);
    }

    pub fn flush_pending_requests(&mut self, session: Option<&PhienMang>) {
        let Some(s) = session else { return };
        if !s.is_connected() {
            return;
        }
        for req_id in self.inven.pending_icon_requests.drain(..) {
            crate::net::global_service::DichVuMang::load_image(s, req_id);
        }
        for req_id in self.skills.pending_skill_icons.drain(..) {
            crate::net::global_service::DichVuMang::load_image(s, req_id);
        }
        for mat_id in self.inven.pending_material_requests.drain(..) {
            GoiLenhGame::send(s, GoiLenhGame::build_request_material_tem(mat_id));
        }
        let drain_n = self.effects.pending_eff_requests.len().min(8);
        for eff_id in self.effects.pending_eff_requests.drain(..drain_n) {
            crate::net::global_service::DichVuMang::load_image_data_part_char(s, 110, eff_id);
        }
    }

    pub fn add_info_char(&mut self, msg: impl Into<String>) {
        self.info_char_banner = Some((msg.into(), 70));
    }

    /// Resolves speaker name and big portrait (`IdBigAvatar >= 0`) for the last interacted NPC (`Menu2.IdNPCLast`).
    pub fn npc_talk_header(&self, npc_id: i32) -> (String, i16) {
        self.vec_players
            .iter()
            .find(|o| o.is_npc_actor() && (o.id == npc_id || o.get_npc_wire_id() as i32 == npc_id))
            .map(|o| {
                let name = if !o.name.is_empty() { o.name.clone() } else { o.name_giaotiep.clone() };
                (name, o.id_big_avatar)
            })
            .unwrap_or_else(|| ("NPC".into(), -1))
    }

    pub fn can_invite_to_clan(&self) -> bool {
        self.player.main.my_clan.as_ref().is_some_and(|clan| {
            crate::model::social::BangHoi::role_can_invite(clan.chuc_vu)
        })
    }

    fn is_area_sign(npc: &DoiTuongGame) -> bool {
        npc.is_npc_actor() && [&npc.name, &npc.name_giaotiep].iter()
            .any(|name| name.trim().eq_ignore_ascii_case("Khu"))
    }

    pub(crate) fn nearest_area_sign(&self) -> Option<(i32, i32)> {
        let player = &self.player.main;
        self.vec_players.iter()
            .filter(|npc| !npc.is_remove && !npc.is_stop && Self::is_area_sign(npc))
            .min_by_key(|npc| distance(player.x, player.y, npc.x, npc.y))
            .map(|npc| (npc.x, npc.y))
    }

    pub fn start_npc_interaction(&mut self, npc_id: i32, npc_type: i8, session: Option<&PhienMang>) {
        let mut actors = self.vec_players.iter().filter(|object| object.is_npc_actor());
        let npc = actors.clone()
            .find(|object| (object.id, object.type_object) == (npc_id, npc_type))
            .or_else(|| actors.find(|object| i32::from(object.get_npc_wire_id()) == npc_id));
        let Some(npc) = npc.cloned() else { return; };
        self.npc_interaction_revision = self.npc_interaction_revision.wrapping_add(1);
        if Self::is_area_sign(&npc) {
            crate::clib::diagnostics::record(format_args!("area sign clicked npc={}", npc.id));
            self.pending_menu_request = Some(LoaiMenuGame::AreaList);
            return;
        }
        if npc.is_object_npc {
            return;
        }
        let px = self.player.main.x;
        let py = self.player.main.y;
        self.player.main.direction = if (px - npc.x).abs() > (py - npc.y).abs() {
            if px > npc.x { 2 } else { 3 }
        } else if py > npc.y {
            1
        } else {
            0
        };
        self.player.pos_trans_road.clear();
        self.player.main.reset_action();
        self.pending_npc_walk = None;
        self.pending_menu_request = None;

        let wire_id = npc.get_npc_wire_id();
        self.last_npc_id = wire_id as i32;
        if npc.is_person == 0 {
            if let Some(s) = session.filter(|s| s.is_connected()) {
                GoiLenhGame::send(s, GoiLenhGame::build_getlist_from_npc(wire_id));
            }
            return;
        }

        let q_marker = self
            .inven
            .npc_quest_marker(wire_id as i32)
            .max(self.inven.npc_quest_marker(npc.id));
        let mut items = Vec::new();
        if !npc.name_giaotiep.trim().is_empty() {
            items.push(LenhGiaoDien::new(&npc.name_giaotiep, 50, wire_id as i32, NoiNhanLenh::GameScreen));
        }
        if q_marker > 0 {
            let sub_q = (((npc.id as i16 as u16 as u32) << 16) | (wire_id as i16 as u16 as u32)) as i32;
            items.push(LenhGiaoDien::new("Nhiệm vụ", 51, sub_q, NoiNhanLenh::GameScreen));
        }
        if npc.type_object == CAT_PLAYER && !npc.is_npc_server {
            self.pending_menu_request = Some(LoaiMenuGame::SimpleNpcMenu {
                title: "Giao tiếp".into(),
                items,
            });
            return;
        }
        let speaker = if !npc.name.is_empty() {
            npc.name
        } else {
            npc.name_giaotiep
        };
        self.pending_menu_request = Some(LoaiMenuGame::NpcTalk {
            npc_id: wire_id as i32,
            speaker_name: speaker,
            big_avatar: npc.id_big_avatar,
            type_obj: CAT_NPC,
            talk_text: npc.info_object,
            items,
            disable_close: false,
        });
    }

    pub fn add_or_update_object(&mut self, mut obj: DoiTuongGame) {
        if let Some(existing) = self
            .vec_players
            .iter_mut()
            .find(|o| o.id == obj.id && o.type_object == obj.type_object)
        {
            if !existing.is_remove && obj.type_object == CAT_PLAYER && !obj.is_npc_actor()
                && (existing.name.is_empty() || obj.name.is_empty() || existing.name == obj.name)
            {
                obj.store_slogan = existing.store_slogan.clone();
                obj.store_popup = existing.store_popup.clone();
            }
            *existing = obj;
        } else {
            self.vec_players.push(obj);
        }
    }

    pub fn player_store_request(&self, seller_id: i16, name: &str) -> Option<crate::clib::session_me::GoiTin> {
        self.vec_players.iter().find(|actor| {
            actor.id == i32::from(seller_id) && actor.id != self.player.main.id && actor.name == name
                && actor.type_object == CAT_PLAYER && !actor.is_npc_actor()
                && !actor.is_remove && actor.store_slogan.is_some()
        }).map(|_| crate::net::phase4_service::GoiLenhPhu::build_store_view(seller_id))
    }

    pub fn is_selling(&self) -> bool {
        self.inven.own_store_open || self.player.main.store_slogan.is_some()
    }

    fn auto_fire_enabled(&self) -> bool {
        self.hud.is_auto_fire || self.managed_auto_fire
    }

    pub(crate) fn auto_fire_engaged(&self) -> bool {
        self.auto_fire_enabled() && self.auto_combat_engaged
    }

    pub fn pause_auto_combat(&mut self) {
        self.managed_attack_recovery = false;
        self.last_managed_target = None;
        self.auto_combat_engaged = false;
        self.auto_anchor = None;
        self.managed_farm_anchor = None;
        self.managed_route_pending = false;
        self.managed_farm_paused = false;
        self.managed_quest_target = None;
        self.managed_quest_items.clear();
    }

    pub fn request_manual_movement(&mut self) {
        self.manual_movement_requested = true;
        self.manual_movement_revision = self.manual_movement_revision.wrapping_add(1);
        if self.managed_attack_range.is_none() || !self.auto_fire_enabled() {
            self.pause_auto_combat();
        }
        self.pending_npc_walk = None;
        // Protect the active swing, but let movement cancel a farm cast waiting after its animation.
        if self.pending_attack.as_ref().is_some_and(|cast| {
            !cast.swing_started || cast.managed_auto && self.player.main.action != AC_FIRE
        }) {
            self.pending_attack = None;
        }
    }

    pub(crate) fn prepare_managed_travel(&mut self) {
        self.managed_route_pending = true;
        self.player.pos_trans_road.clear();
        self.pending_npc_walk = None;
        if self.pending_attack.as_ref().is_some_and(|cast| cast.managed_auto && !cast.swing_started) {
            self.pending_attack = None;
        }
    }

    pub(crate) fn cancel_managed_walk(&mut self) {
        self.prepare_managed_travel();
        let player = &mut self.player;
        player.count_auto_move = 0;
        player.x_stop_move = 0;
        player.y_stop_move = 0;
        player.main.vx = 0;
        player.main.vy = 0;
        player.main.to_x = player.main.x;
        player.main.to_y = player.main.y;
        if player.main.action == AC_MOVE {
            player.main.reset_action();
        }
    }

    /// GameScreen case 16 arms auto mode; selecting/attacking a monster starts the fight.
    pub fn toggle_auto_fire(&mut self) {
        self.hud.is_auto_fire = !self.hud.is_auto_fire;
        self.pause_auto_combat();
        self.auto_fire_cooldown = 0;
        if self.hud.is_auto_fire && self.pending_attack.as_ref()
            .is_some_and(|cast| cast.target_type == CAT_MONSTER && !cast.swing_started)
        {
            let cast = self.pending_attack.take().unwrap();
            self.player.pos_trans_road.clear();
            self.player.main.reset_action();
            self.obj_focus = Some((cast.target_id, cast.target_type));
            self.start_or_approach_skill(cast.skill_id, None);
        }
    }

    pub fn block_store_movement(&mut self) -> bool {
        if !self.is_selling() { return false; }
        self.player.stop_movement_for_store();
        self.pending_npc_walk = None;
        self.pending_attack = None;
        if !self.inven.store_request_pending() {
            self.pending_menu_request = Some(LoaiMenuGame::ConfirmStoreMove);
        }
        true
    }

    pub fn find_object_mut(&mut self, id: i32, type_object: i8) -> Option<&mut DoiTuongGame> {
        self.vec_players.iter_mut().find(|o| {
            (type_object == CAT_NPC
                && o.is_npc_actor()
                && (o.id == id || o.get_npc_wire_id() as i32 == id))
                || (o.type_object == type_object && o.id == id)
        })
    }

    pub fn remove_change_map(&mut self) {
        self.battlefield_code_submitted = false;
        self.managed_boss_reading = false;
        self.managed_boss_loot = None;
        self.combo_image = None; self.combo_time = -1; self.world_data_effects.clear();
        self.manual_movement_requested = false;
        self.pause_auto_combat();
        if self.player.main.buff_cast_hold_ticks > 0 { self.player.main.reset_action(); }
        self.vec_players.clear();
        self.inven.active_drops.clear();
        if let Some(party) = &mut self.social.party {
            for member in &mut party.members {
                member.position = None;
            }
        }
        self.effects.clear_scene();
        self.obj_focus = None;
        self.pending_npc_walk = None;
        self.last_npc_id = -1;
        self.pending_attack = None;
        self.pending_remote_skills.clear();
        self.pending_menu_request = None;
        self.pending_dialog_text = None;
        self.pending_dynamic_menu = None;
        self.pending_hotkey_assign = None;
        self.active_quest = None;
        self.server_help_steps.clear();
        self.server_help_idx = 0;
        self.auto_anchor = None;
        self.info_other.is_show = false;
        self.mini_full.is_show = false;
        self.rebuild_panel.is_show = false;
        self.close_trade_input();
        self.social.trade = Default::default();
        self.social.arena_teams = [None; 4];
        self.social.arena_countdown = 0;
        self.social.arena_kills = 0;
        self.social.arena_structure_destroyed = false;
        self.social.duel_until_ms = 0;
        self.social.duel_players = None;
        self.social.castle_clan = None;
        self.social.castle_timers.clear();
        self.social.castle_notice.clear();
        self.social.event_monster_owners.clear();
        self.buy_sell_screen.is_show = false;
        self.tab_screen.close_pet_food_inventory();
        if self.tab_screen.is_shop_mode {
            self.tab_screen.is_show = false;
        }
        self.inven.active_shop = None;
        if matches!(
            self.input_dialog.purpose,
            crate::ui::input_dialog::MucDichNhap::ServerMoreInfo { .. }
                | crate::ui::input_dialog::MucDichNhap::BuyCustomQty { .. }
                | crate::ui::input_dialog::MucDichNhap::MoveChestStack { .. }
        ) {
            self.input_dialog.is_show = false;
        }
    }

    pub fn add_player_chat_bubble(&mut self, obj_id: i32, type_obj: i8, msg: &str, fonts: &BoPhongChu) {
        if obj_id == self.player.main.id && type_obj == CAT_PLAYER {
            let y = self.player.main.overhead_y() - 30;
            self.player.main.popup_chat = Some(BongChat::new(msg, self.player.main.x, y, true, fonts, 14));
        } else if let Some(o) = self.find_object_mut(obj_id, type_obj) {
            let y = o.overhead_y() - 30;
            o.popup_chat = Some(BongChat::new(msg, o.x, y, true, fonts, 14));
        }
    }

    pub fn next_focus(&mut self) {
        let px = self.player.main.x;
        let py = self.player.main.y;
        let mut monsters: Vec<(i32, i8, i32)> = self
            .vec_players
            .iter()
            .filter(|o| !o.is_remove && !o.is_stop && o.action != AC_DIE && (o.type_object == CAT_MONSTER || o.is_npc_actor()))
            .map(|o| (o.id, o.type_object, distance(px, py, o.x, o.y)))
            .collect();
        monsters.sort_by_key(|m| m.2);
        if monsters.is_empty() {
            self.obj_focus = None;
            return;
        }
        if let Some(cur) = self.obj_focus {
            if let Some(pos) = monsters.iter().position(|&(id, t, _)| (id, t) == cur) {
                let next = monsters[(pos + 1) % monsters.len()];
                self.obj_focus = Some((next.0, next.1));
                return;
            }
        }
        let first = monsters[0];
        self.obj_focus = Some((first.0, first.1));
    }

    /// Returns `true` when an actor is alive, active, and valid to keep in `obj_focus`.
    pub fn is_target_focusable(o: &DoiTuongGame) -> bool {
        !o.is_remove
            && !o.is_stop
            && !(o.type_object == CAT_MONSTER && (o.is_die || o.action == AC_DIE || o.hp <= 0))
    }

    fn focus_allows_interaction(&self) -> bool {
        self.visible_focus().is_some_and(|target| {
            target.is_npc_actor()
                || (target.type_object == CAT_PLAYER && self.player.type_pk == 0 && target.type_pk == 0)
        })
    }

    fn visible_focus(&self) -> Option<&DoiTuongGame> {
        let (id, category) = self.obj_focus?;
        self.vec_players.iter().find(|actor| {
            actor.id == id && actor.type_object == category
                && actor.visible_in_world(self.tab_screen.hide_other_players)
                && !self.effects.hides_actor(actor)
                && Self::is_target_focusable(actor)
        })
    }

    fn sync_party_positions(&mut self, map: &BanDo) {
        let Some(party) = &mut self.social.party else { return };
        let player = &self.player.main;
        let map_id = i32::from(map.id_map);
        for member in &mut party.members {
            member.position = None;
            if member.is_remove {
                continue;
            }

            if member.name.eq_ignore_ascii_case(&player.name) {
                member.id_map = map_id;
                member.id_area = map.area;
                member.set_position(player.x, player.y, player.hp, player.max_hp);
                continue;
            }

            if member.id_map == map_id && member.id_area == map.area {
                if let Some(actor) = self.vec_players.iter().find(|actor| {
                    actor.type_object == CAT_PLAYER && actor.has_char_info && !actor.is_npc_actor()
                        && !actor.is_remove && !actor.is_stop && actor.name.eq_ignore_ascii_case(&member.name)
                }) {
                    member.set_position(actor.x, actor.y, actor.hp, actor.max_hp);
                }
            }
        }
    }

    /// Clears `obj_focus` immediately when the focused monster dies or any target disappears (`Player.setAutoFire` / `GameScreen.java`).
    pub fn clear_invalid_focus(&mut self) {
        if let Some((fid, ftype)) = self.obj_focus {
            let valid = self
                .vec_players
                .iter()
                .find(|o| o.id == fid && o.type_object == ftype)
                .map(Self::is_target_focusable)
                .unwrap_or(false);
            if !valid {
                self.obj_focus = None;
            }
        }
    }

    pub fn pickup_nearest_drop(&mut self, session: Option<&PhienMang>) -> bool {
        self.pickup_drop(session, false)
    }

    pub(crate) fn viewing_inventory(&self) -> bool {
        self.tab_screen.is_show
            && !self.tab_screen.is_shop_mode
            && self.tab_screen.select_tab == crate::screen::tab_screen::TAB_INVEN
            && self.tab_screen.pet_food_target().is_none()
    }

    fn pickup_drop(&mut self, session: Option<&PhienMang>, automatic: bool) -> bool {
        const NEARBY_DISTANCE: i32 = 120;
        let px = self.player.main.x;
        let py = self.player.main.y;
        let player_id = self.player.main.id;
        let boss_loot = if automatic { self.managed_boss_loot } else { None };
        let filter_active = self.auto_get_item_enabled;
        let connected_session = session.filter(|s| s.is_connected());
        let pull_on_map = automatic && filter_active && self.managed_pull_drops && connected_session.is_some();
        let item_color = self.auto_item_color_filter;
        let potion_mode = self.auto_potion_mode;
        let inventory_full = self.inven.inventory.len() >= self.inven.max_inven.max(0) as usize;
        let preferred = if automatic { self.managed_preferred_drops.as_slice() } else { &[] };
        let quest_items = if automatic { self.managed_quest_items.as_slice() } else { &[] };
        let main_quest = matches!(self.managed_quest_target, Some(MucTieuNhiemVu::Main { .. }));
        if let Some((drop_distance, drop)) = self
            .inven
            .active_drops
            .iter_mut()
            .filter(|d| d.can_request_pickup())
            .filter_map(|d| {
                let distance = d.ground_position()
                    .map_or(i32::MAX, |(x, y)| distance(px, py, x, y));
                if distance >= NEARBY_DISTANCE
                    && !(pull_on_map && d.can_request_distant_pickup(player_id))
                {
                    return None;
                }
                let priority = matches_managed_name(&d.name, preferred);
                if let Some((x, y)) = boss_loot {
                    let nearby = d.ground_position().is_some_and(|(dx, dy)| {
                        crate::game_objects::main_object::distance(x, y, dx, dy) <= NEARBY_DISTANCE
                    });
                    return (nearby && distance < NEARBY_DISTANCE
                        && d.owner_id.is_none_or(|owner| owner == player_id)
                        && (d.type_object != 3 || !inventory_full)).then_some(((false, distance), d));
                }
                let quest_item = quest_items.contains(&d.image_id) && if main_quest {
                    d.type_object == 5 && d.owner_id.is_none_or(|owner| owner == player_id)
                } else {
                    matches!(d.type_object, 4 | 5 | 7)
                };
                if quest_item { return Some(((false, distance), d)); }
                if !filter_active {
                    if !automatic || (priority && (d.type_object != 3 || !inventory_full)) {
                        return Some(((true, distance), d));
                    }
                    return None;
                }
                let eligible = match d.type_object {
                    3 => !inventory_full && (priority || (item_color >= 0 && d.color_name >= item_color)),
                    4 => match d.color_name {
                        0 => potion_mode == 0 || potion_mode == 1,
                        1 => potion_mode == 0 || potion_mode == 2,
                        // Java keeps other potion/item subtypes independent of the gold option.
                        _ => true,
                    },
                    _ => true,
                };
                eligible.then_some(((!priority, distance), d))
            })
            .min_by_key(|(order, _)| *order)
            .map(|((_, distance), drop)| (distance, drop))
        {
            if let Some(s) = connected_session {
                if !s.try_send_message(GoiLenhGame::build_get_item_map(drop.id as i16, drop.type_object)) {
                    return false;
                }
                if drop_distance >= NEARBY_DISTANCE {
                    // A rejected distant drop can still be picked up later within the usual reach.
                    drop.mark_distant_pickup_requested();
                } else {
                    drop.mark_pickup_requested();
                }
            } else {
                drop.start_pickup(px, self.player.main.overhead_y() + self.player.main.h_one / 2);
                self.effects.add_num(drop.name.clone(), px, py - self.player.main.h_one, HieuUngSo::COLOR_PUT_ITEM);
            }
            return true;
        }
        false
    }

    pub(crate) fn set_managed_target_rotation(&mut self, enabled: bool) {
        if self.managed_rotate_targets != enabled {
            self.managed_rotate_targets = enabled;
            self.last_managed_target = None;
        }
    }

    fn managed_combat_paused(&self) -> bool {
        self.managed_route_pending || self.managed_farm_paused || self.managed_boss_reading
    }

    pub(crate) fn auto_combat_target(&self, x: i32, y: i32) -> Option<i32> {
        if self.managed_combat_paused() { return None; }
        let range = self.managed_attack_range;
        let stationary_reach = (self.holds_farm_position() && !self.managed_ranged_attack)
            .then(|| self.stationary_attack_reach());
        let focused = self.obj_focus;
        let previous = self.last_managed_target.filter(|_| self.managed_quest_target.is_none());
        self.vec_players.iter()
            .filter(|o| o.type_object == CAT_MONSTER && !o.is_remove && !o.is_die
                && o.action != AC_DIE && o.type_boss != 2)
            .filter_map(|o| {
                let target_distance = distance(x, y, o.x, o.y);
                if range.is_some_and(|range| !crate::managed_client::within_farm_radius(
                    (o.x, o.y), (x, y), range,
                ))
                    || !self.farm_target_allowed(o)
                    || stationary_reach.is_some_and(|reach| distance(x, y, o.x, o.y - o.h_one / 4) > reach)
                {
                    return None;
                }
                let target_key = self.farm_target_key(o);
                let order = if let Some(previous) = previous {
                    // Keep a stable order even when the monsters move or the last one dies.
                    (target_key <= previous, target_key.0, target_key.1)
                } else {
                    (target_key.0, focused != Some((o.id, CAT_MONSTER)), target_distance)
                };
                Some((order, o.id))
            })
            .min_by_key(|(order, _)| *order)
            .map(|(_, id)| id)
    }

    fn farm_target_key(&self, target: &DoiTuongGame) -> (bool, i32) {
        (!matches_managed_name(&target.name, &self.managed_preferred_monsters), target.id)
    }

    fn auto_attack_skill_ready(&self, skill: usize) -> bool {
        self.skills.delay_skill.get(skill).is_some_and(|delay| delay.value <= 0)
            && self.skills.can_cast_skill(skill) && self.player.main.mp >= self.skills.mp_cost(skill)
    }

    fn holds_farm_position(&self) -> bool {
        self.managed_farm_anchor.is_some() && self.managed_quest_target.is_none()
    }

    fn stationary_attack_reach(&self) -> i32 {
        let mut reach = 0;
        for skill in (0..5).filter_map(|slot| {
            let key = self.skills.usable_hotkey(slot);
            (key.kind == HOTKEY_SKILL).then_some(key.id.max(0) as usize)
        }).chain(std::iter::once(0)) {
            if self.auto_attack_skill_ready(skill) && self.skills.get_skill(skill as i32)
                .is_none_or(|meta| meta.type_skill != SKILL_BUFF)
            {
                reach = reach.max(self.skills.range_for_skill(self.player.main.clazz, skill));
            }
        }
        reach
    }

    fn battlefield_skills(&self) -> impl Iterator<Item = usize> + '_ {
        (0..5).filter_map(|slot| {
            let key = self.skills.usable_hotkey(slot);
            (key.kind == HOTKEY_SKILL).then(|| usize::try_from(key.id).ok()).flatten()
        }).chain(std::iter::once(0)).filter(|&skill| {
            self.skills.can_cast_skill(skill)
                && self.skills.get_skill(skill as i32).is_none_or(|meta| meta.type_skill == SKILL_ACTIVE)
        })
    }

    pub(crate) fn battlefield_skill_range(&self) -> i32 {
        self.battlefield_skills()
            .map(|skill| self.skills.range_for_skill(self.player.main.clazz, skill))
            .max().unwrap_or(0)
    }

    pub(crate) fn try_battlefield_attack(&mut self, session: &PhienMang, focus: (i32, i8), max_range: i32) {
        let now = current_time_millis();
        let (id, kind) = focus;
        let player = &self.player.main;
        if !session.is_connected() || self.is_selling() || self.player.suc_khoe <= 0
            || matches!(player.action, AC_DIE | AC_FIRE) || player.buff_cast_hold_ticks > 0
            || self.pending_attack.is_some() || !self.skills.skill_send_ready(now)
            || self.effects.server_movement_blocked(player.id, CAT_PLAYER)
        {
            return;
        }
        let Some(target) = self.skill_actor(id, kind).filter(|target| {
            kind == CAT_MONSTER || kind == CAT_PLAYER && matches!(target.is_bot, 126 | -126)
        }) else { return };
        let gap = distance(player.x, player.y, target.x, target.y);
        let Some(skill) = self.battlefield_skills().find(|&skill| {
            self.auto_attack_skill_ready(skill)
                && gap <= self.skills.range_for_skill(player.clazz, skill).min(max_range)
        }) else { return };
        let Ok(wire_id) = i16::try_from(id) else { return };
        let packet = if kind == CAT_MONSTER {
            GoiLenhGame::build_fire_monster(&[wire_id], skill as i8)
        } else {
            GoiLenhGame::build_fire_pk(&[wire_id], skill as i8)
        };
        let visual = target.into();
        if session.try_send_message(packet) {
            self.skills.begin_skill_send(skill, now);
            self.player.main.mp -= self.skills.mp_cost(skill).max(0);
            let effect = m_effect_kill(self.skills.skill_class_idx(self.player.main.clazz, skill));
            if effect != 27 {
                self.effects.add_attack_cast(effect, (&self.player.main).into(), &[visual],
                    (self.hud.w_screen, self.hud.h_screen));
            }
        }
    }

    pub(crate) fn try_boss_attack(&mut self, session: &PhienMang) {
        let now = current_time_millis();
        let player = &self.player.main;
        if !session.is_connected() || self.is_selling() || self.player.suc_khoe <= 0
            || matches!(player.action, AC_DIE | AC_FIRE)
            || player.buff_cast_hold_ticks > 0 || self.pending_attack.is_some()
            || self.effects.server_movement_blocked(player.id, CAT_PLAYER)
            || !self.skills.skill_send_ready(now)
        {
            return;
        }
        let Some(target @ MucTieuNhiemVu::Boss { id, .. }) = self.managed_quest_target.as_ref() else {
            return;
        };
        let id = *id;
        let (px, py) = (player.x, player.y);
        let Some((boss_x, boss_y)) = self.skill_actor(id, CAT_MONSTER).filter(|actor| {
            actor.max_hp > 0 && actor.type_boss != 2 && target.matches(actor)
                && distance(px, py, actor.x, actor.y) <= BOSS_ATTACK_LIMIT
        }).map(|actor| (actor.x, actor.y)) else {
            return;
        };
        let Ok(wire_id) = i16::try_from(id) else { return };
        let Some((skill_id, level)) = self.skills.cur_lv_skill.iter().enumerate()
            .filter_map(|(id, &learned)| {
                if learned <= 0 || self.skills.delay_skill[id].value > 0 { return None; }
                let skill = self.skills.get_skill(id as i32).filter(|skill| skill.type_skill == SKILL_ACTIVE)?;
                let level = skill.levels.get(usize::try_from(learned + self.skills.plus_lv_skill[id] - 1).ok()?)?;
                (level.n_target > 0 && i32::from(level.mp_lost) <= player.mp).then_some((id, level))
            })
            .min_by_key(|(id, level)| (level.n_target == 1, *id))
        else {
            return;
        };
        let mp_cost = i32::from(level.mp_lost).max(0);
        let mut targets = vec![wire_id];
        if level.n_target > 1 && level.range_lan > 0 {
            targets.extend(self.vec_players.iter()
                .filter(|actor| actor.id != id && actor.type_object == CAT_MONSTER
                    && actor.type_boss != 2 && actor.max_hp > 0 && !actor.is_npc_actor()
                    && actor.hp > 0 && !actor.is_remove && !actor.is_stop && !actor.is_die
                    && actor.action != AC_DIE
                    && distance(boss_x, boss_y, actor.x, actor.y) <= i32::from(level.range_lan))
                .filter_map(|actor| i16::try_from(actor.id).ok())
                .take(level.n_target as usize - 1));
        }
        // The native monster command leaves the Boss approach route in control of movement.
        if !session.try_send_message(GoiLenhGame::build_fire_monster(&targets, skill_id as i8)) {
            return;
        }
        self.skills.begin_skill_send(skill_id, now);
        self.player.main.mp -= mp_cost;
        let effect = m_effect_kill(self.skills.skill_class_idx(self.player.main.clazz, skill_id));
        // The local dash effect moves the caster and can break the Boss hold.
        if effect != 27 {
            let visual_targets: Vec<_> = targets.iter().filter_map(|id| {
                self.skill_actor(i32::from(*id), CAT_MONSTER).map(Into::into)
            }).collect();
            self.effects.add_attack_cast(effect, (&self.player.main).into(), &visual_targets,
                (self.hud.w_screen, self.hud.h_screen));
        }
        if self.last_boss_attack_logged != Some(id) {
            self.last_boss_attack_logged = Some(id);
            crate::clib::diagnostics::record(format_args!(
                "boss first attack cmd=9 target={id} skill={skill_id} from=({px}, {py})"
            ));
        }
    }

    fn managed_attack_reaches(&self, target: &DoiTuongGame, skill: usize, tolerance: i32) -> bool {
        let player = &self.player.main;
        if self.managed_ranged_attack && !matches!(self.managed_quest_target, Some(MucTieuNhiemVu::Boss { .. }))
            && self.skills.get_skill(skill as i32)
            .is_none_or(|meta| meta.type_skill != SKILL_BUFF)
        {
            return self.managed_attack_range.is_some_and(|range| crate::managed_client::within_farm_radius(
                (target.x, target.y), (player.x, player.y), range,
            ));
        }
        distance(player.x, player.y, target.x, target.y - target.h_one / 4)
            <= self.skills.range_for_skill(player.clazz, skill) + tolerance
    }

    fn farm_target_allowed(&self, target: &DoiTuongGame) -> bool {
        if let Some(quest @ MucTieuNhiemVu::Boss { .. }) = &self.managed_quest_target {
            return quest.matches(target);
        }
        self.managed_quest_target.as_ref().map_or_else(
            || !matches_managed_name(&target.name, &self.managed_ignored_monsters),
            |quest| quest.matches(target),
        )
            && self.managed_farm_anchor.zip(self.managed_attack_range).is_none_or(|(anchor, range)| {
                let range = if matches!(self.managed_quest_target, Some(MucTieuNhiemVu::Main { .. })) {
                    range.max(400)
                } else { range };
                crate::managed_client::within_farm_radius((target.x, target.y), anchor, range)
            })
    }

    pub fn walk_to_managed_position(&mut self, map: &BanDo, x: i32, y: i32) -> bool {
        self.walk_to_managed_destination(map, (x, y), DichDiBo::Exact).is_ok()
    }

    pub(crate) fn walk_to_managed_farm_position(
        &mut self, map: &BanDo, center: (i32, i32), radius: i32,
    ) -> Result<(), &'static str> {
        self.walk_to_managed_destination(map, center, DichDiBo::Farm(radius))
    }

    pub(crate) fn walk_to_managed_boss_position(
        &mut self, map: &BanDo, point: (i32, i32), radius: i32,
    ) -> Result<(), &'static str> {
        self.walk_to_managed_destination(map, point, DichDiBo::Boss(radius))
    }

    fn walk_to_managed_destination(
        &mut self, map: &BanDo, target: (i32, i32), goal: DichDiBo,
    ) -> Result<(), &'static str> {
        if self.is_selling() {
            return Err("store_open");
        }
        let player = &mut self.player;
        if self.effects.server_movement_blocked(player.main.id, CAT_PLAYER) {
            return Err("server_movement_blocked");
        }
        if matches!(player.main.action, AC_DIE | AC_FIRE) || self.pending_attack.is_some() {
            return Err("combat_in_progress");
        }
        if self.pending_npc_walk.is_some() {
            return Err("npc_walk_in_progress");
        }
        if !player.pos_trans_road.is_empty() || player.main.vx != 0 || player.main.vy != 0 {
            return Err("movement_in_progress");
        }
        let start = (player.main.x, player.main.y);
        let (destination, path) = find_managed_route(map, start, target, goal)
            .ok_or("no_walkable_route")?;
        (player.x_stop_move, player.y_stop_move) = destination;
        player.pos_trans_road = path;
        player.count_auto_move = 0;
        Ok(())
    }

    pub fn collect_auto_buff_slots(&mut self) -> Vec<crate::ui::msg_dialog::OAutoBuff> {
        self.refresh_auto_buff_ids();
        let buff_skills: Vec<_> = self
            .skills
            .skills
            .iter()
            .filter(|sk| sk.type_skill == 1)
            .take(3)
            .collect();
        buff_skills
            .into_iter()
            .enumerate()
            .map(|(i, sk)| {
                let learned = self.skills.cur_lv_skill.get(sk.id.max(0) as usize).copied().unwrap_or(0) > 0;
                crate::ui::msg_dialog::OAutoBuff {
                    skill_id: sk.id as i16,
                    icon_id: sk.icon_id,
                    learned,
                    enabled: learned && self.auto_buff_enabled[i],
                }
            })
            .collect()
    }

    pub fn refresh_auto_buff_ids(&mut self) {
        self.auto_buff_ids = self.skills.skills.iter().filter(|skill| skill.type_skill == SKILL_BUFF)
            .take(self.auto_buff_enabled.len()).map(|skill| skill.id as i16).collect();
    }

    fn preferred_potion_id(&self, kind: i8) -> Option<i16> {
        let candidates = self.inven.inventory.iter()
            .filter(|item| item.item_category == 4 && item.type_potion == kind && item.num_potion > 0)
            .filter_map(|item| i16::try_from(item.id).ok());
        if self.auto_priority_large_first { candidates.max() } else { candidates.min() }
    }

    pub fn assign_auto_potion_hotkeys(&mut self) {
        if self.managed_skill_hotkeys {
            return;
        }
        for (slot, kind) in [(4, 0), (3, 1)] {
            if let Some(id) = self.preferred_potion_id(kind) {
                self.skills.hotkeys[self.skills.level_tab][slot].set_hotkey(id, HOTKEY_POTION, kind);
            }
        }
    }

    fn observe_disciple_ticket_use(&mut self, id: i16) {
        if self.inven.inventory.iter().any(|item| {
            if item.id != i32::from(id) || item.item_category != 4 || item.num_potion <= 0 {
                return false;
            }
            let name = knight_client::fold_vietnamese(&item.item_name);
            matches!(name.as_str(), "ve luyen de tu" | "ve luyen de tu [khoa]" | "ve luyen de tu (khoa)")
        }) {
            self.disciple_ticket_use_revision = self.disciple_ticket_use_revision.wrapping_add(1);
        }
    }

    fn use_potion(&mut self, id: i16, kind: i8, session: Option<&PhienMang>, manual: bool) {
        if self.skills.delay_potion.get(kind as usize).is_some_and(|delay| delay.value > 0) {
            return;
        }
        if let Some(session) = session.filter(|session| session.is_connected()) {
            if session.try_send_message(GoiLenhGame::build_use_potion(id)) && manual {
                self.observe_disciple_ticket_use(id);
            }
        } else if kind == 0 && self.player.main.hp < self.player.main.max_hp {
            let heal = 300.min(self.player.main.max_hp - self.player.main.hp);
            self.player.main.hp += heal;
            self.effects.add_num(format!("+{heal}"), self.player.main.x,
                self.player.main.y - self.player.main.h_one / 2, HieuUngSo::COLOR_PLUS_HP);
        } else if kind == 1 && self.player.main.mp < self.player.main.max_mp {
            let gain = 250.min(self.player.main.max_mp - self.player.main.mp);
            self.player.main.mp += gain;
            self.effects.add_num(format!("+{gain}"), self.player.main.x,
                self.player.main.y - self.player.main.h_one / 2, HieuUngSo::COLOR_PLUS_MP);
        }
        if let Some(delay) = self.skills.delay_potion.get_mut(kind as usize) {
            delay.start(HOTKEY_POTION, 2000, current_time_millis());
        }
    }

    pub fn trigger_hotkey(&mut self, slot: usize, session: Option<&PhienMang>, _fonts: &BoPhongChu) {
        if self.player.main.action == AC_DIE {
            return;
        }
        let hk = self.skills.usable_hotkey(slot.min(4));
        match hk.kind {
            HOTKEY_POTION => self.use_potion(hk.id, hk.type_potion, session, true),
            HOTKEY_SKILL => {
                // If focused target is any NPC (`NPC`, `Other_Players` bot NPC, or `NPCserver`), run `GiaoTiep`
                if let Some((fid, ftype)) = self.obj_focus.filter(|_| slot == 2) {
                    if let Some(d_npc) = self
                        .vec_players
                        .iter()
                        .find(|o| o.id == fid && o.type_object == ftype && o.is_npc_actor())
                        .map(|o| distance(self.player.main.x, self.player.main.y, o.x, o.y))
                    {
                        if d_npc <= 76 {
                            self.start_npc_interaction(fid, ftype, session);
                        } else {
                            if self.block_store_movement() { return; }
                            self.pending_npc_walk = Some((fid, ftype));
                        }
                        return;
                    }
                }
                if slot == 2 && self.pickup_nearest_drop(session) {
                    return;
                }
                if self.obj_focus.is_none() && self.skills.get_skill(i32::from(hk.id))
                    .is_none_or(|skill| skill.type_skill != SKILL_BUFF)
                {
                    self.next_focus();
                }
                let skill_id = hk.id as usize;
                self.start_or_approach_skill(skill_id, session);
            }
            _ => {}
        }
    }

    pub fn skill_point_limit(&self, id: i32) -> i16 {
        if id == 0 || self.skills.get_skill(id).is_none_or(|skill| skill.lv_min > self.player.main.lv) {
            return 0;
        }
        self.player.diem_ky_nang.max(0).min((10 - self.skills.learned_level(id)).clamp(0, 10) as i16)
    }

    fn skill_actor(&self, id: i32, kind: i8) -> Option<&DoiTuongGame> {
        let actor = if (id, kind) == (self.player.main.id, CAT_PLAYER) {
            Some(&self.player.main)
        } else {
            self.vec_players.iter().find(|actor| (actor.id, actor.type_object) == (id, kind))
        }?;
        (!actor.is_remove && !actor.is_stop && !actor.is_die && actor.hp > 0 && actor.action != AC_DIE
            && !actor.is_npc_actor() && matches!(kind, CAT_PLAYER | CAT_MONSTER)).then_some(actor)
    }

    /// Normal PK rules from Player.setFirePlayer, including revenge targets and event flags.
    fn can_receive_hostile_buff(&self, target: &DoiTuongGame) -> bool {
        let me = &self.player.main;
        if (target.id, target.type_object) == (me.id, CAT_PLAYER) || self.is_map_lang
            || target.is_npc_actor() || target.is_die || target.is_remove || target.action == AC_DIE
        { return false; }
        if target.type_object == CAT_MONSTER {
            return self.player.suc_khoe > 0 && target.type_boss != 2
                && !(target.type_monster == 7 && me.my_clan.as_ref().zip(target.my_clan.as_ref())
                    .is_some_and(|(mine, theirs)| mine.id == theirs.id));
        }
        if target.type_object != CAT_PLAYER || me.point_pk >= 2000 { return false; }
        let (mine, theirs) = (me.type_pk, target.type_pk);
        if (1..=9).contains(&mine) && mine == theirs { return false; }
        match (mine, theirs) {
            (12, 13 | 11) | (13, 12) | (11, 12) => true,
            (12, 12) | (13, 13 | 11) | (11, 11 | 13) => false,
            _ if mine == 10 && self.social.pk_targets.contains(&(target.id as i16)) => true,
            (_, 0 | 10) => true,
            _ if theirs != -1 && mine != -1 && mine != theirs && mine != 10 => true,
            _ => target.lv > 10 && mine == 0,
        }
    }

    fn buff_target_allowed(&self, kind: i8, target: &DoiTuongGame) -> bool {
        let me = &self.player.main;
        let is_self = (target.id, target.type_object) == (me.id, CAT_PLAYER);
        match kind {
            BUFF_ME => is_self,
            BUFF_TEAM => is_self || !target.is_npc_actor()
                && me.type_pk != 0 && !matches!(target.type_pk, 0 | 10)
                && (target.type_pk == -1 || me.type_pk == -1 || me.type_pk == target.type_pk),
            BUFF_ENEMY => self.can_receive_hostile_buff(target),
            _ => false,
        }
    }

    fn resolve_buff_target(&self, kind: i8) -> Option<(i32, i8)> {
        let own = (self.player.main.id, CAT_PLAYER);
        match kind {
            BUFF_ME => Some(own),
            BUFF_TEAM => Some(self.obj_focus.filter(|(id, ty)| self.skill_actor(*id, *ty)
                .is_some_and(|actor| self.buff_target_allowed(kind, actor))).unwrap_or(own)),
            BUFF_ENEMY => self.obj_focus.filter(|(id, ty)| self.skill_actor(*id, *ty)
                .is_some_and(|actor| self.buff_target_allowed(kind, actor))),
            _ => None,
        }
    }

    fn try_auto_buff(&mut self) -> bool {
        if !self.hud.auto_buff_active || self.is_selling() || self.player.suc_khoe <= 0
            || self.pending_attack.is_some() || self.player.main.action != crate::game_objects::main_object::AC_STAND
            || !self.player.pos_trans_road.is_empty()
            || self.player.main.to_x != self.player.main.x || self.player.main.to_y != self.player.main.y
            || self.pending_npc_walk.is_some()
        { return false; }
        let now = current_time_millis();
        let interval = self.skills.limit_time_att.max(1);
        if (now - self.last_auto_buff_ms) / interval <= 2
            || now - self.skills.last_time_attack_ms <= interval
            || self.managed_attack_range.is_some() && !self.skills.skill_send_ready(now)
        { return false; }
        self.last_auto_buff_ms = now;
        for (index, id) in self.auto_buff_ids.clone().into_iter().enumerate() {
            let Ok(id) = usize::try_from(id) else { continue };
            if self.auto_buff_enabled.get(index) != Some(&true) || !self.skills.can_cast_skill(id)
                || !self.skills.get_skill(id as i32).is_some_and(|skill| skill.type_skill == SKILL_BUFF
                    && self.resolve_buff_target(skill.type_buff).is_some())
                || self.skills.delay_skill.get(id).is_none_or(|delay| delay.value > 0)
                || self.player.main.mp < self.skills.mp_cost(id)
            { continue; }
            self.start_skill(id, true);
            if self.pending_attack.is_some() { return true; }
        }
        false
    }

    /// Manual casts follow Java range/approach rules. Auto monster casts stay
    /// in place and let the server validate the requested hit.
    pub fn start_or_approach_skill(&mut self, skill_id: usize, _session: Option<&PhienMang>) {
        self.start_skill(skill_id, false);
    }

    fn start_skill(&mut self, skill_id: usize, automatic: bool) {
        if !self.skills.can_cast_skill(skill_id) || self.effects.server_movement_blocked(self.player.main.id, CAT_PLAYER) {
            return;
        }
        if self.player.main.action == AC_DIE
            || self.player.main.action == AC_FIRE && !(automatic && self.managed_attack_recovery)
            || self.pending_attack.as_ref().is_some_and(|cast| cast.swing_started)
        {
            return;
        }
        let skill_meta = self.skills.get_skill(skill_id as i32).cloned();
        let is_buff = skill_meta.as_ref().map(|s| s.type_skill == SKILL_BUFF).unwrap_or(false);
        if self.skills.delay_skill.get(skill_id).map(|d| d.value > 0).unwrap_or(false) {
            return;
        }
        let mp_need = self.skills.mp_cost(skill_id);
        if mp_need > 0 && self.player.main.mp < mp_need {
            self.add_info_char("Không đủ năng lượng (MP)!");
            return;
        }
        let selected = if is_buff {
            skill_meta.as_ref().and_then(|skill| self.resolve_buff_target(skill.type_buff))
        } else { self.obj_focus };
        let Some((fid, ftype)) = selected else {
            return;
        };
        if ftype != CAT_MONSTER && ftype != CAT_PLAYER {
            return;
        }
        let Some(target) = self.skill_actor(fid, ftype) else {
            return;
        };
        let managed_auto = automatic && ftype == CAT_MONSTER && self.managed_attack_range.is_some();
        if self.player.main.action == AC_FIRE && (!managed_auto || is_buff) {
            return;
        }
        if managed_auto && (self.managed_combat_paused() || !self.farm_target_allowed(target)) {
            return;
        }
        let managed_in_reach = managed_auto && self.managed_attack_reaches(target, skill_id, 0);
        if managed_auto && self.holds_farm_position() && !managed_in_reach {
            return;
        }
        let rotation_target = (managed_auto && !is_buff && self.managed_rotate_targets
            && self.managed_quest_target.is_none())
            .then(|| self.farm_target_key(target));
        let (tx, ty, th, t_die) = (target.x, target.y, target.h_one, target.action == AC_DIE || target.is_die);
        if t_die {
            self.obj_focus = None;
            return;
        }
        if !is_buff && ftype == CAT_MONSTER && self.hud.is_auto_fire && !self.auto_combat_engaged {
            self.auto_combat_engaged = true;
            self.auto_anchor = Some((self.player.main.x, self.player.main.y));
        }

        let px = self.player.main.x;
        let py = self.player.main.y;
        let range = self.skills.range_for_skill(self.player.main.clazz, skill_id);
        let hit_frame = self.skills.hit_frame(self.player.main.clazz, skill_id);
        let dist = distance(px, py, tx, ty - th / 4);
        if self.managed_attack_recovery && self.player.main.action == AC_FIRE {
            self.player.main.reset_action();
        }
        self.managed_attack_recovery = false;

        let stand_ground = !managed_auto
            && (self.hud.is_auto_fire || automatic && self.managed_quest_target.is_some()) && ftype == CAT_MONSTER;
        if managed_in_reach || dist <= range || stand_ground {
            let skill_cls = self.skills.skill_class_idx(self.player.main.clazz, skill_id);
            let mut plash_type = M_PLASH.get(skill_cls as usize).copied().unwrap_or(0);
            if self.player.main.clazz == 3 {
                plash_type /= 2;
            }
            self.player.pos_trans_road.clear();
            self.player.main.vx = 0;
            self.player.main.vy = 0;
            self.player.main.to_x = px;
            self.player.main.to_y = py;
            self.player.main.direction = if (px - tx).abs() > (py - ty).abs() {
                if px > tx { 2 } else { 3 }
            } else if py > ty {
                1
            } else {
                0
            };
            self.player.main.action = AC_FIRE;
            self.player.main.fplash = 0;
            self.player.main.plash_now.set_plash(plash_type);
            self.effects.add_cast_charge(skill_cls, (&self.player.main).into());
            self.pending_attack = Some(ChoRaKyNang {
                target_id: fid,
                target_type: ftype,
                skill_id,
                x_fire: px,
                y_fire: py,
                hit_frame,
                swing_started: true,
                packet_sent: false,
                retry_ticks: 0,
                managed_auto,
            });
        } else {
            // Out of skill range: compute approach point `(range - 6)` away from target (`ListSkill.java:95-140`)
            if self.block_store_movement() { return; }
            let dx = px - tx;
            let dy = py - ty;
            let d = dist.max(1);
            let stand_r = (range - 6).max(24);
            let x_fire = tx + dx * stand_r / d;
            let y_fire = ty + dy * stand_r / d;
            self.player.main.to_x = x_fire;
            self.player.main.to_y = y_fire;
            self.player.x_stop_move = x_fire;
            self.player.y_stop_move = y_fire;
            self.pending_attack = Some(ChoRaKyNang {
                target_id: fid,
                target_type: ftype,
                skill_id,
                x_fire,
                y_fire,
                hit_frame,
                swing_started: false,
                packet_sent: false,
                retry_ticks: 0,
                managed_auto,
            });
        }
        if let Some(target) = rotation_target {
            self.last_managed_target = Some(target);
        }
    }

    /// Remote poses use the same class and weapon hit frame as local casting.
    pub fn queue_remote_attack(&mut self, caster_id: i32, caster_type: i8, skill_id: usize, targets: Vec<(i32, i8)>) {
        let Some(caster) = self.vec_players.iter().find(|actor| actor.id == caster_id && actor.type_object == caster_type
            && !actor.is_remove && !actor.is_stop && actor.action != AC_DIE) else { return };
        let clazz = caster.clazz;
        let (x, y) = (caster.x, caster.y);
        let skill_class = self.skills.skill_class_idx(clazz, skill_id);
        let hit_frame = self.skills.hit_frame(clazz, skill_id);
        let direction = targets.first().and_then(|(id, category)| {
            if (*id, *category) == (self.player.main.id, CAT_PLAYER) { Some(&self.player.main) }
            else { self.vec_players.iter().find(|actor| (actor.id, actor.type_object) == (*id, *category)) }
        }).map(|target| {
            if (x - target.x).abs() > (y - target.y).abs() { if x > target.x { 2 } else { 3 } }
            else if y > target.y { 1 } else { 0 }
        });
        let Some(caster) = self.find_object_mut(caster_id, caster_type) else { return };
        caster.action = AC_FIRE;
        caster.fplash = 0;
        caster.vx = 0;
        caster.vy = 0;
        caster.to_x = caster.x;
        caster.to_y = caster.y;
        if let Some(direction) = direction { caster.direction = direction; }
        let mut plash = M_PLASH.get(skill_class as usize).copied().unwrap_or(0);
        if clazz == 3 { plash /= 2; }
        caster.plash_now.set_plash(plash);
        let pose = (&*caster).into();
        self.effects.add_cast_charge(skill_class, pose);
        self.pending_remote_skills.retain(|cast| (cast.caster_id, cast.caster_type) != (caster_id, caster_type));
        self.pending_remote_skills.push(KyNangTuXa { caster_id, caster_type, skill_class, hit_frame, targets });
    }

    fn update_remote_attacks(&mut self, viewport: (i32, i32)) {
        for cast in std::mem::take(&mut self.pending_remote_skills) {
            let Some(caster) = self.vec_players.iter().find(|actor| (actor.id, actor.type_object) == (cast.caster_id, cast.caster_type)
                && !actor.is_remove && !actor.is_stop && actor.action == AC_FIRE && !actor.is_die) else { continue };
            if caster.fplash < cast.hit_frame {
                self.pending_remote_skills.push(cast);
                continue;
            }
            let pose = caster.into();
            let targets: Vec<crate::effect::AnhNhanVat> = cast.targets.iter().filter_map(|&(id, category)| {
                if (id, category) == (self.player.main.id, CAT_PLAYER) { Some((&self.player.main).into()) }
                else { self.vec_players.iter().find(|actor| (actor.id, actor.type_object) == (id, category)
                    && !actor.is_remove && !actor.is_stop).map(Into::into) }
            }).collect();
            self.effects.add_attack_cast(m_effect_kill(cast.skill_class), pose, &targets, viewport);
        }
    }

    fn apply_effect_moves(&mut self, map: &BanDo, session: Option<&PhienMang>) {
        for motion in self.effects.take_actor_moves() {
            if matches!(map.get_tile(motion.to.0, motion.to.1), 1 | -1)
                || self.effects.server_movement_blocked(motion.actor.0, motion.actor.1) { continue; }
            let local = motion.actor == (self.player.main.id, CAT_PLAYER);
            if local && !self.player.pos_trans_road.is_empty() { continue; }
            let actor = if local { Some(&mut self.player.main) } else {
                self.vec_players.iter_mut().find(|actor| (actor.id, actor.type_object) == motion.actor)
            };
            if let Some(actor) = actor.filter(|actor| !actor.is_remove && !actor.is_stop && !actor.is_die && actor.hp > 0
                && !matches!(actor.action, AC_MOVE | AC_DIE)
                && distance(actor.x, actor.y, motion.from.0, motion.from.1) <= 8) {
                actor.x = motion.to.0; actor.y = motion.to.1;
                actor.to_x = actor.x; actor.to_y = actor.y;
                actor.x_stand = actor.x; actor.y_stand = actor.y;
                actor.vx = 0; actor.vy = 0;
                actor.is_water = map.get_tile(actor.x, actor.y) == 2;
                if local {
                    self.player.pos_trans_road.clear();
                    if let Some(session) = session.filter(|session| session.is_connected()) {
                        crate::net::global_service::DichVuMang::player_move(session, motion.to.0 as i16, motion.to.1 as i16);
                    }
                }
            }
        }
    }

    /// Fires packet + AoE multi-target impact at the weapon hit frame.
    fn execute_skill_impact(
        &mut self,
        attack: &ChoRaKyNang,
        session: Option<&PhienMang>,
    ) {
        let (skill_id, fid, ftype) = (attack.skill_id, attack.target_id, attack.target_type);
        let now_ms = current_time_millis();
        let skill_cls = self.skills.skill_class_idx(self.player.main.clazz, skill_id);
        let eff_id = m_effect_kill(skill_cls);
        let px = self.player.main.x;
        let py = self.player.main.y;
        let ph = self.player.main.h_one;

        let Some(target) = self.skill_actor(fid, ftype) else {
            return;
        };
        if attack.managed_auto && (self.managed_combat_paused()
            || !self.farm_target_allowed(target)
            || !self.managed_attack_reaches(target, skill_id, 4))
        {
            return;
        }
        let (tx, ty) = (target.x, target.y);
        if let Some(kind) = self.skills.get_skill(skill_id as i32)
            .filter(|skill| skill.type_skill == SKILL_BUFF).map(|skill| skill.type_buff)
        {
            if !self.skill_actor(fid, ftype).is_some_and(|actor| self.buff_target_allowed(kind, actor)) {
                return;
            }
            let send_ready = self.skills.begin_skill_send(skill_id, now_ms);
            let (max_targets, radius) = self.skills.aoe_params(skill_id);
            let mut targets = vec![fid as i16];
            if max_targets > 1 && radius > 0 && (ftype == CAT_PLAYER || kind == BUFF_ENEMY) {
                for actor in &self.vec_players {
                    if targets.len() >= max_targets { break; }
                    if actor.type_object != ftype || actor.id == fid || actor.id == self.player.main.id
                        || self.skill_actor(actor.id, actor.type_object).is_none()
                        || distance(tx, ty, actor.x, actor.y) > radius
                        || (attack.managed_auto && !self.farm_target_allowed(actor))
                    { continue; }
                    let allowed = match kind {
                        BUFF_TEAM => !self.can_receive_hostile_buff(actor),
                        BUFF_ENEMY => self.can_receive_hostile_buff(actor),
                        _ => false,
                    };
                    if allowed { targets.push(actor.id as i16); }
                }
            }
            if eff_id == 57 {
                let kind = crate::skill::M_BUFF_ALL_CLASSES.get(self.player.main.clazz.max(0) as usize)
                    .and_then(|skills| skills.get(skill_id)).copied().unwrap_or(0);
                self.player.main.buff_cast_hold_ticks = self.effects.add_buff_cast(kind, px, py - ph / 2, 1250);
            } else {
                for id in &targets {
                    if let Some((x, y, height)) = self.skill_actor(i32::from(*id), ftype)
                        .map(|actor| (actor.x, actor.y, actor.h_one))
                    {
                        self.effects.add_skill_effect(eff_id, px, py - ph / 2, x, y - height / 2);
                    }
                }
            }
            if let Some(session) = session.filter(|session| send_ready && session.is_connected()) {
                GoiLenhGame::send(session, GoiLenhGame::build_buff_more(skill_id as i8, ftype, &targets));
            }
            return;
        }
        let send_ready = self.skills.begin_skill_send(skill_id, now_ms);

        // Gather AoE targets (`nTarget`, `rangeLan` from `LvSkill`)
        let (max_targets, range_lan) = self.skills.aoe_params(skill_id);
        let mut hit_ids: Vec<i16> = vec![fid as i16];
        if ftype == CAT_MONSTER && max_targets > 1 && range_lan > 0 {
            let mut extras: Vec<(i16, i32, i32, i32, i32)> = self
                .vec_players
                .iter()
                .filter(|o| {
                    o.type_object == CAT_MONSTER
                        && o.id != fid
                        && !o.is_remove
                        && !o.is_die
                        && o.action != AC_DIE
                        && distance(tx, ty, o.x, o.y) <= range_lan
                        && (!attack.managed_auto || self.farm_target_allowed(o))
                })
                .map(|o| (o.id as i16, distance(tx, ty, o.x, o.y), o.x, o.y, o.h_one))
                .collect();
            extras.sort_by_key(|e| e.1);
            for (eid, _, _, _, _) in extras.into_iter().take(max_targets - 1) {
                hit_ids.push(eid);
            }
        }

        let visual_targets: Vec<crate::effect::AnhNhanVat> = hit_ids.iter()
            .filter_map(|id| self.skill_actor(i32::from(*id), ftype).map(Into::into)).collect();
        self.effects.add_attack_cast(eff_id, (&self.player.main).into(), &visual_targets,
            (self.hud.w_screen, self.hud.h_screen));

        if !send_ready { return; }
        self.managed_attack_recovery = attack.managed_auto;
        if let Some(s) = session.filter(|s| s.is_connected()) {
            if ftype == CAT_MONSTER {
                GoiLenhGame::send(s, GoiLenhGame::build_fire_monster(&hit_ids, skill_id as i8));
            } else {
                GoiLenhGame::send(s, GoiLenhGame::build_fire_pk(&hit_ids, skill_id as i8));
            }
        } else {
            // Offline demo combat preview
            for &hid in &hit_ids {
                if let Some(target) = self
                    .vec_players
                    .iter_mut()
                    .find(|o| o.id == hid as i32 && o.type_object == ftype)
                {
                    let dmg = 180 + (skill_id as i32) * 145 + (self.skills.cur_lv_skill[skill_id] * 40);
                    target.hp = (target.hp - dmg).max(0);
                    let num_color = if skill_id > 0 {
                        HieuUngSo::COLOR_EFF_CRI
                    } else {
                        HieuUngSo::COLOR_FIRE
                    };
                    let (mx, my, mh, mcat, mname, died) = (
                        target.x,
                        target.y,
                        target.h_one,
                        target.catalogy_monster,
                        target.name.clone(),
                        target.hp == 0,
                    );
                    if died {
                        target.mark_monster_dead(now_ms);
                        self.clear_invalid_focus();
                    }
                    self.effects.add_num(format!("-{dmg}"), mx, my - mh, num_color);
                    if died {
                        self.effects.add_end_effect(11, mx, my);
                        self.effects.add_num("+120xp", px, py - ph, HieuUngSo::COLOR_XP);
                        self.player.main.phantram_lv = (self.player.main.phantram_lv + 25).min(999);
                        if let Some(prog) = self.inven.update_quest_kill_monster(mcat, &mname) {
                            self.add_info_char(prog);
                        }
                        self.inven.active_drops.push(DoRot::new(
                            9000 + hid as i32,
                            4,
                            "Bình HP nhỏ".into(),
                            mx,
                            my,
                            2000,
                            2000,
                            0,
                            0,
                        ));
                    }
                }
            }
        }
    }

    pub fn handle_pointer_overlay_or_world(
        &mut self,
        px: i32,
        py: i32,
        map: &BanDo,
        w: i32,
        h: i32,
        session: Option<&PhienMang>,
        fonts: &BoPhongChu,
        is_touch: &mut bool,
    ) -> Option<ThaoTacTab> {
        if self.handle_phase4_pointer(px, py, map, w, h, session, fonts) {
            return None;
        }
        // 1. Active modal MsgChat dialog
        if self.msg_chat.is_show {
            match self.msg_chat.handle_click(px, py, fonts) {
                ThaoTacChat::SendTabChat { channel, message } => {
                    if let Some(s) = session.filter(|s| s.is_connected()) {
                        GoiLenhGame::send(s, GoiLenhGame::build_chat_tab(&channel, &message));
                    }
                }
                ThaoTacChat::OpenMenu(name) => {
                    self.pending_menu_request = Some(LoaiMenuGame::Social(crate::model::social::MenuCongDong::ChatTab(name)));
                }
                ThaoTacChat::Close | ThaoTacChat::None => {}
            }
            return None;
        }

        // 2. Active full-screen TabScreenNew / Shop
        if self.tab_screen.is_show {
            let act = self.tab_screen.handle_click(
                px,
                py,
                &self.player,
                &self.inven,
                &self.skills,
                &self.rebuild,
                self.social.party.is_some(),
            );
            let action = self.apply_tab_action(act, session, is_touch);
            if matches!(action, ThaoTacTab::OpenMiniMap) {
                self.mini_full.open(map, w, h);
            }
            return Some(action);
        }

        // 3. Bottom ChatTextField input bar
        if self.chat_bar.is_show {
            match self.chat_bar.hit_send_or_close(px, py, w) {
                BamBongChat::Send => {
                    if let Some(msg) = self.chat_bar.take_submit() {
                        let pid = self.player.main.id;
                        self.add_player_chat_bubble(pid, CAT_PLAYER, &msg, fonts);
                        let pname = self.player.main.name.clone();
                        self.msg_chat.add_java_chat("Tin đến", &format!("{pname}: "), &msg, false, fonts);
                        if let Some(s) = session.filter(|s| s.is_connected()) {
                            GoiLenhGame::send(s, GoiLenhGame::build_chat_popup(&msg));
                        }
                    }
                    return None;
                }
                BamBongChat::Closed | BamBongChat::FocusInput => return None,
                BamBongChat::None => {}
            }
        }

        // 3b. Death buttons (`Hồi sinh` & `Về làng` matching `Player.java:332-370`)
        if self.player.main.action == AC_DIE {
            if py >= h - 36 {
                if px <= 96 {
                    if let Some(s) = session.filter(|s| s.is_connected()) {
                        GoiLenhGame::send(s, GoiLenhGame::build_gohome(1));
                    } else {
                        self.player.main.hp = self.player.main.max_hp;
                        self.player.main.action = crate::game_objects::main_object::AC_STAND;
                    }
                    return None;
                }
                if px >= w - 96 {
                    if let Some(s) = session.filter(|s| s.is_connected()) {
                        GoiLenhGame::send(s, GoiLenhGame::build_gohome(0));
                    } else {
                        self.player.main.hp = self.player.main.max_hp;
                        self.player.main.action = crate::game_objects::main_object::AC_STAND;
                    }
                    return None;
                }
            }
            return None;
        }

        // Non-touch softkeys: Menu, optional Giao tiếp, and Mục tiêu (`AvMain.paintCmd_OnlyText`).
        if !self.hud.is_touch_controls && py >= h - 26 {
            if px < w / 3 {
                self.tab_screen.open_hero_tabs(TAB_INVEN);
                if let Some(s) = session.filter(|s| s.is_connected()) {
                    crate::net::global_service::DichVuMang::send_cmd_server(s, 59);
                }
            } else if px < w * 2 / 3 {
                if self.focus_allows_interaction() {
                    self.trigger_hotkey(2, session, fonts);
                }
            } else {
                self.next_focus();
            }
            return None;
        }

        // 4. Phase 3 HUD buttons & skill orbs
        match self.hud.handle_pointer(px, py, self.player.main.lv) {
            ThaoTacHud::AttackOrHotkey(slot) => {
                self.trigger_hotkey(slot, session, fonts);
                return None;
            }
            ThaoTacHud::ToggleHotkeyTab => {
                self.skills.level_tab = (self.skills.level_tab + 1) % 2;
                return None;
            }
            ThaoTacHud::OpenMainMenu | ThaoTacHud::OpenTabScreen => {
                self.tab_screen.open_hero_tabs(TAB_INVEN);
                if let Some(s) = session.filter(|s| s.is_connected()) {
                    crate::net::global_service::DichVuMang::send_cmd_server(s, 59);
                }
                return None;
            }
            ThaoTacHud::OpenChatPopup => {
                if !self.msg_chat.is_show {
                    self.chat_bar.toggle();
                }
                return None;
            }
            ThaoTacHud::ToggleMsgChat => {
                self.msg_chat.is_show = !self.msg_chat.is_show;
                return None;
            }
            ThaoTacHud::NextFocus => {
                self.next_focus();
                return None;
            }
            ThaoTacHud::ToggleAutoFire => {
                self.toggle_auto_fire();
                return None;
            }
            ThaoTacHud::QuickMenuCommand(idx) => {
                if idx == 8 {
                    self.pending_menu_request = Some(LoaiMenuGame::ConfirmLogout);
                    return None;
                }
                if idx == 9 {
                    self.hud.set_touch_layout(!self.hud.is_level_point);
                    return None;
                }
                self.handle_phase4_quick_menu(idx, map, w, h, session);
                return None;
            }
            ThaoTacHud::DpadDirection(dir) => {
                self.request_manual_movement();
                if matches!(self.player.main.action, AC_FIRE | AC_DIE) { return None; }
                let spd = self.player.main.v_max + if self.player.main.type_mount >= 0 { 3 } else { 0 };
                self.player.pos_trans_road.clear();
                self.pending_attack = None;
                self.pending_npc_walk = None;
                self.player.main.direction = dir as i32;
                self.player.main.action = AC_MOVE;
                self.player.main.vx = 0;
                self.player.main.vy = 0;
                match dir {
                    1 => self.player.main.vy = -spd,
                    0 => self.player.main.vy = spd,
                    2 => self.player.main.vx = -spd,
                    3 => self.player.main.vx = spd,
                    _ => {}
                }
                self.player.main.set_move(true, map);
                self.player.main.x += self.player.main.vx;
                self.player.main.y += self.player.main.vy;
                self.player.main.to_x = self.player.main.x;
                self.player.main.to_y = self.player.main.y;
                if (self.player.main.vx != 0 || self.player.main.vy != 0)
                    && session.filter(|s| s.is_connected()).is_some()
                {
                    if let Some(s) = session {
                        crate::net::global_service::DichVuMang::player_move(
                            s,
                            self.player.main.x as i16,
                            self.player.main.y as i16,
                        );
                    }
                }
                return None;
            }
            ThaoTacHud::ToggleQuickMenu => return None,
            ThaoTacHud::None => {}
        }

        // 4b. Authentic top HUD hitboxes (`PaintInfoGameScreen.java:1361-1371` & `GameScreen.java:365`):
        // - Top-left HP/MP/Lv bar `(0..96, 0..44)` opens `TabScreenNew(TAB_INVEN)`
        // - Level-up `+` indicators `(95..120, 0..38)` jump straight to `TAB_INFO` or `TAB_SKILL`
        if px >= 0 && px <= 95 && py >= 0 && py <= 44 {
            self.tab_screen.open_hero_tabs(TAB_INVEN);
            if let Some(s) = session.filter(|s| s.is_connected()) {
                crate::net::global_service::DichVuMang::send_cmd_server(s, 59);
            }
            return None;
        }
        if px > 95 && px <= 122 && py >= 0 && py <= 40 {
            if self.player.diem_tiem_nang > 0 {
                self.tab_screen.open_hero_tabs(crate::screen::tab_screen::TAB_INFO);
                return None;
            } else if self.player.diem_ky_nang > 0 {
                self.tab_screen.open_hero_tabs(TAB_SKILL);
                return None;
            }
        }
        // - Top-center Target Focus HUD `(w/2 - 12..w/2 + 56, 0..42)` interacts with focused NPC/Player
        if px >= w / 2 - 12 && px <= w / 2 + 56 && py >= 0 && py <= 42 {
            if let Some((fid, ftype)) = self.obj_focus {
                if let Some(t) = self.vec_players.iter().find(|o| o.id == fid && o.type_object == ftype).cloned() {
                    if t.is_npc_actor() {
                        let d_npc = distance(self.player.main.x, self.player.main.y, t.x, t.y);
                        if d_npc <= 76 {
                            self.start_npc_interaction(fid, ftype, session);
                        } else {
                            if self.block_store_movement() { return None; }
                            self.pending_npc_walk = Some((fid, ftype));
                        }
                        return None;
                    } else if ftype == CAT_PLAYER {
                        self.pending_menu_request = Some(LoaiMenuGame::PlayerContext {
                            id: t.id,
                            name: t.name,
                        });
                        return None;
                    }
                }
            }
        }
        // - Top-right MiniMap opens `MiniMapFullScreen` (`PaintInfoGameScreen.selectPointer(-4)`)
        let mini_w = map.map_w.min(25) * crate::map::load_map::MINIMAP_TILE_PIXELS;
        let mini_h = map.map_h.min(20) * crate::map::load_map::MINIMAP_TILE_PIXELS;
        if map.map_w > 0 && px >= w - mini_w - 6 && py <= mini_h + 6 {
            self.mini_full.open(map, w, h);
            return None;
        }

        // 5. Fallback: world tap (suppress inside virtual D-pad / skill orb ring per `PaintInfoGameScreen.java:1457`)
        if self.hud.is_in_touch_pad_zone(px, py) {
            return None;
        }
        self.handle_world_tap(px, py, map, w, h, session, fonts);
        None
    }

    pub fn apply_tab_action(&mut self, act: ThaoTacTab, session: Option<&PhienMang>, _is_touch: &mut bool) -> ThaoTacTab {
        match &act {
            ThaoTacTab::UseInventoryItem { idx } => {
                if let Some(item) = self.inven.inventory.get(*idx).cloned() {
                    use crate::model::item::CachDungMon;
                    let use_kind = item.inventory_use();
                    if use_kind == CachDungMon::Quest {
                        self.pending_dialog_text =
                            Some("Vật phẩm nhiệm vụ không thể sử dụng trực tiếp.".into());
                    } else if item.item_category == 4 && item.type_potion == crate::model::item::STORE_TICKET_TYPE {
                        self.inven.active_shop = Some(crate::net::phase4_decoder::make_shop_state(
                            "Gian hàng".into(), Vec::new(), LoaiCuaHang::OwnStore, 0,
                        ));
                        self.inven.refresh_own_store();
                        self.tab_screen.open_shop();
                        self.tab_screen.select_tab = 0;
                    } else if item.item_category == 4 {
                        if matches!(item.type_potion, 0 | 1) && self.skills.delay_potion.get(item.type_potion as usize).is_some_and(|delay| delay.value > 0) {
                            return act;
                        }
                        let is_loaded_hp_pot =
                            item.type_potion == 0 && !item.item_name.starts_with("Vật phẩm #");
                        let is_loaded_mp_pot =
                            item.type_potion == 1 && !item.item_name.starts_with("Vật phẩm #");
                        if is_loaded_hp_pot && self.player.main.hp >= self.player.main.max_hp {
                            self.pending_dialog_text = Some("Máu đang đầy!".into());
                        } else if is_loaded_mp_pot && self.player.main.mp >= self.player.main.max_mp {
                            self.pending_dialog_text = Some("Năng lượng (MP) đang đầy!".into());
                        } else if let Some(s) = session.filter(|s| s.is_connected()) {
                            if s.try_send_message(GoiLenhGame::build_use_potion(item.id as i16)) {
                                self.observe_disciple_ticket_use(item.id as i16);
                            }
                            if item.type_potion == 0 || item.type_potion == 1 {
                                if let Some(d) = self.skills.delay_potion.get_mut(item.type_potion as usize) {
                                    d.start(HOTKEY_POTION, 2000, current_time_millis());
                                }
                            }
                        } else {
                            if item.type_potion == 0 {
                                self.player.main.hp = (self.player.main.hp + 300).min(self.player.main.max_hp);
                            } else if item.type_potion == 1 {
                                self.player.main.mp = (self.player.main.mp + 250).min(self.player.main.max_mp);
                            }
                        }
                    } else if item.item_category == 7 {
                        // Exact `TabShopNew.java` -> `GlobalService.gI().doUseMaterial((short)item.Id)` (`opcode -107`)!
                        if let Some(s) = session.filter(|s| s.is_connected()) {
                            crate::net::phase4_service::GoiLenhPhu::send(
                                s,
                                crate::net::phase4_service::GoiLenhPhu::build_use_material(item.id as i16),
                            );
                        } else {
                            self.add_info_char(format!("Đã sử dụng {}", item.display_name()));
                        }
                    } else if let CachDungMon::Equip(eq_slot) = use_kind {
                        if eq_slot == -1 {
                            self.pending_menu_request = Some(LoaiMenuGame::RingSlotMenu {
                                item_target: (item.item_category, item.id),
                            });
                        } else if let Some(s) = session.filter(|s| s.is_connected()) {
                            GoiLenhGame::send(s, GoiLenhGame::build_use_item(item.id as i8, eq_slot));
                        } else {
                            self.inven.equip_player.insert(eq_slot.max(0) as u8, item);
                            self.inven.inventory.remove(*idx);
                        }
                    } else if let Some(s) = session.filter(|s| s.is_connected()) {
                        // Generic item use is the same command as Java and uses operand zero for non-wearable types.
                        let slot = if item.item_category == 3 && (0..12).contains(&item.type_only_item) {
                            crate::model::item::M_ITEM_ROTATE_TEM_EQUIP[item.type_only_item as usize].max(0)
                        } else {
                            0
                        };
                        GoiLenhGame::send(s, GoiLenhGame::build_use_item(item.id as i8, slot));
                    }
                }
            }
            ThaoTacTab::EquipToSlot { inv_idx, equip_slot } => {
                if let Some(item) = self.inven.inventory.get(*inv_idx).cloned() {
                    if item.inventory_use() == crate::model::item::CachDungMon::Open {
                        return act;
                    }
                    if let Some(s) = session.filter(|s| s.is_connected()) {
                        GoiLenhGame::send(s, GoiLenhGame::build_use_item(item.id as i8, *equip_slot as i8));
                    } else {
                        self.inven.equip_player.insert(*equip_slot, item);
                        self.inven.inventory.remove(*inv_idx);
                    }
                }
            }
            ThaoTacTab::DeleteInventoryItem { idx } => {
                if let Some(item) = self.inven.inventory.get(*idx).cloned() {
                    if let Some(s) = session.filter(|s| s.is_connected()) {
                        GoiLenhGame::send(s, GoiLenhGame::build_delete_item(item.item_category, item.id as i16, 0));
                    } else {
                        self.inven.inventory.remove(*idx);
                    }
                }
            }
            ThaoTacTab::SellInventoryItem { idx } => {
                if let Some(item) = self.inven.inventory.get(*idx).cloned() {
                    if let Some(s) = session.filter(|s| s.is_connected()) {
                        GoiLenhGame::send(s, GoiLenhGame::build_delete_item(item.item_category, item.id as i16, 1));
                    } else {
                        self.player.coin += item.resale_price(&self.inven);
                        self.inven.inventory.remove(*idx);
                    }
                }
            }
            ThaoTacTab::InspectEquipment { slot } => {
                self.pending_menu_request = Some(LoaiMenuGame::EquipmentDetails { slot: *slot });
            }
            ThaoTacTab::RequestMountInfo => {
                if let Some(session) = session.filter(|session| session.is_connected()) {
                    let mut message = crate::clib::session_me::GoiTin::new_out(-110);
                    message.write_byte(0);
                    session.send_message(message);
                }
            }
            ThaoTacTab::ReadQuest { completed, id, is_main } => {
                self.pending_menu_request = Some(LoaiMenuGame::ReadQuest {
                    completed: *completed, id: *id, is_main: *is_main,
                });
            }
            ThaoTacTab::CancelQuest { id, is_main } => {
                self.pending_menu_request = Some(LoaiMenuGame::ConfirmCancelQuest { id: *id, is_main: *is_main });
            }
            ThaoTacTab::OpenItemContextMenu { idx } => {
                self.pending_menu_request = Some(LoaiMenuGame::ItemContextMenu { idx: *idx });
            }
            ThaoTacTab::OpenChestItemContextMenu { idx } => {
                self.pending_menu_request = Some(LoaiMenuGame::ChestItemContextMenu { idx: *idx });
            }
            ThaoTacTab::PickPetFoodItem { idx } => {
                if let (Some(target), Some(item)) = (self.tab_screen.pet_food_target(), self.inven.inventory.get(*idx)) {
                    self.pending_menu_request = Some(LoaiMenuGame::ConfirmPetFood {
                        target: target.clone(),
                        item: (item.item_category, item.id),
                    });
                }
            }
            ThaoTacTab::OpenItemHotkeyMenu { item_id, type_potion } => {
                self.pending_menu_request = Some(LoaiMenuGame::HotkeySlotMenu {
                    is_skill: false,
                    id: *item_id,
                    type_potion: *type_potion,
                });
            }
            ThaoTacTab::PromptDeleteInventoryItem { idx } => {
                self.pending_menu_request = Some(LoaiMenuGame::ConfirmDeleteItem { idx: *idx });
            }
            ThaoTacTab::PromptSellInventoryItem { idx } => {
                self.pending_menu_request = Some(LoaiMenuGame::ConfirmSellItem { idx: *idx });
            }
            ThaoTacTab::SellMoreItems { color } => {
                self.pending_menu_request = Some(LoaiMenuGame::ConfirmSellMoreItems { color: *color });
            }
            ThaoTacTab::DoOtherInventoryItem { idx } => {
                if let Some(it) = self.inven.inventory.get(*idx) {
                    if let Some(s) = session.filter(|s| s.is_connected()) {
                        let mut m = crate::clib::session_me::GoiTin::new_out(-91);
                        m.write_byte(6);
                        m.write_byte(it.item_category);
                        m.write_short(it.id as i16);
                        crate::net::phase4_service::GoiLenhPhu::send(s, m);
                    } else {
                        self.add_info_char(format!("Khác: {}", it.display_name()));
                    }
                }
            }
            ThaoTacTab::OpenShopBuyMenu { idx } => {
                self.pending_menu_request = Some(LoaiMenuGame::ShopBuyMenu { idx: *idx });
            }
            ThaoTacTab::PromptConfirmBuyShop { idx, qty } => {
                self.pending_menu_request = Some(LoaiMenuGame::PromptConfirmBuyShop { idx: *idx, qty: *qty });
            }
            ThaoTacTab::OpenBuyCustomQty { idx } => {
                self.pending_menu_request = Some(LoaiMenuGame::OpenBuyCustomQty { idx: *idx });
            }
            ThaoTacTab::OpenOwnStoreMenu { idx } => {
                self.pending_menu_request = Some(LoaiMenuGame::OwnStoreMenu { idx: *idx });
            }
            ThaoTacTab::DepositChestItem { idx } | ThaoTacTab::WithdrawChestItem { idx } => {
                let take = matches!(&act, ThaoTacTab::WithdrawChestItem { .. });
                let source = if take { &self.inven.chest } else { &self.inven.inventory };
                if let Some(item) = source.get(*idx) {
                    let (category, id) = (item.item_category, item.id);
                    if matches!(category, 4 | 7) && item.num_potion > 1 {
                        let prompt = if take { "Nhập số lượng cần lấy" } else { "Nhập số lượng cần cất" };
                        self.input_dialog.open_single(
                            &format!("{prompt} (1–{})", item.num_potion),
                            &item.display_name(), true,
                            crate::ui::input_dialog::MucDichNhap::MoveChestStack { take, category, id },
                            self.hud.w_screen, self.hud.h_screen, 24,
                        );
                    } else {
                        self.move_chest_item(take, category, id, 1, session);
                    }
                }
            }
            ThaoTacTab::AssignItemHotkey { item_id, type_potion, slot } => {
                self.skills.hotkeys[self.skills.level_tab][(*slot).min(4)]
                    .set_hotkey(*item_id, HOTKEY_POTION, *type_potion);
            }
            ThaoTacTab::BuyShopItem { id_tab, item_id, qty } => {
                if let Some(ref shop) = self.inven.active_shop {
                    if let Some((idx, it)) = shop
                        .items
                        .iter()
                        .enumerate()
                        .find(|(_, x)| x.id as i16 == *item_id && !x.dia_hoi_event.is_empty())
                    {
                        self.pending_menu_request = Some(LoaiMenuGame::ConfirmEventBuy {
                            idx,
                            prompt: it.dia_hoi_event.clone(),
                        });
                        return act;
                    }
                }
                if let Some(s) = session.filter(|s| s.is_connected()) {
                    GoiLenhGame::send(s, GoiLenhGame::build_buy_item(*id_tab, *item_id, *qty));
                }
            }
            ThaoTacTab::BuyOtherPlayerShopItem { idx } => {
                if let Some(shop) = self.inven.active_shop.as_ref().filter(|shop| shop.kind == LoaiCuaHang::OtherPlayer) {
                    if let Some(it) = shop.items.get(*idx) {
                        if let Some(s) = session.filter(|s| s.is_connected()) {
                            crate::net::phase4_service::GoiLenhPhu::send(
                                s,
                                crate::net::phase4_service::GoiLenhPhu::build_store_buy(
                                    it.id as i16,
                                    shop.id_seller,
                                    it.item_category,
                                ),
                            );
                        }
                    }
                }
            }
            ThaoTacTab::UseClanInventoryItem { idx } => {
                let item_opt = self
                    .social
                    .clan_members_inventory
                    .get(*idx)
                    .cloned()
                    .or_else(|| self.inven.active_shop.as_ref().and_then(|s| s.items.get(*idx).cloned()));
                if let Some(it) = item_opt {
                    if let Some(s) = session.filter(|s| s.is_connected()) {
                        GoiLenhGame::send(s, GoiLenhGame::build_use_potion(it.id as i16));
                    } else {
                        self.add_info_char(format!("Đã dùng vật phẩm bang: {}", it.display_name()));
                    }
                }
            }
            ThaoTacTab::NextClanIcons => {
                if let Some(s) = session.filter(|s| s.is_connected()) {
                    crate::net::phase4_service::GoiLenhPhu::send(
                        s,
                        crate::net::phase4_service::GoiLenhPhu::build_clan_sub(8),
                    );
                }
            }
            ThaoTacTab::DepositPetItem { idx } => {
                if let Some(it) = self.inven.inventory.get(*idx).filter(|item| {
                    item.item_category == 3 && item.type_only_item == 14
                        && self.inven.active_shop.as_ref().is_some_and(|shop| shop.kind == LoaiCuaHang::InvenAndPetKeeper)
                }) {
                    if let Some(s) = session.filter(|s| s.is_connected()) {
                        crate::net::phase4_service::GoiLenhPhu::send(
                            s,
                            crate::net::phase4_service::GoiLenhPhu::build_update_pet_container(
                                1,
                                it.id as i16,
                                it.item_category,
                                1,
                            ),
                        );
                    }
                }
            }
            ThaoTacTab::WithdrawPetItem { idx } => {
                if let Some(it) = self.inven.pet_container.get(*idx) {
                    if let Some(s) = session.filter(|s| s.is_connected()) {
                        crate::net::phase4_service::GoiLenhPhu::send(
                            s,
                            crate::net::phase4_service::GoiLenhPhu::build_update_pet_container(
                                0,
                                it.id as i16,
                                it.item_category,
                                1,
                            ),
                        );
                    }
                }
            }
            ThaoTacTab::FeedPetItem { idx } => {
                if let Some(pet) = self.inven.pet_container.get(*idx).filter(|pet| pet.item_category == 9) {
                    self.pending_menu_request = Some(if self.tab_screen.cell_tooltips_enabled() {
                        LoaiMenuGame::PetKeeperDetails { idx: *idx }
                    } else {
                        LoaiMenuGame::PickPetFood(crate::model::item::MonChoPetAn::InKeeper(pet.id))
                    });
                }
            }
            ThaoTacTab::PutRebuildItem { idx } => {
                if let Some(it) = self.inven.inventory.get(*idx).cloned() {
                    use crate::model::rebuild::{LoaiVatLieuRen, CheDoRen};
                    let live = session.filter(|s| s.is_connected());
                    match self.rebuild.mode {
                        CheDoRen::Rebuild => {
                            if self.rebuild.is_tab_hop_nl {
                                self.rebuild.item_re = Some(it.clone());
                                if let Some(s) = live {
                                    crate::net::phase4_service::GoiLenhPhu::send(
                                        s,
                                        crate::net::phase4_service::GoiLenhPhu::build_rebuild_item(4, it.id as i16, it.item_category),
                                    );
                                }
                            } else {
                                if it.item_category == 3 {
                                    self.rebuild.item_re = Some(it.clone());
                                } else {
                                    self.rebuild.is_lucky = true;
                                }
                                if let Some(s) = live {
                                    crate::net::phase4_service::GoiLenhPhu::send(
                                        s,
                                        crate::net::phase4_service::GoiLenhPhu::build_rebuild_item(0, it.id as i16, it.item_category),
                                    );
                                }
                            }
                        }
                        CheDoRen::ReplacePlus => {
                            if self.rebuild.item_plus.is_none() {
                                self.rebuild.item_plus = Some(it.clone());
                            } else {
                                self.rebuild.item_free = Some(it.clone());
                            }
                            self.rebuild.item_re = Some(it.clone());
                            if let Some(s) = live {
                                crate::net::phase4_service::GoiLenhPhu::send(
                                    s,
                                    crate::net::phase4_service::GoiLenhPhu::build_replace_item(0, it.id as i16),
                                );
                            }
                        }
                        CheDoRen::RebuildWing => {
                            self.rebuild.item_wing = Some(it.clone());
                            self.rebuild.item_re = Some(it.clone());
                            if let Some(s) = live {
                                crate::net::phase4_service::GoiLenhPhu::send(
                                    s,
                                    crate::net::phase4_service::GoiLenhPhu::build_rebuild_wing(2, 0, it.id as i16),
                                );
                            }
                        }
                        CheDoRen::KhamNgoc | CheDoRen::DucLo => {
                            if it.item_category == 3 {
                                self.rebuild.item_re = Some(it);
                            } else {
                                let max_g = if self.rebuild.mode == CheDoRen::DucLo { 1 } else { 3 };
                                let _ = self.rebuild.toggle_gem(it, max_g);
                            }
                        }
                        CheDoRen::GhepNgoc => {
                            if it.num_potion >= 5 || live.is_none() {
                                self.rebuild.vec_gem.clear();
                                for _ in 0..5 {
                                    self.rebuild.vec_gem.push(it.clone());
                                }
                            } else {
                                self.pending_dialog_text = Some("Không đủ 5 viên ngọc để ghép!".into());
                            }
                        }
                        CheDoRen::Any => {
                            if self.rebuild.any_sub == LoaiVatLieuRen::UpgradeMedal {
                                self.rebuild.item_re = Some(it.clone());
                            } else {
                                self.rebuild.vec_gem.clear();
                                self.rebuild.vec_gem.push(it.clone());
                            }
                            if let Some(s) = live {
                                crate::net::phase4_service::GoiLenhPhu::send(
                                    s,
                                    crate::net::phase4_service::GoiLenhPhu::build_hop_rac_item(0, it.id as i16, it.item_category),
                                );
                            }
                        }
                    }
                }
            }
            ThaoTacTab::TakeRebuildItem { idx } => {
                if let Some(it) = self.inven.inventory.get(*idx).cloned() {
                    use crate::model::rebuild::CheDoRen;
                    let live = session.filter(|s| s.is_connected());
                    match self.rebuild.mode {
                        CheDoRen::Rebuild => {
                            if self.rebuild.is_tab_hop_nl {
                                self.rebuild.item_re = None;
                                if let Some(s) = live {
                                    crate::net::phase4_service::GoiLenhPhu::send(
                                        s,
                                        crate::net::phase4_service::GoiLenhPhu::build_rebuild_item(6, it.id as i16, it.item_category),
                                    );
                                }
                            } else {
                                if it.item_category == 3 {
                                    self.rebuild.item_re = None;
                                } else {
                                    self.rebuild.is_lucky = false;
                                }
                                if let Some(s) = live {
                                    crate::net::phase4_service::GoiLenhPhu::send(
                                        s,
                                        crate::net::phase4_service::GoiLenhPhu::build_rebuild_item(1, it.id as i16, it.item_category),
                                    );
                                }
                            }
                        }
                        CheDoRen::KhamNgoc | CheDoRen::GhepNgoc | CheDoRen::DucLo => {
                            self.rebuild.vec_gem.retain(|g| !(g.id == it.id && g.item_category == it.item_category));
                        }
                        CheDoRen::Any => {
                            self.rebuild.vec_gem.clear();
                            if let Some(s) = live {
                                crate::net::phase4_service::GoiLenhPhu::send(
                                    s,
                                    crate::net::phase4_service::GoiLenhPhu::build_hop_rac_item(1, it.id as i16, it.item_category),
                                );
                            }
                        }
                        _ => {}
                    }
                }
            }
            ThaoTacTab::RebuildUiAction(ract) => {
                use crate::screen::rebuild::ThaoTacRen;
                match ract {
                    ThaoTacRen::Close => self.tab_screen.is_show = false,
                    other => self.apply_rebuild_action(other.clone(), session),
                }
            }
            ThaoTacTab::AddStatPoint { stat_id } => {
                if self.player.diem_tiem_nang > 0 {
                    if let Some(s) = session.filter(|s| s.is_connected()) {
                        GoiLenhGame::send(s, GoiLenhGame::build_add_base_skill_point(0, *stat_id, Some(1)));
                    } else {
                        self.player.diem_tiem_nang -= 1;
                        if let Some(col) = self.player.tiem_nang[0].get_mut(*stat_id as usize) {
                            *col += 1;
                        }
                    }
                }
            }
            ThaoTacTab::PromptStatPoint { stat_id } => {
                if self.player.diem_tiem_nang == 1 {
                    self.pending_menu_request = Some(LoaiMenuGame::ConfirmPoints { kind: 0, id: *stat_id, points: 1 });
                } else if self.player.diem_tiem_nang > 1 {
                    let stat_names = ["Sức mạnh", "Khéo léo", "Thể lực", "Tinh thần"];
                    let sname = stat_names.get(*stat_id as usize).copied().unwrap_or("Tiềm năng");
                    self.input_dialog.open_single(
                        &format!("Nhập số điểm {sname} (<= {}):", self.player.diem_tiem_nang),
                        "Cộng tiềm năng",
                        true,
                        crate::ui::input_dialog::MucDichNhap::AddStatPoints { stat_id: *stat_id },
                        self.hud.w_screen,
                        self.hud.h_screen,
                        24,
                    );
                }
            }
            ThaoTacTab::UpgradeSkillPoint { skill_id } => {
                if self.skill_point_limit(i32::from(*skill_id)) > 0 {
                    if let Some(s) = session.filter(|s| s.is_connected()) {
                        GoiLenhGame::send(s, GoiLenhGame::build_add_base_skill_point(1, *skill_id, Some(1)));
                    } else if let Some(lv) = self.skills.cur_lv_skill.get_mut(*skill_id as usize) {
                        self.player.diem_ky_nang -= 1;
                        *lv += 1;
                    }
                }
            }
            ThaoTacTab::PromptSkillPoint { skill_id } => {
                let limit = self.skill_point_limit(i32::from(*skill_id));
                if limit > 0 && self.player.diem_ky_nang == 1 {
                    self.pending_menu_request = Some(LoaiMenuGame::ConfirmPoints { kind: 1, id: *skill_id, points: 1 });
                } else if limit > 0 {
                    self.input_dialog.open_single(
                        &format!("Nhập điểm kỹ năng (<= {limit}):"),
                        "Cộng kỹ năng",
                        true,
                        crate::ui::input_dialog::MucDichNhap::UpgradeSkillPoints { skill_id: *skill_id },
                        self.hud.w_screen,
                        self.hud.h_screen,
                        24,
                    );
                }
            }
            ThaoTacTab::OpenSkillHotkeyMenu { skill_id } => {
                if self.skills.can_assign_skill(i32::from(*skill_id)) {
                    self.pending_menu_request = Some(LoaiMenuGame::HotkeySlotMenu {
                        is_skill: true,
                        id: *skill_id,
                        type_potion: 0,
                    });
                }
            }
            ThaoTacTab::OpenSkillDetails { idx } => {
                if let Some(skill) = self.skills.skills.get(*idx) {
                    self.pending_menu_request = Some(LoaiMenuGame::SkillDetails { skill_id: skill.id });
                }
            }
            ThaoTacTab::AssignSkillHotkey { skill_id, slot } => {
                if self.skills.can_assign_skill(i32::from(*skill_id)) {
                    self.skills.hotkeys[self.skills.level_tab][(*slot).min(4)]
                        .set_hotkey(*skill_id, HOTKEY_SKILL, 0);
                    self.add_info_char(format!("Đã gán kỹ năng vào Ô số {}", slot + 1));
                }
            }
            ThaoTacTab::ToggleAutoFire => self.toggle_auto_fire(),
            ThaoTacTab::ToggleTouchMode => {
                self.hud.set_touch_layout(!self.hud.is_level_point);
            }
            ThaoTacTab::ToggleHidePlayers => {
                let msg = if self.tab_screen.hide_other_players {
                    "Đã ẩn người chơi khác"
                } else {
                    "Đã hiện người chơi khác"
                };
                self.add_info_char(msg);
            }
            ThaoTacTab::ToggleHideEffects => {
                let msg = if self.tab_screen.hide_effects {
                    "Đã tắt hiệu ứng"
                } else {
                    "Đã bật hiệu ứng"
                };
                self.add_info_char(msg);
            }
            ThaoTacTab::ToggleTaiTho => {
                self.hud.set_tai_tho(self.tab_screen.tai_tho);
                let msg = if self.tab_screen.tai_tho {
                    "Đã bật chế độ Tai thỏ"
                } else {
                    "Đã tắt chế độ Tai thỏ"
                };
                self.add_info_char(msg);
            }
            ThaoTacTab::Dismount => {
                self.tab_screen.is_show = false;
                if let Some(s) = session.filter(|s| s.is_connected()) {
                    let mut m = crate::clib::session_me::GoiTin::new_out(-97);
                    m.write_byte(-1);
                    crate::net::phase4_service::GoiLenhPhu::send(s, m);
                } else {
                    self.player.main.type_mount = -1;
                    self.player.main.id_horse = -1;
                }
            }
            ThaoTacTab::OpenHelp => {
                self.tab_screen.is_show = false;
                self.pending_dialog_text = Some(
                    "Hướng dẫn điều khiển:\n- Di chuyển: Phím mũi tên / WASD hoặc chạm đất.\n- Đánh & Giao tiếp: Phím 1-5, Space hoặc chạm mục tiêu.\n- Đổi mục tiêu: Phím N.\n- Mở Hành trang: Phím U hoặc Tab.".into(),
                );
            }
            ThaoTacTab::OpenLottery5 => {
                self.tab_screen.is_show = false;
                if let Some(s) = session.filter(|s| s.is_connected()) {
                    crate::net::phase4_service::GoiLenhPhu::send(
                        s,
                        crate::net::phase4_service::GoiLenhPhu::build_lottery_action(5, 0),
                    );
                } else {
                    self.pending_menu_request = Some(LoaiMenuGame::ChucNangMenu);
                }
            }
            ThaoTacTab::OpenParty => {
                self.tab_screen.is_show = false;
                if let Some(s) = session.filter(|s| s.is_connected()) {
                    crate::net::phase4_service::GoiLenhPhu::send(
                        s,
                        crate::net::phase4_service::GoiLenhPhu::build_party(0, ""),
                    );
                }
                self.pending_menu_request = Some(LoaiMenuGame::PartyMenu);
            }
            ThaoTacTab::SetPkMode(pk) => {
                if let Some(s) = session.filter(|s| s.is_connected()) {
                    GoiLenhGame::send(s, GoiLenhGame::build_set_pk(*pk));
                } else {
                    self.player.type_pk = *pk;
                }
            }
            ThaoTacTab::OpenWorldMap => {
                self.tab_screen.is_show = false;
                self.world_map.open(0);
            }
            ThaoTacTab::OpenMapChart => {
                self.pending_menu_request = Some(LoaiMenuGame::MapChart);
            }
            ThaoTacTab::OpenMiniMap => {
                self.tab_screen.is_show = false;
            }
            ThaoTacTab::ChangeArea => {
                self.tab_screen.is_show = false;
                self.pending_menu_request = Some(LoaiMenuGame::AreaList);
            }
            ThaoTacTab::OpenFriends => {
                self.tab_screen.is_show = false;
                if let Some(s) = session.filter(|s| s.is_connected()) {
                    self.social.server_list_open = true;
                    crate::net::phase4_service::GoiLenhPhu::send(
                        s,
                        crate::net::phase4_service::GoiLenhPhu::build_friend(4, ""),
                    );
                } else {
                    self.server_list_screen.is_show = true;
                }
            }
            ThaoTacTab::OpenClan => {
                self.tab_screen.is_show = false;
                self.open_own_clan(session);
            }
            ThaoTacTab::OpenEvents => {
                self.tab_screen.is_show = false;
                self.event_screen.is_show = true;
            }
            ThaoTacTab::OpenChatWorld => {
                self.tab_screen.is_show = false;
                self.input_dialog.open_single(
                    "Nội dung chat Thế Giới:",
                    "Chat Thế Giới",
                    false,
                    crate::ui::input_dialog::MucDichNhap::ChatWorld,
                    self.hud.w_screen,
                    self.hud.h_screen,
                    25,
                );
            }
            ThaoTacTab::None | ThaoTacTab::Close | ThaoTacTab::Logout => {}
        }
        act
    }

    pub fn handle_world_tap(
        &mut self,
        px: i32,
        py: i32,
        map: &BanDo,
        w: i32,
        _h: i32,
        session: Option<&PhienMang>,
        fonts: &BoPhongChu,
    ) {
        let mini_w = map.map_w.min(25) * 3;
        let mini_h = map.map_h.min(20) * 3;
        if px >= w - mini_w - 4 && py <= mini_h + 4 {
            return;
        }
        let world_x = px + self.camera_main.x_cam;
        let world_y = py + self.camera_main.y_cam;

        // Check dropped items first (`ItemDrop`)
        if let Some(drop) = self
            .inven
            .active_drops
            .iter_mut()
            .find(|d| {
                d.can_request_pickup() && d.ground_position()
                    .is_some_and(|(x, y)| distance(world_x, world_y, x, y) < 26)
            })
        {
            if let Some(s) = session.filter(|s| s.is_connected()) {
                drop.mark_pickup_requested();
                GoiLenhGame::send(s, GoiLenhGame::build_get_item_map(drop.id as i16, drop.type_object));
            } else {
                drop.start_pickup(self.player.main.x, self.player.main.overhead_y() + self.player.main.h_one / 2);
                self.effects.add_num(
                    drop.name.clone(),
                    self.player.main.x,
                    self.player.main.y - self.player.main.h_one,
                    HieuUngSo::COLOR_PUT_ITEM,
                );
            }
            return;
        }

        let mut best: Option<(i32, i8, i32)> = None;
        for o in &self.vec_players {
            if !Self::is_target_focusable(o) {
                continue;
            }
            let d = distance(world_x, world_y, o.x, o.y - o.h_one / 4);
            if d < 40 && best.map(|b| d < b.2).unwrap_or(true) {
                best = Some((o.id, o.type_object, d));
            }
        }
        if let Some((oid, otype, _)) = best {
            if otype != CAT_MONSTER { self.pause_auto_combat(); }
            let already_focused = self.obj_focus == Some((oid, otype));
            self.obj_focus = Some((oid, otype));
            if let Some(target) = self.vec_players.iter().find(|o| o.id == oid && o.type_object == otype).cloned() {
                let d_player = distance(target.x, target.y, self.player.main.x, self.player.main.y);
                if target.is_npc_actor() {
                    if d_player <= 76 {
                        self.start_npc_interaction(oid, otype, session);
                    } else {
                        if self.block_store_movement() { return; }
                        self.pending_npc_walk = Some((oid, otype));
                        if let Some(path) = update_find_road(
                            map,
                            target.x / W_TILE,
                            target.y / W_TILE,
                            self.player.main.x / W_TILE,
                            self.player.main.y / W_TILE,
                            100,
                        ) {
                            self.player.pos_trans_road = path;
                            self.player.count_auto_move = 0;
                            self.player.x_stop_move = target.x;
                            self.player.y_stop_move = target.y;
                        } else {
                            self.player.main.to_x = target.x;
                            self.player.main.to_y = target.y;
                        }
                    }
                    return;
                }
                if otype == CAT_PLAYER && already_focused {
                    if self.player.type_pk == 0 || target.type_pk == 0 {
                        self.trigger_hotkey(2, session, fonts);
                        return;
                    } else {
                        self.pending_menu_request = Some(LoaiMenuGame::PlayerContext {
                            id: target.id,
                            name: target.name.clone(),
                        });
                        return;
                    }
                }
                if otype == CAT_MONSTER && already_focused {
                    self.trigger_hotkey(2, session, fonts);
                    return;
                }
                if d_player > 48 {
                    if self.block_store_movement() { return; }
                    let tx = target.x / W_TILE;
                    let ty = target.y / W_TILE;
                    if let Some(path) = update_find_road(
                        map,
                        tx,
                        ty,
                        self.player.main.x / W_TILE,
                        self.player.main.y / W_TILE,
                        100,
                    ) {
                        self.player.pos_trans_road = path;
                        self.player.count_auto_move = 0;
                        self.player.x_stop_move = target.x;
                        self.player.y_stop_move = target.y;
                    }
                }
            }
            return;
        }

        if self.player.main.action == AC_DIE {
            return;
        }
        let t = map.get_tile(world_x, world_y);
        if t != -1 && t != T_MAP_STAND {
            if self.block_store_movement() { return; }
            self.request_manual_movement();
            if let Some(path) = update_find_road(
                map,
                world_x / W_TILE,
                world_y / W_TILE,
                self.player.main.x / W_TILE,
                self.player.main.y / W_TILE,
                100,
            ) {
                self.player.main.to_x = self.player.main.x;
                self.player.main.to_y = self.player.main.y;
                self.player.x_stop_move = world_x;
                self.player.y_stop_move = world_y;
                self.player.pos_trans_road = path;
                self.player.count_auto_move = 0;
                self.player.focus_pos = Some((world_x, world_y, 9));
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        map: &BanDo,
        mount_templates: &crate::game_objects::pet_mount::BangMauThuCuoi,
        session: Option<&PhienMang>,
        w: i32,
        h: i32,
        low_graphic: bool,
        fonts: &BoPhongChu,
        game_tick: i32,
    ) {
        // Input is read before the actor's animation advances. Remember held
        // movement across the update that releases a cast, so auto buff cannot
        // take that newly idle frame before the next movement-key update.
        let manual_movement_requested = std::mem::take(&mut self.manual_movement_requested);
        if let Some(ref mut mb) = self.map_back {
            mb.update_cloud(map.map_w, low_graphic);
        }
        if self.effects.preloaded_clazz != Some(self.player.main.clazz) && self.player.main.id != 0 {
            self.effects.preload_class_combat_effs(self.player.main.clazz);
        }
        self.effects.prepare_buff_images(&self.player.main, &self.vec_players);
        self.flush_pending_requests(session);
        self.skills.update_delays(current_time_millis());
        self.hud.sync_quick_state(
            self.player.main.type_mount >= 0 || self.player.main.id_horse >= 0,
            self.player.main.my_clan.is_some(),
            self.social.party.is_some(),
        );
        self.hud.update();
        self.effects.set_graphics_quality(low_graphic, game_tick);
        self.effects.prepare_world(map, self.camera_main.x_cam, self.camera_main.y_cam);
        self.effects.update_server_positions(&self.player.main, &self.vec_players);
        for (id, category) in self.effects.take_actor_jumps() {
            if (id, category) == (self.player.main.id, self.player.main.type_object) { self.player.main.start_jump(); }
            else if let Some(actor) = self.find_object_mut(id, category) { actor.start_jump(); }
        }
        self.effects.update();
        self.apply_effect_moves(map, session);
        let collector = &self.player.main;
        self.inven.update_drops(map, (collector.x, collector.overhead_y() + collector.h_one / 2));
        let now_fx_ms = current_time_millis();
        let fx_tick = (now_fx_ms / 40) as i32;
        if self.effects.server_movement_blocked(self.player.main.id, CAT_PLAYER) {
            self.player.main.reset_action();
            self.player.pos_trans_road.clear();
            self.player.count_auto_move = 0;
            self.pending_attack = None;
            self.pending_npc_walk = None;
        }
        if self.is_selling() && (!self.player.pos_trans_road.is_empty()
            || self.player.main.to_x != self.player.main.x || self.player.main.to_y != self.player.main.y
            || self.player.main.vx != 0 || self.player.main.vy != 0)
        {
            self.block_store_movement();
        }
        for (dx, dy, ddir) in self.player.update(map, mount_templates, session) {
            self.effects.add_end_effect_dir(55, dx, dy, ddir);
        }
        self.effects.add_foot_trails(&self.player.main, game_tick, true);
        self.player.main.update_effects(fx_tick, now_fx_ms);
        self.player.main.update_store_popup();

        // Update player popup bubble position
        let player_chat_y = self.player.main.overhead_y() - 30;
        if let Some(ref mut pop) = self.player.main.popup_chat {
            if pop.update(self.player.main.x, player_chat_y) {
                self.player.main.popup_chat = None;
            }
        }

        let px = self.player.main.x;
        let py = self.player.main.y;
        self.vec_players.retain(|o| !o.is_remove);
        let mut other_dusts: Vec<(i32, i32, i32)> = Vec::new();
        let party = self.social.party.as_ref();
        let target_poses: std::collections::HashMap<_, _> = std::iter::once(&self.player.main).chain(&self.vec_players)
            .filter(|o| !o.is_remove && !o.is_stop).map(|o| ((o.id, o.type_object), crate::effect::AnhNhanVat::from(o))).collect();
        for o in &mut self.vec_players {
            o.is_party_member = o.type_object == CAT_PLAYER && !o.is_npc_actor()
                && party.is_some_and(|party| party.members.iter().any(|member| {
                    !member.is_remove && member.name.eq_ignore_ascii_case(&o.name)
                }));
            if o.is_stop {
                o.time_stop += 1;
                if o.time_stop >= 5 {
                    o.is_remove = true;
                }
                continue;
            }
            let chat_y = o.overhead_y() - 30;
            o.update_store_popup();
            if let Some(ref mut pop) = o.popup_chat {
                if pop.update(o.x, chat_y) {
                    o.popup_chat = None;
                }
            }
            match o.type_object {
                1 => {
                    o.update_monster_lifecycle(map, game_tick, now_fx_ms);
                    o.update_effects(fx_tick, now_fx_ms);
                    if o.is_die { continue; }
                    if self.effects.server_movement_blocked(o.id, CAT_MONSTER) {
                        let destination = (o.to_x, o.to_y);
                        o.reset_action();
                        (o.to_x, o.to_y) = destination;
                    } else {
                        if let Some(mut cast) = o.pending_monster_cast.clone() {
                            cast.targets.retain_mut(|target| {
                                if let Some(pose) = target_poses.get(&(target.id, target.category)) { *target = *pose; true } else { false }
                            });
                            if o.is_die || o.detonate_at_destination || cast.targets.is_empty() {
                                o.pending_monster_cast = None;
                            } else {
                                let target = cast.targets[0];
                                if distance(o.x, o.y, target.x, target.y) <= cast.range || now_fx_ms >= cast.deadline_ms {
                                    o.pending_monster_cast = None;
                                    o.reset_action(); o.action = AC_FIRE; o.fplash = 0;
                                    self.effects.add_monster_cast(cast.skill_id, (&*o).into(), &cast.targets, (w, h));
                                } else {
                                    o.to_x = target.x; o.to_y = target.y;
                                    o.pending_monster_cast = Some(cast);
                                }
                            }
                        }
                        o.update_monster(map, px, py);
                        if o.detonate_at_destination && (o.x, o.y) == (o.to_x, o.to_y) {
                            o.detonate_at_destination = false;
                            o.is_stop = true;
                            self.effects.add_end_effect(43, o.x, o.y);
                            self.screen_shake_ticks = self.screen_shake_ticks.max(10);
                        }
                    }
                }
                2 => {
                    o.type_npc = self
                        .inven
                        .npc_quest_marker(o.get_npc_wire_id() as i32)
                        .max(self.inven.npc_quest_marker(o.id));
                    o.y_sort = o.y + o.ysai;
                }
                _ => {
                    if o.is_npc_server {
                        o.type_npc = self.inven.npc_quest_marker(o.get_npc_wire_id() as i32);
                        o.y_sort = o.y + o.ysai;
                        continue;
                    }
                    if o.is_npc_actor() {
                        o.type_npc = self.inven.npc_quest_marker(o.get_npc_wire_id() as i32);
                    }
                    if self.effects.server_movement_blocked(o.id, o.type_object) {
                        o.reset_action();
                    }
                    other_dusts.extend(o.update_other_player(map, mount_templates));
                    self.effects.add_foot_trails(o, game_tick, false);
                    o.update_effects(fx_tick, now_fx_ms);
                    // Match `MainObject.setReInfo`: retry `char_info` if initial town burst dropped
                    if !o.has_char_info {
                        o.reinfo_cooldown += 1;
                        if o.reinfo_cooldown >= 75 {
                            o.reinfo_cooldown = 0;
                            if let Some(s) = session.filter(|s| s.is_connected()) {
                                crate::net::global_service::DichVuMang::char_info(s, o.id as i16);
                            }
                        }
                    }
                }
            }
        }
        for (dx, dy, ddir) in other_dusts {
            self.effects.add_end_effect_dir(55, dx, dy, ddir);
        }
        self.vec_players.sort_by_key(|o| o.y_sort);
        self.update_remote_attacks((w, h));
        self.sync_party_positions(map);
        self.clear_invalid_focus();

        // 1. Auto-walk to NPC interaction (`NPC.GiaoTiep` / `Other_Players.GiaoTiep` / `NPCserver.GiaoTiep`)
        if let Some((nid, ntype)) = self.pending_npc_walk {
            if let Some(npc) = self
                .vec_players
                .iter()
                .find(|o| o.id == nid && o.type_object == ntype && o.is_npc_actor())
                .cloned()
            {
                let d_npc = distance(px, py, npc.x, npc.y);
                let stopped = self.player.pos_trans_road.is_empty()
                    && self.player.main.vx == 0
                    && self.player.main.vy == 0;
                if d_npc <= 76 || (stopped && d_npc <= 104) {
                    self.pending_npc_walk = None;
                    self.start_npc_interaction(nid, ntype, session);
                } else if stopped {
                    if let Some(path) = update_find_road(
                        map,
                        npc.x / W_TILE,
                        npc.y / W_TILE,
                        px / W_TILE,
                        py / W_TILE,
                        80,
                    ) {
                        self.player.pos_trans_road = path;
                        self.player.count_auto_move = 0;
                        self.player.x_stop_move = npc.x;
                        self.player.y_stop_move = npc.y;
                    } else if (self.player.main.to_x - npc.x).abs() > 4 || (self.player.main.to_y - npc.y).abs() > 4 {
                        self.player.main.to_x = npc.x;
                        self.player.main.to_y = npc.y;
                    } else {
                        self.pending_npc_walk = None;
                    }
                }
            } else {
                self.pending_npc_walk = None;
            }
        }

        // 2. Pending skill range-approach + `mFramePlash` swing impact (`ListSkill.java:75-218`)
        if self.player.main.action != AC_FIRE {
            self.managed_attack_recovery = false;
        }
        if self.player.main.action == AC_DIE { self.pending_attack = None; }
        if let Some(mut atk) = self.pending_attack.take() {
            let target_pos = self.skill_actor(atk.target_id, atk.target_type)
                .filter(|actor| self.skills.get_skill(atk.skill_id as i32).is_none_or(|skill| {
                    skill.type_skill != SKILL_BUFF || self.buff_target_allowed(skill.type_buff, actor)
                }))
                .map(|o| (o.x, o.y, o.h_one));
            if let Some((tx, ty, th)) = target_pos {
                if !atk.swing_started {
                    let range = self.skills.range_for_skill(self.player.main.clazz, atk.skill_id);
                    let dist = distance(px, py, tx, ty - th / 4);
                    if dist <= range + 4
                        || ((px - atk.x_fire).abs() <= 8 && (py - atk.y_fire).abs() <= 8)
                    {
                        let skill_cls = self.skills.skill_class_idx(self.player.main.clazz, atk.skill_id);
                        let mut plash_type = M_PLASH.get(skill_cls as usize).copied().unwrap_or(0);
                        if self.player.main.clazz == 3 {
                            plash_type /= 2;
                        }
                        self.player.pos_trans_road.clear();
                        self.player.main.vx = 0;
                        self.player.main.vy = 0;
                        self.player.main.to_x = px;
                        self.player.main.to_y = py;
                        self.player.main.direction = if (px - tx).abs() > (py - ty).abs() {
                            if px > tx { 2 } else { 3 }
                        } else if py > ty {
                            1
                        } else {
                            0
                        };
                        self.player.main.action = AC_FIRE;
                        self.player.main.fplash = 0;
                        self.player.main.plash_now.set_plash(plash_type);
                        self.effects.add_cast_charge(skill_cls, (&self.player.main).into());
                        atk.swing_started = true;
                        self.pending_attack = Some(atk);
                    } else {
                        atk.retry_ticks += 1;
                        if atk.retry_ticks <= 90 {
                            if self.player.pos_trans_road.is_empty() {
                                if let Some(path) = update_find_road(
                                    map,
                                    atk.x_fire / W_TILE,
                                    atk.y_fire / W_TILE,
                                    px / W_TILE,
                                    py / W_TILE,
                                    16,
                                ) {
                                    self.player.pos_trans_road = path;
                                    self.player.count_auto_move = 0;
                                    self.player.x_stop_move = atk.x_fire;
                                    self.player.y_stop_move = atk.y_fire;
                                } else {
                                    self.player.main.to_x = atk.x_fire;
                                    self.player.main.to_y = atk.y_fire;
                                }
                            }
                            self.pending_attack = Some(atk);
                        } else {
                            self.add_info_char("Mục tiêu ở quá xa!");
                        }
                    }
                } else if !atk.packet_sent {
                    let reached_hit = self.player.main.fplash >= atk.hit_frame || self.player.main.action != AC_FIRE;
                    let can_send = !atk.managed_auto || self.skills.skill_send_ready(current_time_millis());
                    if reached_hit && can_send {
                        atk.packet_sent = true;
                        self.execute_skill_impact(&atk, session);
                    } else {
                        self.pending_attack = Some(atk);
                    }
                }
            }
        }

        // 3. Auto-focus (`Player.setFocus`, `wFocus = 140`) when idle
        if self.obj_focus.is_none() && self.player.main.action != AC_DIE && self.active_quest.is_none() {
            let mut best_target: Option<(i32, i8, i32, i32)> = None; // (id, type, prio, dist)
            for o in &self.vec_players {
                if !Self::is_target_focusable(o) {
                    continue;
                }
                let d = distance(px, py, o.x, o.y);
                if d > 140 {
                    continue;
                }
                let prio = if o.type_object == CAT_MONSTER { 2 } else { 1 };
                if best_target
                    .map(|b| prio > b.2 || (prio == b.2 && d < b.3))
                    .unwrap_or(true)
                {
                    best_target = Some((o.id, o.type_object, prio, d));
                }
            }
            if let Some((bid, btype, _, _)) = best_target {
                self.obj_focus = Some((bid, btype));
            }
        }

        // 4. Auto-HP/MP (`Player.updatePlayer:287`) & Auto-Get-Item (`Player.java:470`) & Auto-Fire
        let auto_ui_clear = !self.msg_chat.is_show && (
            !self.tab_screen.is_show || self.managed_attack_range.is_some()
                && self.viewing_inventory() && !self.any_phase4_overlay_open()
        );
        if self.auto_hpmp_enabled && self.player.main.action != AC_DIE && auto_ui_clear {
            let hp_low = self.player.main.hp * 100 / self.player.main.max_hp.max(1) < self.auto_hp_pct;
            let mp_low = self.player.main.mp * 100 / self.player.main.max_mp.max(1) < self.auto_mp_pct;
            for (slot, kind, needs_potion) in [(4, 0, hp_low), (3, 1, mp_low)] {
                if !needs_potion {
                    continue;
                }
                let id = if self.managed_skill_hotkeys {
                    self.preferred_potion_id(kind)
                } else {
                    let key = self.skills.hotkeys[self.skills.level_tab][slot];
                    (key.kind == HOTKEY_POTION && key.type_potion == kind).then_some(key.id)
                };
                if let Some(id) = id {
                    self.use_potion(id, kind, session, false);
                }
            }
        }
        if (self.auto_get_item_enabled || !self.managed_preferred_drops.is_empty() || !self.managed_quest_items.is_empty()
            || self.managed_boss_loot.is_some())
            && self.player.main.action != AC_DIE
            && auto_ui_clear
        {
            let _ = self.pickup_drop(session, true);
        }
        if self.player.main.action == AC_DIE || self.player.suc_khoe <= 0 {
            self.pause_auto_combat();
        }
        // Selected self/team buffs run while idle, independently of the combat
        // latch and monster focus. Hostile buffs still require a valid target.
        if !manual_movement_requested && auto_ui_clear {
            self.try_auto_buff();
        }
        let auto_farm = !matches!(self.managed_quest_target, Some(MucTieuNhiemVu::Boss { .. }))
            && (self.auto_fire_engaged() || self.managed_quest_target.is_some());
        let holding_position = self.holds_farm_position();
        if auto_farm && !manual_movement_requested
            && !self.is_selling() && self.player.main.action != AC_DIE && auto_ui_clear
            && (!holding_position || (self.player.main.to_x, self.player.main.to_y) == (px, py))
        {
            if self.auto_anchor.is_none() {
                self.auto_anchor = Some((px, py));
            }

            let managed = self.managed_attack_range.is_some();
            let now = current_time_millis();
            let can_prepare = managed
                || now.saturating_sub(self.skills.last_time_attack_ms) > self.skills.limit_time_att;
            let animation_available = self.player.main.action != AC_FIRE || managed && self.managed_attack_recovery;
            if self.auto_fire_cooldown > 0 {
                self.auto_fire_cooldown -= 1;
            } else if can_prepare && self.pending_attack.is_none()
                && animation_available && self.player.pos_trans_road.is_empty()
            {
                if let Some(target_id) = self.auto_combat_target(px, py) {
                    let target_distance = if managed {
                        self.skill_actor(target_id, CAT_MONSTER)
                            .map(|actor| distance(px, py, actor.x, actor.y - actor.h_one / 4))
                    } else {
                        None
                    };
                    let next = (0..5).filter_map(|offset| {
                        let slot = (self.auto_skill_cursor + offset) % 5;
                        let hotkey = self.skills.usable_hotkey(slot);
                        if hotkey.kind != HOTKEY_SKILL { return None; }
                        let skill = hotkey.id.max(0) as usize;
                        let ready = self.auto_attack_skill_ready(skill);
                        let castable = !managed || self.skills.get_skill(skill as i32)
                            .is_none_or(|meta| meta.type_skill != SKILL_BUFF);
                        let range = self.skills.range_for_skill(self.player.main.clazz, skill);
                        let approach = target_distance.is_some_and(|distance| range < distance);
                        if approach && holding_position && !self.managed_ranged_attack { return None; }
                        let reach_order = if approach && self.managed_ranged_attack { -range } else { 0 };
                        let basic = managed && skill == 0;
                        (ready && castable).then_some(((approach, basic, reach_order, offset), (slot, skill)))
                    }).min_by_key(|(order, _)| *order).map(|(_, next)| next);
                    let skill = next.map_or(0, |(_, skill)| skill);
                    let windup_ms = i64::from(self.skills.hit_frame(self.player.main.clazz, skill))
                        * crate::TICK_MS as i64;
                    // Let the next wind-up overlap the previous skill's recovery.
                    // The hit frame still checks the real shared cooldown before sending.
                    if !managed || (self.auto_attack_skill_ready(skill)
                        && self.skills.skill_send_ready(now.saturating_add(windup_ms)))
                    {
                        self.obj_focus = Some((target_id, CAT_MONSTER));
                        if let Some((slot, _)) = next {
                            self.auto_skill_cursor = (slot + 1) % 5;
                        }
                        self.start_skill(skill, true);
                        if !managed { self.auto_fire_cooldown = 12; }
                    }
                } else {
                    self.obj_focus = None;
                }
            }
        } else if !self.auto_fire_enabled() {
            self.auto_anchor = None;
        }

        // 5. Camera tracking (pans slightly toward NPC during active quest dialogue `GameScreen.java:988-991`)
        if let Some(ref chain) = self.active_quest {
            if let Some(npc) = self
                .vec_players
                .iter()
                .find(|o| o.type_object == CAT_NPC && (o.id == chain.npc_id || o.is_bot as i32 == chain.npc_id))
            {
                self.camera_main.move_camera(px - w / 2, npc.y - h / 2 - h / 8);
            } else {
                self.camera_main.move_camera(px - w / 2, py - h / 2);
            }
        } else {
            self.camera_main.move_camera(px - w / 2, py - h / 2);
        }
        self.camera_main.update_camera();
        let approx_tick = (current_time_millis() / 40) as i32;
        self.update_phase4(map, w, h, fonts, approx_tick);
        if self.name_map_banner_timer > 0 {
            self.name_map_banner_timer -= 1;
        }
        if let Some((_, ref mut t)) = self.info_char_banner {
            *t -= 1;
            if *t <= 0 {
                self.info_char_banner = None;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn refresh_quest_detail(&mut self, fonts: &BoPhongChu, world_imgs: &KhoAnhGame) {
        if !self.tab_screen.is_show || self.tab_screen.w_long <= 0
            || self.tab_screen.select_tab != crate::screen::tab_screen::TAB_QUEST
        {
            return;
        }
        let completed = self.tab_screen.quest_sub_tab == 1;
        let quest = self.inven.journal_quests(completed).nth(self.tab_screen.id_select);
        let key = quest.map(|quest| (completed, quest.id, quest.is_main));
        let text = quest.map(|quest| quest.journal_text(completed, |id| {
            if quest.type_quest == 1 {
                world_imgs.get_catalogy(id).map(|monster| monster.name.clone())
            } else {
                usize::try_from(id).ok().and_then(|i| self.inven.quest_item_names.get(i)).cloned()
            }
        })).unwrap_or_default();
        self.tab_screen.prepare_quest_detail(key, &text, fonts);
    }

    pub fn paint(
        &mut self,
        g: &mut DoHoa,
        map: &mut BanDo,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        parts: &mut KhoAnhBoPhan,
        world_imgs: &mut KhoAnhGame,
        session: Option<&PhienMang>,
        w: i32,
        h: i32,
        game_tick: i32,
        low_graphic: bool,
        hide_touch_pointers: bool,
    ) {
        g.set_color(0);
        g.fill_rect(0, 0, w, h, false);

        g.translate(-self.camera_main.x_cam, -self.camera_main.y_cam);
        if let Some(ref mb) = self.map_back {
            mb.paint(g, &self.camera_main, w, h, low_graphic);
        }
        if map.id_tile == 9 {
            g.set_color(367554);
            g.fill_rect(self.camera_main.x_cam, self.camera_main.y_cam, w, h, false);
        }
        map.paint(g, &self.camera_main, game_tick);
        if self.auto_fire_engaged() {
            if let Some(((x, y), radius)) = self.managed_farm_anchor.zip(self.managed_attack_range) {
                g.set_color(0xffffff);
                g.draw_ring(x, y, radius, false);
                g.draw_ring(x, y, crate::managed_client::farm_inner_radius(radius), false);
            }
        }
        if !self.tab_screen.hide_effects {
            self.effects.paint_ground_trails(g);
        }

        // Click-to-move focus ripple
        if let Some((fx, fy, ft)) = self.player.focus_pos {
            let nf = assets.fra_focus_ingame.n_frame.max(1);
            assets.fra_focus_ingame.draw_frame((4 - ft / 2).abs() % nf, fx, fy, 0, HCENTER | VCENTER, g);
        }

        enum HinhTrongMap {
            Pet(Option<usize>),
            Drop(usize),
        }
        let mut world_sprites = Vec::new();
        if let Some(pet) = &self.pet {
            world_sprites.push((pet.y, HinhTrongMap::Pet(None)));
        }
        let hide_players = self.tab_screen.hide_other_players;
        for (index, owner) in self.vec_players.iter().enumerate() {
            if owner.visible_in_world(hide_players) {
                if let Some(pet) = &owner.companion {
                    world_sprites.push((pet.y, HinhTrongMap::Pet(Some(index))));
                }
            }
        }
        world_sprites.extend(self.inven.active_drops.iter().enumerate()
            .filter_map(|(index, drop)| {
                let (_, y) = drop.ground_position()?;
                (!drop.is_remove).then_some((y, HinhTrongMap::Drop(index)))
            }));
        world_sprites.sort_by_key(|(y, _)| *y);
        let mut world_sprites = world_sprites.into_iter().peekable();
        let mut p_idx = 0usize;
        let mut o_idx = 0usize;
        let mut player_drawn = false;
        let cam_snap = self.camera_main.clone();

        loop {
            let next_actor_y = self.vec_players.get(p_idx).map(|o| o.y + o.ysai).unwrap_or(100_000);
            let player_y = if !player_drawn { self.player.main.y + self.player.main.ysai } else { 100_000 };
            let actor_y = next_actor_y.min(player_y);
            let tree_y = map.m_item_map.get(o_idx).map(|tr| tr.y + W_TILE).unwrap_or(100_000);

            if world_sprites.peek().is_some_and(|(y, _)| *y < actor_y.min(tree_y)) {
                match world_sprites.next().unwrap().1 {
                    HinhTrongMap::Pet(owner) => {
                        let pet = match owner {
                            Some(index) => self.vec_players[index].companion.as_ref(),
                            None => self.pet.as_ref(),
                        };
                        if let Some(pet) = pet {
                            pet.paint(g, assets, world_imgs, session, game_tick);
                        }
                    }
                    HinhTrongMap::Drop(index) => self.inven.paint_ground_drop(
                        g, assets, fonts, index, game_tick, !self.hud.is_touch_controls,
                    ),
                }
                continue;
            }
            if actor_y >= 100_000 && tree_y >= 100_000 {
                break;
            }
            if actor_y < tree_y {
                if !player_drawn && player_y <= next_actor_y {
                    player_drawn = true;
                    let p_clone = &self.player.main;
                    p_clone.paint_player(g, assets, fonts, parts, world_imgs, session, game_tick, -1, !self.managed_hide_name, Some(&self.effects));
                    self.effects.paint_actor_status_auto(p_clone, g, parts, session, game_tick);
                    self.effects.paint_actor_buffs(p_clone, g, game_tick, true);
                    self.effects.paint_arena_effects(g, p_clone, game_tick);
                } else if let Some(obj) = self.vec_players.get_mut(p_idx) {
                    if obj.visible_in_world(hide_players) {
                        let focused = self.obj_focus == Some((obj.id, obj.type_object));
                        obj.paint(g, assets, fonts, parts, world_imgs, session, game_tick, focused, Some(&self.effects));
                        self.effects.paint_actor_status_auto(obj, g, parts, session, game_tick);
                        self.effects.paint_actor_buffs(obj, g, game_tick, true);
                        self.effects.paint_arena_effects(g, obj, game_tick);
                        if obj.type_object == CAT_MONSTER {
                            if let Some(owner) = self.social.event_monster_owners.get(&(obj.id as i16)) {
                                fonts.tahoma_7_yellow.draw_string(g, owner, obj.x, obj.overhead_y() - 14, ALIGN_CENTER, false);
                            }
                        }
                    }
                    p_idx += 1;
                }
            } else {
                if map.m_item_map.get(o_idx).map(|tr| tr.is_in_screen(&cam_snap, w, h)).unwrap_or(false) {
                    map.paint_item_map(g, o_idx, session);
                }
                o_idx += 1;
            }
        }

        // Active ground item drops (`Item_Drop`)
        for i in 0..self.inven.active_drops.len() {
            let (dx, dy, color_name, drop_item) = {
                let drop = &self.inven.active_drops[i];
                if drop.is_remove || drop.ground_position().is_none() {
                    continue;
                }
                (
                    drop.x,
                    drop.y,
                    drop.color_name,
                    crate::model::item::VatPham {
                        id: drop.id,
                        item_name: drop.name.clone(),
                        image_id: drop.image_id,
                        item_category: drop.type_object,
                        color_name_item: drop.color_name,
                        ..Default::default()
                    },
                )
            };
            if let Some(ref water) = assets.img_water {
                let _ = water;
            }
            // Shadow + floating item icon badge + colored name
            if let Some(ref sh) = assets.img_shadow1 {
                g.draw_image(sh, dx, dy + 2, HCENTER | VCENTER, false);
            }
            self.inven
                .paint_item_icon_ex(g, assets, fonts, &drop_item, dx, dy - 6, game_tick as u32, false, 26);
            fonts.by_color_name(color_name as i32).draw_string(
                g,
                &drop_item.item_name,
                dx,
                dy - 24,
                ALIGN_CENTER,
                false,
            );
        }

        // World PopupChat speech bubbles above NPCs & players
        for o in self.vec_players.iter().filter(|o| o.visible_in_world(hide_players)) {
            for pop in o.store_popup.iter().chain(o.popup_chat.iter()) {
                pop.paint(
                    g,
                    fonts,
                    self.effects.popup_corner.as_ref(),
                    self.effects.popup_tail.as_ref(),
                    14,
                );
            }
        }
        for pop in self.player.main.store_popup.iter().chain(self.player.main.popup_chat.iter()) {
            pop.paint(
                g,
                fonts,
                self.effects.popup_corner.as_ref(),
                self.effects.popup_tail.as_ref(),
                14,
            );
        }

        for exit in &map.vec_point_change {
            let phase = game_tick.rem_euclid(6);
            let (dx, dy) = (phase * exit.vx, phase * exit.vy);
            if let Some(arrow) = &assets.img_select {
                let transform = [5, 4, 1, 0].get(exit.dis as usize).copied().unwrap_or(0);
                g.draw_region(
                    arrow, 0, 0, 12, 16, transform,
                    exit.x + dx, exit.y + dy, HCENTER | VCENTER, false,
                );
            }
            GiaoDienNen::font_3d_white(g, fonts, &exit.name, exit.x2 + dx, exit.y2 + dy, exit.f);
        }

        // Combat effects, skill projectiles & floating damage/XP numbers
        if !self.tab_screen.hide_effects {
            self.effects.paint(g, fonts);
            self.world_data_effects.retain_mut(|(id, x, y, age, last_tick)| {
                let Some((image, data)) = parts.get_dynamic_effect(*id, game_tick, session, 112) else { return true };
                if data.sequence.is_empty() { return false; }
                if *last_tick != game_tick { *age += 1; *last_tick = game_tick; }
                let Some(&frame) = data.sequence.get(*age) else { return false };
                let mut data = data.clone(); data.frame = frame.max(0) as usize;
                data.paint_top_parts(g, image, *x, *y); data.paint_bottom_parts(g, image, *x, *y);
                true
            });
        }

        // Active target HP-colored focus arrow & bold focused name (`MainObject.paintFocus` + `paintNameFocus`)
        if let Some(target) = self.visible_focus() {
            target.paint_focus_and_name(g, assets, fonts, world_imgs, session, game_tick);
        }

        g.reset_trans();
        let is_giao_tiep = self.focus_allows_interaction();
        if !self.tab_screen.is_show && !self.msg_chat.is_show {
            if let Some(image) = &self.combo_image { g.draw_image(image, 5, 46, LEFT | TOP, false); }
        }
        self.paint_hud(g, map, assets, fonts, world_imgs, session, w, h, game_tick, low_graphic);
        if !hide_touch_pointers
            && !self.tab_screen.is_show
            && !self.msg_chat.is_show
            && !self.chat_bar.is_show
            && !self.any_phase4_overlay_open()
        {
            self.hud.paint(
                g,
                assets,
                fonts,
                &mut self.skills,
                &mut self.inven,
                game_tick as u32,
                self.player.main.action == AC_DIE,
                self.player.main.lv,
                is_giao_tiep,
            );
        }
        self.chat_bar.paint(g, assets, fonts, w, game_tick as u32);
        self.refresh_quest_detail(fonts, world_imgs);
        self.tab_screen.paint(
            g,
            assets,
            fonts,
            parts,
            session,
            &self.player,
            &mut self.inven,
            &mut self.skills,
            &self.rebuild,
            &self.rebuild_panel,
            self.social.my_clan.as_ref(),
            self.social.party.is_some(),
            low_graphic,
            game_tick as u32,
        );
        if self.tab_screen.is_show {
            let x = 108;
            let width = self.tab_screen.x_money - x - 8;
            self.hud.paint_server_banner(g, assets, fonts, x, 7, width);
            let info_y = if self.hud.server_banner.is_empty() { 7 } else { 29 };
            self.paint_info_banner(g, assets, fonts, x, info_y, width);
        }
        self.msg_chat
            .paint(g, assets, fonts, low_graphic, game_tick as u32);
        self.paint_phase4_overlays(
            g,
            map,
            assets,
            fonts,
            parts,
            world_imgs,
            session,
            w,
            h,
            game_tick,
            low_graphic,
            !hide_touch_pointers,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_hud(
        &self,
        g: &mut DoHoa,
        map: &BanDo,
        assets: &TaiNguyenGiaoDien,
        fonts: &BoPhongChu,
        world_imgs: &mut KhoAnhGame,
        session: Option<&PhienMang>,
        w: i32,
        _h: i32,
        game_tick: i32,
        low_graphic: bool,
    ) {
        BangTabGame::paint_info_player_bar(g, assets, fonts, &self.player, 0, 0);

        // Exact `PaintInfoGameScreen.PaintIconPlayer` (`PaintInfoGameScreen.java:867-890`)
        if self.player.diem_tiem_nang > 0 {
            if assets.fra_level_up.n_frame >= 2 {
                assets.fra_level_up.draw_frame((game_tick / 4) % 2, 102, 8, 0, HCENTER | VCENTER, g);
            } else if (game_tick / 4) % 2 == 0 {
                fonts.tahoma_7b_yellow.draw_string_shadow(g, "+", 102, 4, ALIGN_CENTER, &fonts.tahoma_7b_black, false);
            }
        }
        if self.player.diem_ky_nang > 0 {
            if assets.fra_level_up.n_frame >= 4 {
                assets.fra_level_up.draw_frame(2 + (game_tick / 4) % 2, 102, 22, 0, HCENTER | VCENTER, g);
            } else if (game_tick / 4) % 2 == 0 {
                fonts.tahoma_7b_green.draw_string_shadow(g, "+", 102, 18, ALIGN_CENTER, &fonts.tahoma_7b_black, false);
            }
        }
        if self.hud.is_auto_fire {
            if let Some(ref iauto) = assets.img_icon_auto {
                g.draw_image(iauto, 103, 36, HCENTER | VCENTER, false);
            }
        }
        if let Some(mins) = self.social.double_xp_remaining_minutes(current_time_millis()) {
            if game_tick % 200 < 100 {
                if let Some(ref ixp) = assets.img_icon_xp {
                    g.draw_image(ixp, 103, 50, HCENTER | VCENTER, false);
                }
            } else {
                let s = if mins >= 60 {
                    format!("{}h{}'", mins / 60, mins % 60)
                } else {
                    format!("{mins}'")
                };
                fonts.tahoma_7_green.draw_string(g, &s, 95, 44, ALIGN_LEFT, false);
            }
        }

        // Exact `PaintInfoGameScreen.paintInfoFocus` (`PaintInfoGameScreen.java:960-1013` — clean 3D text + `imghpsmall`, NO dialog box!)
        if let Some(target) = self.visible_focus() {
            let mini_mw = if !self.mini_full.is_show && map.map_w > 0 && map.map_h > 0 {
                map.map_w.min(25) * crate::map::load_map::MINIMAP_TILE_PIXELS
            } else {
                0
            };
            // `MiniMap.setSize()` (`MiniMap.java:50`): tuck target focus cleanly beside minimap
            let x_focus = if self.hud.is_touch_controls && mini_mw > 0 {
                w - mini_mw - 55
            } else if self.hud.is_touch_controls {
                w / 2
            } else {
                w - 52
            };
            let mut y_cur = 2;
            if target.type_object == CAT_PLAYER || target.type_object == CAT_MONSTER {
                if let Some(ref clan) = target.my_clan {
                    let nw = fonts.tahoma_7b_white.get_width(&target.name) + 1;
                    clan.paint_label(g, fonts, world_imgs, session, x_focus + 48 - nw / 2, y_cur + 7, game_tick);
                    y_cur += 12;
                }
                if target.type_object == CAT_MONSTER {
                    GiaoDienNen::font_3d_color_and_color(
                        g,
                        fonts,
                        &target.name,
                        x_focus + 48,
                        y_cur + 2,
                        ALIGN_RIGHT,
                        7,
                        target.color_name as i32,
                    );
                } else {
                    GiaoDienNen::font_3d_white(g, fonts, &target.name, x_focus + 48, y_cur + 2, ALIGN_RIGHT);
                }
                y_cur += 10;
                let raw_c = target.color_name as i32;
                let lv_color = if target.type_object != CAT_MONSTER || raw_c % 10 == 7 { 0 } else { raw_c };
                GiaoDienNen::font_3d_color_and_color(
                    g,
                    fonts,
                    &format!("Lv.{}", target.lv),
                    x_focus + 48,
                    y_cur + 2,
                    ALIGN_RIGHT,
                    7,
                    lv_color,
                );
            } else {
                GiaoDienNen::font_3d_white(g, fonts, &target.name, x_focus + 48, y_cur + 2, ALIGN_RIGHT);
            }
            if target.type_object == CAT_PLAYER || target.type_object == CAT_MONSTER || target.type_object == CAT_NPC {
                if let Some(ref hp_back) = assets.img_color_hp_small_back {
                    g.draw_image(hp_back, x_focus - 4, y_cur + 14, TOP | LEFT, false);
                }
                if target.max_hp > 0 && target.hp > 0 {
                    let hp_w = ((50i64 * target.hp as i64) / target.max_hp as i64).clamp(1, 50) as i32;
                    if let Some(ref hp_fill) = assets.img_color_hp_small {
                        g.draw_region(hp_fill, 0, 0, hp_w + 1, 7, 0, x_focus - 4, y_cur + 14, TOP | LEFT, false);
                    } else {
                        g.set_color(-579511);
                        g.fill_rect(x_focus - 3, y_cur + 15, hp_w, 5, false);
                    }
                }
                fonts.tahoma_7_white.draw_string(
                    g,
                    &format!("{}/{}", target.hp, target.max_hp),
                    x_focus + 48,
                    y_cur + 20,
                    ALIGN_RIGHT,
                    false,
                );
            }
        }

        // Top-right MiniMap + area badge, flush to the top-right corner.
        if !self.mini_full.is_show && map.map_w > 0 && map.map_h > 0 {
            let w_mini = crate::map::load_map::MINIMAP_TILE_PIXELS;
            let max_x = map.map_w.min(25);
            let max_y = map.map_h.min(20);
            let mw = max_x * w_mini;
            let mh = max_y * w_mini;
            let mx = w - mw;
            let my = 0;
            let area_label = format!("Khu {}", i32::from(map.area) + 1);
            let badge_width = (fonts.tahoma_7b_black.get_width(&area_label) + 8).max(40);
            GiaoDienNen::paint_dialog(g, assets, w - badge_width, my + mh - 19, badge_width, 35, 1, low_graphic);
            fonts.tahoma_7b_black.draw_string(
                g,
                &area_label,
                w - badge_width / 2,
                my + mh + 3,
                ALIGN_CENTER,
                false,
            );

            paint_minimap(
                g, map, assets, &self.player.main, &self.vec_players, self.social.party.as_ref(),
                mx, my, max_x, max_y,
            );
            // `PaintInfoGameScreen.paintPos_minimap` (`GameScreen.java:784`, right-aligned tile coords `x:y`)
            let tx = self.player.main.x / W_TILE;
            let ty = self.player.main.y / W_TILE;
            fonts.tahoma_7_yellow.draw_string(
                g,
                &format!("{tx}:{ty}"),
                w - mw + 21,
                my,
                ALIGN_RIGHT,
                false,
            );
        }

        if self.name_map_banner_timer > 0 && !map.name_map.is_empty() {
            let nw = fonts.tahoma_7b_white.get_width(&map.name_map);
            GiaoDienNen::paint_dialog(g, assets, w / 2 - nw / 2 - 12, 40, nw + 24, 22, 12, low_graphic);
            fonts.tahoma_7b_white.draw_string(g, &map.name_map, w / 2, 45, ALIGN_CENTER, false);
        }

        if !self.tab_screen.is_show {
            let y_info = ((_h / 4 - 75).max(1)) + if self.hud.server_banner.is_empty() { 0 } else { 22 };
            self.paint_info_banner(g, assets, fonts, w / 2 - 70, y_info, 140);
        }

        // Death buttons (`cmdRevice` & `cmdVeLang` matching `Player.java:344-345`)
        if self.player.main.action == AC_DIE {
            let by = _h - LenhGiaoDien::H_BUTTON_CMD / 2 - 2;
            let lx = LenhGiaoDien::W_BUTTON_CMD / 2 + 4;
            let rx = w - LenhGiaoDien::W_BUTTON_CMD / 2 - 4;
            assets.fra_button.draw_frame(0, lx, by, 0, HCENTER | VCENTER, g);
            GiaoDienNen::font_3d_white(g, fonts, "Hồi sinh", lx, by - 6, ALIGN_CENTER);
            assets.fra_button.draw_frame(0, rx, by, 0, HCENTER | VCENTER, g);
            GiaoDienNen::font_3d_white(g, fonts, "Về làng", rx, by - 6, ALIGN_CENTER);
        } else if !self.hud.is_touch_controls {
            // Classic J2ME non-touch softkey bar (`GameScreen.paintCmd_OnlyText`)
            GiaoDienNen::font_3d_white(g, fonts, "Menu", 30, _h - 16, ALIGN_CENTER);
            if self.focus_allows_interaction() {
                GiaoDienNen::font_3d_white(g, fonts, "Giao tiếp", w / 2, _h - 16, ALIGN_CENTER);
            }
            GiaoDienNen::font_3d_white(g, fonts, "Mục tiêu", w - 30, _h - 16, ALIGN_CENTER);
        }

        let _ = (game_tick, AC_MOVE);
    }

    fn paint_info_banner(&self, g: &mut DoHoa, assets: &TaiNguyenGiaoDien, fonts: &BoPhongChu, x: i32, y: i32, w: i32) {
        if let Some((message, _)) = &self.info_char_banner {
            if w <= 8 {
                return;
            }
            g.save_canvas();
            g.set_clip(x, y, w, 20);
            let font = &fonts.tahoma_7_white;
            let message = font.fit_width(message, w - 8);
            if self.auto_fire_enabled() {
                font.draw_string_shadow(g, &message, x + w / 2, y + 4, ALIGN_CENTER, &fonts.tahoma_7_black, false);
            } else {
                g.set_color(0x41372F);
                g.fill_rect(x, y, w, 20, false);
                if let Some(back) = &assets.img_back_info {
                    g.draw_image(back, x, y, TOP | LEFT, false);
                }
                font.draw_string(g, &message, x + w / 2, y + 4, ALIGN_CENTER, false);
            }
            g.restore_canvas();
        }
    }

    pub fn seed_phase3_demo(&mut self, fonts: &BoPhongChu, mode: &str) {
        self.inven.seed_demo_items();
        self.skills.seed_demo_skills();
        self.msg_chat.seed_demo_messages(fonts);
        self.player.diem_tiem_nang = 5;
        self.player.diem_ky_nang = 3;
        self.player.main.hp = 1240;
        self.player.main.max_hp = 1500;
        self.player.main.mp = 420;
        self.player.main.max_mp = 600;
        self.player.coin = 358_400;
        self.player.gold = 250;

        let mut monster = DoiTuongGame::new_player(55, CAT_MONSTER, "Sói Xám", 268, 250);
        monster.lv = 5;
        monster.hp = 540;
        monster.max_hp = 850;
        monster.id_image = 0;
        monster.color_name = 4;
        self.add_or_update_object(monster);
        self.obj_focus = Some((55, CAT_MONSTER));

        let mut npc = DoiTuongGame::new_player(10, CAT_NPC, "Lisa", 156, 232);
        npc.lv = 1;
        npc.id_image = -1;
        npc.set_info(0, 8, 2);
        npc.body = 3;
        npc.leg = 3;
        npc.popup_chat = Some(BongChat::new("Hành trang & Kỹ năng đã sẵn sàng!", 156, 168, false, fonts, 14));
        self.add_or_update_object(npc);

        match mode {
            "combat" => {
                self.player.main.action = AC_FIRE;
                self.player.main.direction = 3;
                self.player.main.fplash = 4;
                self.player.main.plash_now.set_plash(5);
                self.hud.is_auto_fire = true;
                self.auto_combat_engaged = true;
                self.hud.server_banner = "Sự kiện Làng Sói: x2 Kinh Nghiệm đang diễn ra!".into();
                self.effects.add_skill_effect(21, 210, 224, 268, 224);
                self.effects.add_num("-425", 268, 198, HieuUngSo::COLOR_EFF_CRI);
                self.effects.add_num("+180xp", 210, 190, HieuUngSo::COLOR_XP);
                self.inven.active_drops.push(DoRot::new(
                    8001,
                    3,
                    "Đại Đao Hỏa Long".into(),
                    255,
                    256,
                    2000,
                    2000,
                    2,
                    3,
                ));
            }
            "hud_tab" => {
                self.tab_screen.open_hero_tabs(TAB_INVEN);
                self.hud.server_banner = "Thông báo máy chủ đang hiển thị.".into();
                self.hud.banner_scroll_x = 145;
                self.add_info_char("Đã cập nhật Hành Trang");
            }
            "skill_tab" => {
                self.tab_screen.open_hero_tabs(TAB_SKILL);
            }
            "shop" => {
                self.inven.active_shop = Some(crate::model::item::CuaHangNpc {
                    title: "Cửa hàng Lisa".into(),
                    id_tab: 0,
                    raw_tab: 0,
                    kind: LoaiCuaHang::Normal,
                    id_seller: 10,
                    cmd_name: String::new(),
                    is_clan: false,
                    is_single_tab: false,
                    items: self.inven.inventory.clone(),
                });
                self.tab_screen.open_shop();
            }
            "chat" => {
                self.msg_chat.is_show = true;
            }
            _ => {}
        }
    }
}

enum DichDiBo {
    Exact,
    Farm(i32),
    Boss(i32),
}

fn find_managed_route(
    map: &BanDo, start: (i32, i32), target: (i32, i32), mode: DichDiBo,
) -> Option<((i32, i32), Vec<(i32, i32)>)> {
    if start == target {
        return None;
    }
    let width = map.map_w as usize;
    let index_at = |x: i32, y: i32| {
        ((0..map.map_w).contains(&x) && (0..map.map_h).contains(&y))
            .then(|| y as usize * width + x as usize)
    };
    let tile_at = |index: usize| ((index % width) as i32, (index / width) as i32);
    let to_index = |(x, y): (i32, i32)| index_at(x.div_euclid(W_TILE), y.div_euclid(W_TILE));
    let walkable = |(x, y)| matches!(map.get_tile(x, y), T_MAP_NORMAL | T_MAP_SLOW);
    let distance_to_target = |(x, y): (i32, i32)| {
        (i64::from(x) - i64::from(target.0)).pow(2) + (i64::from(y) - i64::from(target.1)).pow(2)
    };
    let origin = to_index(start)?;
    let boss = matches!(mode, DichDiBo::Boss(_));
    let goal = to_index(target).filter(|_| !boss && walkable(target));
    if goal.is_none() && matches!(mode, DichDiBo::Exact) {
        return None;
    }

    let tile_center = |x: i32, y: i32| (x * W_TILE + W_TILE / 2, y * W_TILE + W_TILE / 2);
    let portal_gap = |point: (i32, i32), exit: &crate::map::load_map::CongDoiMap| {
        let y = if exit.dis == 2 { exit.y2 } else { exit.y };
        (point.0 - exit.x).abs() + (point.1 - y).abs()
    };
    let portal_buffer = W_TILE * 2 + 12;
    let safe = |point| !boss || map.vec_point_change.iter().all(|exit| portal_gap(point, exit) > portal_buffer);
    let mut previous = vec![None; width * map.map_h as usize];
    previous[origin] = Some(origin);
    let mut queue = VecDeque::from([origin]);
    let mut closest = None;
    let mut reached_goal = None;
    let start_distance = distance_to_target(start);
    let partial_boss_limit = boss.then(|| {
        let start_gap = distance(start.0, start.1, target.0, target.1);
        i64::from((start_gap - W_TILE).max(0)).pow(2)
    });
    while let Some(index) = queue.pop_front() {
        if goal == Some(index) {
            reached_goal = Some((target, index));
            break;
        }
        let (x, y) = tile_at(index);
        let point = tile_center(x, y);
        let squared = distance_to_target(point);
        if (!boss || index != origin) && safe(point) {
            match mode {
                DichDiBo::Boss(radius) if squared <= i64::from(radius).pow(2) => {
                    reached_goal = Some((point, index));
                    break;
                }
                DichDiBo::Boss(_) if partial_boss_limit.is_some_and(|limit| squared <= limit) => {
                    if closest.is_none_or(|(best, _, _)| squared < best) {
                        closest = Some((squared, point, index));
                    }
                }
                DichDiBo::Farm(radius) if squared < start_distance && squared <= i64::from(radius).pow(2)
                    && walkable(point) && closest.is_none_or(|best| (squared, point, index) < best) => {
                    closest = Some((squared, point, index));
                }
                _ => {}
            }
        }
        for (next_x, next_y) in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
            if let Some(next) = index_at(next_x, next_y) {
                let midpoint = tile_center(next_x, next_y);
                if previous[next].is_none() && walkable(midpoint) && (!boss
                    || map.vec_point_change.iter().all(|exit| {
                        let next_gap = portal_gap(midpoint, exit);
                        next_gap > portal_buffer || next_gap > portal_gap(point, exit)
                    }))
                {
                    previous[next] = Some(index);
                    queue.push_back(next);
                }
            }
        }
    }

    let (destination, mut index) = reached_goal.or_else(|| closest.map(|(_, point, index)| (point, index)))?;
    let mut path = Vec::new();
    while index != origin {
        path.push(tile_at(index));
        index = previous[index]?;
    }
    // A waypoint at the current tile center would end a multi-tile walk immediately.
    if path.is_empty() {
        path.push(tile_at(origin));
    }
    path.reverse();
    Some((destination, path))
}

fn matches_managed_name(name: &str, patterns: &[String]) -> bool {
    if patterns.is_empty() {
        return false;
    }
    let name = name.to_lowercase();
    patterns.iter().any(|pattern| name.contains(pattern))
}

#[cfg(test)]
mod overhead_tests {
    use super::*;
    use crate::game_objects::pet_mount::BangMauThuCuoi;
    use crate::model::social::NhomChoi;

    #[test]
    fn auto_fire_notice_keeps_text_without_painting_over_the_map() {
        let mut game = ManChoi::new(300, 300, true);
        let fonts = BoPhongChu::load_all();
        let assets = TaiNguyenGiaoDien::load();
        let mut graphics = DoHoa::new(300, 300);
        let map_color = 0x407A45;
        let background_at_notice = 300 + 80;
        game.add_info_char("Số lượng MP lớn đã đầy");

        for (native, managed) in [(true, false), (false, true)] {
            graphics.buffer.fill(map_color);
            game.hud.is_auto_fire = native;
            game.managed_auto_fire = managed;
            game.paint_info_banner(&mut graphics, &assets, &fonts, 80, 1, 140);
            assert_eq!(graphics.buffer[background_at_notice], map_color);
            assert!(graphics.buffer.iter().any(|&pixel| pixel != map_color));
        }

        graphics.buffer.fill(map_color);
        game.managed_auto_fire = false;
        game.paint_info_banner(&mut graphics, &assets, &fonts, 80, 1, 140);
        assert_ne!(graphics.buffer[background_at_notice], map_color);
    }

    #[test]
    fn partial_boss_route_must_close_the_gap_by_at_least_one_tile() {
        let mut map = BanDo::new(300, 300);
        map.map_w = 12;
        map.map_h = 10;
        map.max_w_map = map.map_w * W_TILE;
        map.max_h_map = map.map_h * W_TILE;
        map.map_type = vec![T_MAP_STAND; 120];
        map.map_type[4 * 12 + 4] = T_MAP_NORMAL;
        map.map_type[4 * 12 + 5] = T_MAP_NORMAL;
        let target = (240, 108);
        assert!(find_managed_route(&map, (119, 108), target, DichDiBo::Boss(48)).is_none());
        assert_eq!(
            find_managed_route(&map, (108, 108), target, DichDiBo::Boss(48)),
            Some(((132, 108), vec![(5, 4)])),
        );
    }

    #[test]
    fn managed_combat_prefers_names_inside_range_and_respects_ignores_and_existing_focus() {
        let mut game = ManChoi::new(300, 300, true);
        game.vec_players = vec![
            DoiTuongGame::new_monster(1, 0, 0, "Sói Xám".into(), 120, 100, 100, 1),
            DoiTuongGame::new_monster(2, 0, 0, "Sói Trắng".into(), 140, 100, 100, 1),
            DoiTuongGame::new_monster(3, 0, 0, "Sói Trắng Chúa".into(), 240, 100, 100, 1),
        ];
        game.obj_focus = Some((1, CAT_MONSTER));
        game.managed_attack_range = Some(80);
        assert_eq!(game.auto_combat_target(100, 100), Some(1));
        game.managed_preferred_monsters = vec!["sói trắng".into()];
        assert_eq!(game.auto_combat_target(100, 100), Some(2));
        game.managed_ignored_monsters = vec!["trắng".into()];
        assert_eq!(game.auto_combat_target(100, 100), Some(1));
        game.managed_ignored_monsters.push("xám".into());
        assert_eq!(game.auto_combat_target(100, 100), None);
    }

    #[test]
    fn skill_dash_moves_once_and_never_overrides_death_manual_movement_or_a_blocked_tile() {
        for scenario in ["normal", "wall", "death", "manual", "freeze", "remote", "map_change"] {
            let mut game = ManChoi::new(300, 300, true);
            game.player.main = DoiTuongGame::new_player(1, CAT_PLAYER, "", 72, 96);
            game.player.main.hp = 100;
            let mut map = BanDo::new(300, 300);
            map.map_w = 20; map.map_h = 20; map.max_w_map = 480; map.max_h_map = 480;
            map.map_type = vec![0; 400];
            let target = DoiTuongGame::new_player(2, CAT_PLAYER, "", 140, 96);
            let remote = scenario == "remote";
            let caster = if remote {
                let mut actor = DoiTuongGame::new_player(3, CAT_PLAYER, "", 72, 96);
                actor.hp = 100;
                game.vec_players.push(actor);
                (&game.vec_players[0]).into()
            } else { (&game.player.main).into() };
            game.effects.add_attack_cast(27, caster, &[(&target).into()], (300, 300));
            for _ in 0..32 {
                game.effects.prepare_world(&map, 0, 0);
                game.effects.update_server_positions(&game.player.main, &game.vec_players);
                game.effects.update();
                let actor = if remote { &game.vec_players[0] } else { &game.player.main };
                if !game.effects.hides_actor(actor) { break; }
            }
            match scenario {
                "wall" => map.map_type.fill(1),
                "death" => { game.player.main.hp = 0; game.player.main.action = AC_DIE; },
                "manual" => { game.player.main.x += 4; game.player.main.action = AC_MOVE; },
                "freeze" => game.effects.set_server_effect(5, (1, CAT_PLAYER), 10, 72, 96),
                "map_change" => game.remove_change_map(),
                _ => {},
            }
            let before = (game.player.main.x, game.player.main.y);
            let (session, sent) = PhienMang::recording();
            game.apply_effect_moves(&map, Some(&session));
            game.apply_effect_moves(&map, Some(&session));
            let packets: Vec<_> = sent.try_iter().collect();
            if scenario == "normal" {
                assert_ne!((game.player.main.x, game.player.main.y), before);
                assert_eq!(packets.len(), 1, "exactly one move packet");
                assert_eq!(packets[0].command, 4);
                let mut reader = packets[0].reader();
                assert_eq!(reader.read_short(), Some(game.player.main.x as i16));
                assert_eq!(reader.read_short(), Some(game.player.main.y as i16));
                assert_eq!((game.player.main.vx, game.player.main.vy), (0, 0));
            } else {
                assert_eq!((game.player.main.x, game.player.main.y), before, "scenario {scenario}");
                assert!(packets.is_empty(), "scenario {scenario} must not send a local move");
                if remote { assert_ne!((game.vec_players[0].x, game.vec_players[0].y), (72, 96)); }
            }
        }
    }

    #[test]
    fn hidden_player_focus_is_suppressed_and_npc_focus_stays_visible() {
        let mut game = ManChoi::new(420, 380, true);
        game.add_or_update_object(DoiTuongGame::new_player(5, CAT_PLAYER, "Player", 20, 20));
        let mut npc = DoiTuongGame::new_player(6, CAT_PLAYER, "NPC", 30, 30);
        npc.is_bot = -3;
        game.add_or_update_object(npc);

        game.obj_focus = Some((5, CAT_PLAYER));
        assert!(game.visible_focus().is_some());
        game.tab_screen.hide_other_players = true;
        assert!(game.visible_focus().is_none());
        game.obj_focus = Some((6, CAT_PLAYER));
        assert!(game.visible_focus().is_some());
        game.find_object_mut(6, CAT_PLAYER).unwrap().is_tan_hinh = true;
        assert!(game.visible_focus().is_none());
    }

    #[test]
    fn party_health_marker_tracks_party_membership() {
        let mut game = ManChoi::new(420, 380, true);
        game.add_or_update_object(DoiTuongGame::new_player(5, CAT_PLAYER, "player", 60, 60));
        game.social.party = Some(NhomChoi::new("Player".into(), 5, 1, 0));
        let mut map = BanDo::new(420, 380);
        map.id_map = 1;
        let templates = BangMauThuCuoi::default();
        let fonts = BoPhongChu::load_all();
        game.update(&map, &templates, None, 420, 380, false, &fonts, 1);
        assert!(game.find_object_mut(5, CAT_PLAYER).unwrap().is_party_member);
        let member = &game.social.party.as_ref().unwrap().members[0];
        assert_eq!(member.position, Some((60, 60)));

        game.remove_change_map();
        assert_eq!(game.social.party.as_ref().unwrap().members[0].position, None);

        game.add_or_update_object(DoiTuongGame::new_player(5, CAT_PLAYER, "player", 65, 65));
        map.area = 2;
        game.update(&map, &templates, None, 420, 380, false, &fonts, 2);
        assert_eq!(game.social.party.as_ref().unwrap().members[0].position, None);

        game.social.party = None;
        game.update(&map, &templates, None, 420, 380, false, &fonts, 3);
        assert!(!game.find_object_mut(5, CAT_PLAYER).unwrap().is_party_member);
    }
}
