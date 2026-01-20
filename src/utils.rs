use std::io::{self, Write};

/// RAII guard that waits for Enter key on drop.
/// Create at the start of main() to keep console open after execution.
pub struct ExitGuard;

impl ExitGuard {
    pub fn new() -> Self {
        Self
    }
}

impl Drop for ExitGuard {
    fn drop(&mut self) {
        println!();
        print!("Press Enter to exit...");
        let _ = io::stdout().flush();
        let _ = io::stdin().read_line(&mut String::new());
    }
}
