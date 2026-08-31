// Copyright 2023 Google LLC
// Modified 2026 by Jon Page: reject updates on the single-sided direct target.
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0

use wasefire_board_api::transfer::Api;
use wasefire_error::{Code, Error};
#[cfg(not(feature = "board-supermini-direct"))]
use wasefire_sync::TakeCell;

#[cfg(not(feature = "board-supermini-direct"))]
use crate::storage::{Storage, StorageWriter};

pub enum Impl {}

#[cfg(not(feature = "board-supermini-direct"))]
impl Api for Impl {
    const CHUNK_SIZE: usize = crate::storage::PAGE_SIZE;

    fn start(dry_run: bool) -> Result<usize, Error> {
        STATE.with(|state| state.start(dry_run))
    }

    fn erase() -> Result<(), Error> {
        STATE.with(|state| state.erase())
    }

    fn write(chunk: &[u8]) -> Result<(), Error> {
        STATE.with(|state| state.write(chunk))
    }

    fn finish() -> Result<(), Error> {
        STATE.with(|state| {
            let dry_run = state.dry_run()?;
            state.finish()?;
            if dry_run { Ok(()) } else { super::reboot() }
        })
    }
}

#[cfg(feature = "board-supermini-direct")]
impl Api for Impl {
    const CHUNK_SIZE: usize = crate::storage::PAGE_SIZE;

    fn start(_: bool) -> Result<usize, Error> {
        Err(Error::world(Code::NotEnough))
    }

    fn erase() -> Result<(), Error> {
        Err(Error::world(Code::NotEnough))
    }

    fn write(_: &[u8]) -> Result<(), Error> {
        Err(Error::world(Code::NotEnough))
    }

    fn finish() -> Result<(), Error> {
        Err(Error::world(Code::NotEnough))
    }
}

#[cfg(not(feature = "board-supermini-direct"))]
pub fn init(storage: Storage) {
    STATE.put(StorageWriter::new(storage));
}

#[cfg(not(feature = "board-supermini-direct"))]
static STATE: TakeCell<StorageWriter> = TakeCell::new(None);
