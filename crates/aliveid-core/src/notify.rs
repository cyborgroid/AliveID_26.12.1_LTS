//! Desktop notifications (org.freedesktop.Notifications).

use anyhow::Result;
use std::collections::HashMap;
use zbus::blocking::Connection;
use zbus::zvariant::Value;

pub fn send(summary: &str, body: &str, icon: &str) -> Result<u32> {
    let conn = Connection::session()?;
    let hints: HashMap<&str, Value> = HashMap::new();
    let actions: Vec<&str> = vec![];
    let reply = conn.call_method(
        Some("org.freedesktop.Notifications"),
        "/org/freedesktop/Notifications",
        Some("org.freedesktop.Notifications"),
        "Notify",
        &(
            "AliveID OS",
            0u32,
            icon,
            summary,
            body,
            actions,
            hints,
            -1i32,
        ),
    )?;
    Ok(reply.body().deserialize()?)
}
