use std::process::ExitCode;

fn main() -> Result<ExitCode, sottomano::ShellFailure> {
    sottomano::run_shell()
}
