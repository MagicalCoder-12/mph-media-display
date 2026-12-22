//! Ribbon model shared by the desktop shell and tests.
//!
//! The desktop shell draws the controls; this module owns tab identity and the
//! wrapping layout so a narrow window never clips a group.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RibbonTab {
    Text,
    Background,
    Help,
}

impl RibbonTab {
    pub const ALL: [RibbonTab; 3] = [RibbonTab::Text, RibbonTab::Background, RibbonTab::Help];

    pub fn title(self) -> &'static str {
        match self {
            RibbonTab::Text => "Text",
            RibbonTab::Background => "Background",
            RibbonTab::Help => "Help",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            RibbonTab::Text => "text",
            RibbonTab::Background => "background",
            RibbonTab::Help => "help",
        }
    }
}

/// Widths of the groups on each tab. The values fit a 1280 px window on one
/// row; wider groups wrap to a second row and the bar grows with them.
pub const TEXT_GROUP_WIDTHS: &[f32] = &[128.0, 148.0, 276.0, 148.0, 202.0, 156.0, 148.0];
pub const BACKGROUND_GROUP_WIDTHS: &[f32] = &[168.0, 228.0, 248.0, 294.0, 386.0];
pub const HELP_GROUP_WIDTHS: &[f32] = &[330.0, 310.0, 230.0, 190.0, 190.0];

pub const GROUP_HEIGHT: f32 = 104.0;

pub fn group_widths(tab: RibbonTab) -> &'static [f32] {
    match tab {
        RibbonTab::Text => TEXT_GROUP_WIDTHS,
        RibbonTab::Background => BACKGROUND_GROUP_WIDTHS,
        RibbonTab::Help => HELP_GROUP_WIDTHS,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RibbonGroupPlacement {
    pub index: usize,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub row: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RibbonRowLayout {
    pub placements: Vec<RibbonGroupPlacement>,
    pub rows: usize,
    pub height: f32,
}

/// Places groups left to right and wraps a group to a new row when it does
/// not fit. When the available width is zero (a resize in flight) the groups
/// stay on one row instead of collapsing into a tall stack.
pub fn layout_ribbon_groups(
    widths: &[f32],
    available_width: f32,
    group_height: f32,
) -> RibbonRowLayout {
    if widths.is_empty() {
        return RibbonRowLayout {
            placements: Vec::new(),
            rows: 0,
            height: 0.0,
        };
    }
    let limit = if available_width.is_finite() && available_width > 1.0 {
        available_width
    } else {
        f32::INFINITY
    };
    let mut placements = Vec::with_capacity(widths.len());
    let mut x = 0.0f32;
    let mut row = 0usize;
    for (index, &raw_width) in widths.iter().enumerate() {
        let width = raw_width.max(1.0);
        if x > 0.0 && x + width > limit {
            x = 0.0;
            row += 1;
        }
        placements.push(RibbonGroupPlacement {
            index,
            x,
            y: row as f32 * group_height,
            width,
            row,
        });
        x += width;
    }
    let rows = row + 1;
    RibbonRowLayout {
        placements,
        rows,
        height: rows as f32 * group_height,
    }
}

/// True when a separator belongs on the right edge of a group.
pub fn has_separator(layout: &RibbonRowLayout, placement: &RibbonGroupPlacement) -> bool {
    layout
        .placements
        .iter()
        .find(|next| next.index == placement.index + 1)
        .is_some_and(|next| next.row == placement.row)
}
