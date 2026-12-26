//! Indexed dots shared by the window, pictograms and low-poly instruments.
//! Coordinates are logical dots; only the final view applies the RGB palette.
pub mod art;
pub mod badge;
pub mod mesh;
pub mod paint;
pub mod palette;
pub mod screen;
pub mod signs;
pub mod solids;
pub mod toys;
pub mod view;

#[cfg(test)]
mod tests;
