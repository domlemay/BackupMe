//! Client du service, utilisé par la fenêtre et par la ligne de commande.

use crate::{
    endpoint,
    protocol::{Command, Request, Response, VERSION},
};
use interprocess::local_socket::{prelude::*, Stream};
use std::io::{self, BufRead, BufReader, Write};

/// Envoie une commande et attend la réponse. Bloquant.
pub fn call(command: Command) -> io::Result<Response> {
    let conn = Stream::connect(endpoint::name()?)?;
    // Un autre programme pourrait prendre l'adresse du service quand il est
    // arrêté, pour recevoir les clés à sa place.
    if !backupme_account::is_trusted_server(&conn)? {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let mut conn = BufReader::new(conn);
    let mut line = serde_json::to_vec(&Request {
        version: VERSION,
        command,
    })?;
    line.push(b'\n');
    conn.get_mut().write_all(&line)?;
    let mut answer = String::new();
    if conn.read_line(&mut answer)? == 0 {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(serde_json::from_str(&answer)?)
}
