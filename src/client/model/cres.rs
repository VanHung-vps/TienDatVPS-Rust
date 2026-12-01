use std::sync::atomic::{AtomicU64, Ordering};

use crate::clib::m_system::current_time_millis;

static RNG_SEED: AtomicU64 = AtomicU64::new(0x5DEECE66D);

pub fn random_int(n: i32) -> i32 {
    if n <= 0 {
        return 0;
    }
    let cur = RNG_SEED.load(Ordering::Relaxed) ^ (current_time_millis() as u64);
    let next = cur.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    RNG_SEED.store(next, Ordering::Relaxed);
    ((next >> 16) % (n as u64)) as i32
}

pub fn random_range(min: i32, max: i32) -> i32 {
    if max <= min {
        return min;
    }
    min + random_int(max - min)
}

pub fn abs_i32(n: i32) -> i32 {
    n.abs()
}

pub fn abs_diff_sum(x1: i32, y1: i32, x2: i32, y2: i32) -> i32 {
    (x1 - x2).abs() + (y1 - y2).abs()
}

/// Exact J2ME `CRes.sin` table scaled by 1000 (`0..=90` deg).
const SIN_TABLE: [i32; 91] = [
    0, 18, 36, 54, 71, 89, 107, 125, 143, 160, 178, 195, 213, 230, 248, 265, 282, 299, 316, 333,
    350, 367, 384, 400, 416, 433, 449, 465, 481, 496, 512, 527, 543, 558, 573, 587, 602, 616, 630,
    644, 658, 672, 685, 698, 711, 724, 737, 749, 761, 773, 784, 796, 807, 818, 828, 839, 849, 859,
    868, 878, 887, 896, 904, 912, 920, 928, 935, 943, 949, 956, 962, 968, 974, 979, 984, 989, 994,
    998, 1002, 1005, 1008, 1011, 1014, 1016, 1018, 1020, 1022, 1023, 1023, 1024, 1024,
];

const COS_TABLE: [i32; 91] = [
    1024, 1024, 1023, 1023, 1022, 1020, 1018, 1016, 1014, 1011, 1008, 1005, 1002, 998, 994, 989,
    984, 979, 974, 968, 962, 956, 949, 943, 935, 928, 920, 912, 904, 896, 887, 878, 868, 859, 849,
    839, 828, 818, 807, 796, 784, 773, 761, 749, 737, 724, 711, 698, 685, 672, 658, 644, 630, 616,
    602, 587, 573, 558, 543, 527, 512, 496, 481, 465, 449, 433, 416, 400, 384, 367, 350, 333, 316,
    299, 282, 265, 248, 230, 213, 195, 178, 160, 143, 125, 107, 89, 71, 54, 36, 18, 0,
];

pub fn fix_angle(angle: i32) -> i32 {
    let mut a = angle;
    if a >= 360 {
        a -= 360;
    }
    if a < 0 {
        a += 360;
    }
    a
}

pub fn sin_deg(a: i32) -> i32 {
    let a = fix_angle(a);
    if a <= 90 {
        SIN_TABLE[a as usize]
    } else if a <= 180 {
        SIN_TABLE[(180 - a) as usize]
    } else if a <= 270 {
        -SIN_TABLE[(a - 180) as usize]
    } else {
        -SIN_TABLE[(360 - a) as usize]
    }
}

pub fn cos_deg(a: i32) -> i32 {
    let a = fix_angle(a);
    if a <= 90 {
        COS_TABLE[a as usize]
    } else if a <= 180 {
        -COS_TABLE[(180 - a) as usize]
    } else if a <= 270 {
        -COS_TABLE[(a - 180) as usize]
    } else {
        COS_TABLE[(360 - a) as usize]
    }
}

/// Used by `GameScreen.updateFindRoad` (`CRes.setDis`): squared distance heuristic.
pub fn random_am(min: i32, max: i32) -> i32 {
    let v = random_range(min, max);
    if random_int(2) == 0 { v } else { -v }
}

pub fn random_am_0(max_abs: i32) -> i32 {
    if max_abs <= 0 {
        return 0;
    }
    let v = random_int(max_abs);
    if random_int(2) == 0 { v } else { -v }
}

pub fn set_dis(x1: i32, y1: i32, x2: i32, y2: i32) -> i32 {
    (x1 - x2) * (x1 - x2) + (y1 - y2) * (y1 - y2)
}

pub fn ktvc(x1: i32, x1_max: i32, x2: i32, x2_max: i32, y1: i32, y1_max: i32, y2: i32, y2_max: i32) -> bool {
    !(x1 > x2_max || x1_max < x2 || y1 > y2_max || y1_max < y2)
}

/// Exact port of `CRes.angle(dx, dy)` returning degrees in `0..360` (clockwise from +X).
pub fn angle(dx: i32, dy: i32) -> i32 {
    if dx == 0 {
        return if dy > 0 { 90 } else { 270 };
    }
    let deg = (dy as f32).atan2(dx as f32).to_degrees().round() as i32;
    fix_angle(deg)
}
