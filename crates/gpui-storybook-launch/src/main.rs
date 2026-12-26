use gpui_storybook_launch::{FAKELAND_ENV_VAR, LaunchCommand, LaunchOptions};
use std::{ffi::OsString, io, process::ExitCode};

fn main() -> ExitCode {
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    match run(&args) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("gpui-storybook-launch: {error}");
            ExitCode::FAILURE
        },
    }
}

fn run(args: &[OsString]) -> io::Result<ExitCode> {
    let Some((command, options)) = parse_args(args)? else {
        print_usage();
        return Ok(ExitCode::SUCCESS);
    };
    let status = gpui_storybook_launch::run(&command, &options)?;
    Ok(ExitCode::from(
        status.code().unwrap_or(1).try_into().unwrap_or(1),
    ))
}

fn parse_args(args: &[OsString]) -> io::Result<Option<(LaunchCommand, LaunchOptions)>> {
    let (launcher, child) = args.split_once(|arg| arg == "--").unwrap_or((args, &[]));
    if launcher.iter().any(|arg| arg == "--help" || arg == "-h") {
        return Ok(None);
    }

    let mut args = launcher.iter();
    let mut options = LaunchOptions::default();

    while let Some(arg) = args.next() {
        if arg == "--fakeland" {
            let path = args
                .next()
                .filter(|path| !path.is_empty())
                .ok_or_else(|| io::Error::other("--fakeland requires an executable path"))?;
            options.fakeland = Some(path.clone());
        } else {
            return Err(io::Error::other(format!(
                "unexpected launcher argument `{}`; put the child command after `--`",
                arg.to_string_lossy()
            )));
        }
    }
    let (program, args) = child
        .split_first()
        .filter(|(program, _)| !program.is_empty())
        .ok_or_else(|| io::Error::other("missing child command after `--`"))?;
    Ok(Some((LaunchCommand::new(program, args), options)))
}

fn print_usage() {
    println!(
        "Run a command in a private headless Fakeland session.\n\nUsage: gpui-storybook-launch [--fakeland PATH] -- COMMAND [ARGS...]\n\nEnvironment:\n  {FAKELAND_ENV_VAR}  Override the Fakeland executable"
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::ffi::OsStringExt as _;

    #[test]
    fn missing_fakeland_path_does_not_consume_the_child_separator() {
        for args in [
            vec!["--fakeland"],
            vec!["--fakeland", "--", "cargo", "run"],
            vec!["--fakeland", "", "--", "cargo"],
        ] {
            let args = args.into_iter().map(OsString::from).collect::<Vec<_>>();
            let error = parse_args(&args).unwrap_err();
            assert_eq!(error.to_string(), "--fakeland requires an executable path");
        }
    }

    #[test]
    fn parser_keeps_child_arguments_after_separator() {
        let args = [
            OsString::from("--fakeland"),
            OsString::from("/tmp/fakeland"),
            OsString::from("--"),
            OsString::from("cargo"),
            OsString::from("run"),
            OsString::from("--features"),
            OsString::from("mcp"),
            OsString::from("--"),
            OsString::from("--help"),
            OsString::new(),
            OsString::from_vec(vec![0xff]),
        ];
        let (command, options) = parse_args(&args)
            .expect("arguments should parse")
            .expect("child help is not launcher help");
        assert_eq!(command.program(), "cargo");
        assert_eq!(command.args(), &args[4..]);
        assert_eq!(
            options.fakeland.as_deref(),
            Some(OsString::from("/tmp/fakeland").as_os_str())
        );
    }
}
