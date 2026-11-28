//! Single source of truth for the game's name and legal wording.

/// Display title used by the window, the UI, the About panel and the README.
pub const GAME_TITLE: &str = "Rollercoaster Tycoon";

/// Short title for narrow spaces (window title bars, task switchers).
pub const GAME_SHORT_TITLE: &str = "Rollercoaster Tycoon";

/// Package version, surfaced in the About panel and save files.
pub const GAME_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Shown in the About panel and the README. Required by the project brief.
pub const TRADEMARK_DISCLAIMER: &str = "This is an unofficial, fan-made tribute: not affiliated \
with, endorsed by, or sponsored by Atari or Chris Sawyer. RollerCoaster Tycoon is a trademark of \
its respective owner. This project contains no original game assets, art, names, sound or code; \
every ride, sprite, sound and name here was invented for this project.";

/// One-line credit line rendered under the wordmark.
pub const CREDIT_LINE: &str =
    "An unofficial fan-made tribute. Original art and code, MIT licensed.";
