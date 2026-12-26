use std::time::Instant;

/// Smooth cubic-eased scalar animation with zero allocations and zero idle cost.
#[derive(Debug, Clone, Copy)]
pub struct AnimatedScalar {
    pub current: f32,
    pub target: f32,
    start_value: f32,
    start_time: Instant,
    duration_secs: f32,
}

impl AnimatedScalar {
    pub fn new(initial: f32, duration_secs: f32) -> Self {
        Self {
            current: initial,
            target: initial,
            start_value: initial,
            start_time: Instant::now(),
            duration_secs: duration_secs.max(0.05),
        }
    }

    pub fn set_target(&mut self, next: f32) {
        if (self.target - next).abs() < f32::EPSILON {
            return;
        }
        self.start_value = self.current;
        self.target = next;
        self.start_time = Instant::now();
    }

    pub fn is_animating(&self) -> bool {
        (self.current - self.target).abs() > 0.002
    }

    /// Advance animation using cubic ease-out (`1 - (1 - t)^3`).
    pub fn tick(&mut self, now: Instant) -> bool {
        if !self.is_animating() {
            self.current = self.target;
            return false;
        }
        let elapsed = now.duration_since(self.start_time).as_secs_f32();
        let t = (elapsed / self.duration_secs).clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - t).powi(3);
        self.current = self.start_value + (self.target - self.start_value) * eased;
        if t >= 1.0 {
            self.current = self.target;
            false
        } else {
            true
        }
    }
}

/// Collection of UI motion channels driven at 60fps ONLY when active.
#[derive(Debug, Clone)]
pub struct UiMotion {
    pub sidebar: AnimatedScalar,
    pub diff_drawer: AnimatedScalar,
    pub search_bar: AnimatedScalar,
    pub phase_secs: f32,
    last_tick: Instant,
}

impl UiMotion {
    pub fn new(sidebar_open: bool) -> Self {
        Self {
            sidebar: AnimatedScalar::new(if sidebar_open { 1.0 } else { 0.0 }, 0.22),
            diff_drawer: AnimatedScalar::new(0.0, 0.24),
            search_bar: AnimatedScalar::new(0.0, 0.18),
            phase_secs: 0.0,
            last_tick: Instant::now(),
        }
    }

    pub fn is_running(&self, streaming_active: bool) -> bool {
        streaming_active
            || self.sidebar.is_animating()
            || self.diff_drawer.is_animating()
            || self.search_bar.is_animating()
    }

    pub fn tick(&mut self, now: Instant, streaming_active: bool) {
        let dt = now
            .duration_since(self.last_tick)
            .as_secs_f32()
            .clamp(0.0, 0.1);
        self.last_tick = now;
        self.sidebar.tick(now);
        self.diff_drawer.tick(now);
        self.search_bar.tick(now);
        if streaming_active {
            self.phase_secs = (self.phase_secs + dt * 3.8) % (std::f32::consts::TAU * 100.0);
        } else {
            self.phase_secs = 0.0;
        }
    }

    /// Smooth pulsing value in `[0.0, 1.0]` for active streaming glow / breathing cursor.
    pub fn pulse(&self) -> f32 {
        (self.phase_secs.sin() * 0.5 + 0.5).clamp(0.0, 1.0)
    }

    /// Current animated sidebar width in logical pixels.
    pub fn sidebar_width(&self) -> f32 {
        244.0 * self.sidebar.current
    }

    /// Current animated diff inspector drawer width in logical pixels.
    pub fn diff_width(&self) -> f32 {
        380.0 * self.diff_drawer.current
    }
}
