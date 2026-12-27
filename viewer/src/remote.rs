use std::io;
use std::os::unix::net::UnixDatagram;
use std::path::{Path, PathBuf};

use bevy::prelude::*;

use crate::{EXPRESSIONS, Pose};

#[derive(Resource)]
pub struct Remote(UnixDatagram);

pub fn address() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR").map_or_else(std::env::temp_dir, PathBuf::from).join("foundry-viewer.sock")
}

pub fn send(address: &Path, expression: usize) -> io::Result<()> {
    UnixDatagram::unbound()?.send_to(EXPRESSIONS[expression].as_bytes(), address).map(drop)
}

impl Remote {
    pub fn open(address: &Path) -> io::Result<Self> {
        match std::fs::remove_file(address) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        let socket = UnixDatagram::bind(address)?;
        socket.set_nonblocking(true)?;
        Ok(Self(socket))
    }
}

pub fn listen(remote: Res<Remote>, mut pose: ResMut<Pose>) {
    let mut message = [0; 32];
    while let Ok(length) = remote.0.recv(&mut message) {
        if let Some(expression) = EXPRESSIONS.iter().position(|name| name.as_bytes() == &message[..length]) {
            info!("expression: {}", EXPRESSIONS[expression]);
            pose.expression = expression;
        }
    }
}
