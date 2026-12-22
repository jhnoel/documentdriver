//! Command sdkworker is an experiment (docs/rust-sdk-native.md, section 3):
//! the program's command lines answered over pipes, many or one per
//! process. Nothing ships it, and the program does not have it.
//!
//!     sdkworker [--one] [--same-thread] [--launch PROGRAM]
//!
//! A request on stdin is a count and that many strings, the first the
//! working directory and the rest the command line; an answer on stdout is
//! the exit code and two strings, what the program printed. Counts, codes
//! and lengths are 32-bit little-endian. `-` cannot stand for stdin here. A
//! request gets a thread of its own, or with --same-thread shares one, which
//! keeps the caches of the crates; with --one the process answers one.
//! With --launch it runs PROGRAM for each request and holds no document:
//! it only starts processes in place of a host whose own memory makes that
//! slow.
#![forbid(unsafe_code)]

use std::io::{self, Read, Write};
use std::rc::Rc;

/// The stack of the thread a command runs on, as in the program.
const STACK: usize = 256 << 20;

/// The program, as crates/documentdriver builds it.
fn program() -> cli::Program {
    let apps = [docx_cli::app("0.0.0"), pptx_cli::app("0.0.0"), xlsx_cli::app("0.0.0"), vsdx_cli::app("0.0.0")];
    let recognise = |path: &str| opc::recognise(path).map_err(|e| cli::wrap(cli::CODE_USAGE, "", e));
    cli::Program { apps: apps.into_iter().map(Rc::unwrap_or_clone).collect(), recognise: Rc::new(recognise) }
}

/// Reads one number.
fn number(r: &mut dyn Read) -> io::Result<usize> {
    let mut b = [0; 4];
    r.read_exact(&mut b)?;
    Ok(u32::from_le_bytes(b) as usize)
}

/// Reads one string.
fn string(r: &mut dyn Read) -> io::Result<String> {
    let n = number(r)?;
    let mut b = Vec::new();
    r.take(n as u64).read_to_end(&mut b)?;
    if b.len() != n {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    String::from_utf8(b).map_err(io::Error::other)
}

/// Reads one request; None at the end of the input.
fn request(r: &mut dyn Read) -> io::Result<Option<Vec<String>>> {
    let n = match number(r) {
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        n => n?,
    };
    (0..n).map(|_| string(r)).collect::<io::Result<_>>().map(Some)
}

/// Answers one request with program and reports whether it did.
fn answer(program: &cli::Program, request: &[String]) -> io::Result<()> {
    let (Some(dir), args) = (request.first(), request.get(1..).unwrap_or(&[])) else {
        return Err(io::ErrorKind::InvalidInput.into());
    };
    std::env::set_current_dir(dir)?;
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = program.run(args, &mut out, &mut err);
    reply(code as u32, out, err)
}

/// Runs binary for one request in a process of its own.
fn launch(binary: &str, request: &[String]) -> io::Result<()> {
    let (Some(dir), args) = (request.first(), request.get(1..).unwrap_or(&[])) else {
        return Err(io::ErrorKind::InvalidInput.into());
    };
    let done = std::process::Command::new(binary).args(args).current_dir(dir).stdin(std::process::Stdio::null()).output()?;
    reply(done.status.code().unwrap_or(-1) as u32, done.stdout, done.stderr)
}

/// Writes one answer.
fn reply(code: u32, out: Vec<u8>, err: Vec<u8>) -> io::Result<()> {
    let mut b = code.to_le_bytes().to_vec();
    for s in [out, err] {
        b.extend((s.len() as u32).to_le_bytes());
        b.extend(s);
    }
    let mut stdout = io::stdout().lock();
    stdout.write_all(&b)?;
    stdout.flush()
}

/// Runs f on a thread with the program's stack.
fn on_stack(f: impl FnOnce() -> io::Result<()> + Send + 'static) -> io::Result<()> {
    let thread = std::thread::Builder::new().stack_size(STACK).spawn(f)?;
    thread.join().unwrap_or_else(|_| Err(io::Error::other("the command panicked")))
}

/// Answers requests until the input ends, or one.
fn main() -> io::Result<()> {
    let has = |flag: &str| std::env::args().any(|a| a == flag);
    if has("--launch") {
        let binary = std::env::args().skip_while(|a| a != "--launch").nth(1).unwrap_or_default();
        while let Some(r) = request(&mut io::stdin().lock())? {
            launch(&binary, &r)?;
        }
        return Ok(());
    }
    let one = has("--one");
    if one || has("--same-thread") {
        return on_stack(move || {
            let program = program();
            while let Some(r) = request(&mut io::stdin().lock())? {
                answer(&program, &r)?;
                if one {
                    break;
                }
            }
            Ok(())
        });
    }
    while let Some(r) = request(&mut io::stdin().lock())? {
        on_stack(move || answer(&program(), &r))?;
    }
    Ok(())
}
