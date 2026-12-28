use glyphs_game::SavePlugin;

fn main() {
    let save = SavePlugin::default();
    // Held until the game closes.
    let Some(_claim) = save.claim() else {
        eprintln!("Glyphs of Time is already open.");
        return;
    };
    glyphs_game::app().add_plugins(save).run();
}
