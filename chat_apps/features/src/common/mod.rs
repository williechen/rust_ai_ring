pub mod contract;
pub mod domain;
pub mod ui;
pub mod web;

pub mod sql_mapper;

#[cfg(not(target_arch = "wasm32"))]
pub mod database;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod admin_access;
#[cfg(all(not(target_arch = "wasm32"), feature = "ssr"))]
pub(crate) mod admin_web;
#[cfg(not(target_arch = "wasm32"))]
pub mod member_access;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod room_categories;
pub mod room_presence;
