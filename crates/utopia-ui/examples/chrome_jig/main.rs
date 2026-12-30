#![allow(unexpected_cfgs, clippy::disallowed_methods)]

#[cfg(target_os = "macos")]
mod blocks;
#[cfg(target_os = "macos")]
mod controls;
#[cfg(target_os = "macos")]
mod deck;
#[cfg(target_os = "macos")]
mod look;
#[cfg(target_os = "macos")]
mod native;
#[cfg(target_os = "macos")]
mod pages;
#[cfg(target_os = "macos")]
mod preview;
#[cfg(target_os = "macos")]
mod run;
#[cfg(target_os = "macos")]
mod turned;

fn main() {
    #[cfg(target_os = "macos")]
    run::run();
    #[cfg(not(target_os = "macos"))]
    eprintln!("the chrome jig needs macOS");
}
