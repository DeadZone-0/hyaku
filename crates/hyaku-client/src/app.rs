use crate::sound::Cue;
use crate::ui::prologue::Prologue;
use crate::ui::{BurstKind, ParticleField, ENDING_DURATION, RESPAWN_OVERLAY};
use crossterm::event::KeyCode;
use hyaku_protocol::{
    basic_attack_tiles, get_class_preset, tether_range, ClientPacket, Direction, FloorCarving, FloorMap, HallOfFame, PlayerState, Position,
    ProjectileState, ServerPacket, SlashTile, TickState, Tile, PLAYER_CLASSES,
};
use ratatui::style::Color;
use std::collections::HashMap;
use std::time::Instant;

pub const CLASS_PREVIEWS: &[&[&str]] = &[
    &[
        r"  |    __________/\ ",
        r"==|==<___________/  ",
        r"  |                 ",
    ],
    &[
        r"        _/\_        ",
        r"       { <> }       ",
        r"        \||/        ",
        r"         ||         ",
        r"         ||         ",
    ],
    &[
        r"        .-\         ",
        r"       /   \        ",
        r"      {----->-->    ",
        r"       \   /        ",
        r"        '-/         ",
    ],
    &[
        r"     .--------.     ",
        r"     |   ____  |*   ",
        r"     '---|  |--'    ",
        r"         |  |       ",
        r"         |__|       ",
    ],
];

pub const TITLE_COLOR_ACCENT: Color = Color::Yellow;
pub const TITLE_COLOR_MUTED: Color = Color::DarkGray;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    TitleScreen,
    Connecting,
    Connected,
    Disconnected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMode {
    Normal,
    Chatting,
    CarvingMessage,
}

#[derive(Debug, Clone)]
pub struct FloatingText {
    pub pos: Position,
    pub text: String,
    pub color: Color,
    pub ttl: u8,
}

#[derive(Debug, Clone)]
pub struct SpeechBubble {
    pub text: String,
    pub ttl: u16,
}

#[derive(Debug, Clone)]
pub struct ServerBannerData {
    pub title: String,
    pub message: String,
    pub ttl: u16,
}

pub struct AppState {
    pub screen: Screen,
    pub input_mode: InputMode,
    pub explore: bool,
    pub floor_input: Option<String>,
    pub username: String,
    pub server_url: String,
    pub class_idx: usize,
    pub my_player_id: Option<String>,
    pub sound_cue: Option<Cue>,
    pub milestone_cues: Vec<Cue>,
    pub current_floor: u32,
    pub highest_unlocked_floor: u32,
    pub hall_of_fame: HallOfFame,
    pub lore_open: bool,
    pub victory_open: bool,
    pub ending_started: Option<Instant>,
    pub prologue: Option<Prologue>,
    pub respawned_at: Option<Instant>,
    pub floor_entered_at: Option<Instant>,
    pub stratum_entered_from: Option<u32>,
    pub hud_glow_at: Option<Instant>,
    pub particles: ParticleField,
    pub lore_floor: u32,
    pub world_seed: u64,
    pub current_map: Option<FloorMap>,
    pub stair_road: Vec<Position>,
    pub fixture_touch: Option<(Position, Instant)>,
    pub fixtures: Vec<crate::ui::scenery::Fixture>,
    pub tick_state: Option<TickState>,
    pub chat_input: String,
    pub carving_input: String,
    pub chat_log: Vec<(String, String)>,
    pub speech_bubbles: HashMap<String, SpeechBubble>,
    pub announcement: Option<String>,
    pub combat_log: Vec<String>,
    pub floating_texts: Vec<FloatingText>,
    pub screen_flash: Option<(Color, u8)>,
    pub camera_offset: (i32, i32),
    pub outbound_queue: Vec<ClientPacket>,
    pub should_quit: bool,
    pub title_edit_name: bool,
    pub last_dir: Direction,
    pub server_banner: Option<ServerBannerData>,
    pub predicted_pos: Option<Position>,
    pub predicted_time: Option<std::time::Instant>,
}

impl AppState {
    pub fn new(username: String, server_url: String, class_idx: usize) -> Self {
        let valid_class = class_idx.min(PLAYER_CLASSES.len().saturating_sub(1));
        Self {
            screen: Screen::TitleScreen,
            input_mode: InputMode::Normal,
            explore: false,
            floor_input: None,
            username,
            server_url,
            class_idx: valid_class,
            my_player_id: None,
            sound_cue: None,
            milestone_cues: Vec::new(),
            current_floor: 1,
            highest_unlocked_floor: 1,
            hall_of_fame: HallOfFame::new(),
            lore_open: false,
            victory_open: false,
            ending_started: None,
            prologue: None,
            respawned_at: None,
            floor_entered_at: None,
            stratum_entered_from: None,
            hud_glow_at: None,
            particles: ParticleField::default(),
            lore_floor: 1,
            world_seed: 0,
            current_map: None,
            stair_road: Vec::new(),
            fixture_touch: None,
            fixtures: Vec::new(),
            tick_state: None,
            chat_input: String::new(),
            carving_input: String::new(),
            chat_log: Vec::new(),
            speech_bubbles: HashMap::new(),
            announcement: None,
            combat_log: Vec::new(),
            floating_texts: Vec::new(),
            screen_flash: None,
            camera_offset: (0, 0),
            outbound_queue: Vec::new(),
            should_quit: false,
            title_edit_name: false,
            last_dir: Direction::Down,
            server_banner: None,
            predicted_pos: None,
            predicted_time: None,
        }
    }

    pub fn pop_outbound_packet(&mut self) -> Option<ClientPacket> {
        if self.outbound_queue.is_empty() {
            None
        } else {
            Some(self.outbound_queue.remove(0))
        }
    }

    pub fn queue_packet(&mut self, packet: ClientPacket) {
        self.outbound_queue.push(packet);
    }

    pub fn tick_effects(&mut self) {
        if let Some(book) = &mut self.prologue {
            if book.take_landing() {
                self.sound_cue = self.sound_cue.max(Some(Cue::BookDrop));
            }
            if book.finished() {
                self.prologue = None;
            }
        }
        if self.ending_started.is_some_and(|start| start.elapsed() >= ENDING_DURATION) {
            self.ending_started = None;
        }
        self.particles.expire(Instant::now());
        if self.respawned_at.is_some_and(|at| at.elapsed() >= RESPAWN_OVERLAY) {
            self.respawned_at = None;
        }
        if let Some((color, ttl)) = self.screen_flash {
            if ttl > 1 {
                self.screen_flash = Some((color, ttl - 1));
            } else {
                self.screen_flash = None;
            }
        }

        self.floating_texts.retain_mut(|ft| {
            if ft.ttl > 1 {
                ft.ttl -= 1;
                true
            } else {
                false
            }
        });

        self.speech_bubbles.retain(|_, bubble| {
            if bubble.ttl > 1 {
                bubble.ttl -= 1;
                true
            } else {
                false
            }
        });

        if let Some(ref mut banner) = self.server_banner {
            if banner.ttl > 1 {
                banner.ttl -= 1;
            } else {
                self.server_banner = None;
            }
        }
    }

    pub fn spawn_floating_text(&mut self, pos: Position, text: String, color: Color) {
        self.floating_texts.push(FloatingText {
            pos,
            text,
            color,
            ttl: 20,
        });
    }

    pub fn my_player(&self) -> Option<&PlayerState> {
        let id = self.my_player_id.as_ref()?;
        let tick = self.tick_state.as_ref()?;
        tick.players.iter().find(|p| &p.id == id)
    }

    pub fn try_predict_move(&mut self, dir: Direction) {
        if let Some(id) = &self.my_player_id {
            if let Some(tick) = &mut self.tick_state {
                if let Some(player) = tick.players.iter_mut().find(|p| &p.id == id) {
                    if !player.is_alive() {
                        return;
                    }
                    let next_pos = player.pos.step(dir);
                    let can_walk = if let Some(map) = &self.current_map {
                        if next_pos.in_bounds(map.width, map.height) {
                            if let Some(&(_, override_tile)) =
                                tick.tiles_override.iter().find(|(p, _)| *p == next_pos)
                            {
                                override_tile.is_walkable()
                            } else if let Some(tile) = map.get_tile(next_pos) {
                                tile.is_walkable()
                            } else {
                                false
                            }
                        } else {
                            false
                        }
                    } else {
                        true
                    };

                    let boss_blocks = tick.enemies.iter().any(|e| {
                        e.boss_phase.is_some() && e.is_alive() && e.occupies(next_pos)
                    });
                    if can_walk && !boss_blocks {
                        player.pos = next_pos;
                        self.predicted_pos = Some(next_pos);
                        self.predicted_time = Some(std::time::Instant::now());
                    }
                }
            }
        }
    }

    pub fn ambience_level(&self) -> f32 {
        match self.screen {
            Screen::TitleScreen => 1.0,
            Screen::Connecting => 0.35,
            Screen::Connected if self.prologue.is_some() => 0.85,
            Screen::Connected if self.ending_started.is_some() => 0.40,
            Screen::Connected => match self.my_player() {
                None => 0.35,
                Some(player) if player.is_alive() && !self.raid_music_active() => 0.65,
                _ => 0.0,
            },
            Screen::Disconnected => 0.0,
        }
    }

    pub fn raid_music_active(&self) -> bool {
        self.screen == Screen::Connected
            && self.prologue.is_none()
            && !self.victory_open
            && self.my_player().is_some_and(PlayerState::is_alive)
            && self.tick_state.as_ref().is_some_and(|tick| {
                tick.floor == self.current_floor && raid_active(tick)
            })
    }

    pub fn attack_tiles(&self) -> Vec<SlashTile> {
        let (Some(player), Some(tick)) = (self.my_player(), &self.tick_state) else {
            return Vec::new();
        };
        if !player.is_alive() {
            return Vec::new();
        }
        basic_attack_tiles(player.class_idx, player.pos, self.last_dir, &tick.enemies, |pos| {
            tick.tiles_override.iter().find(|(p, _)| *p == pos).map(|(_, tile)| *tile)
                .or_else(|| self.current_map.as_ref()?.get_tile(pos))
        })
    }

    pub fn nearby_carving(&self) -> Option<&FloorCarving> {
        let me = self.my_player()?;
        let tick = self.tick_state.as_ref()?;
        tick.carvings
            .iter()
            .filter(|c| me.pos.manhattan_distance(c.pos) <= 2)
            .min_by_key(|c| me.pos.manhattan_distance(c.pos))
    }

    pub fn update_camera(&mut self, viewport_w: i32, viewport_h: i32) {
        if let Some(player) = self.my_player() {
            let px = player.pos.x;
            let py = player.pos.y;

            let (map_w, map_h) = self
                .current_map
                .as_ref()
                .map(|m| (m.width, m.height))
                .unwrap_or((80, 30));

            let raw_x = px - viewport_w / 2;
            let raw_y = py - viewport_h / 2;

            let clamped_x = raw_x.clamp(0, (map_w - viewport_w).max(0));
            let clamped_y = raw_y.clamp(0, (map_h - viewport_h).max(0));

            self.camera_offset = (clamped_x, clamped_y);
        }
    }

    pub fn world_to_screen(&self, pos: Position) -> (i32, i32) {
        (pos.x - self.camera_offset.0, pos.y - self.camera_offset.1)
    }

    pub fn handle_key(&mut self, key: KeyCode) {
        if self.screen == Screen::Connected {
            if let Some(book) = &mut self.prologue {
                if key == KeyCode::Esc {
                    self.prologue = None;
                } else if book.read_key(key) {
                    self.sound_cue = self.sound_cue.max(Some(Cue::PageTurn));
                }
                return;
            }
        }
        let screen = self.screen;
        let editing = self.title_edit_name;
        let lore_open = self.lore_open;
        let lore_floor = self.lore_floor;
        let class = self.class_idx;
        let name_len = self.username.len();
        match self.screen {
            Screen::TitleScreen => self.handle_title_key(key),
            Screen::Connecting => {
                if key == KeyCode::Esc {
                    self.screen = Screen::TitleScreen;
                }
            }
            Screen::Connected => self.handle_connected_key(key),
            Screen::Disconnected => {
                if key == KeyCode::Esc || key == KeyCode::Enter {
                    self.screen = Screen::TitleScreen;
                }
            }
        }

        let cue = if screen != self.screen || editing != self.title_edit_name || lore_open != self.lore_open {
            Some(Cue::MenuConfirm)
        } else if lore_floor != self.lore_floor
            || (screen == Screen::TitleScreen && (class != self.class_idx || name_len != self.username.len()))
        {
            Some(Cue::MenuMove)
        } else {
            None
        };
        self.sound_cue = self.sound_cue.max(cue);
    }

    fn handle_title_key(&mut self, key: KeyCode) {
        if self.title_edit_name {
            match key {
                KeyCode::Enter => {
                    self.title_edit_name = false;
                }
                KeyCode::Esc => {
                    self.title_edit_name = false;
                }
                KeyCode::Backspace => {
                    self.username.pop();
                }
                KeyCode::Char(c) => {
                    if self.username.len() < 16 && !c.is_control() {
                        self.username.push(c);
                    }
                }
                _ => {}
            }
            return;
        }

        match key {
            KeyCode::Char('q') | KeyCode::Esc => {
                self.should_quit = true;
            }
            KeyCode::Tab => {
                self.title_edit_name = true;
            }
            KeyCode::Left | KeyCode::Char('a') => {
                if self.class_idx == 0 {
                    self.class_idx = PLAYER_CLASSES.len().saturating_sub(1);
                } else {
                    self.class_idx -= 1;
                }
            }
            KeyCode::Right | KeyCode::Char('d') => {
                self.class_idx = (self.class_idx + 1) % PLAYER_CLASSES.len();
            }
            KeyCode::Enter => {
                if self.username.trim().is_empty() {
                    self.username = "Adventurer".to_string();
                }
                self.screen = Screen::Connecting;
            }
            _ => {}
        }
    }

    fn handle_connected_key(&mut self, key: KeyCode) {
        if self.ending_started.is_some() {
            if matches!(key, KeyCode::Enter | KeyCode::Esc) {
                self.ending_started = None;
            }
            return;
        }
        if self.victory_open {
            match key {
                KeyCode::Enter => self.victory_open = false,
                KeyCode::Esc | KeyCode::Char('q') => self.should_quit = true,
                _ => {}
            }
            return;
        }
        self.respawned_at = None;

        if self.explore && self.input_mode == InputMode::Normal && !self.lore_open
            && self.handle_explorer_key(key)
        {
            return;
        }

        if self.lore_open {
            self.lore_floor = match key {
                KeyCode::Up => self.lore_floor.saturating_sub(1).max(1),
                KeyCode::Down => (self.lore_floor + 1).min(self.highest_unlocked_floor),
                KeyCode::PageUp => self.lore_floor.saturating_sub(5).max(1),
                KeyCode::PageDown => (self.lore_floor + 5).min(self.highest_unlocked_floor),
                KeyCode::Esc | KeyCode::Tab => {
                    self.lore_open = false;
                    self.lore_floor
                }
                _ => self.lore_floor,
            };
            return;
        }
        if key == KeyCode::Tab && self.input_mode == InputMode::Normal {
            self.lore_open = true;
            self.lore_floor = self.highest_unlocked_floor;
            return;
        }

        if self.my_player().map_or(false, |p| !p.is_alive()) {
            self.input_mode = InputMode::Normal;
            match key {
                KeyCode::Char('r') | KeyCode::Char('R') => {
                    self.queue_packet(ClientPacket::Respawn);
                }
                KeyCode::Char('q') | KeyCode::Esc => {
                    self.should_quit = true;
                }
                _ => {}
            }
            return;
        }

        if self.input_mode == InputMode::CarvingMessage {
            match key {
                KeyCode::Enter => {
                    let text = self.carving_input.trim().to_string();
                    if !text.is_empty() {
                        self.queue_packet(ClientPacket::CarveFloor { message: text });
                        self.carving_input.clear();
                    }
                    self.input_mode = InputMode::Normal;
                }
                KeyCode::Esc => {
                    self.carving_input.clear();
                    self.input_mode = InputMode::Normal;
                }
                KeyCode::Backspace => {
                    self.carving_input.pop();
                }
                KeyCode::Char(c) => {
                    if self.carving_input.chars().count() < 80 && !c.is_control() {
                        self.carving_input.push(c);
                    }
                }
                _ => {}
            }
            return;
        }

        if self.input_mode == InputMode::Chatting {
            match key {
                KeyCode::Enter => {
                    let text = self.chat_input.trim().to_string();
                    if !text.is_empty() {
                        self.speech_bubbles.insert(
                            self.username.clone(),
                            SpeechBubble {
                                text: text.clone(),
                                ttl: 210, // ~3.5s at 60 FPS
                            },
                        );
                        self.queue_packet(ClientPacket::Chat { text });
                        self.chat_input.clear();
                    }
                    self.input_mode = InputMode::Normal;
                }
                KeyCode::Esc => {
                    self.chat_input.clear();
                    self.input_mode = InputMode::Normal;
                }
                KeyCode::Backspace => {
                    self.chat_input.pop();
                }
                KeyCode::Char(c) => {
                    if self.chat_input.len() < 80 {
                        self.chat_input.push(c);
                    }
                }
                _ => {}
            }
            return;
        }

        // InputMode::Normal
        match key {
            KeyCode::Esc => {
                self.should_quit = true;
            }
            KeyCode::Char('q') | KeyCode::Char('Q') => {
                let range = tether_range(self.current_floor);
                let (target_opt, is_already_tethered) = if let (Some(me), Some(tick)) = (self.my_player(), &self.tick_state) {
                    let cur_tether = me.tether_target.clone().filter(|target| {
                        tick.players.iter().any(|p| &p.id == target && p.is_alive())
                            || tick.decoys.iter().any(|d| *target == format!("decoy-{}", d.id))
                    });
                    if cur_tether.is_some() {
                        (cur_tether, true)
                    } else {
                        let closest_ally = tick.players
                            .iter()
                            .filter(|p| p.id != me.id && p.is_alive() && me.pos.manhattan_distance(p.pos) <= range)
                            .min_by_key(|p| me.pos.manhattan_distance(p.pos))
                            .map(|p| (p.id.clone(), p.username.clone()));

                        let closest = closest_ally.or_else(|| {
                            tick.decoys
                                .iter()
                                .filter(|d| me.pos.manhattan_distance(d.pos) <= range)
                                .max_by_key(|d| (d.owner_name == me.username, d.id))
                                .map(|d| (format!("decoy-{}", d.id), "Holo-Decoy §".to_string()))
                        });

                        (closest.map(|(id, _)| id), false)
                    }
                } else {
                    (None, false)
                };

                if is_already_tethered {
                    self.announcement = Some("Severing Aetheric Lightning Tether...".to_string());
                    self.queue_packet(ClientPacket::ToggleTether { target_id: None });
                } else if let Some(target_id) = target_opt {
                    let target_name = if target_id.starts_with("decoy-") {
                        "Holo-Decoy §".to_string()
                    } else {
                        self.tick_state.as_ref().and_then(|t| t.players.iter().find(|p| p.id == target_id).map(|p| p.username.clone())).unwrap_or_else(|| "Ally".to_string())
                    };
                    if let Some(me) = self.my_player() {
                        self.spawn_floating_text(
                            me.pos,
                            format!("* TETHER: @{} ↯ *", target_name),
                            Color::Rgb(120, 240, 255),
                        );
                    }
                    self.announcement = Some(format!("Tether linked to {target_name}."));
                    self.queue_packet(ClientPacket::ToggleTether { target_id: Some(target_id) });
                } else {
                    if let Some(me) = self.my_player() {
                        self.spawn_floating_text(
                            me.pos,
                            format!("[Q] NEEDS A TARGET WITHIN {range} TILES"),
                            Color::Rgb(255, 100, 100),
                        );
                    }
                    self.announcement = Some(format!("No ally or decoy within {range} tiles. [R] places a decoy."));
                }
            }
            KeyCode::Enter => {
                self.input_mode = InputMode::Chatting;
            }
            KeyCode::Char('g') | KeyCode::Char('G') => {
                self.queue_packet(ClientPacket::TemperGear);
            }
            KeyCode::Char('m') | KeyCode::Char('M') | KeyCode::Char('f') => {
                self.input_mode = InputMode::CarvingMessage;
            }
            KeyCode::Char('l') | KeyCode::Char('L') | KeyCode::Char('u') | KeyCode::Char('U') => {
                if let Some(pos) = self.nearby_carving().map(|carving| carving.pos) {
                    self.queue_packet(ClientPacket::UpvoteCarving { pos });
                } else {
                    self.announcement = Some("Stand within two steps of a carving to praise it.".into());
                }
            }
            KeyCode::Char('1') => {
                let callout = "Step on the Pressure Plate [o]!".to_string();
                self.speech_bubbles.insert(
                    self.username.clone(),
                    SpeechBubble {
                        text: callout.clone(),
                        ttl: 200,
                    },
                );
                self.queue_packet(ClientPacket::Chat { text: callout });
                if let Some(me) = self.my_player() {
                    self.spawn_floating_text(me.pos, "* PING: PLATE [o] *".to_string(), Color::Yellow);
                }
            }
            KeyCode::Char('2') => {
                let callout = "Gather at the Tower Shrine [百]!".to_string();
                self.speech_bubbles.insert(
                    self.username.clone(),
                    SpeechBubble {
                        text: callout.clone(),
                        ttl: 200,
                    },
                );
                self.queue_packet(ClientPacket::Chat { text: callout });
                if let Some(me) = self.my_player() {
                    self.spawn_floating_text(me.pos, "* PING: SHRINE [百] *".to_string(), Color::Cyan);
                }
            }
            KeyCode::Char('3') => {
                let callout = "Rest by the campfire [♨] to heal!".to_string();
                self.speech_bubbles.insert(
                    self.username.clone(),
                    SpeechBubble {
                        text: callout.clone(),
                        ttl: 200,
                    },
                );
                self.queue_packet(ClientPacket::Chat { text: callout });
                if let Some(me) = self.my_player() {
                    self.spawn_floating_text(
                        me.pos,
                        "* PING: CAMPFIRE [*] *".to_string(),
                        Color::Rgb(255, 160, 40),
                    );
                }
            }
            KeyCode::Char('4') => {
                let callout = "Praise the Hundred Shards! [百] Let's ascend!".to_string();
                self.speech_bubbles.insert(
                    self.username.clone(),
                    SpeechBubble {
                        text: callout.clone(),
                        ttl: 200,
                    },
                );
                self.queue_packet(ClientPacket::Chat { text: callout });
                if let Some(me) = self.my_player() {
                    self.spawn_floating_text(
                        me.pos,
                        "* PRAISE [百] *".to_string(),
                        Color::LightMagenta,
                    );
                }
            }
            KeyCode::Up | KeyCode::Char('w') | KeyCode::Char('k') => {
                self.last_dir = Direction::Up;
                self.try_predict_move(Direction::Up);
                self.queue_packet(ClientPacket::Move(Direction::Up));
            }
            KeyCode::Down | KeyCode::Char('s') | KeyCode::Char('j') => {
                self.last_dir = Direction::Down;
                self.try_predict_move(Direction::Down);
                self.queue_packet(ClientPacket::Move(Direction::Down));
            }
            KeyCode::Left | KeyCode::Char('a') | KeyCode::Char('h') => {
                self.last_dir = Direction::Left;
                self.try_predict_move(Direction::Left);
                self.queue_packet(ClientPacket::Move(Direction::Left));
            }
            KeyCode::Right | KeyCode::Char('d') => {
                self.last_dir = Direction::Right;
                self.try_predict_move(Direction::Right);
                self.queue_packet(ClientPacket::Move(Direction::Right));
            }
            KeyCode::Char(' ') => {
                let tiles = self.attack_tiles();
                let color = self.current_class_preset().color_rgb;
                if let Some(tick) = &mut self.tick_state {
                    tick.projectiles.extend(tiles.into_iter().map(|tile| {
                        ProjectileState::new(tile.pos, tile.glyph, color)
                    }));
                }
                self.sound_cue = self.sound_cue.max(Some(Cue::Swing));
                self.queue_packet(ClientPacket::Attack(self.last_dir));
            }
            KeyCode::Char('r') | KeyCode::Char('R') | KeyCode::Char('x') => {
                let player_mana = self.my_player().map(|p| (p.pos, p.mana));
                if let Some((pos, mana)) = player_mana {
                    if mana >= 20 {
                        self.spawn_floating_text(
                            pos,
                            "* HOLO-DECOY § *".to_string(),
                            Color::Rgb(100, 230, 255),
                        );
                        self.announcement = Some("Projecting Holo-Decoy (-20 MP)...".to_string());
                    }
                }
                self.queue_packet(ClientPacket::DeployDecoy);
            }
            KeyCode::Char('t') | KeyCode::Char('T') => {
                let (target_opt, is_already_tethered) = if let (Some(me), Some(tick)) = (self.my_player(), &self.tick_state) {
                    let cur_tether = me.tether_target.clone();
                    if cur_tether.is_some() {
                        (cur_tether, true)
                    } else {
                        // Find closest alive teammate within range 14
                        let closest = tick.players
                            .iter()
                            .filter(|p| p.id != me.id && p.is_alive())
                            .min_by_key(|p| me.pos.manhattan_distance(p.pos))
                            .map(|p| (p.id.clone(), p.username.clone(), p.pos));
                        (closest.map(|(id, _, _)| id), false)
                    }
                } else {
                    (None, false)
                };

                if is_already_tethered {
                    self.announcement = Some("Severing Aetheric Lightning Tether...".to_string());
                    self.queue_packet(ClientPacket::ToggleTether { target_id: None });
                } else if let Some(target_id) = target_opt {
                    let ally_name = self.tick_state.as_ref().and_then(|t| t.players.iter().find(|p| p.id == target_id).map(|p| p.username.clone())).unwrap_or_else(|| "Ally".to_string());
                    if let Some(me) = self.my_player() {
                        self.spawn_floating_text(
                            me.pos,
                            format!("* TETHER LINKED: @{} ⚡ *", ally_name),
                            Color::Rgb(120, 240, 255),
                        );
                    }
                    self.announcement = Some(format!("Forging Aetheric Lightning Tether with @{}! Arc active!", ally_name));
                    self.queue_packet(ClientPacket::ToggleTether { target_id: Some(target_id) });
                } else {
                    self.announcement = Some("No alive climbers nearby to tether (stand within 14 steps of a teammate)".to_string());
                }
            }
            KeyCode::Char('e') | KeyCode::Char('E') => {
                // 1. Check if a fallen teammate is nearby to revive!
                let fallen_ally = if let (Some(me), Some(tick)) = (self.my_player(), &self.tick_state) {
                    tick.players
                        .iter()
                        .find(|p| p.id != me.id && !p.is_alive() && me.pos.manhattan_distance(p.pos) <= 2)
                        .map(|p| (p.id.clone(), p.username.clone(), p.pos))
                } else {
                    None
                };

                if let Some((ally_id, ally_name, ally_pos)) = fallen_ally {
                    self.spawn_floating_text(
                        ally_pos,
                        format!("* RESURRECTING @{}! *", ally_name),
                        Color::Green,
                    );
                    self.announcement = Some(format!("Channeling spirit energy to revive @{}...", ally_name));
                    self.queue_packet(ClientPacket::ReviveAlly { target_id: ally_id });
                    return;
                }

                let player_info = self.my_player().map(|p| (p.pos, p.shards));
                let is_near_shrine = if let (Some((pos, _)), Some(map)) = (player_info, &self.current_map) {
                    map.shrine_pos.map_or(false, |sp| pos.chebyshev_distance(sp) <= 3)
                        || self.tick_state.as_ref().map_or(false, |tick| {
                            tick.tiles_override.iter().any(|(p, t)| *p == pos && matches!(t, hyaku_protocol::Tile::Shrine))
                        })
                        || map.get_tile(pos) == Some(hyaku_protocol::Tile::Shrine)
                } else {
                    false
                };

                let raid_floor = self.current_floor % 10 == 0;
                if is_near_shrine && raid_floor {
                    self.announcement = Some("Rest here and recover. This shrine requires no offering.".to_string());
                    return;
                }
                if is_near_shrine {
                    if let Some((pos, shards)) = player_info {
                        if shards > 0 {
                            self.spawn_floating_text(
                                pos,
                                format!("+{} SHARDS OFFERED [百]", shards),
                                Color::Cyan,
                            );
                            self.announcement = Some(format!(
                                "Laying {} shards before the shrine [百]...",
                                shards
                            ));
                            self.queue_packet(ClientPacket::DepositShards { amount: shards });
                        } else {
                            self.announcement = Some(
                                "You have no shards to lay before the shrine. Seek them among the guardians."
                                    .to_string(),
                            );
                        }
                    }
                    return;
                }

                let is_near_stairs = if let (Some((pos, _)), Some(map)) = (player_info, &self.current_map) {
                    pos.chebyshev_distance(map.stairs_pos) <= 2
                        || map.get_tile(pos) == Some(hyaku_protocol::Tile::StairsUp)
                } else {
                    false
                };

                if is_near_stairs {
                    let is_gate_locked = self.current_map.as_ref().map_or(false, |map| {
                        if map.gates.is_empty() {
                            return false;
                        }
                        map.gates.iter().any(|&(_id, gpos)| {
                            if let Some(tick) = &self.tick_state {
                                if let Some(&(_, hyaku_protocol::Tile::Gate { open, .. })) =
                                    tick.tiles_override.iter().find(|(p, _)| *p == gpos)
                                {
                                    return !open;
                                }
                            }
                            true
                        })
                    });

                    let is_shrine_locked = self
                        .tick_state
                        .as_ref()
                        .map_or(false, |tick| !tick.stairs_unlocked);

                    if is_gate_locked {
                        if let Some((pos, _)) = player_info {
                            self.spawn_floating_text(
                                pos,
                                "* GATE SEALED! *".to_string(),
                                ratatui::style::Color::Red,
                            );
                        }
                        self.announcement = Some(if raid_floor {
                            "Set weight upon both plates to open the stair gate.".to_string()
                        } else {
                            "The gate is sealed. Stand upon its plate or slay its guardian.".to_string()
                        });
                    } else if is_shrine_locked {
                        if let Some((pos, _)) = player_info {
                            self.spawn_floating_text(
                                pos,
                                "STAIRS SEALED".to_string(),
                                ratatui::style::Color::LightRed,
                            );
                        }
                        let (cur, goal) = self
                            .tick_state
                            .as_ref()
                            .map(|t| (t.shrine_shards, t.shrine_goal))
                            .unwrap_or((0, 0));
                        self.announcement = Some(if raid_floor {
                            "The keeper yet lives. Slay it to unseal the stairs.".to_string()
                        } else {
                            format!("The gate is open. Lay shards before the shrine [百] to wake the stair ({cur}/{goal}).")
                        });
                    } else {
                        self.queue_packet(ClientPacket::AscendStairs);
                    }
                } else if let Some(fixture) = crate::ui::scenery::nearby(self) {
                    self.fixture_touch = Some((fixture.anchor, Instant::now()));
                } else {
                    self.announcement = Some(
                        "Stand near the Shrine [百] to deposit shards, or stand on the Stairs [▲] to ascend!"
                            .to_string(),
                    );
                }
            }
            KeyCode::Char('b') | KeyCode::Char('B') => {
                let player_info = self.my_player().map(|p| (p.pos, p.shards));
                let target_pos = player_info.map(|(pos, _)| pos.step(self.last_dir));
                let is_chasm = if let (Some(tpos), Some(map)) = (target_pos, &self.current_map) {
                    if let Some(tick) = &self.tick_state {
                        if let Some(&(_, tile)) = tick.tiles_override.iter().find(|(p, _)| *p == tpos) {
                            tile.is_chasm()
                        } else {
                            map.get_tile(tpos).map_or(false, |t| t.is_chasm())
                        }
                    } else {
                        map.get_tile(tpos).map_or(false, |t| t.is_chasm())
                    }
                } else {
                    false
                };

                if is_chasm {
                    if let (Some((_pos, shards)), Some(tpos)) = (player_info, target_pos) {
                        if shards >= 5 {
                            self.spawn_floating_text(
                                tpos,
                                "* BRIDGE (═) *".to_string(),
                                Color::Yellow,
                            );
                        }
                    }
                }
                self.queue_packet(ClientPacket::BuildBridge(self.last_dir));
            }
            KeyCode::Char('c') | KeyCode::Char('C') => {
                self.queue_packet(ClientPacket::LightCampfire);
            }
            KeyCode::Char('z') | KeyCode::Char('Z') => {
                if let Some(player) = self.my_player() {
                    if player.shards > 0 {
                        self.queue_packet(ClientPacket::DepositShards { amount: player.shards });
                    }
                }
            }
            _ => {}
        }
    }

    fn handle_explorer_key(&mut self, key: KeyCode) -> bool {
        if let Some(input) = &mut self.floor_input {
            match key {
                KeyCode::Esc | KeyCode::F(6) => self.floor_input = None,
                KeyCode::Char(digit) if digit.is_ascii_digit() && input.len() < 3 => input.push(digit),
                KeyCode::Backspace => { input.pop(); }
                KeyCode::Enter => {
                    if let Ok(floor @ 1..=100) = input.parse() {
                        self.floor_input = None;
                        self.queue_packet(ClientPacket::ExploreFloor { floor });
                    }
                }
                _ => {}
            }
            return true;
        }
        let floor = match key {
            KeyCode::F(6) => {
                self.floor_input = Some(String::new());
                return true;
            }
            KeyCode::PageUp => (self.current_floor + 1).min(100),
            KeyCode::PageDown => self.current_floor.saturating_sub(1).max(1),
            _ => return false,
        };
        if floor != self.current_floor {
            self.queue_packet(ClientPacket::ExploreFloor { floor });
        }
        true
    }

    fn load_floor_map(&mut self, seed: u64, floor: u32) {
        let map = FloorMap::generate(seed, floor);
        self.stratum_entered_from = self.current_map.as_ref().map(|map| map.floor)
            .filter(|&previous| previous.saturating_sub(1) / 10 != floor.saturating_sub(1) / 10);
        self.stair_road = if floor == 1 || (floor < 100 && floor % 10 == 0) {
            crate::ui::terrain::stair_road(&map)
        } else {
            Vec::new()
        };
        self.fixtures = crate::ui::scenery::build(&map, &self.stair_road);
        self.current_map = Some(map);
        self.fixture_touch = None;
    }

    pub fn handle_server_packet(&mut self, packet: ServerPacket) {
        match packet {
            ServerPacket::Welcome {
                player_id,
                floor,
                map_seed,
                skip_prologue,
            } => {
                self.my_player_id = Some(player_id);
                self.floor_entered_at = Some(Instant::now());
                self.hud_glow_at = None;
                self.current_floor = floor;
                self.world_seed = map_seed;
                self.load_floor_map(map_seed, floor);
                self.stratum_entered_from = None;
                self.tick_state = None;
                self.predicted_pos = None;
                self.predicted_time = None;
                self.screen = Screen::Connected;
                self.lore_open = false;
                self.victory_open = false;
                self.ending_started = None;
                self.prologue = (floor == 1 && !skip_prologue).then(Prologue::new);
                if self.prologue.is_some() {
                    self.sound_cue = self.sound_cue.max(Some(Cue::PageTurn));
                }
                self.respawned_at = None;
                self.particles.clear();
                self.announcement = Some(format!("Entered Floor {} of the Tower", floor));
            }
            ServerPacket::HallOfFame { highest_unlocked_floor, hall_of_fame } => {
                self.highest_unlocked_floor = highest_unlocked_floor.clamp(1, 100);
                self.lore_floor = self.lore_floor.clamp(1, self.highest_unlocked_floor);
                self.hall_of_fame = hall_of_fame;
            }
            ServerPacket::Tick(mut state) => {
                if self.current_floor != state.floor {
                    self.floor_entered_at = Some(Instant::now());
                    self.hud_glow_at = None;
                    self.particles.clear();
                    self.respawned_at = None;
                    self.current_floor = state.floor;
                    self.load_floor_map(self.world_seed, state.floor);
                    self.predicted_pos = None;
                    self.predicted_time = None;
                }

                // Reconcile client-predicted movement with incoming server tick
                if let (Some(my_id), Some(predicted)) = (&self.my_player_id, self.predicted_pos) {
                    if let Some(player) = state.players.iter_mut().find(|p| &p.id == my_id) {
                        if player.pos == predicted {
                            self.predicted_pos = None;
                            self.predicted_time = None;
                        } else if let Some(time) = self.predicted_time {
                            // Within 350ms RTT window: prevent in-flight old server ticks from causing jitter
                            if time.elapsed() < std::time::Duration::from_millis(350) {
                                player.pos = predicted;
                            } else {
                                self.predicted_pos = None;
                                self.predicted_time = None;
                            }
                        }
                    }
                }

                if raid_active(&state)
                    && !self.tick_state.as_ref().is_some_and(|old| old.floor == state.floor && raid_active(old))
                {
                    self.milestone_cues.push(Cue::Raid);
                }
                let mut cue = None;
                let listener = state.players.iter()
                    .find(|p| Some(p.id.as_str()) == self.my_player_id.as_deref() && p.is_alive())
                    .map(|p| p.pos);

                // 2. Track HP deltas between ticks for per-player damage feedback
                let mut floaters: Vec<(Position, String, Color)> = Vec::new();
                let mut local_took_damage = false;

                if let Some(old_tick) = &self.tick_state {
                    // Check players taking damage or healing
                    for new_player in &state.players {
                        if let Some(old_player) = old_tick.players.iter().find(|p| p.id == new_player.id) {
                            if old_tick.floor == state.floor && new_player.shards > old_player.shards {
                                self.particles.emit(new_player.pos, BurstKind::Shards);
                            }
                            if new_player.hp < old_player.hp {
                                let dmg = old_player.hp - new_player.hp;
                                floaters.push((
                                    new_player.pos,
                                    format!("-{} HP", dmg),
                                    Color::Rgb(255, 60, 60),
                                ));
                                // ONLY flash the screen red if the LOCAL player was damaged!
                                if self.my_player_id.as_deref() == Some(&new_player.id) {
                                    local_took_damage = true;
                                    let hit = if new_player.is_alive() { Cue::Hurt } else { Cue::Fallen };
                                    cue = cue.max(Some(hit));
                                }
                            } else if new_player.hp - old_player.hp > 1 && old_player.hp > 0 {
                                let heal = new_player.hp - old_player.hp;
                                floaters.push((
                                    new_player.pos,
                                    format!("+{} HP", heal),
                                    Color::Green,
                                ));
                            }
                        }
                    }

                    if old_tick.floor == state.floor {
                        if state.tiles_override.iter().any(|entry| {
                            entry.1 == Tile::Campfire && !old_tick.tiles_override.contains(entry)
                        }) {
                            self.hud_glow_at = Some(Instant::now());
                        }
                        if state.shrine_goal > 0
                            && old_tick.shrine_shards < state.shrine_goal
                            && state.shrine_shards >= state.shrine_goal
                            && state.stairs_unlocked
                            && !old_tick.stairs_unlocked
                        {
                            self.hud_glow_at = Some(Instant::now());
                            self.milestone_cues.push(Cue::Shrine);
                            if let Some(pos) = self.current_map.as_ref().and_then(|map| map.shrine_pos) {
                                self.particles.emit(pos, BurstKind::Shrine);
                            }
                        }

                        for old_enemy in &old_tick.enemies {
                            let current = state.enemies.iter().find(|enemy| enemy.id == old_enemy.id);
                            let hp = current.map_or(0, |enemy| enemy.hp);
                            if hp < old_enemy.hp {
                                let dmg = old_enemy.hp - hp;
                                let pos = current.map_or(old_enemy.pos, |enemy| enemy.pos);
                                if hp == 0 {
                                    self.particles.emit(pos, BurstKind::Enemy);
                                }
                                if listener.is_some_and(|listener| listener.chebyshev_distance(pos) <= 5) {
                                    cue = cue.max(Some(Cue::Impact));
                                }
                                floaters.push((
                                    pos,
                                    format!("-{} DMG", dmg),
                                    Color::Rgb(255, 220, 60),
                                ));
                            }
                        }
                    }
                }

                for (pos, text, color) in floaters {
                    self.spawn_floating_text(pos, text, color);
                }
                if local_took_damage {
                    self.screen_flash = Some((Color::Red, 4));
                }

                self.sound_cue = self.sound_cue.max(cue);
                self.tick_state = Some(state);
            }
            ServerPacket::Victory => {
                if self.victory_open {
                    return;
                }
                self.victory_open = true;
                self.ending_started = Some(Instant::now());
                self.lore_open = false;
                self.milestone_cues.push(Cue::Ascend);
            }
            ServerPacket::Respawned => {
                self.respawned_at = Some(Instant::now());
                self.predicted_time = None;
                self.predicted_pos = None;
                self.lore_open = false;
                self.input_mode = InputMode::Normal;
            }
            ServerPacket::FloorTransition {
                floor,
                map_seed,
                message,
            } => {
                if floor > self.current_floor {
                    self.milestone_cues.push(Cue::Ascend);
                }
                if floor != self.current_floor {
                    self.floor_entered_at = Some(Instant::now());
                    self.hud_glow_at = None;
                }
                self.particles.clear();
                self.respawned_at = None;
                self.current_floor = floor;
                self.world_seed = map_seed;
                self.load_floor_map(map_seed, floor);
                if self.explore {
                    self.tick_state = None;
                    self.predicted_pos = None;
                    self.predicted_time = None;
                }
                self.announcement = Some(message);
            }
            ServerPacket::ChatMessage {
                sender,
                text,
                ..
            } => {
                self.speech_bubbles.insert(
                    sender.clone(),
                    SpeechBubble {
                        text: text.clone(),
                        ttl: 210, // ~3.5s at 60 FPS
                    },
                );
                self.chat_log.push((sender, text));
                if self.chat_log.len() > 50 {
                    self.chat_log.remove(0);
                }
            }
            ServerPacket::Announcement { text } => {
                self.announcement = Some(text.clone());
                self.combat_log.push(text.clone());
                if self.combat_log.len() > 10 {
                    self.combat_log.remove(0);
                }

                // Personal combo feedback: only trigger screen flash if local player performed the combo
                let is_my_action = text.contains(&format!(":: {}", self.username))
                    || text.contains(&format!("@{}", self.username));

                if is_my_action {
                    if text.contains("ABYSS EXECUTION") {
                        self.screen_flash = Some((Color::Magenta, 5));
                    } else if text.contains("WALL SLAM") {
                        self.screen_flash = Some((Color::Yellow, 4));
                    } else if text.contains("CRIT") {
                        self.screen_flash = Some((Color::Rgb(255, 230, 40), 3));
                    }
                }
            }
            ServerPacket::ServerBanner { title, message } => {
                self.server_banner = Some(ServerBannerData {
                    title: title.clone(),
                    message: message.clone(),
                    ttl: 240,
                });
                self.screen_flash = Some((Color::Cyan, 6));
                self.announcement = Some(format!("★ {} ★ {}", title, message));
                self.combat_log.push(format!("★ {} ★ {}", title, message));
            }
            ServerPacket::Error { message } => {
                self.announcement = Some(format!("Error: {}", message));
                if self.screen == Screen::Connecting {
                    self.screen = Screen::Disconnected;
                }
            }
            ServerPacket::Pong { .. } => {}
        }
    }

    pub fn current_class_preset(&self) -> &'static hyaku_protocol::PlayerClassPreset {
        get_class_preset(self.class_idx)
    }
}

fn raid_active(tick: &TickState) -> bool {
    tick.enemies.iter().any(|enemy| enemy.is_alive() && enemy.boss_phase.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn victory_plays_the_ending_before_the_summit_panel() {
        let mut app = AppState::new("Alice".into(), "ws://localhost".into(), 0);
        app.screen = Screen::Connected;
        app.handle_server_packet(ServerPacket::Victory);
        assert!(app.ending_started.is_some());
        app.handle_key(KeyCode::Right);
        assert_eq!(app.pop_outbound_packet(), None);

        app.handle_key(KeyCode::Esc);
        assert!(app.ending_started.is_none());
        assert!(app.victory_open);
        assert!(!app.should_quit);
        app.handle_key(KeyCode::Enter);
        assert!(!app.victory_open);

        app.handle_server_packet(ServerPacket::Victory);
        app.ending_started = Some(Instant::now() - ENDING_DURATION);
        app.tick_effects();
        assert!(app.ending_started.is_none());
        assert!(app.victory_open);
    }

    #[test]
    fn prologue_gates_input_until_skipped() {
        let mut app = AppState::new("Alice".into(), "ws://localhost".into(), 0);
        let welcome = |floor, skip_prologue| ServerPacket::Welcome {
            player_id: "p1".into(),
            floor,
            map_seed: 42,
            skip_prologue,
        };
        app.handle_server_packet(welcome(1, false));
        assert!(app.prologue.is_some());
        app.handle_key(KeyCode::Down);
        assert_eq!(app.pop_outbound_packet(), None);
        app.handle_key(KeyCode::Esc);
        assert!(!app.should_quit);
        assert!(app.prologue.is_none());
        app.handle_key(KeyCode::Right);
        assert_eq!(app.pop_outbound_packet(), Some(ClientPacket::Move(Direction::Right)));

        app.handle_server_packet(welcome(1, true));
        assert!(app.prologue.is_none());
        app.handle_server_packet(welcome(10, false));
        assert!(app.prologue.is_none());
    }

    #[test]
    fn test_app_title_navigation() {
        let mut app = AppState::new(
            "ZeHero".to_string(),
            "ws://127.0.0.1:3000/ws".to_string(),
            0,
        );
        assert_eq!(app.screen, Screen::TitleScreen);
        assert_eq!(app.class_idx, 0);
        assert_eq!(app.ambience_level(), 1.0);

        // Move to next class
        app.handle_key(KeyCode::Right);
        assert_eq!(app.class_idx, 1);
        assert_eq!(app.sound_cue.take(), Some(Cue::MenuMove));

        // Cycle through all
        app.handle_key(KeyCode::Left);
        assert_eq!(app.class_idx, 0);

        // Edit name
        app.handle_key(KeyCode::Tab);
        assert!(app.title_edit_name);
        assert_eq!(app.sound_cue.take(), Some(Cue::MenuConfirm));
        app.handle_key(KeyCode::Backspace);
        assert_eq!(app.username, "ZeHer");
        assert_eq!(app.sound_cue.take(), Some(Cue::MenuMove));
        app.handle_key(KeyCode::Char('o'));
        assert_eq!(app.username, "ZeHero");
        app.handle_key(KeyCode::Enter);
        assert!(!app.title_edit_name);

        // Connect
        app.handle_key(KeyCode::Enter);
        assert_eq!(app.screen, Screen::Connecting);
        assert_eq!(app.sound_cue.take(), Some(Cue::MenuConfirm));
        assert!(app.ambience_level() < 1.0);
    }

    #[test]
    fn test_camera_math_and_screen_projection() {
        let mut app = AppState::new(
            "ZeHero".to_string(),
            "ws://127.0.0.1:3000/ws".to_string(),
            0,
        );
        app.current_map = Some(FloorMap::new_empty(1, 80, 30));
        app.my_player_id = Some("p-1".to_string());
        app.tick_state = Some(TickState {
            tick: 1,
            floor: 1,
            players: vec![PlayerState::new(
                "p-1".to_string(),
                "ZeHero".to_string(),
                0,
                Position::new(40, 15),
                1,
            )],
            enemies: Vec::new(),
            projectiles: Vec::new(),
            tiles_override: Vec::new(),
            carvings: Vec::new(),
            tower_shards_bank: 0,
            decoys: Vec::new(),
            shrine_shards: 0,
            shrine_goal: 0,
            stairs_unlocked: true,
        });

        // Center on (40, 15) with viewport 40x20
        app.update_camera(40, 20);
        assert_eq!(app.camera_offset, (20, 5));

        let screen_pos = app.world_to_screen(Position::new(40, 15));
        assert_eq!(screen_pos, (20, 10)); // Exactly in the middle of 40x20
    }

    #[test]
    fn test_speech_bubble_ttl_expiration() {
        let mut app = AppState::new(
            "ZeHero".to_string(),
            "ws://127.0.0.1:3000/ws".to_string(),
            0,
        );

        app.handle_server_packet(ServerPacket::ChatMessage {
            sender: "ZeHero".to_string(),
            text: "sup".to_string(),
            timestamp: 100,
        });

        assert!(app.speech_bubbles.contains_key("ZeHero"));
        assert_eq!(app.speech_bubbles.get("ZeHero").unwrap().text, "sup");

        // Tick effects forward until TTL expires
        for _ in 0..220 {
            app.tick_effects();
        }

        // Bubble should be completely expired and removed
        assert!(!app.speech_bubbles.contains_key("ZeHero"));
    }

    #[test]
    fn test_nearby_carving_detection_and_appraisal() {
        let mut app = AppState::new(
            "ZeHero".to_string(),
            "ws://127.0.0.1:3000/ws".to_string(),
            0,
        );
        app.screen = Screen::Connected;
        app.my_player_id = Some("p-1".to_string());
        app.tick_state = Some(TickState {
            tick: 1,
            floor: 1,
            players: vec![PlayerState::new(
                "p-1".to_string(),
                "ZeHero".to_string(),
                0,
                Position::new(10, 10),
                1,
            )],
            enemies: Vec::new(),
            projectiles: Vec::new(),
            tiles_override: Vec::new(),
            carvings: vec![FloorCarving::new(
                Position::new(11, 10),
                "Aria".to_string(),
                "Watch out for traps!".to_string(),
            )],
            tower_shards_bank: 0,
            decoys: Vec::new(),
            shrine_shards: 0,
            shrine_goal: 0,
            stairs_unlocked: true,
        });

        // Standing 1 step away -> carving is detected
        let carving = app.nearby_carving();
        assert!(carving.is_some());
        assert_eq!(carving.unwrap().author, "Aria");

        // Press 'U' to upvote
        app.handle_key(KeyCode::Char('l'));
        assert_eq!(app.outbound_queue.len(), 1);
        match &app.outbound_queue[0] {
            ClientPacket::UpvoteCarving { pos } => {
                assert_eq!(*pos, Position::new(11, 10));
            }
            other => panic!("expected UpvoteCarving, got {:?}", other),
        }
    }

    #[test]
    fn test_client_keybinds_stage_6_coop_mechanics() {
        let mut app = AppState::new(
            "ZeHero".to_string(),
            "ws://127.0.0.1:3000/ws".to_string(),
            0,
        );
        app.screen = Screen::Connected;
        app.my_player_id = Some("p-1".to_string());

        let mut p = PlayerState::new("p-1".to_string(), "ZeHero".to_string(), 0, Position::new(20, 20), 1);
        p.shards = 15;
        p.mana = 40;

        let mut map = FloorMap::new_empty(1, 80, 30);
        map.shrine_pos = Some(Position::new(21, 20)); // Shrine adjacent to player
        map.set_tile(Position::new(21, 20), hyaku_protocol::Tile::Shrine);
        app.current_map = Some(map);

        app.tick_state = Some(TickState {
            tick: 1,
            floor: 1,
            players: vec![p],
            enemies: Vec::new(),
            projectiles: Vec::new(),
            tiles_override: Vec::new(),
            carvings: Vec::new(),
            tower_shards_bank: 0,
            decoys: Vec::new(),
            shrine_shards: 0,
            shrine_goal: 10,
            stairs_unlocked: false,
        });

        // 1. Test [R] key: Deploys Holo-Decoy (20 MP)
        app.handle_key(KeyCode::Char('r'));
        assert_eq!(app.pop_outbound_packet(), Some(ClientPacket::DeployDecoy));

        // 2. Test [B] key: Builds bridge in facing direction
        app.last_dir = Direction::Right;
        app.handle_key(KeyCode::Char('b'));
        assert_eq!(app.pop_outbound_packet(), Some(ClientPacket::BuildBridge(Direction::Right)));

        // 3. Test [E] key near Shrine: Deposits all held shards into Shrine [百]
        app.handle_key(KeyCode::Char('e'));
        assert_eq!(app.pop_outbound_packet(), Some(ClientPacket::DepositShards { amount: 15 }));

        // 4. Test ServerBanner reception and TTL expiration
        app.handle_server_packet(ServerPacket::ServerBanner {
            title: "TOWER FLOOR 1 SHRINE UNLOCKED!".to_string(),
            message: "The stairs are unsealed!".to_string(),
        });
        assert!(app.server_banner.is_some());
        assert_eq!(app.server_banner.as_ref().unwrap().ttl, 240);

        // Tick effects forward
        for _ in 0..245 {
            app.tick_effects();
        }
        assert!(app.server_banner.is_none(), "ServerBanner must expire after its TTL");

        // 5. Test [Q] key (Stage 7 Co-op Lightning Tether within 8 tiles)
        let mut ally = PlayerState::new("p-2".to_string(), "Ally".to_string(), 1, Position::new(22, 20), 1);
        if let Some(ref mut ts) = app.tick_state {
            ts.players.push(ally.clone());
        }
        app.handle_key(KeyCode::Char('q'));
        assert_eq!(app.pop_outbound_packet(), Some(ClientPacket::ToggleTether { target_id: Some("p-2".to_string()) }));

        // 5b. Test [Space] key: Directional Slash sweep
        app.last_dir = Direction::Up;
        app.handle_key(KeyCode::Char(' '));
        assert_eq!(app.pop_outbound_packet(), Some(ClientPacket::Attack(Direction::Up)));

        // 6. Test [E] key near fallen ally: Resurrects comrade
        ally.hp = 0;
        if let Some(ref mut ts) = app.tick_state {
            ts.players.retain(|p| p.id != "p-2");
            ts.players.push(ally);
        }
        app.handle_key(KeyCode::Char('e'));
        assert_eq!(app.pop_outbound_packet(), Some(ClientPacket::ReviveAlly { target_id: "p-2".to_string() }));
    }

    #[test]
    fn test_client_side_prediction_and_reconciliation() {
        let mut app = AppState::new("Alice".to_string(), "ws://127.0.0.1:3000/ws".to_string(), 0);
        app.screen = Screen::Connected;
        app.my_player_id = Some("p-1".to_string());
        app.current_map = Some(FloorMap::generate(42, 1));

        let p = PlayerState::new("p-1".to_string(), "Alice".to_string(), 0, Position::new(10, 10), 1);
        app.tick_state = Some(TickState {
            tick: 1,
            floor: 1,
            players: vec![p],
            enemies: Vec::new(),
            projectiles: Vec::new(),
            tiles_override: Vec::new(),
            carvings: Vec::new(),
            tower_shards_bank: 0,
            decoys: Vec::new(),
            shrine_shards: 0,
            shrine_goal: 10,
            stairs_unlocked: false,
        });

        // Press 'd' (move Right): position must immediately update to (11, 10) locally
        app.handle_key(KeyCode::Char('d'));
        assert_eq!(app.my_player().unwrap().pos, Position::new(11, 10));
        assert_eq!(app.predicted_pos, Some(Position::new(11, 10)));
        assert_eq!(app.pop_outbound_packet(), Some(ClientPacket::Move(Direction::Right)));

        // An old in-flight server tick arrives with old pos (10, 10)
        let mut old_tick = app.tick_state.as_ref().unwrap().clone();
        old_tick.tick = 2;
        old_tick.players[0].pos = Position::new(10, 10);
        app.handle_server_packet(ServerPacket::Tick(old_tick));

        // Prediction prevents rubberbanding back to (10, 10)
        assert_eq!(app.my_player().unwrap().pos, Position::new(11, 10));

        // New server tick arrives confirming pos (11, 10)
        let mut confirmed_tick = app.tick_state.as_ref().unwrap().clone();
        confirmed_tick.tick = 3;
        confirmed_tick.players[0].pos = Position::new(11, 10);
        app.handle_server_packet(ServerPacket::Tick(confirmed_tick));

        // Prediction clears cleanly upon confirmation
        assert_eq!(app.predicted_pos, None);
        assert_eq!(app.my_player().unwrap().pos, Position::new(11, 10));
    }

    #[test]
    fn floor_and_shrine_cues_follow_confirmed_progress() {
        let mut app = AppState::new("Alice".into(), "ws://localhost".into(), 0);
        app.screen = Screen::Connected;
        app.my_player_id = Some("p1".into());
        let mut tick = TickState {
            tick: 1,
            floor: 2,
            players: vec![PlayerState::new("p1".into(), "Alice".into(), 0, Position::new(10, 10), 2)],
            enemies: Vec::new(),
            projectiles: Vec::new(),
            tiles_override: Vec::new(),
            carvings: Vec::new(),
            tower_shards_bank: 0,
            decoys: Vec::new(),
            shrine_shards: 9,
            shrine_goal: 10,
            stairs_unlocked: false,
        };

        app.handle_server_packet(ServerPacket::Tick(tick.clone()));
        assert!(app.milestone_cues.is_empty());
        tick.tick += 1;
        tick.shrine_shards = 10;
        tick.stairs_unlocked = true;
        app.handle_server_packet(ServerPacket::Tick(tick.clone()));
        tick.tick += 1;
        app.handle_server_packet(ServerPacket::Tick(tick));
        assert_eq!(app.milestone_cues, [Cue::Shrine]);

        app.handle_server_packet(ServerPacket::FloorTransition {
            floor: 10,
            map_seed: 42,
            message: "Ascended to Floor 10".into(),
        });
        let mut raid = app.tick_state.as_ref().unwrap().clone();
        raid.floor = 10;
        raid.shrine_goal = 0;
        raid.shrine_shards = 0;
        raid.stairs_unlocked = false;
        raid.enemies = app.current_map.as_ref().unwrap().initial_enemies.clone();
        app.handle_server_packet(ServerPacket::Tick(raid.clone()));
        assert!(app.raid_music_active());
        assert_eq!(app.ambience_level(), 0.0);
        raid.stairs_unlocked = true;
        app.handle_server_packet(ServerPacket::Tick(raid.clone()));
        assert_eq!(app.milestone_cues, [Cue::Shrine, Cue::Ascend, Cue::Raid]);
        raid.enemies.clear();
        app.handle_server_packet(ServerPacket::Tick(raid));
        assert!(!app.raid_music_active());
        assert_eq!(app.ambience_level(), 0.65);
    }

    #[test]
    fn test_damage_isolation_between_players() {
        let mut app = AppState::new("Alice".to_string(), "ws://127.0.0.1:3000/ws".to_string(), 0);
        app.screen = Screen::Connected;
        app.my_player_id = Some("p-1".to_string());
        app.current_map = Some(FloorMap::generate(42, 1));

        let me = PlayerState::new("p-1".to_string(), "Alice".to_string(), 0, Position::new(10, 10), 1);
        let mut ally = PlayerState::new("p-2".to_string(), "Bob".to_string(), 1, Position::new(20, 20), 1);
        ally.hp = 100;
        ally.max_hp = 100;

        app.tick_state = Some(TickState {
            tick: 1,
            floor: 1,
            players: vec![me, ally.clone()],
            enemies: Vec::new(),
            projectiles: Vec::new(),
            tiles_override: Vec::new(),
            carvings: Vec::new(),
            tower_shards_bank: 0,
            decoys: Vec::new(),
            shrine_shards: 0,
            shrine_goal: 10,
            stairs_unlocked: false,
        });

        // Tick 2: Teammate Bob takes 15 damage (HP: 100 -> 85). Local player takes 0 damage.
        let mut tick_2 = app.tick_state.as_ref().unwrap().clone();
        tick_2.tick = 2;
        tick_2.players[1].hp = 85;
        app.handle_server_packet(ServerPacket::Tick(tick_2));

        // Local player screen must NOT flash red when a teammate takes damage
        assert_eq!(app.screen_flash, None, "Local screen must not flash red for teammate damage");
        assert_eq!(app.sound_cue, None);

        let bob_floater = app.floating_texts.iter().find(|ft| ft.text == "-15 HP");
        assert!(bob_floater.is_some(), "-15 HP floater must spawn");
        assert_eq!(bob_floater.unwrap().pos, Position::new(20, 20));

        let mut tick_3 = app.tick_state.as_ref().unwrap().clone();
        tick_3.tick = 3;
        tick_3.players[0].hp = 100;
        app.handle_server_packet(ServerPacket::Tick(tick_3));

        // Local screen DOES flash red when local player takes damage
        assert_eq!(app.screen_flash, Some((Color::Red, 4)));
        assert_eq!(app.sound_cue.take(), Some(Cue::Hurt));

        let local_floater = app.floating_texts.iter().find(|ft| ft.text == "-20 HP");
        assert!(local_floater.is_some());
        assert_eq!(local_floater.unwrap().pos, Position::new(10, 10));

        let mut fallen = app.tick_state.as_ref().unwrap().clone();
        fallen.tick = 4;
        fallen.players[0].hp = 0;
        app.handle_server_packet(ServerPacket::Tick(fallen.clone()));
        assert_eq!(app.sound_cue.take(), Some(Cue::Fallen));
        assert_eq!(app.ambience_level(), 0.0);

        fallen.tick = 5;
        app.handle_server_packet(ServerPacket::Tick(fallen));
        assert_eq!(app.sound_cue, None);
    }
}
