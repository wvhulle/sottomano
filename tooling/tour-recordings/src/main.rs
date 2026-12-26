use std::{
    env,
    ffi::OsStr,
    io, iter,
    num::NonZeroUsize,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
    process::{Command, ExitStatus},
    sync::atomic::{AtomicUsize, Ordering},
    thread,
    time::Instant,
};

use clap::{Args, Parser, Subcommand, ValueEnum};
use sottomano_widget_scenes::{scripted_session::ColorMode, showcase_program::booting_clock};

use crate::demo_script::{DEMOS, Demo};

mod animation_recording;
mod demo_script;
mod recording_still;

const WORKSPACE_ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const RECORDINGS_DIRECTORY: &str = "recordings";
const RECORDING_EXTENSION: &str = "webp";

const LAVAPIPE_THREADS_VARIABLE: &str = "LP_NUM_THREADS";
const LAVAPIPE_THREADS_PER_DEMO: usize = 4;
const ICED_TEST_BACKEND_VARIABLE: &str = "ICED_TEST_BACKEND";
const RECORDING_BACKEND: &str = "wgpu";
const RENDER_IN_THIS_PROCESS_COMMAND: &str = "render-in-this-process";

#[derive(Debug, Parser)]
#[command(
    name = "record",
    about = "Render the tour recordings of sottomano into recordings/."
)]
struct CommandLine {
    #[command(subcommand)]
    recorder_command: RecorderCommand,
}

#[derive(Debug, Subcommand)]
enum RecorderCommand {
    #[command(about = "Print every demo with the scene it records.")]
    List,
    #[command(about = "Render demos, each in a child process of its own.")]
    Render {
        #[arg(help = "Render only these demos; all demos when none are named.")]
        demo_names: Vec<String>,
        #[arg(
            long,
            default_value_t = default_render_jobs(),
            help = "How many demos to render at the same time, by default one per four cores. \
                    Each demo buffers its frames, up to 2 GB."
        )]
        jobs: NonZeroUsize,
        #[command(flatten)]
        output_directory: OutputDirectory,
    },
    #[command(hide = true)]
    RenderInThisProcess {
        demo_name: String,
        #[arg(long, value_enum)]
        scheme: RecordedScheme,
        #[command(flatten)]
        output_directory: OutputDirectory,
    },
}

#[derive(Debug, Args)]
struct OutputDirectory {
    #[arg(
        long = "output",
        default_value = WORKSPACE_ROOT,
        help = "Directory to write recordings/ into."
    )]
    path: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum RecordedScheme {
    Dark,
    Light,
}

const RECORDED_SCHEMES: [RecordedScheme; 2] = [RecordedScheme::Dark, RecordedScheme::Light];

impl RecordedScheme {
    pub(crate) const fn directory_name(self) -> &'static str {
        match self {
            RecordedScheme::Dark => "dark",
            RecordedScheme::Light => "light",
        }
    }
}

impl From<RecordedScheme> for ColorMode {
    fn from(scheme: RecordedScheme) -> Self {
        match scheme {
            RecordedScheme::Dark => ColorMode::Dark,
            RecordedScheme::Light => ColorMode::Light,
        }
    }
}

#[derive(Clone, Copy)]
struct SchemedDemo {
    demo: &'static Demo,
    scheme: RecordedScheme,
}

fn default_render_jobs() -> NonZeroUsize {
    let available_cores =
        thread::available_parallelism().expect("the number of available cores is queryable");
    NonZeroUsize::new(available_cores.get() / LAVAPIPE_THREADS_PER_DEMO)
        .unwrap_or(NonZeroUsize::MIN)
}

#[derive(Debug, thiserror::Error)]
enum RecorderFailure {
    #[error("no demo is named {0}")]
    UnknownDemo(String),
    #[error("demos failed to render: {}", .0.join(", "))]
    DemosFailed(Vec<&'static str>),
    #[error("resolving the output directory: {0}")]
    OutputDirectory(#[source] io::Error),
}

#[derive(Debug, thiserror::Error)]
enum ChildRenderFailure {
    #[error("cannot start the renderer: {0}")]
    Spawn(#[from] io::Error),
    #[error("{status}\n{stderr}")]
    Exited { status: ExitStatus, stderr: String },
}

fn select_demos(demo_names: &[String]) -> Result<Vec<&'static Demo>, RecorderFailure> {
    if let Some(unknown_name) = demo_names
        .iter()
        .find(|demo_name| DEMOS.iter().all(|demo| demo.name != demo_name.as_str()))
    {
        return Err(RecorderFailure::UnknownDemo(unknown_name.clone()));
    }
    Ok(DEMOS
        .iter()
        .filter(|demo| {
            demo_names.is_empty() || demo_names.iter().any(|demo_name| demo.name == demo_name)
        })
        .collect())
}

fn render_in_child_process(
    schemed_demo: SchemedDemo,
    output: &Path,
) -> Result<(), ChildRenderFailure> {
    let child_output = Command::new(env::current_exe()?)
        .arg(RENDER_IN_THIS_PROCESS_COMMAND)
        .arg(schemed_demo.demo.name)
        .arg("--scheme")
        .arg(schemed_demo.scheme.directory_name())
        .arg("--output")
        .arg(output)
        .env(
            LAVAPIPE_THREADS_VARIABLE,
            LAVAPIPE_THREADS_PER_DEMO.to_string(),
        )
        .env(ICED_TEST_BACKEND_VARIABLE, RECORDING_BACKEND)
        .output()?;
    if child_output.status.success() {
        Ok(())
    } else {
        Err(ChildRenderFailure::Exited {
            status: child_output.status,
            stderr: OsStr::from_bytes(&child_output.stderr)
                .display()
                .to_string(),
        })
    }
}

fn render_demos(
    demos: &[SchemedDemo],
    jobs: NonZeroUsize,
    output: &Path,
) -> Result<(), RecorderFailure> {
    let next_demo_position = AtomicUsize::new(0);
    let finished_demo_count = AtomicUsize::new(0);
    let run_started = Instant::now();
    let render_queued_demos = || {
        iter::from_fn(|| demos.get(next_demo_position.fetch_add(1, Ordering::Relaxed)))
            .filter_map(|schemed_demo| {
                let demo_started = Instant::now();
                let render_outcome = render_in_child_process(*schemed_demo, output);
                let scheme_name = schemed_demo.scheme.directory_name();
                let demo = schemed_demo.demo;
                let finished = finished_demo_count.fetch_add(1, Ordering::Relaxed) + 1;
                match render_outcome {
                    Ok(()) => {
                        eprintln!(
                            "[{finished}/{}] {} {scheme_name} recorded in {:.1}s",
                            demos.len(),
                            demo.name,
                            seconds_since(demo_started)
                        );
                        None
                    }
                    Err(failure_report) => {
                        eprintln!(
                            "[{finished}/{}] {} {scheme_name} failed: {failure_report}",
                            demos.len(),
                            demo.name
                        );
                        Some(demo.name)
                    }
                }
            })
            .collect::<Vec<_>>()
    };
    let failed_demos: Vec<&'static str> = thread::scope(|scope| {
        let workers: Vec<_> = (0..jobs.get())
            .map(|_| scope.spawn(render_queued_demos))
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().expect("render workers do not panic"))
            .collect()
    });
    if !failed_demos.is_empty() {
        return Err(RecorderFailure::DemosFailed(failed_demos));
    }
    eprintln!(
        "recorded {} recordings in {:.0}s",
        demos.len(),
        seconds_since(run_started)
    );
    Ok(())
}

fn print_preview_commands(demos: &[&Demo], output_root: &Path) -> Result<(), RecorderFailure> {
    let output_root = output_root
        .canonicalize()
        .map_err(RecorderFailure::OutputDirectory)?;
    demos.iter().for_each(|demo| {
        println!(
            "xdg-open {}",
            animation_recording::animation_path(&output_root, demo.name, RecordedScheme::Dark)
                .display()
        );
    });
    Ok(())
}

fn seconds_since(started: Instant) -> f32 {
    Instant::now()
        .checked_duration_since(started)
        .expect("the monotonic clock does not run backwards")
        .as_secs_f32()
}

fn main() -> Result<(), RecorderFailure> {
    match CommandLine::parse().recorder_command {
        RecorderCommand::List => {
            DEMOS
                .iter()
                .for_each(|demo| println!("{:<32} {}", demo.name, demo.scene.name));
            Ok(())
        }
        RecorderCommand::Render {
            demo_names,
            jobs,
            output_directory,
        } => {
            let selected_demos = select_demos(&demo_names)?;
            let schemed_demos: Vec<SchemedDemo> = selected_demos
                .iter()
                .flat_map(|demo| RECORDED_SCHEMES.map(|scheme| SchemedDemo { demo, scheme }))
                .collect();
            render_demos(&schemed_demos, jobs, &output_directory.path)?;
            print_preview_commands(&selected_demos, &output_directory.path)
        }
        RecorderCommand::RenderInThisProcess {
            demo_name,
            scheme,
            output_directory,
        } => {
            select_demos(&[demo_name])?.iter().for_each(|demo| {
                animation_recording::record(demo, booting_clock(), scheme, &output_directory.path);
            });
            Ok(())
        }
    }
}
