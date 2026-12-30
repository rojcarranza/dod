//! What the checks of Shell code share: the programs they start, and the settings of both sides.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use dod_core::Language;

use crate::shell_settings::{ShellSettings, Tool};
use crate::sides::{Sides, put};
use crate::toolchain::{find, text};
use crate::under_main::{Settled, Settles};

/// Counts a letter as one, whatever its bytes. macOS has no `C.UTF-8`.
pub const LOCALE: &str = if cfg!(target_os = "macos") {
    "en_US.UTF-8"
} else {
    "C.UTF-8"
};

pub struct Shell {
    shfmt: Result<PathBuf, String>,
    shellcheck: Result<PathBuf, String>,
    /// A home folder with no settings in it.
    home: PathBuf,
    settled: Settled<ShellSettings>,
}

impl Settles for Shell {
    type Of = ShellSettings;

    fn settled(&self) -> &Settled<ShellSettings> {
        &self.settled
    }
}

impl Shell {
    /// Enough to read a script. `beside_main` adds what it takes to judge one.
    pub fn new(root: &Path, sides: &Sides) -> Result<Self, String> {
        let above = sides.above();
        // The nearest `.shellcheckrc` counts and no other, and `root` ends the search for an
        // `.editorconfig`. Without these two a file above the temporary folder could count.
        put(above, ".shellcheckrc", "")?;
        put(above, ".editorconfig", "root = true\n")?;
        let home = above.join("home");
        std::fs::create_dir_all(&home).map_err(|why| format!("no temporary folder: {why}"))?;
        Ok(Self {
            shfmt: find(root, "shfmt"),
            shellcheck: find(root, "shellcheck"),
            home,
            settled: Settled::of_change(sides),
        })
    }

    /// `files` are the scripts of the change.
    pub fn beside_main(mut self, sides: &Sides, files: &[String]) -> Result<Self, String> {
        self.settled = self.settled.beside_main(Language::Shell, sides, files)?;
        Ok(self)
    }

    /// Whether shfmt reads a script in the dialect that it has on main. In another one `((a))` may
    /// be a subshell in a subshell, and shfmt then writes other code. The ending of a script's name
    /// says its dialect too, and a section of an `.editorconfig` names places.
    pub fn keeps_dialect(&self, script: &str) -> bool {
        let Some(mains) = self.settled.settings_on_main() else {
            return false;
        };
        let dialects = mains.dialects();
        let ending = |name: &str| Path::new(name).extension().map(ToOwned::to_owned);
        let stays = self
            .settled
            .old_name(script)
            .is_none_or(|old| dialects.is_empty() && ending(old) == ending(script));
        stays && self.settled.change.dialects() == dialects
    }

    fn program(&self, tool: Tool) -> &Result<PathBuf, String> {
        match tool {
            Tool::Shfmt => &self.shfmt,
            Tool::Shellcheck => &self.shellcheck,
        }
    }

    /// Starts a tool with no setting from outside the project, so that one commit gets one verdict.
    pub fn command(&self, tool: Tool, at: &Path) -> Result<Command, String> {
        let mut command = Command::new(self.program(tool).as_ref()?);
        // Both read names and scripts as UTF-8 only where the locale says so.
        command
            .current_dir(at)
            .env("HOME", &self.home)
            .env("XDG_CONFIG_HOME", &self.home)
            .env("LC_ALL", LOCALE)
            .env_remove("SHELLCHECK_OPTS")
            .env_remove("FORCE_COLOR")
            .stdin(Stdio::null());
        Ok(command)
    }

    /// The version a tool prints: `v3.15.0` for shfmt, and a line `version: 0.12.0` for shellcheck.
    pub fn version(&self, tool: Tool, at: &Path) -> Result<String, String> {
        let out = self
            .command(tool, at)?
            .arg("--version")
            .output()
            .map_err(|why| format!("it did not start: {why}"))?;
        let printed = text(&out);
        let version = match tool {
            Tool::Shfmt => printed.split_whitespace().next(),
            Tool::Shellcheck => printed
                .lines()
                .find_map(|line| line.strip_prefix("version: ")),
        };
        match version {
            Some(version) if out.status.success() => {
                let version = version.trim();
                Ok(version.strip_prefix('v').unwrap_or(version).into())
            }
            _ => Err(printed.trim().into()),
        }
    }
}
