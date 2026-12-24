mod background;
mod dialogs;
mod file_actions;
mod folder;
mod launch;
mod overview;
mod recovery;
mod review;
mod save;
mod search;
mod session;
mod state;
mod tab;
mod tabs;
mod ui;

#[cfg(test)]
mod tests;

pub(crate) use launch::run;
