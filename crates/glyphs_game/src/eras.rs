//! The eras: what leads to them, and their pages.

/// One era, which is a chapter of a book.
pub struct Era {
    pub id: &'static str,
    pub name: &'static str,
    /// The id of the book it is a chapter of.
    pub book: &'static str,
    /// What the era is about, in a sentence.
    pub about: &'static str,
    /// The eras that lead here. Finishing enough of any one of them opens this era.
    pub after: &'static [&'static str],
    /// The name each page is saved under, and its puzzle. Names must never change, because saved
    /// games find pages by them. An era without pages is shown as still to come.
    pub pages: &'static [(&'static str, &'static str)],
}

/// Each era must come after the ones that lead to it.
pub const ERAS: &[Era] = &[
    // Starts with small lessons in black and white, then adds colour, then size.
    Era {
        id: "ice-age-caves",
        name: "Ice Age caves",
        book: "prehistory",
        about: "Charcoal and ochre on rock. Learn to read the clues.",
        after: &[],
        pages: &[
            (
                "ice-age-caves/spear-point",
                include_str!("../../../content/eras/ice-age-caves/01-spear-point.txt"),
            ),
            (
                "ice-age-caves/bone",
                include_str!("../../../content/eras/ice-age-caves/02-bone.txt"),
            ),
            (
                "ice-age-caves/fish",
                include_str!("../../../content/eras/ice-age-caves/03-fish.txt"),
            ),
            (
                "ice-age-caves/mammoth",
                include_str!("../../../content/eras/ice-age-caves/04-mammoth.txt"),
            ),
            (
                "ice-age-caves/campfire",
                include_str!("../../../content/eras/ice-age-caves/05-campfire.txt"),
            ),
            (
                "ice-age-caves/horse",
                include_str!("../../../content/eras/ice-age-caves/06-horse.txt"),
            ),
            (
                "ice-age-caves/hand",
                include_str!("../../../content/eras/ice-age-caves/07-hand.txt"),
            ),
            (
                "ice-age-caves/bison",
                include_str!("../../../content/eras/ice-age-caves/08-bison.txt"),
            ),
        ],
    },
    Era {
        id: "first-farmers",
        name: "First farmers",
        book: "prehistory",
        about: "Grain, clay and great stones. Some cells are already found for you.",
        after: &["ice-age-caves"],
        pages: &[
            (
                "first-farmers/wheat",
                include_str!("../../../content/eras/first-farmers/01-wheat.txt"),
            ),
            (
                "first-farmers/pot",
                include_str!("../../../content/eras/first-farmers/02-pot.txt"),
            ),
            (
                "first-farmers/house",
                include_str!("../../../content/eras/first-farmers/03-house.txt"),
            ),
            (
                "first-farmers/stones",
                include_str!("../../../content/eras/first-farmers/04-stones.txt"),
            ),
        ],
    },
    Era {
        id: "ancient-egypt",
        name: "Ancient Egypt",
        book: "ancient-world",
        about: "Hieroglyphs on papyrus. Some are symmetrical, and a fold shows you where.",
        after: &["first-farmers"],
        pages: &[
            (
                "ancient-egypt/ankh",
                include_str!("../../../content/eras/ancient-egypt/01-ankh.txt"),
            ),
            (
                "ancient-egypt/viper",
                include_str!("../../../content/eras/ancient-egypt/02-viper.txt"),
            ),
            (
                "ancient-egypt/djed",
                include_str!("../../../content/eras/ancient-egypt/03-djed.txt"),
            ),
            (
                "ancient-egypt/lotus",
                include_str!("../../../content/eras/ancient-egypt/04-lotus.txt"),
            ),
            (
                "ancient-egypt/eye",
                include_str!("../../../content/eras/ancient-egypt/05-eye.txt"),
            ),
            (
                "ancient-egypt/scarab",
                include_str!("../../../content/eras/ancient-egypt/06-scarab.txt"),
            ),
            (
                "ancient-egypt/ibis",
                include_str!("../../../content/eras/ancient-egypt/07-ibis.txt"),
            ),
            (
                "ancient-egypt/mask",
                include_str!("../../../content/eras/ancient-egypt/08-mask.txt"),
            ),
        ],
    },
    Era {
        id: "shang-china",
        name: "Shang China",
        book: "ancient-world",
        about: "Early characters on oracle bone.",
        after: &["first-farmers"],
        pages: &[],
    },
];

impl Era {
    /// How many pages must be solved to open the eras that follow: about 60%.
    pub fn needed(&self) -> usize {
        (self.pages.len() * 3).div_ceil(5)
    }

    /// The numbers of the eras that lead here.
    pub fn parents(&self) -> impl Iterator<Item = usize> {
        self.after
            .iter()
            .filter_map(|id| ERAS.iter().position(|era| era.id == *id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_eras_are_connected_and_its_names_are_unique() {
        for (i, era) in ERAS.iter().enumerate() {
            assert_eq!(era.parents().count(), era.after.len(), "{}", era.id);
            assert!(era.parents().all(|parent| parent < i), "{}", era.id);
            assert_eq!(
                era.after.is_empty(),
                i == 0,
                "only the first era has no way in"
            );
        }
        let mut names: Vec<&str> = ERAS.iter().flat_map(|era| era.pages).map(|p| p.0).collect();
        let count = names.len();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), count);
    }

    #[test]
    fn about_three_in_five_pages_open_the_next_era() {
        assert_eq!(ERAS[0].needed(), 5);
        assert_eq!(ERAS[1].needed(), 3);
    }
}
