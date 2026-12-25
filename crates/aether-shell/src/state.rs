use aether_proto::{PerfProfile, PowerAction, SystemSnapshot};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Lock,
    Home,
    ControlCenter,
    Settings,
}

#[derive(Debug, Clone)]
pub enum HitAction {
    Unlock,
    OpenScreen(Screen),
    LaunchApp(String),
    ToggleWifi,
    ToggleBluetooth,
    ToggleTorch,
    ToggleAirplane,
    ToggleRotationLock,
    ToggleWaydroid,
    CyclePerfProfile,
    SetPerfProfile(PerfProfile),
    SetBrightness(u8),
    SetVolume(u8),
    DismissNotification(u64),
    Power(PowerAction),
}

#[derive(Debug, Clone)]
pub struct HitBox {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub action: HitAction,
}

impl HitBox {
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}

pub struct ShellState {
    pub screen: Screen,
    pub snapshot: SystemSnapshot,
    pub toast: Option<String>,
    pub hitboxes: Vec<HitBox>,
    pub dirty: bool,
}

impl ShellState {
    pub fn new(snapshot: SystemSnapshot, screen: Screen) -> Self {
        Self {
            screen,
            snapshot,
            toast: None,
            hitboxes: Vec::new(),
            dirty: true,
        }
    }

    pub fn set_screen(&mut self, screen: Screen) {
        if self.screen != screen {
            self.screen = screen;
            self.dirty = true;
        }
    }

    pub fn set_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some(msg.into());
        self.dirty = true;
    }

    pub fn hit_test(&self, x: f32, y: f32) -> Option<HitAction> {
        for hb in self.hitboxes.iter().rev() {
            if hb.contains(x, y) {
                return Some(hb.action.clone());
            }
        }
        None
    }
}
