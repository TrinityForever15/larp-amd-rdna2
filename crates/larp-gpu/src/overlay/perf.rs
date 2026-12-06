//! The performance panel, in the output's top left corner
//! ([`super::show_in_corner`]): the title's frame rate and frame time over
//! the last second (with the rate frame generation presents at, while it
//! runs, in brackets after the title's) and a graph of the last frames'
//! times, the same pair
//! for the slowest hundredth and thousandth of the last minute's frames and
//! for its longest frame, how busy the card is and what a frame copies, the
//! process's and the card's memory (the card's as use / the limit of the
//! kept textures / budget), what of the card's memory each of the layer's
//! pools holds (`crate::hostmem`), and the host pipelines made and being
//! made. Toggled with F9 (`larp_hle`'s
//! gameinput), shown from the start with `LARP_PERF_OVERLAY=1`. The
//! settings menu, in the middle, shows beside it.
//!
//! Hidden, a present reads one atomic here. Shown, each of the title's
//! frames at the host's present notes its time ([`frame`]), and four times a
//! second the panel is made anew from counts kept elsewhere: atomics, the
//! frame line's per-second figures ([`second`]) and the system's memory
//! queries; no lock of the submission path is taken.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, Ordering};

const UNREAD_U8: u8 = u8::MAX;
const STYLE_DARNER: u8 = 1;

/// Screen placement options for the F9 performance panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum PerfPosition {
    #[default]
    TopLeft = 0,
    TopCenter = 1,
    TopRight = 2,
    BottomLeft = 3,
    BottomCenter = 4,
    BottomRight = 5,
}

impl PerfPosition {
    pub const ALL: [PerfPosition; 6] = [
        Self::TopLeft,
        Self::TopCenter,
        Self::TopRight,
        Self::BottomLeft,
        Self::BottomCenter,
        Self::BottomRight,
    ];

    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::TopCenter,
            2 => Self::TopRight,
            3 => Self::BottomLeft,
            4 => Self::BottomCenter,
            5 => Self::BottomRight,
            _ => Self::TopLeft,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::TopLeft => "top-left",
            Self::TopCenter => "top-center",
            Self::TopRight => "top-right",
            Self::BottomLeft => "bottom-left",
            Self::BottomCenter => "bottom-center",
            Self::BottomRight => "bottom-right",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "top-left" | "top_left" | "tl" => Some(Self::TopLeft),
            "top-center" | "top_center" | "tc" => Some(Self::TopCenter),
            "top-right" | "top_right" | "tr" => Some(Self::TopRight),
            "bottom-left" | "bottom_left" | "bl" => Some(Self::BottomLeft),
            "bottom-center" | "bottom_center" | "bc" => Some(Self::BottomCenter),
            "bottom-right" | "bottom_right" | "br" => Some(Self::BottomRight),
            _ => None,
        }
    }

    pub fn i18n_key(self) -> &'static str {
        match self {
            Self::TopLeft => "look.perf_pos.top_left",
            Self::TopCenter => "look.perf_pos.top_center",
            Self::TopRight => "look.perf_pos.top_right",
            Self::BottomLeft => "look.perf_pos.bottom_left",
            Self::BottomCenter => "look.perf_pos.bottom_center",
            Self::BottomRight => "look.perf_pos.bottom_right",
        }
    }
}

/// Visual style options for the F9 performance panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum PerfStyle {
    #[default]
    Classic = 0,
    Darner = STYLE_DARNER,
}

impl PerfStyle {
    pub const ALL: [PerfStyle; 2] = [Self::Classic, Self::Darner];

    pub fn from_u8(v: u8) -> Self {
        if v == STYLE_DARNER { Self::Darner } else { Self::Classic }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Classic => "classic",
            Self::Darner => "darner",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "classic" | "default" => Some(Self::Classic),
            "darner" | "new" => Some(Self::Darner),
            _ => None,
        }
    }

    pub fn i18n_key(self) -> &'static str {
        match self {
            Self::Classic => "look.perf_style.classic",
            Self::Darner => "look.perf_style.darner",
        }
    }
}

static STYLE: AtomicU8 = AtomicU8::new(UNREAD_U8);
static POSITION: AtomicU8 = AtomicU8::new(UNREAD_U8);

pub fn style() -> PerfStyle {
    let raw = STYLE.load(Ordering::Acquire);
    if raw != UNREAD_U8 {
        return PerfStyle::from_u8(raw);
    }
    let parsed = std::env::var("LARP_PERF_STYLE")
        .ok()
        .and_then(|v| PerfStyle::parse(&v))
        .unwrap_or_default();
    let _ = STYLE.compare_exchange(UNREAD_U8, parsed as u8, Ordering::AcqRel, Ordering::Acquire);
    PerfStyle::from_u8(STYLE.load(Ordering::Acquire))
}

pub fn set_style(style: PerfStyle) {
    STYLE.store(style as u8, Ordering::Release);
    if toggles() % 2 == 1 {
        let held = sampler::lock();
        if let Some(s) = held.as_ref() {
            s.show();
        }
    }
}

pub fn position() -> PerfPosition {
    let raw = POSITION.load(Ordering::Acquire);
    if raw != UNREAD_U8 {
        return PerfPosition::from_u8(raw);
    }
    let parsed = std::env::var("LARP_PERF_POSITION")
        .ok()
        .and_then(|v| PerfPosition::parse(&v))
        .unwrap_or_default();
    let _ = POSITION.compare_exchange(UNREAD_U8, parsed as u8, Ordering::AcqRel, Ordering::Acquire);
    PerfPosition::from_u8(POSITION.load(Ordering::Acquire))
}

pub fn set_position(pos: PerfPosition) {
    POSITION.store(pos as u8, Ordering::Release);
}

/// Toggles of the panel so far, odd while it shows; [`UNREAD`] until the
/// environment was read.
static TOGGLES: AtomicU32 = AtomicU32::new(UNREAD);
const UNREAD: u32 = u32::MAX;

/// [`TOGGLES`], read from the environment the first time.
fn toggles() -> u32 {
    let t = TOGGLES.load(Ordering::Acquire);
    if t != UNREAD {
        return t;
    }
    let on = std::env::var("LARP_PERF_OVERLAY").is_ok_and(|v| !matches!(v.trim(), "" | "0"));
    let _ = TOGGLES.compare_exchange(UNREAD, u32::from(on), Ordering::AcqRel, Ordering::Acquire);
    TOGGLES.load(Ordering::Acquire)
}

/// Shows the panel if it is hidden, hides it if it shows.
pub fn toggle() {
    toggles();
    // Under the sampler's lock, so that a panel being made as it is hidden
    // is not shown after.
    let _sampler = sampler::lock();
    if TOGGLES.fetch_add(1, Ordering::AcqRel).wrapping_add(1) % 2 == 0 {
        super::hide_corner();
    }
}

/// Whether the performance panel is currently open.
pub(crate) fn shown() -> bool {
    toggles() % 2 != 0
}

/// Swap chain presents so far, on either path (the title's frames, and
/// frame generation's own with them).
static PRESENTS: AtomicU64 = AtomicU64::new(0);

/// A swap chain present was made.
pub(crate) fn presented() {
    PRESENTS.fetch_add(1, Ordering::Relaxed);
}

/// The frame line's figures of its last second, as f32 bits (NaN before
/// the first): the card's busy share in percent, and the megabytes of title
/// memory a frame copied.
static BUSY: AtomicU32 = AtomicU32::new(u32::MAX);
static COPIED: AtomicU32 = AtomicU32::new(u32::MAX);

/// The frame line's figures of the second just counted (`host`'s meter).
pub(crate) fn second(busy_percent: f64, copied_mb: f64) {
    BUSY.store((busy_percent as f32).to_bits(), Ordering::Relaxed);
    COPIED.store((copied_mb as f32).to_bits(), Ordering::Relaxed);
}

pub(crate) use sampler::frame;

mod sampler {
    use std::collections::VecDeque;
    use std::sync::{Mutex, MutexGuard};
    use std::time::{Duration, Instant};

    use super::super::{Band, Panel, Row, Span, Tone};
    use crate::hostmem::{Place, Pool};
    use super::{BUSY, COPIED, Ordering, PRESENTS, TOGGLES, toggles};
    use windows::Win32::Graphics::Dxgi::IDXGISwapChain3;

    #[derive(Clone, Copy)]
    enum PresentCount {
        Layer(u64),
        Proxy(u32),
    }

    impl PresentCount {
        fn sample(proxy_chain: Option<&IDXGISwapChain3>) -> Self {
            if let Some(chain) = proxy_chain {
                // SAFETY: the presenter holds the live swap chain.
                if let Ok(count) = unsafe { chain.GetLastPresentCount() } {
                    return Self::Proxy(count);
                }
            }
            Self::Layer(PRESENTS.load(Ordering::Relaxed))
        }

        fn since(self, previous: Self) -> Option<u64> {
            match (self, previous) {
                (Self::Layer(now), Self::Layer(before)) => now.checked_sub(before),
                (Self::Proxy(now), Self::Proxy(before)) => {
                    let delta = now.wrapping_sub(before);
                    (delta <= i32::MAX as u32).then_some(u64::from(delta))
                }
                _ => None,
            }
        }
    }

    /// The panel's width in characters. The graph has a bar for each three
    /// pixels of it before scaling ([`GRAPH`] frames).
    const COLUMNS: u16 = 30;
    const GRAPH: usize = COLUMNS as usize * 4;
    /// How often the panel is made anew.
    const REFRESH: Duration = Duration::from_millis(250);
    /// The frames the rate and the time are of: the last second's.
    const RATE_OVER_MS: f32 = 1000.0;
    /// The frames the lows and the longest frame are of: the last minute's.
    const LOWS_OVER_MS: f32 = 60_000.0;
    /// The lows have a figure from this many frames on.
    const LOWS_LEAST: usize = 100;
    /// The samples of the presents' count the presented rate is over (the
    /// last second's, at [`REFRESH`]).
    const PRESENT_SAMPLES: usize = 5;
    /// What the panel is made from, kept while it shows.
    pub(super) struct Sampler {
        /// The [`TOGGLES`] it was started at: shown again, it starts anew.
        toggles: u32,
        last: Instant,
        /// The last frames' times, milliseconds, oldest first.
        times: VecDeque<f32>,
        /// The times of the last [`LOWS_OVER_MS`] of frames, oldest first,
        /// and their sum.
        minute: VecDeque<f32>,
        minute_ms: f32,
        refreshed: Option<Instant>,
        /// The presents' count at the last refreshes, oldest first.
        presents: VecDeque<(Instant, PresentCount)>,
    }

    static SAMPLER: Mutex<Option<Sampler>> = Mutex::new(None);

    pub(super) fn lock() -> MutexGuard<'static, Option<Sampler>> {
        SAMPLER.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// One of the title's frames reached the host's present (on either
    /// path).
    pub(crate) fn frame(proxy_chain: Option<&IDXGISwapChain3>) {
        if toggles() % 2 == 0 {
            return;
        }
        let mut held = lock();
        let t = TOGGLES.load(Ordering::Acquire);
        if t % 2 == 0 {
            return;
        }
        let now = Instant::now();
        if held.as_ref().is_none_or(|s| s.toggles != t) {
            *held = Some(Sampler {
                toggles: t,
                last: now,
                times: VecDeque::with_capacity(GRAPH + 1),
                minute: VecDeque::new(),
                minute_ms: 0.0,
                refreshed: None,
                presents: VecDeque::with_capacity(PRESENT_SAMPLES + 1),
            });
        }
        let s = held.as_mut().expect("made above");
        if s.refreshed.is_some() {
            let ms = now.duration_since(s.last).as_secs_f32() * 1000.0;
            s.times.push_back(ms);
            if s.times.len() > GRAPH {
                s.times.pop_front();
            }
            s.minute.push_back(ms);
            s.minute_ms += ms;
            while s.minute.len() > 1 && s.minute_ms - s.minute[0] >= LOWS_OVER_MS {
                s.minute_ms -= s.minute.pop_front().unwrap_or(0.0);
            }
        }
        s.last = now;
        if s.refreshed.is_some_and(|at| now.duration_since(at) < REFRESH) {
            return;
        }
        s.refreshed = Some(now);
        let count = PresentCount::sample(proxy_chain);
        if s.presents.back().is_some_and(|&(_, last)| count.since(last).is_none()) {
            s.presents.clear();
        }
        s.presents.push_back((now, count));
        if s.presents.len() > PRESENT_SAMPLES {
            s.presents.pop_front();
        }
        s.show();
    }

    fn span(column: u16, text: impl Into<String>, tone: Tone) -> Span {
        Span {
            column,
            text: text.into(),
            tone,
        }
    }

    /// A span that ends at the panel's right edge.
    fn right(text: impl Into<String>, tone: Tone) -> Span {
        let text = text.into();
        span(COLUMNS.saturating_sub(larp_core::i18n::display_width(&text) as u16), text, tone)
    }

    /// A row of a label at the left and its value at the right.
    fn line(label: &str, value: impl Into<String>, tone: Tone) -> Row {
        Row {
            band: Band::Plain,
            spans: vec![span(0, label, Tone::Dim), right(value, tone)],
        }
    }

    /// A frame time as the rate it makes and itself, in the columns every
    /// such row shares: "<rate> fps  <time> ms", the time with a decimal
    /// under 100 ms.
    fn rate_and_time(ms: f32) -> String {
        let time = if ms < 99.95 { format!("{ms:.1}") } else { format!("{ms:.0}") };
        format!("{:>3.0} fps {time:>6} ms", 1000.0 / ms.max(0.001))
    }

    fn gb(bytes: u64) -> f64 {
        bytes as f64 / f64::from(1u32 << 30)
    }

    /// A size as the pools' rows give it: GB with a decimal from 1 GB on,
    /// else MB.
    fn size(bytes: u64) -> String {
        if bytes >= 1 << 30 { format!("{:.1} GB", gb(bytes)) } else { format!("{} MB", bytes >> 20) }
    }

    /// A pool's colour, distinct from the others' on the panel's dark
    /// ground.
    fn colour(pool: Pool) -> [u8; 3] {
        match pool {
            Pool::Streamed => [86, 156, 255],
            Pool::Textures => [255, 146, 72],
            Pool::Copies => [96, 206, 124],
            Pool::FedHeap => [236, 206, 76],
            Pool::Geometry => [184, 124, 255],
            Pool::RayTracing => [255, 98, 124],
            Pool::Bind => [80, 214, 214],
            Pool::FrameGen => [244, 124, 206],
            Pool::Sharpen => [140, 232, 176],
            Pool::Upload => [168, 196, 92],
            Pool::ReadBack => [204, 164, 126],
            Pool::Diagnostics => [164, 164, 196],
            Pool::AliasPool => [226, 232, 120],
        }
    }

    /// The rate frame generation presents at, in the head.
    const GENERATED: [u8; 3] = [132, 204, 148];

    /// The free space of the layer's heaps, what is under [`ROW_LEAST`]
    /// together, and the card's memory no pool names.
    const FREE: [u8; 3] = [112, 132, 162];
    const OTHER: [u8; 3] = [136, 140, 150];
    const UNNAMED: [u8; 3] = [84, 92, 110];

    /// A pool with less than this on the card has no row of its own.
    const ROW_LEAST: u64 = 64 << 20;

    fn memory(rows: &mut Vec<Row>, budget: u64, used: u64) {
        let a = crate::hostmem::now();
        let mut parts: Vec<(String, u64, [u8; 3])> = a
            .largest(Place::Card)
            .into_iter()
            .map(|(p, bytes)| (p.name().to_owned(), bytes, colour(p)))
            .collect();
        if a.free[Place::Card as usize] > 0 {
            parts.push((larp_core::i18n::text("perf.heaps_free").to_owned(), a.free[Place::Card as usize], FREE));
        }
        parts.sort_by_key(|&(_, bytes, _)| std::cmp::Reverse(bytes));
        let named = a.total(Place::Card);
        let unnamed = used.saturating_sub(named);
        let scale = budget.max(used).max(named).max(1);
        let share = |bytes: u64| (u128::from(bytes) * u128::from(u16::MAX) / u128::from(scale)) as u16;
        let meter = |parts: Vec<(u16, [u8; 3])>, mark: Option<u16>, thick: u8| Row {
            band: Band::Meter { parts, mark, thick },
            spans: Vec::new(),
        };
        let stacked = parts
            .iter()
            .map(|(_, bytes, c)| (share(*bytes), *c))
            .chain([(share(unnamed), UNNAMED)])
            .collect();
        rows.push(meter(stacked, Some(share(budget)), 4));
        if unnamed > 0 {
            let at = parts.iter().position(|p| p.1 < unnamed).unwrap_or(parts.len());
            parts.insert(at, (larp_core::i18n::text("perf.unnamed_vram").to_owned(), unnamed, UNNAMED));
        }
        let small: u64 = parts.iter().filter(|p| p.1 < ROW_LEAST).map(|p| p.1).sum();
        parts.retain(|p| p.1 >= ROW_LEAST);
        if small > 0 {
            parts.push((larp_core::i18n::text("perf.smaller_pools").to_owned(), small, OTHER));
        }
        for (name, bytes, c) in parts {
            // The remainder's name in the panel's dim tone: its colour is
            // dimmer, as its bar's place is.
            let tone = if c == UNNAMED { Tone::Dim } else { Tone::Rgb(c) };
            let spans = vec![span(0, name, tone), right(size(bytes), Tone::Text)];
            rows.push(Row { band: Band::Plain, spans });
            rows.push(meter(vec![(share(bytes), c)], None, 2));
        }
    }

    impl Sampler {
        fn rate_window(&self) -> (u32, f32) {
            let (mut n, mut sum) = (0u32, 0.0f32);
            for &ms in self.times.iter().rev() {
                if sum >= RATE_OVER_MS {
                    break;
                }
                (n, sum) = (n + 1, sum + ms);
            }
            (n, sum)
        }

        pub(super) fn show(&self) {
            let panel = self.panel();
            if super::style() == super::PerfStyle::Darner {
                let panel = super::Arc::new(panel);
                super::super::show_in_corner_painted(super::Arc::new(move |w, h| {
                    super::super::perf_darner::paint(&panel, w, h)
                }));
            } else {
                super::super::show_in_corner(panel);
            }
        }
        fn panel(&self) -> Panel {
            // The title's frames: the last second's rate, large, and its
            // frame time; after the rate, in brackets, what the swap chain
            // was given while frame generation runs.
            let each = crate::dlssfg::generated_each();
            let shown = match (self.presents.front(), self.presents.back()) {
                (Some(&(t0, c0)), Some(&(t1, c1))) if each > 0 && t1 > t0 => {
                    c1.since(c0).map(|count| count as f64 / t1.duration_since(t0).as_secs_f64())
                }
                _ => None,
            };
            let (n, sum) = self.rate_window();
            let longest = self.times.iter().copied().fold(0.0f32, f32::max);
            let mut head = Vec::new();
            if n > 0 {
                let rate = format!("{:.0}", n as f32 * 1000.0 / sum);
                let mut after = rate.chars().count() as u16 * 2 + 1;
                head.push(span(0, rate, Tone::Heading));
                if let Some(shown) = shown {
                    let shown = format!("({shown:.0})");
                    let width = shown.chars().count() as u16;
                    head.push(span(after, shown, Tone::Rgb(GENERATED)));
                    after += width + 1;
                }
                head.push(span(after, "fps", Tone::Dim));
                head.push(right(format!("{:.1} ms", sum / n as f32), Tone::Value));
            } else {
                head.push(span(0, "-", Tone::Dim));
                head.push(span(3, "fps", Tone::Dim));
            }
            let mut rows = vec![Row { band: Band::Head, spans: head }];
            // The frames' times, a bar each, the top of the graph the
            // longest (at least 33.3 ms, a frame at 30 fps); one more than
            // half again as long as the median is a hitch.
            let mut sorted: Vec<f32> = self.times.iter().copied().collect();
            sorted.sort_by(f32::total_cmp);
            let median = sorted.get(sorted.len() / 2).copied().unwrap_or(0.0);
            let top = longest.max(1000.0 / 30.0);
            let bars = self
                .times
                .iter()
                .map(|&ms| {
                    let tone = if ms > 1.5 * median { Tone::Fixed } else { Tone::Value };
                    ((ms / top * 255.0).clamp(0.0, 255.0) as u8, tone)
                })
                .collect();
            rows.push(Row {
                band: Band::Bars(bars),
                spans: Vec::new(),
            });
            // The last minute's frames: the slowest hundredth and the
            // slowest thousandth of them, each as the mean of those
            // frames' times (at least one frame), and the longest.
            let mut slowest: Vec<f32> = self.minute.iter().copied().collect();
            slowest.sort_by(|a, b| b.total_cmp(a));
            let low = |share: f32| {
                let k = ((slowest.len() as f32 * share).ceil() as usize).max(1);
                slowest[..k].iter().sum::<f32>() / k as f32
            };
            if slowest.len() >= LOWS_LEAST {
                rows.push(line(larp_core::i18n::text("perf.1pct_low"), rate_and_time(low(0.01)), Tone::Value));
                rows.push(line(larp_core::i18n::text("perf.01pct_low"), rate_and_time(low(0.001)), Tone::Value));
                rows.push(line(larp_core::i18n::text("perf.longest"), rate_and_time(slowest[0]), Tone::Dim));
            } else {
                for key in ["perf.1pct_low", "perf.01pct_low", "perf.longest"] {
                    rows.push(line(larp_core::i18n::text(key), "-", Tone::Dim));
                }
            }
            // The card's last second, from the frame line.
            let [busy, copied] = [&BUSY, &COPIED].map(|v| f32::from_bits(v.load(Ordering::Relaxed)));
            if !busy.is_nan() {
                rows.push(line("GPU", format!("{busy:.0}%  {copied:.0} MB/frame"), Tone::Value));
            }
            // Memory: the process's committed private memory, labelled
            // Commit, not RAM: it counts pages committed whether in the PC's
            // physical memory or not, so it reads above the resident figure
            // (`crate::host::private_bytes`: one counter, no walk of the
            // working set on the present thread); the card's own memory in
            // use, the target the layer aims to stay under
            // (`crate::cardmem`) and the budget, then that memory by the
            // layer's pools ([`memory`]); and the PC's memory shared with
            // the card once it is used.
            rows.push(line("Commit", format!("{:.1} GB", gb(crate::host::private_bytes())), Tone::Value));
            if let Some(g) = crate::host::host().and_then(|h| h.video_memory_groups()) {
                let over = |group: [u64; 4]| if group[1] > group[0] { Tone::Fixed } else { Tone::Value };
                let target = crate::cardmem::figures().map_or(g[0][0], |f| f.target());
                rows.push(line("VRAM", format!("{:.1} / {:.1} / {:.1} GB", gb(g[0][1]), gb(target), gb(g[0][0])), over(g[0])));
                memory(&mut rows, g[0][0], g[0][1]);
                if g[1][1] >= 1 << 29 {
                    rows.push(line(
                        larp_core::i18n::text("perf.shared"),
                        format!("{:.1} / {:.1} GB", gb(g[1][1]), gb(g[1][0])),
                        over(g[1]),
                    ));
                }
            }
            // Host pipelines made and loaded so far; and, while any is being
            // made, those being made now and those queued behind them (the
            // queue's count holds both).
            let [made, loaded, making, waiting] = crate::pipeline::host_counts();
            rows.push(line(larp_core::i18n::text("perf.pipelines"), format!("{}", made + loaded), Tone::Value));
            if waiting > 0 {
                let queued = waiting.saturating_sub(making);
                rows.push(line(
                    larp_core::i18n::text("perf.compiling"),
                    larp_core::i18n::format("perf.compiling_detail", &[&making, &queued]),
                    Tone::Fixed,
                ));
            }
            Panel { columns: COLUMNS, rows }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn perf_position_parse_and_roundtrip() {
        for pos in PerfPosition::ALL {
            assert_eq!(PerfPosition::parse(pos.as_str()), Some(pos));
            assert!(!pos.i18n_key().is_empty());
        }
        assert_eq!(PerfPosition::parse("TR"), Some(PerfPosition::TopRight));
        assert_eq!(PerfPosition::parse("bottom_center"), Some(PerfPosition::BottomCenter));
        assert_eq!(PerfPosition::parse("unknown"), None);
    }

    #[test]
    fn perf_style_parse_and_roundtrip() {
        for s in PerfStyle::ALL {
            assert_eq!(PerfStyle::parse(s.as_str()), Some(s));
            assert!(!s.i18n_key().is_empty());
        }
        assert_eq!(PerfStyle::parse("new"), Some(PerfStyle::Darner));
        assert_eq!(PerfStyle::parse("DEFAULT"), Some(PerfStyle::Classic));
        assert_eq!(PerfStyle::parse("other"), None);
    }

    #[test]
    fn place_corner_positions_and_bounds() {
        let screen = (1920, 1080);
        let box_sz = (300, 400);
        let inset = 12;
        assert_eq!(crate::overlay::place_corner(PerfPosition::TopLeft, box_sz, screen, inset), Some((12, 12)));
        assert_eq!(crate::overlay::place_corner(PerfPosition::TopCenter, box_sz, screen, inset), Some((810, 12)));
        assert_eq!(crate::overlay::place_corner(PerfPosition::TopRight, box_sz, screen, inset), Some((1608, 12)));
        assert_eq!(crate::overlay::place_corner(PerfPosition::BottomLeft, box_sz, screen, inset), Some((12, 668)));
        assert_eq!(crate::overlay::place_corner(PerfPosition::BottomCenter, box_sz, screen, inset), Some((810, 668)));
        assert_eq!(crate::overlay::place_corner(PerfPosition::BottomRight, box_sz, screen, inset), Some((1608, 668)));
        assert_eq!(crate::overlay::place_corner(PerfPosition::BottomRight, (300, 400), (310, 410), 20), Some((5, 5)));
        assert_eq!(crate::overlay::place_corner(PerfPosition::TopLeft, (320, 400), (310, 500), 10), None);
    }
}
