#![cfg(target_os = "linux")]

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use zbus::blocking::Connection;
use zbus::zvariant::OwnedValue;

use super::{
    MediaBackend, MediaMonitorConfig, RawMediaSample, classify_media_source,
    is_ignored_mpris_bus_name,
};

const DBUS_BUS_NAME: &str = "org.freedesktop.DBus";
const DBUS_PATH: &str = "/org/freedesktop/DBus";
const DBUS_IFACE: &str = "org.freedesktop.DBus";
const DBUS_PROPS_IFACE: &str = "org.freedesktop.DBus.Properties";

const MPRIS_PREFIX: &str = "org.mpris.MediaPlayer2.";
const MPRIS_PATH: &str = "/org/mpris/MediaPlayer2";
const MPRIS_ROOT_IFACE: &str = "org.mpris.MediaPlayer2";
const MPRIS_PLAYER_IFACE: &str = "org.mpris.MediaPlayer2.Player";

const RECONNECT_BACKOFF: Duration = Duration::from_secs(10);

#[derive(Debug, Clone)]
struct CachedPlayerIdentity {
    identity: Option<String>,
    desktop_entry: Option<String>,
}

pub(super) struct LinuxMprisBackend {
    conn: Option<Connection>,
    last_connect_attempt: Option<Instant>,
    logged_unavailable: bool,
    identity_cache: HashMap<String, CachedPlayerIdentity>,
}

impl LinuxMprisBackend {
    pub fn new() -> Self {
        Self {
            conn: None,
            last_connect_attempt: None,
            logged_unavailable: false,
            identity_cache: HashMap::new(),
        }
    }

    fn ensure_connection(&mut self) -> Option<&Connection> {
        if self.conn.is_some() {
            return self.conn.as_ref();
        }
        if let Some(prev) = self.last_connect_attempt
            && prev.elapsed() < RECONNECT_BACKOFF
        {
            return None;
        }
        self.last_connect_attempt = Some(Instant::now());
        match Connection::session() {
            Ok(conn) => {
                self.logged_unavailable = false;
                self.conn = Some(conn);
                self.conn.as_ref()
            }
            Err(err) => {
                if !self.logged_unavailable {
                    tracing::debug!("MPRIS2 session D-Bus unavailable: {err}");
                    self.logged_unavailable = true;
                }
                None
            }
        }
    }
}

impl MediaBackend for LinuxMprisBackend {
    fn poll_playing(&mut self, config: MediaMonitorConfig) -> Vec<RawMediaSample> {
        if !config.is_active() {
            return Vec::new();
        }

        let bus_names = {
            let Some(conn) = self.ensure_connection() else {
                return Vec::new();
            };
            match list_mpris_bus_names(conn) {
                Ok(names) => names,
                Err(err) => {
                    tracing::debug!("MPRIS2 ListNames failed, resetting D-Bus connection: {err}");
                    self.conn = None;
                    self.identity_cache.clear();
                    return Vec::new();
                }
            }
        };

        let active_set: HashSet<&str> = bus_names.iter().map(String::as_str).collect();
        self.identity_cache
            .retain(|name, _| active_set.contains(name.as_str()));

        let Some(conn) = self.conn.clone() else {
            return Vec::new();
        };

        let mut playing = Vec::new();
        for bus_name in bus_names {
            let Some(status) = get_string_property(&conn, &bus_name, MPRIS_PLAYER_IFACE, "PlaybackStatus")
            else {
                continue;
            };
            if !status.eq_ignore_ascii_case("playing") {
                continue;
            }

            let cached = self.identity_cache.entry(bus_name.clone()).or_insert_with(|| {
                CachedPlayerIdentity {
                    identity: get_string_property(&conn, &bus_name, MPRIS_ROOT_IFACE, "Identity"),
                    desktop_entry: get_string_property(
                        &conn,
                        &bus_name,
                        MPRIS_ROOT_IFACE,
                        "DesktopEntry",
                    ),
                }
            });

            let source_kind = classify_media_source(
                &bus_name,
                cached.identity.as_deref(),
                cached.desktop_entry.as_deref(),
            );
            if !config.accepts(source_kind) {
                continue;
            }

            let player_name = cached
                .identity
                .clone()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| fallback_player_name_from_bus(&bus_name));
            let (title, artist) = get_track_metadata(&conn, &bus_name);

            playing.push(RawMediaSample {
                source_kind,
                player_name,
                title,
                artist,
            });
        }

        playing
    }
}

fn list_mpris_bus_names(conn: &Connection) -> zbus::Result<Vec<String>> {
    let msg = conn.call_method(
        Some(DBUS_BUS_NAME),
        DBUS_PATH,
        Some(DBUS_IFACE),
        "ListNames",
        &(),
    )?;
    let names: Vec<String> = msg.body().deserialize()?;
    Ok(names
        .into_iter()
        .filter(|name| name.starts_with(MPRIS_PREFIX) && !is_ignored_mpris_bus_name(name))
        .collect())
}

fn get_property(conn: &Connection, bus_name: &str, iface: &str, prop: &str) -> Option<OwnedValue> {
    let msg = conn
        .call_method(
            Some(bus_name),
            MPRIS_PATH,
            Some(DBUS_PROPS_IFACE),
            "Get",
            &(iface, prop),
        )
        .ok()?;
    msg.body().deserialize::<OwnedValue>().ok()
}

fn get_string_property(
    conn: &Connection,
    bus_name: &str,
    iface: &str,
    prop: &str,
) -> Option<String> {
    let val = get_property(conn, bus_name, iface, prop)?;
    String::try_from(val)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn get_track_metadata(conn: &Connection, bus_name: &str) -> (Option<String>, Option<String>) {
    let Some(val) = get_property(conn, bus_name, MPRIS_PLAYER_IFACE, "Metadata") else {
        return (None, None);
    };
    let Ok(map) = HashMap::<String, OwnedValue>::try_from(val) else {
        return (None, None);
    };

    let title = map
        .get("xesam:title")
        .and_then(|v| v.try_clone().ok())
        .and_then(|v| String::try_from(v).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let artist = map.get("xesam:artist").and_then(|v| {
        if let Ok(cloned) = v.try_clone()
            && let Ok(list) = Vec::<String>::try_from(cloned)
        {
            let joined = list
                .into_iter()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", ");
            if !joined.is_empty() {
                return Some(joined);
            }
        }
        v.try_clone()
            .ok()
            .and_then(|c| String::try_from(c).ok())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    });

    (title, artist)
}

fn fallback_player_name_from_bus(bus_name: &str) -> String {
    bus_name
        .strip_prefix(MPRIS_PREFIX)
        .and_then(|rest| rest.split('.').next())
        .filter(|s| !s.is_empty())
        .unwrap_or(bus_name)
        .to_string()
}
