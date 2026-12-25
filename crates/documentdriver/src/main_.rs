use crate::stdio;
use gostd::errors::PathError;
use std::rc::Rc;

/// version is the release this binary is built as. A release build sets
/// DOCUMENTDRIVER_VERSION in the compiler's environment; a plain build is
/// 0.0.0.
pub(crate) const VERSION: &str = match option_env!("DOCUMENTDRIVER_VERSION") {
    Some(v) => v,
    None => "0.0.0",
};

/// The stack the program runs on, whatever limit its caller set: the tree
/// walks recurse to the depth limits of the parsers. The system commits
/// only what is used.
const STACK: usize = 256 << 20;

/// The exit code of a crash, Go's for a panic.
const EXIT_PANIC: i32 = 2;

/// Gives the program what WASI does not: the working directory, which its
/// host names in $PWD, as Go's runtime takes it; and the exit code of a
/// crash, since a panic there ends in a trap, with no unwinding.
#[cfg(target_os = "wasi")]
fn prepare() {
    if let Some(dir) = std::env::var_os("PWD") {
        // A directory that is not there leaves the root, and names in it are then not found.
        drop(std::env::set_current_dir(dir));
    }
    let says = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        says(p);
        std::process::exit(EXIT_PANIC)
    }));
}

/// main runs the program and exits with its code.
pub(crate) fn main() {
    #[cfg(target_os = "wasi")]
    prepare();
    let code = match std::thread::Builder::new().stack_size(STACK).spawn(run) {
        // The panic hook has already said what went wrong.
        Ok(program) => program.join().unwrap_or(EXIT_PANIC),
        Err(_) => run(),
    };
    std::process::exit(code)
}

/// Runs the command line and returns the exit code.
fn run() -> i32 {
    program().run(
        &gostd::os::args(),
        &mut stdio::stdout(),
        &mut stdio::stderr(),
    ) as i32
}

#[cfg(not(any(feature = "docx", feature = "pptx", feature = "xlsx", feature = "vsdx")))]
compile_error!("the program needs a format: docx, pptx, xlsx or vsdx");

/// program returns the program: its formats and how a document's
/// format is recognised.
pub(crate) fn program() -> cli::Program {
    let apps = [
        #[cfg(feature = "docx")]
        docx_cli::app(VERSION),
        #[cfg(feature = "pptx")]
        pptx_cli::app(VERSION),
        #[cfg(feature = "xlsx")]
        xlsx_cli::app(VERSION),
        #[cfg(feature = "vsdx")]
        vsdx_cli::app(VERSION),
    ];
    cli::Program {
        apps: apps.into_iter().map(Rc::unwrap_or_clone).collect(),
        recognise: Rc::new(recognise),
    }
}

/// recognise is opc.Recognise with its failures as the contract's errors:
/// a file that cannot be read is io, one that is not a usable package is
/// invalid_document, as every format gives it, and a usable one whose
/// format cannot be stated is usage, because the remedy is on the command
/// line.
pub(crate) fn recognise(path: &str) -> gostd::Result<String> {
    opc::recognise(path).map_err(|e| {
        if e.find::<PathError>().is_some() {
            return cli::err!(cli::CODE_IO, "", "read the document: {e}").into();
        }
        let unrecognised = e.find::<opc::UnrecognisedError>().is_some();
        cli::wrap(
            if unrecognised {
                cli::CODE_USAGE
            } else {
                cli::CODE_INVALID_DOCUMENT
            },
            "",
            e,
        )
    })
}
