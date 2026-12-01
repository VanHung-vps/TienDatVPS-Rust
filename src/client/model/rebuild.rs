use crate::clib::m_font::{BoPhongChu, ALIGN_CENTER, ALIGN_RIGHT};
use crate::clib::m_graphics::DoHoa;
use crate::model::item::{HanhTrang, VatPham};

/// Upgrade cost & material requirement table row matching `InterfaceComponents/DataRebuildItem.java`.
#[derive(Clone, Debug, Default)]
pub struct VatLieuRen {
    pub id: i16,
    pub value_wing: i16,
    pub lv: i8,
    pub cat: i8,
    pub price_coin: i32,
    pub price_gold: i32,
    pub values: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum CheDoRen {
    Rebuild = 0,      // Cường hóa trang bị
    ReplacePlus = 1,  // Chuyển hóa cấp cộng
    RebuildWing = 2,  // Chế tạo / nâng cấp cánh
    KhamNgoc = 3,     // Khảm ngọc
    GhepNgoc = 4,     // Ghép ngọc
    DucLo = 5,        // Đục lỗ trang bị
    Any = 6,          // Hợp nguyên liệu / Hộp rác / Mề đay
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LoaiVatLieuRen {
    #[default]
    HopRac = 0,       // SHOP_ANY_NGUYEN_LIEU (18)
    HopNguyenLieu = 1,// TAB_HOP_NGUYEN_LIEU (12)
    CreateMedal = 2,  // SHOP_HOP_AN (19)
    UpgradeMedal = 3, // SHOP_NANG_CAP_MEDAL (20)
}

#[derive(Clone, Debug)]
pub struct HatCuongHoa {
    pub x: i32,
    pub y: i32,
    pub to_x: i32,
    pub to_y: i32,
    pub progress: i32,
}

/// Complete forge / gem / wing upgrade state matching `TabRebuildItem.java` and opcodes `67, 73, 77, -100, -105`.
#[derive(Clone, Debug)]
pub struct TrangThaiRen {
    pub mode: CheDoRen,
    pub any_sub: LoaiVatLieuRen,
    pub is_tab_hop_nl: bool,
    pub material_ids: Vec<i16>,
    pub material_names: Vec<String>,
    pub data_rebuild: Vec<VatLieuRen>,
    pub data_wing: Vec<VatLieuRen>,
    pub num_wing_material_inven: Vec<i32>,
    pub wing_price: i32,
    pub wing_lv: i16,
    pub wing_time_use: i32,
    pub wing_name: String,
    pub wing_is_che_tao: i32,
    pub item_re: Option<VatPham>,
    pub item_plus: Option<VatPham>,
    pub item_free: Option<VatPham>,
    pub item_wing: Option<VatPham>,
    pub vec_gem: Vec<VatPham>,
    pub num_of_gem: [String; 5],
    pub num_color: [i8; 5],
    pub ti_le_may_man: String,
    pub is_lucky: bool,
    pub selected_luck: Option<i16>,
    pub managed_enhance: bool,
    pub(crate) managed_error: Option<String>,
    pub(crate) managed_result_popup: Option<crate::managed_client::task_popup::HopKetQua>,
    pub server_result: (u64, i8),
    pub is_dap_nhanh: bool,
    pub is_begin_eff: i8, // 0 idle, 1 start, 2 charging, 3 success, 4 fail, 5 summary
    pub is_next_rebuild: i8,
    pub eff_timer: i32,
    pub content_show: String,
    pub particles: Vec<HatCuongHoa>,
}

impl Default for TrangThaiRen {
    fn default() -> Self {
        Self::new()
    }
}

impl TrangThaiRen {
    pub fn new() -> Self {
        Self {
            mode: CheDoRen::Rebuild,
            any_sub: LoaiVatLieuRen::HopRac,
            is_tab_hop_nl: false,
            material_ids: Vec::new(),
            material_names: Vec::new(),
            data_rebuild: Vec::new(),
            data_wing: Vec::new(),
            num_wing_material_inven: Vec::new(),
            wing_price: 0,
            wing_lv: 0,
            wing_time_use: 0,
            wing_name: String::new(),
            wing_is_che_tao: 0,
            item_re: None,
            item_plus: None,
            item_free: None,
            item_wing: None,
            vec_gem: Vec::new(),
            num_of_gem: Default::default(),
            num_color: [0; 5],
            ti_le_may_man: String::new(),
            is_lucky: false,
            selected_luck: None,
            managed_enhance: false,
            managed_error: None,
            managed_result_popup: None,
            server_result: (0, 0),
            is_dap_nhanh: false,
            is_begin_eff: 0,
            is_next_rebuild: 0,
            eff_timer: 0,
            content_show: String::new(),
            particles: Vec::new(),
        }
    }

    pub fn update(&mut self) {
        if self.is_begin_eff == 1 {
            self.eff_timer = 0;
            self.is_begin_eff = 2;
        } else if self.is_begin_eff == 2 {
            self.eff_timer += 1;
            for p in &mut self.particles {
                if p.progress < 16 {
                    p.progress += 1;
                }
            }
            if self.eff_timer > 18 && (self.is_next_rebuild == 3 || self.is_next_rebuild == 4) {
                self.is_begin_eff = self.is_next_rebuild;
                self.eff_timer = 0;
            }
        } else if self.is_begin_eff == 3 || self.is_begin_eff == 4 {
            self.is_begin_eff = 5;
            self.eff_timer = 0;
            self.particles.clear();
        } else if self.is_begin_eff == 5 {
            self.eff_timer += 1;
            if self.eff_timer >= 35 {
                self.is_begin_eff = 0;
                self.eff_timer = 0;
            }
        }
    }

    pub fn seed_demo_rebuild(&mut self, inven: &HanhTrang) {
        self.mode = CheDoRen::Rebuild;
        self.ti_le_may_man = "Tỉ lệ: 75% (Cỏ may mắn +15%)".into();
        self.is_lucky = true;
        self.material_ids = vec![0, 1, 2, 3, 4];
        self.material_names = vec![
            "Đá Hắc Thiết".into(),
            "Đá Tinh Thạch".into(),
            "Ngọc Bích".into(),
            "Thạch Anh".into(),
            "Cỏ 4 Lá".into(),
        ];
        if self.data_rebuild.is_empty() {
            for lv in 0..=15 {
                self.data_rebuild.push(VatLieuRen {
                    id: lv as i16,
                    lv: lv as i8,
                    price_coin: 1000 * (lv + 1),
                    price_gold: 2 * (lv + 1),
                    values: vec![2, 1, if lv >= 5 { 1 } else { 0 }, if lv >= 8 { 1 } else { 0 }],
                    ..Default::default()
                });
            }
        }
        if self.item_re.is_none() {
            self.item_re = inven
                .inventory
                .iter()
                .find(|it| it.item_category == 3)
                .cloned();
        }
        self.content_show = "Đưa trang bị từ hành trang vào để cường hóa.".into();
    }

    pub fn has_gem(&self, id: i32, cat: i8) -> bool {
        self.vec_gem
            .iter()
            .any(|g| g.id == id && g.item_category == cat)
    }

    pub fn toggle_gem(&mut self, item: VatPham, max_gems: usize) -> bool {
        if let Some(pos) = self
            .vec_gem
            .iter()
            .position(|g| g.id == item.id && g.item_category == item.item_category)
        {
            self.vec_gem.remove(pos);
            false
        } else if self.vec_gem.len() < max_gems {
            self.vec_gem.push(item);
            true
        } else {
            false
        }
    }
}

/// Upgrade glowing border matching `GameEffect/Effect_UpLv_Item.java` (+1..+15 tiers).
const BORDER_PALETTE: [[i32; 7]; 5] = [
    [-1, -1, -1052689, -1052689, -4079167, -4079167, -6250336],
    [-14097665, -14097665, -14104585, -14104585, -14114080, -14114080, -14249063],
    [-1280, -1280, -1251840, -1251840, -3949821, -3949821, -5594621],
    [-423937, -423937, -1473281, -1473281, -3768833, -3768833, -5934642],
    [-20158, -20158, -26313, -26313, -34787, -34787, -3179218],
];

fn orbit_x(step: i32, size: i32) -> i32 {
    let perim = 4 * size.max(1);
    let m = step.rem_euclid(perim);
    if m < size {
        m
    } else if m < size * 2 {
        size
    } else if m < size * 3 {
        size - (m % size)
    } else {
        0
    }
}

fn orbit_y(step: i32, size: i32) -> i32 {
    let perim = 4 * size.max(1);
    let m = step.rem_euclid(perim);
    if m < size {
        0
    } else if m < size * 2 {
        m % size
    } else if m < size * 3 {
        size
    } else {
        size - (m % size)
    }
}

pub fn paint_upgrade_effect(g: &mut DoHoa, cx: i32, cy: i32, tier: i8, box_size: i32, tick: i32) {
    if tier <= 0 || box_size <= 0 {
        return;
    }
    let pal = &BORDER_PALETTE[((tier - 1) as usize) % 5];
    g.set_color(pal[6]);
    g.draw_rect(cx - box_size / 2, cy - box_size / 2, box_size, box_size, false);
    let offsets: &[i32] = if tier >= 11 {
        &[0, (box_size * 13) / 10, (box_size * 13) / 5]
    } else if tier >= 6 {
        &[0, box_size * 2]
    } else {
        &[0]
    };
    for &phase in offsets {
        for (i, &col) in pal[..5].iter().enumerate() {
            let sx = cx - box_size / 2 + orbit_x(tick - phase - i as i32, box_size);
            let sy = cy - box_size / 2 + orbit_y(tick - phase - i as i32, box_size);
            g.set_color(col);
            g.fill_rect(sx, sy, 2, 2, false);
        }
    }
}

pub fn paint_material_count(
    g: &mut DoHoa,
    fonts: &BoPhongChu,
    cx: i32,
    cy: i32,
    req: u8,
    have: i32,
) {
    let label = format!("{have}/{req}");
    let f = if have >= req as i32 { &fonts.tahoma_7_white } else { &fonts.tahoma_7_red };
    f.draw_string(g, &label, cx + 10, cy + 4, ALIGN_RIGHT, false);
    let _ = ALIGN_CENTER;
}
