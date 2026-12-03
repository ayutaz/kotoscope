//! KotoScope TSF text input processor (`kotoscope_tip.dll`).
//!
//! The DLL is loaded into every application process (including AppContainer apps), so it stays
//! thin: conversion, dictionaries and learning live in `kotoscope-server.exe`, reached over a
//! per-user named pipe (ADR-0007). This crate is split into:
//! - platform-independent logic, unit-tested on every OS: [`keymap`], [`field`], [`composition`],
//!   [`mode`], [`candidates`], [`registration`], [`app`], [`keyflow`], [`guids`];
//! - the Win32/COM layer in `tsf` (Windows only).

pub mod app;
pub mod candidates;
pub mod composition;
pub mod field;
pub mod guids;
pub mod keyflow;
pub mod keymap;
pub mod mode;
pub mod registration;

#[cfg(windows)]
mod tsf;
