//! Rendering pipeline math shared by preview and projector: aspect fitting,
//! cover scaling, text area, auto-fit search, brightness overlay and slide
//! transitions. Port of `PresentationTheme.cs` and `SlideTransitions.cs`.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StageMode {
    #[default]
    Slide,
    Background,
    Black,
    Logo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlideTransitionKind {
    None,
    Fade,
    CrossFade,
    ZoomIn,
    ZoomOut,
    Scan,
    Discover,
    Diamond,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlideTransitionSpec {
    pub kind: SlideTransitionKind,
    pub direction: String,
}

impl SlideTransitionSpec {
    fn new(kind: SlideTransitionKind, direction: &str) -> Self {
        Self {
            kind,
            direction: direction.to_string(),
        }
    }
}

/// Same list as `SlideTransitions.Choices`.
pub const TRANSITION_CHOICES: &[(&str, &str)] = &[
    ("No animation", "None"),
    ("Fade", "Fade"),
    ("Fade", "Cross fade"),
    ("Fade", "Zoom in"),
    ("Fade", "Zoom out"),
    ("Scanning", "Scan up"),
    ("Scanning", "Scan down"),
    ("Scanning", "Scan right"),
    ("Scanning", "Scan left"),
    ("Scanning", "Scan up-left"),
    ("Scanning", "Scan up-right"),
    ("Scanning", "Scan down-left"),
    ("Scanning", "Scan down-right"),
    ("Discover", "Discover up"),
    ("Discover", "Discover down"),
    ("Discover", "Discover right"),
    ("Discover", "Discover left"),
    ("Discover", "Discover up-left"),
    ("Discover", "Discover up-right"),
    ("Discover", "Discover down-left"),
    ("Discover", "Discover down-right"),
    ("Shape", "Diamond"),
];

pub fn parse_transition(name: &str) -> SlideTransitionSpec {
    let value = name.trim();
    if value.is_empty()
        || value.eq_ignore_ascii_case("None")
        || value.eq_ignore_ascii_case("No animation")
    {
        return SlideTransitionSpec::new(SlideTransitionKind::None, "right");
    }
    if let Some(rest) = value.strip_prefix("Scan ").or_else(|| {
        value
            .get(..5)
            .filter(|p| p.eq_ignore_ascii_case("Scan "))
            .map(|_| &value[5..])
    }) {
        return SlideTransitionSpec::new(SlideTransitionKind::Scan, &rest.to_lowercase());
    }
    if let Some(rest) = value
        .get(..9)
        .filter(|p| p.eq_ignore_ascii_case("Discover "))
        .map(|_| &value[9..])
    {
        return SlideTransitionSpec::new(SlideTransitionKind::Discover, &rest.to_lowercase());
    }
    let lower = value.to_lowercase();
    if lower.contains("diamond") || lower.contains("shape") {
        return SlideTransitionSpec::new(SlideTransitionKind::Diamond, "");
    }
    if lower == "zoom in" {
        return SlideTransitionSpec::new(SlideTransitionKind::ZoomIn, "");
    }
    if lower == "zoom out" {
        return SlideTransitionSpec::new(SlideTransitionKind::ZoomOut, "");
    }
    if lower.contains("cross") {
        return SlideTransitionSpec::new(SlideTransitionKind::CrossFade, "");
    }
    SlideTransitionSpec::new(SlideTransitionKind::Fade, "")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl IRect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
    pub const fn right(&self) -> i32 {
        self.x + self.width
    }
    pub const fn bottom(&self) -> i32 {
        self.y + self.height
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl FRect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
    pub fn right(&self) -> f32 {
        self.x + self.width
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }
}

/// Fit a fixed aspect ratio inside the container, centred. `"Current"` returns
/// the container unchanged. Invalid ratios fall back to 16:9.
pub fn fit_aspect(container: IRect, ratio: &str) -> IRect {
    if ratio.eq_ignore_ascii_case("Current") {
        return container;
    }
    let target = parse_aspect_ratio(ratio).unwrap_or(16.0 / 9.0);
    let mut width = container.width as f64;
    let mut height = (width / target).round();
    if height > container.height as f64 {
        height = container.height as f64;
        width = (height * target).round();
    }
    let width = width as i32;
    let height = height as i32;
    IRect {
        x: container.x + (container.width - width) / 2,
        y: container.y + (container.height - height) / 2,
        width,
        height,
    }
}

/// Parse a positive finite width:height aspect ratio.
pub fn parse_aspect_ratio(ratio: &str) -> Option<f64> {
    let (width, height) = ratio.split_once(':')?;
    let width: f64 = width.trim().parse().ok()?;
    let height: f64 = height.trim().parse().ok()?;
    if width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0 {
        Some(width / height)
    } else {
        None
    }
}

/// Scale the source to cover the target and centre it (may overflow).
pub fn cover(target: IRect, source_width: i32, source_height: i32) -> IRect {
    if source_width <= 0 || source_height <= 0 {
        return target;
    }
    let scale = (target.width as f64 / source_width as f64)
        .max(target.height as f64 / source_height as f64);
    let width = (source_width as f64 * scale).ceil() as i32;
    let height = (source_height as f64 * scale).ceil() as i32;
    IRect {
        x: target.x + (target.width - width) / 2,
        y: target.y + (target.height - height) / 2,
        width,
        height,
    }
}

pub fn reveal_rectangle(area: FRect, progress: f32, direction: &str) -> FRect {
    let progress = progress.clamp(0.0, 1.0);
    let width = area.width * progress;
    let height = area.height * progress;
    let lower = direction.to_lowercase();
    let from_right = lower.contains("left");
    let from_bottom = lower.contains("up");
    FRect {
        x: if from_right {
            area.right() - width
        } else {
            area.x
        },
        y: if from_bottom {
            area.bottom() - height
        } else {
            area.y
        },
        width,
        height,
    }
}

/// Diamond reveal centred in `area`, returned as four points.
pub fn diamond_path(area: FRect, progress: f32) -> [(f32, f32); 4] {
    let progress = progress.clamp(0.0, 1.0);
    let radius = (area.width + area.height) * 0.5 * progress;
    let cx = area.x + area.width * 0.5;
    let cy = area.y + area.height * 0.5;
    [
        (cx, cy - radius),
        (cx + radius, cy),
        (cx, cy + radius),
        (cx - radius, cy),
    ]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayColor {
    Black,
    White,
}

/// Brightness 50 = no overlay; lower darkens with black, higher brightens with
/// white. Returns `(alpha, colour)`, or `None` when alpha is zero.
pub fn brightness_overlay(brightness: i32) -> Option<(u8, OverlayColor)> {
    let brightness = brightness.clamp(0, 100);
    let value = if brightness <= 50 {
        (50 - brightness) as f64 * 255.0 / 50.0
    } else {
        (brightness - 50) as f64 * 255.0 / 50.0
    };
    let alpha = value.round_ties_even() as u8;
    if alpha == 0 {
        return None;
    }
    Some((
        alpha,
        if brightness < 50 {
            OverlayColor::Black
        } else {
            OverlayColor::White
        },
    ))
}

/// Text rectangle inside the slide canvas (`DrawText` in PresentationTheme).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextArea {
    pub rect: FRect,
}

pub fn text_area(canvas: IRect) -> TextArea {
    let available_width = (canvas.width - (canvas.width * 16 / 100)).max(40);
    TextArea {
        rect: FRect::new(
            canvas.x as f32 + canvas.width as f32 * 0.08,
            canvas.y as f32 + canvas.height as f32 * 0.12,
            available_width as f32,
            canvas.height as f32 * 0.76,
        ),
    }
}

/// Scale the chosen size with the canvas, including small previews.
pub fn base_font_size(canvas_width: i32, theme_font_size: f32) -> f32 {
    (canvas_width as f32 * theme_font_size / 1280.0).max(1.0)
}

/// Largest integer font size that fits. Small canvases and long verses may
/// require sizes below 12. AutoFit never enlarges the chosen size.
pub fn fit_font_size(start_size: f32, mut fits: impl FnMut(i32) -> bool) -> i32 {
    let mut low = 1;
    let mut high = (start_size.floor() as i32).max(1);
    let mut best = 1;
    while low <= high {
        let middle = (low + high) / 2;
        if fits(middle) {
            best = middle;
            low = middle + 1;
        } else {
            high = middle - 1;
        }
    }
    best
}
