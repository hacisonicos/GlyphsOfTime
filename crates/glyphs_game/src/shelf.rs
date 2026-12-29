//! The books on the shelf. Each one is an age, its chapters are eras, and it has a look of its own.

use bevy::prelude::*;

use crate::eras::ERAS;

/// What decorates the edge of a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Border {
    /// Uneven dabs of paint.
    Dabs,
    /// Two ruled lines with squares in the corners.
    Ruled,
    Plain,
}

/// What a book tells its stories and tips on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tablet {
    /// A rough slab.
    Stone,
    /// Papyrus or parchment on two rods.
    Scroll,
}

impl Tablet {
    /// The colour behind the words.
    pub const fn face(self) -> Color {
        match self {
            Self::Stone => Color::srgb(0.83, 0.81, 0.77),
            Self::Scroll => Color::srgb(0.91, 0.82, 0.60),
        }
    }
}

/// The lettering of titles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lettering {
    Plain,
    /// Painted with a rough brush.
    Brush,
    /// Cut in stone.
    Stone,
}

/// The fonts for titles. They are part of the program, so they can never be missing.
#[derive(Resource)]
pub struct Fonts {
    brush: Handle<Font>,
    stone: Handle<Font>,
}

impl FromWorld for Fonts {
    fn from_world(world: &mut World) -> Self {
        let mut fonts = world.resource_mut::<Assets<Font>>();
        let mut add = |data: &[u8]| fonts.add(Font::from_bytes(data.to_vec()));
        Self {
            brush: add(include_bytes!(
                "../../../assets/fonts/CaveatBrush-Regular.ttf"
            )),
            stone: add(include_bytes!("../../../assets/fonts/Cinzel.ttf")),
        }
    }
}

impl Fonts {
    /// The font for a title. The size is adjusted, so that all of them look equally large.
    pub fn title(&self, lettering: Lettering, size: f32) -> TextFont {
        match lettering {
            Lettering::Plain => TextFont::from_font_size(size),
            Lettering::Brush => TextFont::from_font_size(size * 1.35).with_font(self.brush.clone()),
            Lettering::Stone => TextFont::from_font_size(size)
                .with_font(self.stone.clone())
                // Its thin lines are hard to read when they are small.
                .with_font_weight(FontWeight(700)),
        }
    }
}

/// The look of a book.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    /// What the page lies on.
    pub desk: Color,
    pub cover: Color,
    /// Lettering and lines on the cover.
    pub trim: Color,
    pub paper: Color,
    pub ink: Color,
    pub faint: Color,
    /// Ornaments on the pages.
    pub accent: Color,
    pub highlight: Color,
    pub border: Border,
    pub lettering: Lettering,
    pub tablet: Tablet,
}

pub struct Volume {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    /// A small picture on the cover.
    pub emblem: [&'static str; 9],
    pub look: Look,
}

const fn plain(cover: Color, trim: Color) -> Look {
    Look {
        cover,
        trim,
        ..SHELF
    }
}

/// The shelf itself, and the sheets that lie over it.
pub const SHELF: Look = Look {
    desk: Color::srgb(0.15, 0.11, 0.09),
    cover: Color::srgb(0.40, 0.27, 0.18),
    trim: Color::srgb(0.90, 0.82, 0.68),
    paper: Color::srgb(0.95, 0.91, 0.82),
    ink: Color::srgb(0.20, 0.17, 0.15),
    faint: Color::srgb(0.42, 0.36, 0.30),
    accent: Color::srgb(0.42, 0.36, 0.30),
    highlight: Color::srgba(0.75, 0.55, 0.25, 0.16),
    border: Border::Plain,
    lettering: Lettering::Plain,
    tablet: Tablet::Scroll,
};

/// In the order of time. A book without chapters is still to come.
pub const VOLUMES: &[Volume] = &[
    Volume {
        id: "prehistory",
        name: "Prehistory",
        about: "Before writing, people left their marks on rock, bone and clay.",
        emblem: [
            "..#.#....",
            "..#.#.#..",
            "..#.#.#.#",
            "..#.#.#.#",
            "#.#######",
            "#########",
            ".########",
            "..######.",
            "...####..",
        ],
        look: Look {
            desk: Color::srgb(0.21, 0.15, 0.12),
            cover: Color::srgb(0.47, 0.20, 0.12),
            trim: Color::srgb(0.93, 0.80, 0.60),
            paper: Color::srgb(0.94, 0.89, 0.81),
            ink: Color::srgb(0.20, 0.16, 0.14),
            faint: Color::srgb(0.43, 0.35, 0.29),
            accent: Color::srgb(0.62, 0.27, 0.15),
            highlight: Color::srgba(0.75, 0.45, 0.25, 0.16),
            border: Border::Dabs,
            lettering: Lettering::Brush,
            tablet: Tablet::Stone,
        },
    },
    Volume {
        id: "ancient-world",
        name: "Ancient World",
        about: "The first scribes wrote on papyrus, bone and stone.",
        emblem: [
            "......##.",
            "......##.",
            "....#....",
            "...###...",
            "..##.##..",
            ".#######.",
            "##.###.##",
            "#########",
            ".........",
        ],
        look: Look {
            desk: Color::srgb(0.09, 0.14, 0.22),
            cover: Color::srgb(0.11, 0.25, 0.43),
            trim: Color::srgb(0.90, 0.74, 0.34),
            paper: Color::srgb(0.96, 0.92, 0.77),
            ink: Color::srgb(0.15, 0.15, 0.20),
            faint: Color::srgb(0.40, 0.36, 0.26),
            accent: Color::srgb(0.15, 0.34, 0.55),
            highlight: Color::srgba(0.75, 0.60, 0.15, 0.18),
            border: Border::Ruled,
            lettering: Lettering::Stone,
            tablet: Tablet::Scroll,
        },
    },
    Volume {
        id: "middle-ages",
        name: "Middle Ages",
        about: "This book is still being written.",
        emblem: [
            "#.#...#.#",
            "###...###",
            "###.#.###",
            "#########",
            "###.#.###",
            "#########",
            "####.####",
            "###...###",
            "###...###",
        ],
        look: plain(Color::srgb(0.16, 0.32, 0.22), Color::srgb(0.85, 0.78, 0.55)),
    },
    Volume {
        id: "early-modern",
        name: "Early Modern",
        about: "This book is still being written.",
        emblem: [
            "....#....",
            "...##....",
            "..###.#..",
            ".####.##.",
            "#####.###",
            "....#....",
            "#########",
            ".#######.",
            "..#####..",
        ],
        look: plain(Color::srgb(0.38, 0.13, 0.24), Color::srgb(0.90, 0.78, 0.66)),
    },
    Volume {
        id: "modern-times",
        name: "Modern Times",
        about: "This book is still being written.",
        emblem: [
            "..#####..",
            ".#.....#.",
            "#..#.#..#",
            "#..###..#",
            "#...#...#",
            ".#..#..#.",
            "..#####..",
            "..#####..",
            "...###...",
        ],
        look: plain(Color::srgb(0.27, 0.31, 0.35), Color::srgb(0.82, 0.87, 0.90)),
    },
];

impl Volume {
    /// The numbers of the eras that are its chapters.
    pub fn chapters(&self) -> impl Iterator<Item = usize> + Clone {
        let id = self.id;
        (0..ERAS.len()).filter(move |&era| ERAS[era].book == id)
    }
}

/// The book that an era is a chapter of.
pub fn volume_of(era: usize) -> usize {
    let found = VOLUMES.iter().position(|book| book.id == ERAS[era].book);
    found.expect("every era is in a book")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_era_is_a_chapter_of_one_book() {
        let count: usize = VOLUMES.iter().map(|book| book.chapters().count()).sum();
        assert_eq!(count, ERAS.len());
        assert!((0..ERAS.len()).is_sorted_by_key(volume_of));
        assert_eq!(volume_of(0), 0);
    }

    #[test]
    fn everything_on_a_page_can_be_read() {
        let light = |colour: Color| {
            let c = colour.to_linear();
            0.2126 * c.red + 0.7152 * c.green + 0.0722 * c.blue
        };
        let contrast = |a: Color, b: Color| {
            let (a, b) = (light(a) + 0.05, light(b) + 0.05);
            a.max(b) / a.min(b)
        };
        for book in VOLUMES {
            let look = book.look;
            assert!(contrast(look.ink, look.paper) >= 7.0, "{}", book.id);
            assert!(contrast(look.faint, look.paper) >= 4.5, "{}", book.id);
            assert!(contrast(look.trim, look.cover) >= 4.5, "{}", book.id);
            let face = look.tablet.face();
            assert!(contrast(look.ink, face) >= 7.0, "{}", book.id);
            for row in book.emblem {
                assert_eq!(row.len(), 9);
            }
        }
    }
}
