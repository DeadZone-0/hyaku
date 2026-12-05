use super::{terrain::wash, BRASS};
use crate::app::AppState;
use hyaku_protocol::{FloorMap, Position, Tile};
use ratatui::style::{Color, Style};
use std::time::Duration;

struct Fitting {
    name: &'static str,
    response: &'static str,
    idle: [&'static str; 2],
    used: [&'static str; 2],
    light: Color,
}

const LANTERN: Fitting = Fitting {
    name: "Shield the lantern", response: "The flame holds steady in your hand.",
    idle: ["╭┬╮", "╰·╯"], used: ["╭┬╮", "╰✦╯"], light: Color::Rgb(222, 156, 82),
};
const IVY: Fitting = Fitting {
    name: "Part the ivy", response: "A mason's mark lies beneath the leaves.",
    idle: ["╮❧╭", " ╰╯"], used: ["╮ᛁ╭", "╰ ╯"], light: Color::Rgb(138, 174, 101),
};
const CHAIN: Fitting = Fitting {
    name: "Pull the chain", response: "The links strike the iron stand.",
    idle: ["╞═╡", " ◌ "], used: ["╞═╡", " ◉ "], light: Color::Rgb(198, 167, 123),
};

const FIXTURES: [[Fitting; 2]; 10] = [
    [LANTERN, IVY],
    [
        Fitting {
            name: "Brush the grave marker", response: "A name comes through the dust.",
            idle: ["╭†╮", "╘═╛"], used: ["╭ᛁ╮", "╘═╛"], light: Color::Rgb(183, 159, 208),
        },
        Fitting {
            name: "Lower the ossuary lid", response: "A bare knuckle slips back inside.",
            idle: ["╱─╮", "╚⊙╝"], used: ["╔═╗", "╚═╝"], light: Color::Rgb(199, 184, 158),
        },
    ],
    [
        Fitting {
            name: "Sound the chimes", response: "The last note falls into the chasm.",
            idle: ["╭┬╮", "╵│╵"], used: ["╭┬╮", "╲♪╱"], light: Color::Rgb(147, 179, 217),
        },
        Fitting {
            name: "Test the pit rope", response: "The rope pulls taut far below.",
            idle: ["╭◉╮", "╰╫╯"], used: ["╭⊙╮", "╰║╯"], light: Color::Rgb(188, 152, 111),
        },
    ],
    [
        CHAIN,
        Fitting {
            name: "Turn the cog", response: "The teeth catch, then turn freely.",
            idle: ["╒╬╕", "╘╧╛"], used: ["╒⊗╕", "╘╧╛"], light: Color::Rgb(219, 186, 108),
        },
    ],
    [
        Fitting {
            name: "Open the vent", response: "Steam hisses through the grate.",
            idle: ["╒≡╕", "╘═╛"], used: [" ≈ ", "╘≋╛"], light: Color::Rgb(237, 144, 87),
        },
        Fitting {
            name: "Tip the crucible", response: "A bead of slag cools on the lip.",
            idle: ["╲■╱", " ╧ "], used: ["╲♦╴", " ╧·"], light: Color::Rgb(243, 176, 80),
        },
    ],
    [
        Fitting {
            name: "Lift the root", response: "The root curls back into the soil.",
            idle: ["╭⌇╮", "╰╮╯"], used: ["╭ ╮", "╰⌇╯"], light: Color::Rgb(127, 201, 129),
        },
        Fitting {
            name: "Tap the spore caps", response: "A few pale spores drift free.",
            idle: ["◠ ◠", "╵ ╵"], used: ["·✧·", "╵ ╵"], light: Color::Rgb(169, 219, 155),
        },
    ],
    [
        Fitting {
            name: "Touch the crystal", response: "Light travels down the crystal into its stand.",
            idle: ["╱◇╲", "╘╧╛"], used: ["╱✦╲", "╘╧╛"], light: Color::Rgb(111, 210, 231),
        },
        Fitting {
            name: "Turn the star chart", response: "The stars line up around a dark one.",
            idle: ["·⊙·", "╘═╛"], used: ["✧●✧", "╘═╛"], light: Color::Rgb(161, 178, 238),
        },
    ],
    [
        Fitting {
            name: "Brush the ice lantern", response: "Frost slips off the glass.",
            idle: ["╭✧╮", "╰╥╯"], used: ["╭✦╮", "╰╥╯"], light: Color::Rgb(167, 215, 247),
        },
        Fitting {
            name: "Strike the icicles", response: "The smallest icicle rings and breaks.",
            idle: ["╤╤╤", "╵│╵"], used: ["╤╤╤", "╵·╵"], light: Color::Rgb(149, 198, 227),
        },
    ],
    [
        Fitting {
            name: "Stir the ember bowl", response: "One hot ember rolls to the rim.",
            idle: ["╲△╱", " ╧ "], used: ["╲▲╱", " ╧·"], light: Color::Rgb(248, 126, 81),
        },
        Fitting {
            name: "Touch the cinder idol", response: "Soot lifts from its face.",
            idle: ["╭◉╮", "╘╤╛"], used: ["╭✦╮", "╘╤╛"], light: Color::Rgb(222, 149, 100),
        },
    ],
    [
        Fitting {
            name: "Turn the astrolabe", response: "The ring turns without a sound.",
            idle: ["╭⊕╮", "╰╥╯"], used: ["╭⊙╮", "╰╥╯"], light: Color::Rgb(232, 204, 128),
        },
        Fitting {
            name: "Lift the crown casket", response: "The velvet still holds the shape of its crown.",
            idle: ["╒♜╕", "╘═╛"], used: ["╱─╮", "╘◇╛"], light: Color::Rgb(217, 178, 107),
        },
    ],
];

pub(crate) struct Fixture {
    pub anchor: Position,
    wide: bool,
    fitting: &'static Fitting,
}

impl Fixture {
    pub fn label(&self, app: &AppState) -> String {
        if self.age(app).is_some() {
            format!(" {} ", self.fitting.response)
        } else {
            format!(" [E] {} ", self.fitting.name)
        }
    }

    fn age(&self, app: &AppState) -> Option<Duration> {
        let (anchor, at) = app.fixture_touch?;
        let age = at.elapsed();
        (anchor == self.anchor && age < Duration::from_millis(1800)).then_some(age)
    }
}

pub(crate) fn build(map: &FloorMap, stair_road: &[Position]) -> Vec<Fixture> {
    let area = (map.floor.saturating_sub(1) / 10).min(9) as usize;
    let themed = &FIXTURES[area];
    let hearth = map.tiles.iter().position(|tile| *tile == Tile::Campfire)
        .map(|i| Position::new(i as i32 % map.width, i as i32 / map.width))
        .unwrap_or(map.spawn_pos);
    let threshold = map.gates.first().map_or(map.stairs_pos, |(_, pos)| *pos);
    let gate = if area == 0 { &CHAIN } else { &themed[(map.floor as usize) % 2] };
    let landmarks = [
        (hearth, &themed[0]),
        (map.shrine_pos.unwrap_or(map.spawn_pos), &themed[1]),
        (threshold, gate),
    ];
    let has_backing = |pos: Position| {
        [(0, -1), (-1, 0), (1, 0), (0, 1)].into_iter()
            .any(|(x, y)| map.get_tile(pos.add_offset(x, y)) == Some(Tile::Wall))
    };
    let clear_floor = |pos| {
        map.get_tile(pos) == Some(Tile::Floor) && pos != map.spawn_pos
            && !stair_road.contains(&pos)
            && !map.initial_carvings.iter().any(|carving| carving.pos == pos)
            && !map.initial_enemies.iter().any(|enemy| enemy.pos == pos)
    };
    let mut fixtures: Vec<Fixture> = Vec::new();

    for (landmark, fitting) in landmarks {
        let mut found = None;
        let mut best = u32::MAX;
        for dy in -8..=8 {
            for dx in -8..=8 {
                let anchor = landmark.add_offset(dx, dy);
                if !clear_floor(anchor)
                    || map.shrine_pos.is_some_and(|pos| anchor.chebyshev_distance(pos) <= 4)
                    || anchor.chebyshev_distance(map.stairs_pos) <= 3
                    || fixtures.iter().any(|fixture| fixture.anchor.chebyshev_distance(anchor) < 4)
                {
                    continue;
                }
                let wide = (0..=1).all(|y| (-1..=1).all(|x| clear_floor(anchor.add_offset(x, y))));
                let backed = has_backing(anchor) || (wide && has_backing(anchor.add_offset(0, 1)));
                let distance = anchor.manhattan_distance(landmark);
                let score = distance + if wide { 0 } else { 15 } + if backed { 0 } else { 8 };
                if score < best {
                    found = Some(Fixture { anchor, wide, fitting });
                    best = score;
                }
            }
        }
        if let Some(fixture) = found {
            fixtures.push(fixture);
        }
    }
    fixtures
}

pub(crate) fn nearby(app: &AppState) -> Option<&Fixture> {
    let player = app.my_player().filter(|player| player.is_alive())?;
    let tick = app.tick_state.as_ref()?;
    if tick.floor != app.current_floor {
        return None;
    }
    app.fixtures.iter()
        .filter(|fixture| player.pos.chebyshev_distance(fixture.anchor) <= 1)
        .filter(|fixture| !tick.tiles_override.iter().any(|(pos, _)| *pos == fixture.anchor))
        .min_by_key(|fixture| player.pos.manhattan_distance(fixture.anchor))
}

pub(super) fn paint(app: &AppState, tick: usize, grid: &mut [Vec<(char, Style)>]) {
    for fixture in &app.fixtures {
        if app.tick_state.as_ref().is_some_and(|tick| {
            tick.tiles_override.iter().any(|(pos, _)| *pos == fixture.anchor)
        }) {
            continue;
        }
        let age = fixture.age(app);
        let art = fixture.fitting;
        let lit = (tick / 20 + fixture.anchor.x as usize) % 5 == 0;
        let pose = if age.is_some() { art.used } else { art.idle };
        for (dy, row) in pose.iter().enumerate() {
            for (dx, glyph) in row.chars().enumerate() {
                if !fixture.wide && (dx != 1 || dy != 0) {
                    continue;
                }
                let glyph = if !fixture.wide && glyph == ' ' {
                    row.chars().find(|&ch| ch != ' ').unwrap_or('·')
                } else {
                    glyph
                };
                if glyph == ' ' { continue; }
                let pos = fixture.anchor.add_offset(dx as i32 - 1, dy as i32);
                let (x, y) = app.world_to_screen(pos);
                let Some(cell) = grid.get_mut(y as usize).and_then(|row| row.get_mut(x as usize)) else {
                    continue;
                };
                let core = dx == 1;
                let ink = if core && age.is_some() { BRASS }
                    else if core || lit { art.light }
                    else { wash(art.light, 80) };
                *cell = (glyph, cell.1.fg(ink).bg(wash(art.light, if core { 18 } else { 11 })));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_floor_has_both_themed_fixtures_on_clear_floor() {
        for (seed, floor) in [42, 42424242, 8675309].into_iter().flat_map(|seed| {
            (1..=100).map(move |floor| (seed, floor))
        }) {
            let map = FloorMap::generate(seed, floor);
            let road = super::super::terrain::stair_road(&map);
            let fixtures = build(&map, &road);
            let themed = &FIXTURES[((floor - 1) / 10) as usize];
            for fitting in themed {
                assert!(fixtures.iter().any(|fixture| fixture.fitting.name == fitting.name),
                    "seed {seed}, floor {floor} is missing {}", fitting.name);
            }
            for fixture in fixtures {
                assert_eq!(map.get_tile(fixture.anchor), Some(Tile::Floor));
                if fixture.wide {
                    for y in 0..=1 {
                        for x in -1..=1 {
                            assert_eq!(map.get_tile(fixture.anchor.add_offset(x, y)), Some(Tile::Floor));
                        }
                    }
                }
            }
        }
    }
}
