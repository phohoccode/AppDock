//! AppDock Desktop GUI library exposing testable backend/state modules and `eframe::App`.

pub mod backend;
pub mod i18n;
pub mod icons;
pub mod state;
pub mod theme;
pub mod ui_kit;
pub mod views;

pub use views::AppDockApp;
