//! Draws the buttons with words on them, and the sheet of a panel.

use bevy::{prelude::*, sprite::Anchor};

use super::{Artist, Drawing, LINE, MARK, ON_PAPER, PANEL, TEXT, menu::NAME, name};
use crate::{
    Book,
    book::{ObviousLines, Panel},
    layout::Button,
    shelf::{Lettering, Look},
};

const NOTCH: f32 = 5.0;
/// For buttons that erase something.
const DANGER: Color = Color::srgb(0.60, 0.14, 0.11);

impl Artist<'_, '_, '_> {
    /// The lettering of the open book, or that of the game where there is no book.
    pub(super) fn lettering(&self) -> &'static Look {
        if self.look.lettering == Lettering::Plain {
            &NAME
        } else {
            self.look
        }
    }

    /// A shape with a square cut out of each corner. The parts do not overlap, so the colour may
    /// be see-through.
    pub(super) fn plate(&mut self, colour: Color, rect: Rect, notch: f32, height: f32) {
        let (middle, size) = (rect.center(), rect.size());
        let centre = Vec2::new(size.x - 2.0 * notch, size.y);
        self.shape(colour, middle, centre, height, 0.0);
        for side in [-0.5, 0.5] {
            let at = middle + Vec2::new(side * (size.x - notch), 0.0);
            let end = Vec2::new(notch, size.y - 2.0 * notch);
            self.shape(colour, at, end, height, 0.0);
        }
    }

    /// A solid button, with a darker edge below it.
    fn raised(&mut self, colour: Color, rect: Rect, base: f32) {
        let edge = Rect::from_center_size(rect.center() - Vec2::new(0.0, 3.0), rect.size());
        let dark = colour.mix(&Color::BLACK, 0.45);
        self.plate(dark, edge, NOTCH, base + 0.8);
        self.plate(colour, rect, NOTCH, base + ON_PAPER);
    }

    /// The paper of a panel, with a thin line along the edge.
    pub(super) fn sheet(&mut self, sheet: Rect) {
        let look = self.look;
        self.plate(look.cover, sheet.inflate(3.0), 12.0, PANEL);
        self.plate(look.paper, sheet, 12.0, PANEL + 0.2);
        let line = look.paper.mix(&look.accent, 0.4);
        self.plate(line, sheet.inflate(-7.0), 12.0, PANEL + 0.4);
        self.plate(look.paper, sheet.inflate(-8.0), 12.0, PANEL + 0.6);
    }

    /// A button with a word or two on it.
    pub(super) fn word_button(&mut self, button: Button, rect: Rect, base: f32) {
        let look = self.look;
        let label = name(self.book, button);
        // The key still works, but would only make the button harder to read.
        let label = label.split(" (").next().unwrap_or_default();
        let panel = self.book.panel();
        let asks = matches!(panel, Some(Panel::Restart | Panel::Erase(_)));
        let ready = self.book.can_press(button);
        let main = match button {
            Button::Close => !asks && panel != Some(Panel::Finished),
            Button::Menu => false,
            _ => ready,
        };
        let ink = if matches!(button, Button::ConfirmErase | Button::ConfirmRestart) {
            self.raised(DANGER, rect, base);
            look.paper
        } else if main {
            self.raised(look.cover, rect, base);
            look.trim
        } else {
            let strength = if ready { 1.0 } else { 0.35 };
            let line = look.faint.mix(&look.paper, 1.0 - strength);
            self.plate(line, rect, NOTCH, base + ON_PAPER);
            self.plate(look.paper, rect.inflate(-1.5), NOTCH, base + MARK);
            look.ink.with_alpha(if ready { 1.0 } else { 0.55 })
        };
        let at = rect.center().extend(base + TEXT);
        self.title_at(label, 14.0, ink, at, self.lettering());
        if let Some(key) = settings_key(button) {
            let at = Vec2::new(rect.min.x + 14.0, rect.center().y);
            self.text_at(key, 12.0, look.faint, at, base + TEXT);
        }
    }

    /// A setting: its key and name on the left, and what it is set to on the right.
    pub(super) fn setting(&mut self, button: Button, rect: Rect) {
        let (book, look) = (self.book, self.look);
        let height = PANEL + TEXT;
        let middle = rect.center().y;
        self.text_at(
            settings_key(button).unwrap_or_default(),
            12.0,
            look.faint,
            Vec2::new(rect.min.x + 10.0, middle),
            height,
        );
        let font = self.fonts.title(self.lettering().lettering, 15.0);
        self.commands.spawn((
            Drawing(self.part),
            Text2d::new(name(book, button)),
            font,
            TextColor(look.ink),
            Anchor::CENTER_LEFT,
            Transform::from_translation(Vec3::new(rect.min.x + 30.0, middle, height)),
        ));
        let line = Vec2::new(rect.width(), 1.0);
        let below = Vec2::new(rect.center().x, rect.min.y - 2.0);
        self.shape(
            look.faint.with_alpha(0.25),
            below,
            line,
            PANEL + ON_PAPER,
            0.0,
        );
        let right = rect.max.x - 10.0;
        let on = match button {
            Button::AutoCross => book.auto_cross(),
            Button::Progress => book.shows_progress(),
            Button::Turning => book.turns_pages(),
            _ => {
                let (chosen, words) = match book.obvious_lines() {
                    ObviousLines::Leave => (0, "Leave to me"),
                    ObviousLines::Offer => (1, "Offer to fill"),
                    ObviousLines::Fill => (2, "Fill on new pages"),
                };
                // One small square for each choice, because a click goes on to the next one.
                for i in 0..3 {
                    let at = Vec2::new(right - 36.0 + i as f32 * 14.0, middle);
                    let square = Rect::from_center_size(at, Vec2::splat(9.0));
                    self.shape(look.cover, at, square.size(), PANEL + MARK, 0.0);
                    if i != chosen {
                        self.shape(look.paper, at, square.size() - 2.5, PANEL + LINE, 0.0);
                    }
                }
                self.commands.spawn((
                    Drawing(self.part),
                    Text2d::new(words),
                    TextFont::from_font_size(13.0),
                    TextColor(look.ink),
                    Anchor::CENTER_RIGHT,
                    Transform::from_translation(Vec3::new(right - 52.0, middle, height)),
                ));
                return;
            }
        };
        let track = Rect::from_center_size(Vec2::new(right - 22.0, middle), Vec2::new(44.0, 22.0));
        let knob = Vec2::new(
            track.center().x + if on { 11.0 } else { -11.0 },
            track.center().y,
        );
        let knob = Rect::from_center_size(knob, Vec2::splat(14.0));
        if on {
            self.plate(look.cover, track, 3.0, PANEL + ON_PAPER);
            self.plate(look.trim, knob, 2.0, PANEL + LINE);
        } else {
            self.plate(look.faint, track, 3.0, PANEL + ON_PAPER);
            self.plate(look.paper, track.inflate(-1.5), 3.0, PANEL + MARK);
            self.plate(look.faint, knob, 2.0, PANEL + LINE);
        }
        let state = if on { "On" } else { "Off" };
        let at = Vec2::new(track.min.x - 24.0, middle);
        self.text_at(state, 13.0, look.ink, at, height);
    }
}

/// The number key of a button on the settings panel. On a page the same keys pick colours and
/// notes, but an open panel takes every key, so they never mix.
fn settings_key(button: Button) -> Option<&'static str> {
    match button {
        Button::AutoCross => Some("1"),
        Button::ObviousLines => Some("2"),
        Button::Progress => Some("3"),
        Button::Turning => Some("4"),
        Button::Menu => Some("5"),
        _ => None,
    }
}

/// The colour that lies over a button with words while the mouse points at it.
pub(super) fn glow(book: &Book, button: Button) -> Option<(Color, f32)> {
    let on_panel = book.panel().is_some();
    if !on_panel && button != Button::Play || !book.can_press(button) {
        return None;
    }
    let colour = book.look().highlight.with_alpha(0.22);
    Some((colour, if on_panel { PANEL } else { 0.0 }))
}
