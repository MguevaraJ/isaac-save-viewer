//! Continuous Menu Canvas Camera & Spatial Map (Authentic Binding of Isaac 480x270 Grid).
//!
//! Every screen in The Binding of Isaac lives physically at a fixed `(x, y)` region on one
//! continuous parchment sketchbook table (`480x270` virtual pixels per cell). Navigating between
//! screens slides the camera cleanly across the table at constant 1:1 scale (pure pan, zero zoom).

use eframe::egui::{Pos2, Rect, Vec2};

pub const CELL_W: f32 = 480.0;
pub const CELL_H: f32 = 270.0;

/// Focal distance for 3D perspective depth projection (in virtual Isaac pixels).
const FOCAL_D: f32 = 460.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WorldScreen {
    Title,
    FileSelect,
    MainMenu,
    WhoAmI,
    CharacterUnlocks,
    Challenges,
    StuffIFound,
    Secrets,
    Bestiary,
    RoomScanner,
}

impl WorldScreen {
    pub const ALL: [WorldScreen; 10] = [
        WorldScreen::Title,
        WorldScreen::FileSelect,
        WorldScreen::MainMenu,
        WorldScreen::WhoAmI,
        WorldScreen::CharacterUnlocks,
        WorldScreen::Challenges,
        WorldScreen::StuffIFound,
        WorldScreen::Secrets,
        WorldScreen::Bestiary,
        WorldScreen::RoomScanner,
    ];

    /// Top-left world origin `(x, y)` of this screen's 480x270 cell on the continuous table.
    ///
    /// Spatial map:
    /// ```text
    ///    Col 0 (x=0)          Col 1 (x=480)       Col 2 (x=960)
    /// y=0    [ TITLE ]                            [ ROOM SCANNER ]
    /// y=270  [ FILE SELECT ]  [ CHAR UNLOCKS ]
    /// y=540  [ MAIN MENU ] -> [ WHO AM I ]     -> [ STUFF I FOUND ]
    /// y=810  [ CHALLENGES ]   [ BESTIARY ]     -> [ SECRETS ]
    /// ```
    pub const fn origin(self) -> Pos2 {
        match self {
            WorldScreen::Title => Pos2::new(0.0, 0.0),
            WorldScreen::RoomScanner => Pos2::new(CELL_W * 2.0, 0.0),
            WorldScreen::FileSelect => Pos2::new(0.0, CELL_H),
            WorldScreen::MainMenu => Pos2::new(0.0, CELL_H * 2.0),
            WorldScreen::WhoAmI => Pos2::new(CELL_W, CELL_H * 2.0),
            WorldScreen::CharacterUnlocks => Pos2::new(CELL_W, CELL_H),
            WorldScreen::Challenges => Pos2::new(0.0, CELL_H * 3.0),
            WorldScreen::StuffIFound => Pos2::new(CELL_W * 2.0, CELL_H * 2.0),
            WorldScreen::Secrets => Pos2::new(CELL_W * 2.0, CELL_H * 3.0),
            WorldScreen::Bestiary => Pos2::new(CELL_W, CELL_H * 3.0),
        }
    }

    /// World center point the camera targets when focused on this screen.
    pub fn center(self) -> Pos2 {
        let o = self.origin();
        Pos2::new(o.x + CELL_W * 0.5, o.y + CELL_H * 0.5)
    }

    /// Default parent screen when pressing ESC / Backspace.
    pub fn default_parent(self) -> Option<WorldScreen> {
        match self {
            WorldScreen::Title => None,
            WorldScreen::FileSelect => Some(WorldScreen::Title),
            WorldScreen::MainMenu => Some(WorldScreen::FileSelect),
            WorldScreen::CharacterUnlocks => Some(WorldScreen::WhoAmI),
            WorldScreen::WhoAmI
            | WorldScreen::Challenges
            | WorldScreen::StuffIFound
            | WorldScreen::Secrets
            | WorldScreen::Bestiary
            | WorldScreen::RoomScanner => Some(WorldScreen::MainMenu),
        }
    }
}

/// Damped-spring 3D camera gliding smoothly over the continuous sketchbook canvas.
#[derive(Debug, Clone)]
pub struct Camera3D {
    pub pos: Pos2,
    pub target: Pos2,
    pub vel: Vec2,
    /// Camera height multiplier (`1.0` at rest; lifts slightly up to ~`1.14` during fast pans
    /// for a physical 3D swooping zoom-out arc across the sketchbook table!).
    pub height: f32,
    pub height_vel: f32,
    /// Subtle 3D tilt offset (virtual px) induced by camera velocity & gentle mouse parallax.
    pub lean: Vec2,
}

impl Camera3D {
    pub fn at_screen(screen: WorldScreen) -> Self {
        let c = screen.center();
        Self {
            pos: c,
            target: c,
            vel: Vec2::ZERO,
            height: 1.0,
            height_vel: 0.0,
            lean: Vec2::ZERO,
        }
    }

    pub fn focus(&mut self, screen: WorldScreen) {
        self.target = screen.center();
    }

    #[allow(dead_code)]
    pub fn snap_to(&mut self, pos: Pos2, height: f32) {
        self.pos = pos;
        self.target = pos;
        self.vel = Vec2::ZERO;
        self.height = height;
        self.height_vel = 0.0;
        self.lean = Vec2::ZERO;
    }

    /// Advance damped spring pan physics at constant 1:1 scale (pure slide, zero zoom).
    pub fn step(&mut self, dt: f32) -> bool {
        let dt = dt.clamp(0.001, 0.033);
        let disp = self.target - self.pos;
        let dist = disp.length();

        // Crisp, critically-damped Binding of Isaac menu slide (zero zoom-out, zero lean!)
        let k = 120.0_f32;
        let c = 21.5_f32;
        let acc = disp * k - self.vel * c;
        self.vel += acc * dt;
        self.pos += self.vel * dt;

        self.height = 1.0;
        self.height_vel = 0.0;
        self.lean = Vec2::ZERO;

        let speed = self.vel.length();
        if dist < 0.18 && speed < 0.8 {
            self.pos = self.target;
            self.vel = Vec2::ZERO;
            false
        } else {
            true
        }
    }

    /// Compute viewport projection helper for the current frame.
    pub fn viewport(&self, screen_rect: Rect) -> CameraViewport {
        let base_scale = (screen_rect.width() / CELL_W)
            .min(screen_rect.height() / CELL_H)
            .max(0.25);
        CameraViewport {
            screen_rect,
            center: screen_rect.center(),
            cam_pos: self.pos,
            cam_height: self.height,
            lean: self.lean,
            base_scale,
        }
    }
}

/// Immutable per-frame 3D projection parameters.
#[derive(Debug, Clone, Copy)]
pub struct CameraViewport {
    pub screen_rect: Rect,
    pub center: Pos2,
    pub cam_pos: Pos2,
    pub cam_height: f32,
    pub lean: Vec2,
    pub base_scale: f32,
}

impl CameraViewport {
    /// Constant 1:1 orthographic scale (pure flat Binding of Isaac menu slide, zero zoom distortion!).
    #[inline]
    pub fn persp_scale(&self, _wz: f32) -> f32 {
        let _ = FOCAL_D;
        let _ = self.cam_height;
        1.0
    }

    /// Project a world point `(wx, wy)` to screen pixels at constant 1:1 scale.
    #[inline]
    pub fn project_point(&self, world: Pos2, _wz: f32) -> Pos2 {
        let _ = self.lean;
        let rx = world.x - self.cam_pos.x;
        let ry = world.y - self.cam_pos.y;
        Pos2::new(
            self.center.x + rx * self.base_scale,
            self.center.y + ry * self.base_scale,
        )
    }

    /// Project a 3D world rectangle at depth `wz` to a screen-space `Rect`.
    #[inline]
    pub fn project_rect(&self, world_rect: Rect, wz: f32) -> Rect {
        let min = self.project_point(world_rect.min, wz);
        let max = self.project_point(world_rect.max, wz);
        Rect::from_min_max(min, max)
    }

    /// Scale a virtual pixel length at depth `wz` into screen pixels.
    #[inline]
    pub fn scale_at(&self, wz: f32) -> f32 {
        self.persp_scale(wz) * self.base_scale
    }

    /// Unproject a screen-space mouse position back to world coordinates on the `wz = 0` plane.
    #[inline]
    pub fn unproject_plane(&self, screen_pos: Pos2) -> Pos2 {
        let p = self.persp_scale(0.0);
        let wx = self.cam_pos.x + (screen_pos.x - self.center.x) / (self.base_scale * p);
        let wy = self.cam_pos.y + (screen_pos.y - self.center.y) / (self.base_scale * p);
        Pos2::new(wx, wy)
    }

    /// Exact `480x270` active 16:9 stage rectangle in world space centered on the camera.
    pub fn stage_world_rect(&self) -> Rect {
        Rect::from_center_size(self.cam_pos, Vec2::new(CELL_W, CELL_H))
    }

    /// Exact `480x270` active 16:9 stage rectangle projected into screen pixels.
    pub fn stage_screen_rect(&self) -> Rect {
        self.project_rect(self.stage_world_rect(), 0.0)
            .intersect(self.screen_rect)
    }

    /// Compute the world-space rectangle currently visible inside the 16:9 sketchbook stage.
    /// Restricting to the `480x270` stage prevents neighboring cells from bleeding into the
    /// left/right margins on ultra-wide (19.5:9 / 20:9 mobile landscape or 21:9) screens.
    pub fn visible_world_bounds(&self) -> Rect {
        Rect::from_center_size(self.cam_pos, Vec2::new(CELL_W + 16.0, CELL_H + 16.0))
    }

    /// Returns `true` if a `480x270` screen cell intersects the visible camera stage.
    pub fn is_screen_visible(&self, screen: WorldScreen) -> bool {
        let o = screen.origin();
        let cell = Rect::from_min_size(o, Vec2::new(CELL_W, CELL_H));
        cell.intersects(self.visible_world_bounds())
    }
}
