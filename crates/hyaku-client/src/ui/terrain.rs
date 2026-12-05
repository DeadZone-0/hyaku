use super::{StratumPalette, DUSK};
use hyaku_protocol::{FloorMap, Position, Tile};
use ratatui::style::{Color, Style};
use std::collections::{HashMap, VecDeque};

pub(super) fn wash(color: Color, strength: u16) -> Color {
    let Color::Rgb(r, g, b) = color else { return DUSK };
    let mix = |low, high| ((low * (100 - strength) + u16::from(high) * strength) / 100) as u8;
    Color::Rgb(mix(19, r), mix(19, g), mix(23, b))
}

const NORTH: u8 = 1;
const EAST: u8 = 2;
const SOUTH: u8 = 4;
const WEST: u8 = 8;

pub(super) fn wall(map: &FloorMap, pos: Position, palette: &StratumPalette) -> (char, Style) {
    let solid = |dx, dy| matches!(
        map.get_tile(pos.add_offset(dx, dy)), None | Some(Tile::Wall | Tile::Gate { .. })
    );
    let mut links = 0;
    for (dx, dy, bit) in [(0, -1, NORTH), (1, 0, EAST), (0, 1, SOUTH), (-1, 0, WEST)] {
        if solid(dx, dy) {
            links |= bit;
        }
    }
    // idk
    let face = match links {
        7 if solid(1, -1) && solid(1, 1) => 5,
        11 if solid(-1, -1) && solid(1, -1) => 10,
        13 if solid(-1, -1) && solid(-1, 1) => 5,
        14 if solid(-1, 1) && solid(1, 1) => 10,
        other => other,
    };
    let filled = face == 15 && [(-1, -1), (1, -1), (-1, 1), (1, 1)]
        .into_iter().any(|(dx, dy)| solid(dx, dy));
    let outline = match palette.stratum_idx {
        4 | 5 => ['▪', '╹', '╺', '╚', '╻', '║', '╔', '╠', '╸', '╝', '═', '╩', '╗', '╣', '╦', '╬'],
        7 | 8 => ['▪', '╵', '╶', '└', '╷', '│', '┌', '├', '╴', '┘', '─', '┴', '┐', '┤', '┬', '┼'],
        _ => ['▪', '╹', '╺', '┗', '╻', '┃', '┏', '┣', '╸', '┛', '━', '┻', '┓', '┫', '┳', '╋'],
    };
    let glyph = if filled { ' ' } else { outline[face as usize] };
    (glyph, Style::default().fg(wash(palette.wall_color, 78)).bg(wash(palette.wall_color, 27)))
}

pub(super) fn floor(
    pos: Position, tick: u64, palette: &StratumPalette, fire: bool, shrine: bool, stairs: bool,
) -> (char, Style) {
    let Position { x, y } = pos;
    let hash = (x * 29 ^ y * 17).rem_euclid(31);
    let light = if fire { Some(Color::Rgb(227, 123, 59)) }
        else if shrine { Some(Color::Rgb(87, 183, 199)) }
        else if stairs { Some(palette.accent_color) }
        else { None };
    if let Some(light) = light {
        let lit = (pos.x * 11 + pos.y * 17 + (tick / 4 % 37) as i32).rem_euclid(17) == 0;
        let glyph = if lit { '·' } else { ' ' };
        return (glyph, Style::default().fg(wash(light, 72)).bg(wash(light, if hash < 8 { 13 } else { 18 })));
    }
    let (mark, pattern, raised) = match palette.stratum_idx {
        // Alternating rows of long flagstones.
        1 => ('┄', y % 3 == 0 && (x + (y / 3 % 2) * 3) % 7 == 0, (x / 7 + y / 3) % 2 == 0),
        // Worn brick courses, offset on every other row.
        2 => ('╴', (x + y % 2 * 2) % 5 == 0 && hash < 19, (x + y % 2 * 2) / 5 % 2 == 0),
        3 => ('╱', (x + y * 2) % 12 < 2 && hash < 17, (x + y * 2) / 8 % 2 == 0),
        4 => ('⊡', x % 7 == 0 && y % 4 == 0, (x / 7 + y / 4) % 2 == 0),
        5 => ('≈', y % 5 == 0 && (x + y / 5 * 3) % 12 < 2, y % 5 <= 1),
        6 => ('⌇', (x - y).rem_euclid(9) == 0 && hash < 22, (x - y).rem_euclid(13) < 4),
        7 => ('⋄', hash == 1 || (x % 10 == 5 && y % 6 == 3), (x % 10 - 5).abs() + (y % 6 - 3).abs() < 4),
        8 => ('╲', (x - y).rem_euclid(13) < 2 && hash < 20, (x - y).rem_euclid(13) < 7),
        9 => ('·', hash == ((tick / 16) % 17) as i32, (x + y * 3) % 16 < 4),
        _ => ('◇', x % 9 == 4 && y % 5 == 2, (x % 9 - 4).abs() + (y % 5 - 2).abs() <= 2),
    };
    (if pattern { mark } else { ' ' }, Style::default().fg(wash(palette.floor_tertiary, 43))
        .bg(wash(palette.floor_primary, if raised { 13 } else { 5 })))
}

pub(crate) fn stair_road(map: &FloorMap) -> Vec<Position> {
    let Some(&(_, gate)) = map.gates.first() else { return Vec::new() };
    let mut queue = VecDeque::from([map.stairs_pos]);
    let mut previous = HashMap::from([(map.stairs_pos, map.stairs_pos)]);
    while let Some(pos) = queue.pop_front() {
        if pos == gate {
            let mut road = vec![gate];
            let mut cursor = gate;
            while cursor != map.stairs_pos {
                cursor = previous[&cursor];
                road.push(cursor);
            }
            let keep = road.len().saturating_sub(12);
            road.drain(..keep);
            return road;
        }
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let next = pos.add_offset(dx, dy);
            if (next == gate || map.is_walkable(next)) && !previous.contains_key(&next) {
                previous.insert(next, pos);
                queue.push_back(next);
            }
        }
    }
    Vec::new()
}

pub(super) fn road_ink(
    palette: &StratumPalette, previous: Option<Position>, current: Position, next: Position,
    light: u16,
) -> (char, Style) {
    let links = [previous, Some(next)].into_iter().flatten().fold(0, |links, pos| {
        links | match (pos.x - current.x, pos.y - current.y) {
            (0, -1) => NORTH,
            (1, 0) => EAST,
            (0, 1) => SOUTH,
            (-1, 0) => WEST,
            _ => 0,
        }
    });
    let glyph = match links {
        3 => '└', 6 => '┌', 9 => '┘', 12 => '┐',
        _ if next.x != current.x => '─',
        _ => '│',
    };
    let fg = wash(palette.accent_color, 42 + light * 14);
    let bg = wash(palette.accent_color, 12 + light * 5);
    (glyph, Style::default().fg(fg).bg(bg))
}
