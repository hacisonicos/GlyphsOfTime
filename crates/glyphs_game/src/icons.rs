//! The pictures on the buttons, as lines and blocks between -1 and 1.

use bevy::prelude::*;

use crate::layout::Button;

#[derive(Default)]
pub struct Icon {
    pub lines: Vec<Vec<Vec2>>,
    pub blocks: Vec<Rect>,
}

fn line<const N: usize>(points: [(f32, f32); N]) -> Vec<Vec2> {
    points.map(Vec2::from).to_vec()
}

/// Part of a circle, with the angles in degrees.
fn arc(centre: (f32, f32), radius: f32, from: f32, to: f32) -> Vec<Vec2> {
    let steps = ((to - from).abs() / 24.0).ceil();
    let angle = |i: usize| (from + (to - from) * i as f32 / steps).to_radians();
    (0..=steps as usize)
        .map(|i| Vec2::from(centre) + Vec2::from_angle(angle(i)) * radius)
        .collect()
}

fn square(x: f32, y: f32, size: f32) -> Rect {
    Rect::from_center_size(Vec2::new(x, y), Vec2::splat(size))
}

fn mirrored(lines: Vec<Vec<Vec2>>) -> Vec<Vec<Vec2>> {
    let flip = |point: Vec2| Vec2::new(-point.x, point.y);
    let line = |line: Vec<Vec2>| line.into_iter().map(flip).collect();
    lines.into_iter().map(line).collect()
}

/// The picture for a button, if it has one.
pub fn icon(button: Button) -> Option<Icon> {
    let undo = || {
        let mut turn = line([(-0.9, 0.35)]);
        turn.extend(arc((0.3, -0.2), 0.55, 90.0, -90.0));
        turn.extend(line([(-0.4, -0.75)]));
        vec![line([(-0.4, 0.85), (-0.9, 0.35), (-0.4, -0.15)]), turn]
    };
    let previous = || vec![line([(0.35, 0.8), (-0.45, 0.0), (0.35, -0.8)])];
    let glass = || {
        vec![
            arc((-0.15, 0.15), 0.7, 0.0, 360.0),
            line([(0.35, -0.35), (0.95, -0.95)]),
            line([(-0.45, 0.15), (0.15, 0.15)]),
        ]
    };
    let mut blocks = Vec::new();
    let lines = match button {
        Button::Eras => vec![
            line([(0.9, 0.0), (-0.9, 0.0)]),
            line([(-0.2, 0.7), (-0.9, 0.0), (-0.2, -0.7)]),
        ],
        Button::PreviousPage => previous(),
        Button::NextPage => mirrored(previous()),
        Button::Undo => undo(),
        Button::Redo => mirrored(undo()),
        // A circle that goes back to its start.
        Button::Restart => vec![
            arc((0.0, 0.0), 0.8, 50.0, 345.0),
            line([(0.4, 1.1), (0.51, 0.61), (0.0, 0.62)]),
        ],
        // One sheet of paper on another.
        Button::StartTracing => vec![
            line([
                (-0.4, -0.3),
                (-0.9, -0.3),
                (-0.9, 0.9),
                (0.3, 0.9),
                (0.3, 0.4),
            ]),
            line([
                (-0.3, -0.9),
                (-0.3, 0.3),
                (0.9, 0.3),
                (0.9, -0.9),
                (-0.3, -0.9),
            ]),
        ],
        // A line that is filled from end to end.
        Button::FillObvious => {
            blocks.extend([-0.65, 0.0, 0.65].map(|x| square(x, 0.0, 0.46)));
            vec![line([
                (-1.0, 0.4),
                (1.0, 0.4),
                (1.0, -0.4),
                (-1.0, -0.4),
                (-1.0, 0.4),
            ])]
        }
        Button::KeepTracing => vec![line([(-0.8, 0.0), (-0.25, -0.6), (0.85, 0.65)])],
        Button::DiscardTracing => vec![
            line([(-0.7, 0.7), (0.7, -0.7)]),
            line([(-0.7, -0.7), (0.7, 0.7)]),
        ],
        Button::ZoomOut => glass(),
        Button::ZoomIn => {
            let mut lines = glass();
            lines.push(line([(-0.15, 0.45), (-0.15, -0.15)]));
            lines
        }
        // An open book.
        Button::Details => vec![
            line([
                (0.0, 0.5),
                (-0.3, 0.75),
                (-1.0, 0.75),
                (-1.0, -0.6),
                (-0.3, -0.6),
                (0.0, -0.8),
                (0.3, -0.6),
                (1.0, -0.6),
                (1.0, 0.75),
                (0.3, 0.75),
                (0.0, 0.5),
            ]),
            line([(0.0, 0.5), (0.0, -0.8)]),
        ],
        // A bin with a lid.
        Button::Erase(_) => vec![
            line([(-0.75, 0.55), (0.75, 0.55)]),
            line([(-0.25, 0.55), (-0.25, 0.85), (0.25, 0.85), (0.25, 0.55)]),
            line([(-0.55, 0.55), (-0.45, -0.85), (0.45, -0.85), (0.55, 0.55)]),
            line([(-0.17, 0.2), (-0.17, -0.5)]),
            line([(0.17, 0.2), (0.17, -0.5)]),
        ],
        // A light bulb.
        Button::Tip => vec![
            arc((0.0, 0.3), 0.65, -60.0, 240.0),
            line([(0.32, -0.26), (0.32, -0.6), (-0.32, -0.6), (-0.32, -0.26)]),
            line([(-0.18, -0.95), (0.18, -0.95)]),
        ],
        Button::Help => {
            blocks.push(square(0.0, 0.45, 0.24));
            vec![
                arc((0.0, 0.0), 0.95, 0.0, 360.0),
                line([(0.0, 0.15), (0.0, -0.5)]),
            ]
        }
        // Three sliders.
        Button::Settings => {
            let knobs = [(-0.35, 0.65), (0.4, 0.0), (-0.1, -0.65)];
            blocks.extend(knobs.map(|(x, y)| square(x, y, 0.42)));
            knobs.map(|(_, y)| line([(-0.95, y), (0.95, y)])).to_vec()
        }
        // Shows that the button opens a menu above it.
        Button::Notes => vec![line([(-0.5, -0.25), (0.0, 0.25), (0.5, -0.25)])],
        _ => return None,
    };
    Some(Icon { lines, blocks })
}
