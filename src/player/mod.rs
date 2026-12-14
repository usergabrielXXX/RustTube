// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::{comando, erro::Erro};

mod controle;
mod eventos;
mod processo;
#[cfg(test)]
mod testes;

pub(crate) use self::controle::*;
pub(crate) use self::eventos::*;
pub(crate) use self::processo::*;
