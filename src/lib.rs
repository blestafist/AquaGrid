#[cfg(not(target_arch = "wasm32"))]
mod generator;
mod history;
pub mod io;
mod model;
mod play;
mod rules;
#[cfg(not(target_arch = "wasm32"))]
pub mod server;
mod solver;
mod view;
