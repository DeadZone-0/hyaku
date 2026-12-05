use crate::direction::Direction;
use crate::entity::{DecoyState, EnemyState, FloorCarving, PlayerState, ProjectileState};
use crate::position::Position;
use crate::tile::Tile;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

pub type HallOfFame = BTreeMap<u32, String>;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ResumeKey(pub String);

impl fmt::Debug for ResumeKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ResumeKey(<redacted>)")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClientPacket {
    Join {
        username: String,
        class_idx: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        resume_key: Option<ResumeKey>,
    },
    Move(Direction),
    Attack(Direction),
    ClassSkill(Direction),
    ToggleTether {
        target_id: Option<String>,
    },
    DeployDecoy,
    DepositShards {
        amount: u32,
    },
    BuildBridge(Direction),
    LightCampfire,
    TemperGear,
    CarveFloor {
        message: String,
    },
    UpvoteCarving {
        pos: Position,
    },
    AscendStairs,
    ExploreFloor { floor: u32 },
    Respawn,
    ReviveAlly {
        target_id: String,
    },
    Chat {
        text: String,
    },
    Ping {
        seq: u64,
    },
}

impl ClientPacket {
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    pub fn from_json(s: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(s)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TickState {
    pub tick: u64,
    pub floor: u32,
    pub players: Vec<PlayerState>,
    pub enemies: Vec<EnemyState>,
    pub projectiles: Vec<ProjectileState>,
    pub tiles_override: Vec<(Position, Tile)>,
    pub carvings: Vec<FloorCarving>,
    pub tower_shards_bank: u32,
    #[serde(default)]
    pub decoys: Vec<DecoyState>,
    #[serde(default)]
    pub shrine_shards: u32,
    #[serde(default)]
    pub shrine_goal: u32,
    #[serde(default)]
    pub stairs_unlocked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServerPacket {
    Welcome {
        player_id: String,
        floor: u32,
        map_seed: u64,
        #[serde(default)]
        skip_prologue: bool,
    },
    Tick(TickState),
    Victory,
    Respawned,
    HallOfFame {
        highest_unlocked_floor: u32,
        hall_of_fame: HallOfFame,
    },
    FloorTransition {
        floor: u32,
        map_seed: u64,
        message: String,
    },
    ChatMessage {
        sender: String,
        text: String,
        timestamp: u64,
    },
    Announcement {
        text: String,
    },
    ServerBanner {
        title: String,
        message: String,
    },
    Error {
        message: String,
    },
    Pong {
        seq: u64,
    },
}

impl ServerPacket {
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    pub fn from_json(s: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(s)
    }
}
