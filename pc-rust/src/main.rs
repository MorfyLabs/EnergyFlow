#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod win;

#[cfg(windows)]
fn main() {
    win::principal();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Este programa é só para o Windows. No Linux: cargo test, e os exemplos desenham as telas.");
}
