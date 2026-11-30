//! Wire format between Spotlight processes.
//!
//! A second launch of `nexora-spotlight.exe` hands a [`Command`] to the running instance as the `WPARAM` of one window
//! message. The same flags are accepted on the command line. Pure encoding and parsing, so it is tested here.

use super::spotlight::Mode;

/// What a second launch of `nexora-spotlight.exe` asks the running instance to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
  /// Open in `mode`, switch to it if another mode is open, or close if that mode is already open.
  Toggle(Mode),
  /// Close the process.
  Quit,
  /// Reload settings from `settings.cfg`.
  ReloadSettings,
}

const QUIT_CODE: usize = 99;
const RELOAD_CODE: usize = 98;

impl Command {
  pub fn to_code(self) -> usize {
    match self {
      Command::Toggle(m) => m.digit() as usize,
      Command::Quit => QUIT_CODE,
      Command::ReloadSettings => RELOAD_CODE,
    }
  }

  pub fn from_code(code: usize) -> Option<Command> {
    match code {
      0 => Some(Command::Toggle(Mode::Search)),
      QUIT_CODE => Some(Command::Quit),
      RELOAD_CODE => Some(Command::ReloadSettings),
      d => Mode::from_digit(u32::try_from(d).ok()?).map(Command::Toggle),
    }
  }
}

pub fn mode_name(m: Mode) -> &'static str {
  match m {
    Mode::Search => "search",
    Mode::Apps => "apps",
    Mode::Files => "files",
    Mode::Actions => "actions",
    Mode::Clipboard => "clipboard",
  }
}

pub fn mode_from_name(name: &str) -> Option<Mode> {
  [Mode::Search, Mode::Apps, Mode::Files, Mode::Actions, Mode::Clipboard]
    .into_iter()
    .find(|m| mode_name(*m).eq_ignore_ascii_case(name.trim()))
}

/// Parsed command line of `nexora-spotlight.exe`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Args {
  /// Run this once the process is up (or forward it to the instance that is already running).
  pub command: Option<Command>,
  /// Exit when this process id ends, so a launcher can tie Spotlight to its own lifetime.
  pub parent: Option<u32>,
}

/// `--toggle`, `--mode <name>`, `--quit`, `--parent <pid>`. Unknown flags and bad values are ignored.
pub fn parse_args<I, S>(args: I) -> Args
where
  I: IntoIterator<Item = S>,
  S: AsRef<str>,
{
  let mut out = Args::default();
  let mut it = args.into_iter();
  while let Some(a) = it.next() {
    match a.as_ref() {
      "--toggle" => out.command = Some(Command::Toggle(Mode::Search)),
      "--quit" => out.command = Some(Command::Quit),
      "--reload" => out.command = Some(Command::ReloadSettings),
      "--mode" => {
        if let Some(m) = it.next().and_then(|v| mode_from_name(v.as_ref())) {
          out.command = Some(Command::Toggle(m));
        }
      }
      "--parent" => {
        out.parent = it
          .next()
          .and_then(|v| v.as_ref().trim().parse().ok())
          .filter(|p| *p != 0)
      }
      _ => {}
    }
  }
  out
}

/// Arguments for spawning `nexora-spotlight.exe`; the inverse of [`parse_args`].
pub fn spawn_args(args: Args) -> Vec<String> {
  let mut v = Vec::new();
  match args.command {
    Some(Command::Quit) => v.push("--quit".to_string()),
    Some(Command::Toggle(m)) => {
      v.push("--mode".to_string());
      v.push(mode_name(m).to_string());
    }
    Some(Command::ReloadSettings) => v.push("--reload".to_string()),
    None => {}
  }
  if let Some(p) = args.parent {
    v.push("--parent".to_string());
    v.push(p.to_string());
  }
  v
}

#[cfg(test)]
mod tests {
  use super::*;

  const MODES: [Mode; 5] = [Mode::Search, Mode::Apps, Mode::Files, Mode::Actions, Mode::Clipboard];

  #[test]
  fn command_codes_round_trip() {
    for m in MODES {
      assert_eq!(
        Command::from_code(Command::Toggle(m).to_code()),
        Some(Command::Toggle(m))
      );
    }
    assert_eq!(Command::from_code(Command::Quit.to_code()), Some(Command::Quit));
    assert_eq!(
      Command::from_code(Command::ReloadSettings.to_code()),
      Some(Command::ReloadSettings)
    );
    assert_eq!(Command::from_code(5), None);
    assert_eq!(Command::from_code(usize::MAX), None);
  }

  #[test]
  fn mode_names_round_trip_and_ignore_case() {
    for m in MODES {
      assert_eq!(mode_from_name(mode_name(m)), Some(m));
    }
    assert_eq!(mode_from_name(" Apps "), Some(Mode::Apps));
    assert_eq!(mode_from_name("nope"), None);
  }

  #[test]
  fn args_parse() {
    assert_eq!(parse_args(["--toggle"]).command, Some(Command::Toggle(Mode::Search)));
    assert_eq!(
      parse_args(["--mode", "apps"]).command,
      Some(Command::Toggle(Mode::Apps))
    );
    assert_eq!(parse_args(["--quit"]).command, Some(Command::Quit));
    assert_eq!(parse_args(["--reload"]).command, Some(Command::ReloadSettings));
    let a = parse_args(["--mode", "files", "--parent", "4242"]);
    assert_eq!((a.command, a.parent), (Some(Command::Toggle(Mode::Files)), Some(4242)));
  }

  #[test]
  fn bad_args_are_ignored() {
    assert_eq!(parse_args(Vec::<String>::new()), Args::default());
    assert_eq!(parse_args(["--mode", "bogus"]).command, None);
    assert_eq!(parse_args(["--mode"]).command, None);
    assert_eq!(parse_args(["--parent", "abc"]).parent, None);
    assert_eq!(parse_args(["--parent", "0"]).parent, None);
    assert_eq!(parse_args(["--whatever", "x"]), Args::default());
  }

  #[test]
  fn spawn_args_round_trip() {
    for m in MODES {
      let a = Args {
        command: Some(Command::Toggle(m)),
        parent: Some(77),
      };
      assert_eq!(parse_args(spawn_args(a)), a);
    }
    let q = Args {
      command: Some(Command::Quit),
      parent: None,
    };
    assert_eq!(parse_args(spawn_args(q)), q);
    let r = Args {
      command: Some(Command::ReloadSettings),
      parent: None,
    };
    assert_eq!(parse_args(spawn_args(r)), r);
    assert!(spawn_args(Args::default()).is_empty());
  }
}
