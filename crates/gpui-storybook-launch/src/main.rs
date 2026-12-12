use gpui_storybook_launch::{FAKELAND_ENV_VAR, LaunchCommand, LaunchOptions};
use std::{ffi::OsString, process::ExitCode};

fn main() -> ExitCode {
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    if args
        .iter()
        .take_while(|arg| *arg != "--")
        .any(|arg| arg == "--help" || arg == "-h")
    {
        print_usage();
        return ExitCode::SUCCESS;
    }
    match parse_args(args)
        .and_then(|(command, options)| gpui_storybook_launch::run(&command, &options))
    {
        Ok(status) => ExitCode::from(status.code().unwrap_or(1).try_into().unwrap_or(1)),
        Err(error) => {
            eprintln!("gpui-storybook-launch: {error}");
            ExitCode::FAILURE
        },
    }
}

fn parse_args(
    args: impl IntoIterator<Item = OsString>,
) -> std::io::Result<(LaunchCommand, LaunchOptions)> {
    let mut args = args.into_iter();
    let mut options = LaunchOptions::default();

    while let Some(arg) = args.next() {
        if arg == "--" {
            let program = args
                .next()
                .ok_or_else(|| std::io::Error::other("missing child command after `--`"))?;
            return Ok((LaunchCommand::new(program, args), options));
        } else if arg == "--fakeland" {
            let path = args
                .next()
                .filter(|path| !path.is_empty() && path != "--")
                .ok_or_else(|| std::io::Error::other("--fakeland requires an executable path"))?;
            options.fakeland = Some(path);
        } else {
            return Err(std::io::Error::other(format!(
                "unexpected launcher argument `{}`; put the child command after `--`",
                arg.to_string_lossy()
            )));
        }
    }
    Err(std::io::Error::other("missing child command after `--`"))
}

fn print_usage() {
    println!(
        "Run a command in a private headless Fakeland session.\n\nUsage: gpui-storybook-launch [--fakeland PATH] -- COMMAND [ARGS...]\n\nEnvironment:\n  {FAKELAND_ENV_VAR}  Override the Fakeland executable"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_fakeland_path_does_not_consume_the_child_separator() {
        for args in [
            vec!["--fakeland"],
            vec!["--fakeland", "--", "cargo", "run"],
            vec!["--fakeland", "", "--", "cargo"],
        ] {
            let error = parse_args(args.into_iter().map(OsString::from)).unwrap_err();
            assert_eq!(error.to_string(), "--fakeland requires an executable path");
        }
    }

    #[test]
    fn parser_keeps_child_arguments_after_separator() {
        let (command, options) = parse_args([
            OsString::from("--fakeland"),
            OsString::from("/tmp/fakeland"),
            OsString::from("--"),
            OsString::from("cargo"),
            OsString::from("run"),
            OsString::from("--features"),
            OsString::from("mcp"),
        ])
        .expect("arguments should parse");
        assert_eq!(command.program(), "cargo");
        assert_eq!(command.args(), ["run", "--features", "mcp"]);
        assert_eq!(
            options.fakeland.as_deref(),
            Some(OsString::from("/tmp/fakeland").as_os_str())
        );
    }
}
