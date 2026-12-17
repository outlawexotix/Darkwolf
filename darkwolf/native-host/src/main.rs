use darkwolf_native_probe::{read_frame, response, valid_arguments, write_frame};
use std::io;

fn run() -> io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !valid_arguments(&args) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "unexpected origin",
        ));
    }
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut input = stdin.lock();
    let mut output = stdout.lock();
    while let Some(frame) = read_frame(&mut input)? {
        let reply = response(&frame)?;
        write_frame(&mut output, &reply)?;
    }
    Ok(())
}

fn main() {
    if run().is_err() {
        // Keep stdout exclusively reserved for framed messages.
        std::process::exit(1);
    }
}
