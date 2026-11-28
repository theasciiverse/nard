//! Boards to play on: every colour of the screen, a set per theme. T
//! changes it during play and on the start screen; the choice is kept.

use std::sync::atomic::{AtomicUsize, Ordering};

use ratatui::style::Color;

const fn rgb(hex: u32) -> Color {
    Color::Rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

pub struct Theme {
    pub name: &'static str,
    /// A few words for the start screen.
    pub about: &'static str,
    // The screen around the board, and the panels.
    pub surface: Color,
    pub border: Color,
    pub primary: Color,
    pub accent: Color,
    pub text: Color,
    pub muted: Color,
    pub cursor: Color,
    pub legal: Color,
    pub selected: Color,
    pub warning: Color,
    // The men.
    pub white_man: Color,
    pub black_man: Color,
    // The board as a piece of furniture.
    pub field: Color,
    pub rim: Color,
    pub bar: Color,
    pub wall: Color,
    pub wall_dim: Color,
    /// The two paints of the points: border, then tip.
    pub paint_a: (Color, Color),
    pub paint_b: (Color, Color),
    /// The braille ground round the board: the stars, then their hearts.
    pub ground: (Color, Color),
}

/// The inlaid tavla of the bazaar, the first board: walnut, brass, ivory
/// and crimson points, the panels in Hadidi's "Obsidian".
const TAVLA: Theme = Theme {
    name: "Tavla",
    about: "walnut and brass, ivory and crimson",
    surface: rgb(0x18181b),
    border: rgb(0x3f3f46),
    primary: rgb(0x06b6d4),
    accent: rgb(0xa855f7),
    text: rgb(0xf4f4f5),
    muted: rgb(0x71717a),
    cursor: rgb(0x38bdf8),
    legal: rgb(0x22c55e),
    selected: rgb(0xeab308),
    warning: rgb(0xef4444),
    white_man: rgb(0xffffff),
    black_man: rgb(0xe11d48),
    field: rgb(0x1f1914),
    rim: rgb(0x2a2017),
    bar: rgb(0x2c2219),
    wall: rgb(0xb8935a),
    wall_dim: rgb(0x6e5836),
    paint_a: (rgb(0x7d735e), rgb(0xd8c9a3)),
    paint_b: (rgb(0x732b37), rgb(0xc8455a)),
    ground: (rgb(0x6e5a35), rgb(0x38625d)),
};

/// A club table: green baize in a saddle-leather case, cream and olive
/// points, cream and cherry men.
const CLUB: Theme = Theme {
    name: "Club",
    about: "green baize and saddle leather",
    surface: rgb(0x151815),
    border: rgb(0x3b4a3b),
    primary: rgb(0xd9b26a),
    accent: rgb(0xc77d4a),
    text: rgb(0xf1eee4),
    muted: rgb(0x7f8a7c),
    cursor: rgb(0xf2d58c),
    legal: rgb(0x7ddc6f),
    selected: rgb(0xffcf40),
    warning: rgb(0xff6b5b),
    white_man: rgb(0xf6efdc),
    black_man: rgb(0xd2343f),
    field: rgb(0x123321),
    rim: rgb(0x3a2414),
    bar: rgb(0x2e1d10),
    wall: rgb(0xa8743f),
    wall_dim: rgb(0x6b4a2a),
    paint_a: (rgb(0x8d8a6c), rgb(0xe8e0c0)),
    paint_b: (rgb(0x3f4a2a), rgb(0x9aa66a)),
    ground: (rgb(0x4a3a22), rgb(0x24452f)),
};

/// Ebony inlaid with mother-of-pearl, silver fittings, pearl and lapis
/// men.
const EBONY: Theme = Theme {
    name: "Ebony",
    about: "ebony, mother-of-pearl and silver",
    surface: rgb(0x111214),
    border: rgb(0x3a3d44),
    primary: rgb(0x9fd3e0),
    accent: rgb(0xc9a4e8),
    text: rgb(0xeef1f4),
    muted: rgb(0x767c86),
    cursor: rgb(0xb4e4ff),
    legal: rgb(0x5fe0a0),
    selected: rgb(0xf0d060),
    warning: rgb(0xff6a6a),
    white_man: rgb(0xf4f6f8),
    black_man: rgb(0x5b8cff),
    field: rgb(0x0b0b0c),
    rim: rgb(0x18181b),
    bar: rgb(0x1c1c20),
    wall: rgb(0xb9c0c8),
    wall_dim: rgb(0x60666e),
    paint_a: (rgb(0x5e8580), rgb(0xa9d6cf)),
    paint_b: (rgb(0x7a5a72), rgb(0xd6a9c8)),
    ground: (rgb(0x4a4f57), rgb(0x2f5550)),
};

/// The terminal itself: phosphor green and amber on black.
const PHOSPHOR: Theme = Theme {
    name: "Phosphor",
    about: "green and amber on a black screen",
    surface: rgb(0x000000),
    border: rgb(0x1f5f2a),
    primary: rgb(0x39ff14),
    accent: rgb(0xffb000),
    text: rgb(0xc8ffc0),
    muted: rgb(0x3f8f4a),
    cursor: rgb(0xffffff),
    legal: rgb(0x9dff8a),
    selected: rgb(0xffe066),
    warning: rgb(0xff5f3f),
    white_man: rgb(0x7dff6a),
    black_man: rgb(0xffa020),
    field: rgb(0x020a03),
    rim: rgb(0x041206),
    bar: rgb(0x051507),
    wall: rgb(0x39ff14),
    wall_dim: rgb(0x1f7f2a),
    paint_a: (rgb(0x1f7f2a), rgb(0x39ff14)),
    paint_b: (rgb(0x7f5800), rgb(0xffb000)),
    ground: (rgb(0x0f4a18), rgb(0x4a3400)),
};

pub const THEMES: [&Theme; 4] = [&TAVLA, &CLUB, &EBONY, &PHOSPHOR];

static CURRENT: AtomicUsize = AtomicUsize::new(0);

/// The theme in use.
pub fn t() -> &'static Theme {
    THEMES[CURRENT.load(Ordering::Relaxed) % THEMES.len()]
}

pub fn index() -> usize {
    CURRENT.load(Ordering::Relaxed) % THEMES.len()
}

pub fn set(i: usize) {
    CURRENT.store(i % THEMES.len(), Ordering::Relaxed);
    log::info!("theme {}", t().name);
}

/// The theme called `name`, ignoring case.
pub fn find(name: &str) -> Option<usize> {
    THEMES.iter().position(|t| t.name.eq_ignore_ascii_case(name))
}

/// The next theme, or the one before.
pub fn step(back: bool) {
    let n = THEMES.len();
    set((index() + if back { n - 1 } else { 1 }) % n);
}
