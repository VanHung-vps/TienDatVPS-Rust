/// In-game atlas names indexed by Knight map ID.
pub const MAP_CHART_NAMES: [&str; 92] = [
    "Ngôi Làng Nhỏ",
    "Làng Sói Trắng",
    "Khu mỏ",
    "Bìa Rừng",
    "Hang Lửa",
    "Rừng Ảo Giác",
    "Khe Vực",
    "Cánh Đồng Sói",
    "Thung Lũng Kỳ Bí",
    "Hồ Ký Ức",
    "Bãi Đất Trống",
    "Bờ Biển",
    "Vực Đá",
    "Rặng Đá Ngầm",
    "Nghĩa Địa Tàu Đắm",
    "Đầm Lầy",
    "Đền Cổ",
    "Hang Dơi",
    "Hang Sói Quỷ",
    "Cửa Biển",
    "Sa Mạc",
    "Đồi Cát",
    "Vực Lún",
    "Hố Tử Thần",
    "Nghĩa địa cát",
    "Rừng Chết",
    "Suối Ma",
    "Thung Lũng Đá",
    "Boss Guardian",
    "Hầm Mộ Tầng 1",
    "Hầm Mộ Tầng 2",
    "Hầm Mộ Tầng 3",
    "Hầm mộ quái vật",
    "Thành Phố Kho Báu",
    "Khu phía Tây",
    "Khu phía Đông",
    "Đấu Trường",
    "Rừng cao nguyên",
    "Con đường hiểm trở",
    "Vách đá cheo leo",
    "Núi Cầu Vòng",
    "Lối lên Thượng giới",
    "Đèo hoang sơ",
    "Đường xuống lòng đất",
    "Cây cầu ma ám",
    "Cổng vào Hạ giới",
    "Đấu Trường",
    "Đồi xác chết",
    "Ngã tư tử thần",
    "Phó bản mới",
    "Khu vườn",
    "Cổng thiên đàng",
    "Cổng địa ngục",
    "Chuẩn bị",
    "Làng ánh sáng",
    "Chuẩn bị",
    "Làng gió",
    "Chuẩn bị",
    "Làng sét",
    "Chuẩn bị",
    "Làng lửa",
    "Chiến trường",
    "Địa ngục tầng 1",
    "Rừng medusa",
    "Rừng Chimera",
    "Rừng quái vật",
    "Thác reo",
    "Thành phố cảng",
    "Khu bờ nam",
    "Khu bờ bắc",
    "Khu bờ tây",
    "Rừng chuột",
    "Rừng hoa đỏ",
    "Vịnh Caribe",
    "Mê cung",
    "Mê cung tầng 1",
    "Mê cung tầng 2",
    "Mê cung tầng 3",
    "Mê cung tầng 4",
    "Mê cung tầng cuối",
    "Thi đấu",
    "",
    "Khu mua bán",
    "Cửa đông",
    "Cửa tây",
    "Cửa nam",
    "Cửa bắc",
    "Đấu trường",
    "Map 88",
    "Map 89",
    "Map 90",
    "Map 91",
];

pub fn map_name(id: i16) -> Option<&'static str> {
    match id {
        92 => Some("Cổng trắng"),
        93 => Some("Thị trấn mùa đông"),
        94 => Some("Thung lũng băng giá"),
        95 => Some("Chân núi tuyết"),
        96 => Some("Đèo băng giá"),
        97 => Some("Vực thẳm sương mù"),
        98 => Some("Trạm núi tuyết"),
        135 => Some("Làng Phủ Sương"),
        136 => Some("Chợ Nguyên Liệu"),
        _ => usize::try_from(id).ok().and_then(|id| MAP_CHART_NAMES.get(id).copied())
            .filter(|name| !name.is_empty()),
    }
}

pub fn world_map_name(id: i16) -> Option<&'static str> {
    // Arena, instance, battlefield staging, trade, castle war and ticketed mines.
    if matches!(id, 36 | 46 | 49 | 53..=61 | 80..=91) {
        return None;
    }
    map_name(id)
}

pub fn is_world_destination(name: &str) -> bool {
    let name = name.trim().to_lowercase();
    !name.is_empty()
        && !name.strip_prefix("map ").is_some_and(|id| id.trim().parse::<u16>().is_ok())
        && !MAP_CHART_NAMES.iter().enumerate().any(|(id, label)| {
            world_map_name(id as i16).is_none() && label.to_lowercase() == name
        })
}
