//! Offline play (Settings' Account section): no Microsoft account, a player name of the
//! player's own. Single player works, and so do servers that allow offline players (the
//! game's `--server … (offline mode)`); official servers refuse the join, as in other
//! launchers' offline mode.
//!
//! The developer option ([`crate::developer_offline`], persisted unsigned checkout lineage)
//! stays stricter: `--developer-single-player`, single player only.
//!
//! The name is the player's own; empty keeps the game's (`horizon-player.txt` next to
//! options.txt, which the game creates on first use).
use crate::backend::Settings;
use std::process::Command;

/// What a start without an account says, in the window and the terminal.
pub const NOTICE: &str =
    "Playing offline without a Microsoft account: servers that allow offline players work; official servers will refuse you.";

/// Whether the player chose to play offline: their profile is selected instead of a
/// Microsoft account (Settings' Account section). The window never leaves it on with a
/// Microsoft account selected.
pub fn wanted(settings: &Settings) -> bool {
    settings.offline_play
}

/// The player's name for offline play, trimmed: none keeps the game's own kept name.
pub fn name(settings: &Settings) -> Option<String> {
    let name = settings.offline_name.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

/// Why `name` can't be a player name, if it can't: the game accepts 1 to 16 printable ASCII
/// characters (`horizon_client::offline_name::is_valid`). Empty keeps the game's own name.
pub fn refuse_name(name: &str) -> Option<String> {
    let name = name.trim();
    let valid = name.len() <= 16 && name.chars().all(|c| c > ' ' && c < '\u{7f}');
    (!valid).then(|| {
        crate::i18n::tr("A name is 1 to 16 letters, digits or symbols, without spaces.").into()
    })
}

/// Whether the developer option is on (`HORIZON_LAUNCHER_DEVELOPER_OFFLINE=1`), which keeps
/// offline play to single player.
pub fn developer_option() -> bool {
    std::env::var_os(crate::developer_offline::ENV).as_deref() == Some(std::ffi::OsStr::new("1"))
}

/// Whether `tag` starts without an account: the player's offline choice, or the developer
/// option (`developer_offline`, persisted unsigned checkout lineage).
pub fn enabled(tag: &str) -> bool {
    enabled_with(tag, &Settings::load())
}

fn enabled_with(tag: &str, settings: &Settings) -> bool {
    wanted(settings) || crate::developer_offline::enabled(tag)
}

/// Starts `cmd` as an offline player: never an inherited account, and the player's name when
/// they chose one. The developer option keeps its single-player-only policy.
pub fn mark(cmd: &mut Command) {
    mark_as(
        cmd,
        developer_option(),
        name(&Settings::load()).as_deref(),
    );
}

fn mark_as(cmd: &mut Command, developer: bool, name: Option<&str>) {
    if developer {
        crate::developer_offline::mark(cmd);
    } else {
        // No session: the game plays as the offline name, in single player and on servers
        // that allow offline players alike.
        cmd.env_remove("HORIZON_SESSION_FILE")
            .env_remove("HORIZON_ACCOUNT_SESSIONS");
    }
    if let Some(name) = name {
        cmd.arg("--name").arg(name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_is_trimmed_and_empty_keeps_the_games_own() {
        let mut settings = Settings::default();
        assert_eq!(name(&settings), None);
        settings.offline_name = "  Steve_ ".into();
        assert_eq!(name(&settings).as_deref(), Some("Steve_"));
        settings.offline_name = "   ".into();
        assert_eq!(name(&settings), None);
    }

    #[test]
    fn names_the_game_refuses_are_refused() {
        let longest = "a".repeat(16);
        for ok in ["", "   ", "A", "Steve", "_x1", longest.as_str()] {
            assert!(refuse_name(ok).is_none(), "{ok:?}");
        }
        let longer = "a".repeat(17);
        for bad in [longer.as_str(), "two words", "Jérome"] {
            assert!(refuse_name(bad).is_some(), "{bad:?}");
        }
    }

    #[test]
    fn offline_launch_has_no_session_and_the_players_name() {
        let mut command = Command::new("game");
        mark_as(&mut command, false, Some("Steve"));
        let args: Vec<_> = command
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        // The player's offline mode is not the developer one: no single-player-only policy.
        assert!(
            !args.iter().any(|a| a == crate::developer_offline::FLAG),
            "{args:?}"
        );
        let at = args
            .iter()
            .position(|a| a == "--name")
            .unwrap_or_else(|| panic!("no --name in {args:?}"));
        assert_eq!(args[at + 1], "Steve");
        for key in ["HORIZON_SESSION_FILE", "HORIZON_ACCOUNT_SESSIONS"] {
            assert_eq!(
                command.get_envs().find(|(name, _)| *name == key).unwrap().1,
                None
            );
        }
        let mut command = Command::new("game");
        mark_as(&mut command, false, None);
        assert!(!command.get_args().any(|a| a == "--name"));
        // The developer option keeps the game single player only.
        let mut command = Command::new("game");
        mark_as(&mut command, true, None);
        assert!(command
            .get_args()
            .any(|a| a == crate::developer_offline::FLAG));
    }

    #[test]
    fn the_players_choice_enables_offline_without_a_developer_build() {
        let mut settings = Settings::default();
        assert!(!wanted(&settings));
        settings.offline_play = true;
        assert!(wanted(&settings));
        // A release tag is no developer checkout, yet offline play is on.
        assert!(enabled_with("v2026.11.10", &settings));
    }
}
