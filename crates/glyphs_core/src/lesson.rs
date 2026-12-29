//! Guided steps: a page can ask for one move at a time and wait for the player to make it.

use crate::Cell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Row(usize),
    Column(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Goal {
    /// Mark these cells of a line.
    Mark {
        line: Line,
        cells: Vec<(usize, usize)>,
        want: Want,
    },
    /// Pick up a pencil.
    Pencil(crate::Colour),
    Zoom,
    LookAround,
    /// Lay tracing paper on the page.
    Trace,
    /// Put a sign on the page.
    Sign,
    /// Solve the rest of the page.
    Finish,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Want {
    /// One colour for each cell.
    Filled(Vec<crate::Colour>),
    Crossed,
    NotFilled,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub goal: Goal,
    pub text: String,
}

/// Reads a goal such as `fill row 3`, `cross column 1 cells 2-3,5`, `pencil 2` or `finish`.
/// Colours to fill come from the picture; a cell that is blank there takes the first colour,
/// which lets a lesson ask for a mistake.
pub(crate) fn parse_step(text: &str, picture: &[Vec<Cell>]) -> Option<Step> {
    let (goal, text) = text.split_once('|')?;
    let words: Vec<&str> = goal.split_whitespace().collect();
    let goal = match words[..] {
        ["finish"] => Goal::Finish,
        ["zoom"] => Goal::Zoom,
        ["trace"] => Goal::Trace,
        ["sign"] => Goal::Sign,
        ["look", "around"] => Goal::LookAround,
        ["pencil", number] => Goal::Pencil(number.parse::<u8>().ok()?.checked_sub(1)?),
        [action, kind, number, ref rest @ ..] => {
            let index = number.parse::<usize>().ok()?.checked_sub(1)?;
            let (line, len) = match kind {
                "row" => (Line::Row(index), picture.first()?.len()),
                "column" => (Line::Column(index), picture.len()),
                _ => return None,
            };
            let places = match rest {
                [] => (0..len).collect(),
                ["cells", ranges] => parse_ranges(ranges)?,
                _ => return None,
            };
            let cells: Vec<(usize, usize)> = places
                .into_iter()
                .map(|place| match line {
                    Line::Row(y) => (place, y),
                    Line::Column(x) => (x, place),
                })
                .collect();
            let answers = cells
                .iter()
                .map(|&(x, y)| picture.get(y)?.get(x).copied())
                .collect::<Option<Vec<Cell>>>()?;
            let want = match action {
                "fill" => Want::Filled(
                    answers
                        .iter()
                        .map(|&a| if let Cell::Filled(c) = a { c } else { 0 })
                        .collect(),
                ),
                "cross" if answers.iter().all(|&a| a == Cell::Empty) => Want::Crossed,
                "clear" => Want::NotFilled,
                _ => return None,
            };
            Goal::Mark { line, cells, want }
        }
        _ => return None,
    };
    Some(Step {
        goal,
        text: text.trim().into(),
    })
}

/// Reads `2-4,6` as the positions 1, 2, 3 and 5, counting from 0.
pub(crate) fn parse_ranges(text: &str) -> Option<Vec<usize>> {
    let mut places = Vec::new();
    for range in text.split(',') {
        let (from, to) = range.split_once('-').unwrap_or((range, range));
        let (from, to) = (from.parse::<usize>().ok()?, to.parse::<usize>().ok()?);
        places.extend(from.checked_sub(1)?..to);
    }
    (!places.is_empty()).then_some(places)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn goal(text: &str) -> Option<Goal> {
        let picture = [
            vec![Cell::Filled(0), Cell::Filled(1)],
            vec![Cell::Empty, Cell::Filled(0)],
        ];
        parse_step(&format!("{text} | Hello."), &picture).map(|step| step.goal)
    }

    #[test]
    fn reads_goals() {
        assert_eq!(goal("finish"), Some(Goal::Finish));
        assert_eq!(goal("sign"), Some(Goal::Sign));
        assert_eq!(goal("pencil 2"), Some(Goal::Pencil(1)));
        assert_eq!(
            goal("fill row 1"),
            Some(Goal::Mark {
                line: Line::Row(0),
                cells: vec![(0, 0), (1, 0)],
                want: Want::Filled(vec![0, 1]),
            })
        );
        assert_eq!(
            goal("cross column 1 cells 2"),
            Some(Goal::Mark {
                line: Line::Column(0),
                cells: vec![(0, 1)],
                want: Want::Crossed
            })
        );
        assert_eq!(parse_ranges("1-2,4"), Some(vec![0, 1, 3]));
    }

    #[test]
    fn rejects_goals_that_make_no_sense() {
        for bad in [
            "fly",
            "fill row 0",
            "fill row 3",
            "fill row 1 cells 2-3",
            "cross row 1",
        ] {
            assert_eq!(goal(bad), None, "{bad}");
        }
        assert_eq!(parse_step("finish", &[]), None);
    }
}
