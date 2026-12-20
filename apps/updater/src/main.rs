//! The launcher updater.
//!
//! The updater is started by the launcher when a new release has been
//! downloaded and verified. It installs the release over the running
//! installation, starts the new launcher, and rolls the installation back
//! when the new version does not come up.
//!
//! Usage:
//!
//! ```text
//! gta6rp-updater --request <path to the handoff request>
//! gta6rp-updater --recover
//! ```
//!
//! The recovery mode restores an installation whose update was interrupted:
//! the files the journal of the update describes are taken from the backup
//! area, and the launcher is started again.

mod flow;
mod package;

use std::path::PathBuf;
use std::process::ExitCode;

/// The argument that points to the handoff request.
const REQUEST_FLAG: &str = "--request";
/// The argument that asks for the recovery of an interrupted update.
const RECOVER_FLAG: &str = "--recover";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if is_recover(&arguments) {
        return match flow::recover_install() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("the launcher recovery failed: {error}");
                ExitCode::FAILURE
            }
        };
    }

    let Some(request_path) = request_path(&arguments) else {
        eprintln!("usage: gta6rp-updater {REQUEST_FLAG} <path>");
        return ExitCode::from(2);
    };

    match flow::run(&request_path) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("the launcher update failed: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Whether the recovery of an interrupted update was asked for.
fn is_recover(arguments: &[String]) -> bool {
    arguments.iter().any(|argument| argument == RECOVER_FLAG)
}

/// The path of the handoff request from the command line.
fn request_path(arguments: &[String]) -> Option<PathBuf> {
    let mut iterator = arguments.iter();
    while let Some(argument) = iterator.next() {
        if argument == REQUEST_FLAG {
            return iterator.next().map(PathBuf::from);
        }
        if let Some(value) = argument.strip_prefix(&format!("{REQUEST_FLAG}=")) {
            return Some(PathBuf::from(value));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{is_recover, request_path};

    #[test]
    fn reads_the_request_path_from_the_arguments() {
        assert_eq!(
            request_path(&["--request".to_owned(), "/tmp/request.json".to_owned()]),
            Some("/tmp/request.json".into())
        );
        assert_eq!(
            request_path(&["--request=/tmp/request.json".to_owned()]),
            Some("/tmp/request.json".into())
        );
        assert_eq!(request_path(&[]), None);
        assert_eq!(request_path(&["--other".to_owned()]), None);
    }

    #[test]
    fn the_recovery_flag_is_recognized() {
        assert!(is_recover(&["--recover".to_owned()]));
        assert!(!is_recover(&[
            "--request".to_owned(),
            "/tmp/request.json".to_owned()
        ]));
    }
}
