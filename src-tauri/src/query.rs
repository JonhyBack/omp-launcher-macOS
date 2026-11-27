use actix_web::web::Buf;
use byteorder::{LittleEndian, ReadBytesExt};
use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::net::{Ipv4Addr, SocketAddr, UdpSocket as StdUdpSocket};
use std::sync::Mutex;
use std::time::Duration;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::net::{lookup_host, UdpSocket as TokioUdpSocket};
use tokio::time::timeout_at;
use tokio::time::Instant;

use crate::{constants::*, errors::*, helpers};

#[derive(Clone, PartialEq)]
struct QueryParams {
    info: bool,
    extra_info: bool,
    players: bool,
    rules: bool,
    ping: bool,
}

struct RateLimitEntry {
    timestamp: u64,
    params: QueryParams,
}

static OMP_EXTRA_INFO_LAST_UPDATE_LIST: Lazy<Mutex<HashMap<String, u64>>> =
    Lazy::new(|| Mutex::new(HashMap::new()));

static QUERY_RATE_LIMIT_LIST: Lazy<Mutex<HashMap<String, RateLimitEntry>>> =
    Lazy::new(|| Mutex::new(HashMap::new()));

static CACHED_QUERY: Lazy<tokio::sync::Mutex<Option<(Query, String)>>> =
    Lazy::new(|| tokio::sync::Mutex::new(None));

pub struct Query {
    address: Ipv4Addr,
    port: i32,
    socket: QuerySocket,
}

enum QuerySocket {
    Tokio(TokioUdpSocket),
    Blocking(StdUdpSocket),
}

#[derive(Serialize, Deserialize, Default)]
pub struct InfoPacket {
    pub password: bool,
    pub players: u16,
    pub max_players: u16,
    pub hostname: String,
    pub gamemode: String,
    pub language: String,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Player {
    pub name: String,
    pub score: i32,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct ExtraInfoPacket {
    pub discord_link: String,
    pub light_banner_url: String,
    pub dark_banner_url: String,
    pub logo_url: String,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct ServerQueryResponse {
    pub info: Option<String>,
    pub extra_info: Option<String>,
    pub players: Option<String>,
    pub rules: Option<String>,
    pub ping: Option<u32>,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct ErrorResponse {
    pub info: String,
    pub error: bool,
}

impl Query {
    pub async fn new(addr: &str, port: i32) -> Result<Self> {
        let parsed_address = if let Ok(ipv4) = addr.parse::<Ipv4Addr>() {
            ipv4
        } else {
            let socket_addresses = lookup_host(format!("{}:{}", addr, port))
                .await
                .map_err(|e| LauncherError::Network(format!("Failed to resolve hostname: {}", e)))?;

            let mut found_ipv4 = None;
            for socket_address in socket_addresses {
                if let std::net::IpAddr::V4(ipv4) = socket_address.ip() {
                    found_ipv4 = Some(ipv4);
                    break;
                }
            }

            found_ipv4.ok_or_else(|| {
                LauncherError::NotFound("No IPv4 address found for hostname".to_string())
            })?
        };

        let socket_port = u16::try_from(port)
            .map_err(|_| LauncherError::InvalidInput("Invalid server port".to_string()))?;
        let socket_address = SocketAddr::new(parsed_address.into(), socket_port);

        #[cfg(windows)]
        let use_blocking_socket = crate::wine::is_wine();
        #[cfg(not(windows))]
        let use_blocking_socket = false;

        let socket = if use_blocking_socket {
            let socket = StdUdpSocket::bind("0.0.0.0:0")
                .map_err(|e| LauncherError::Network(format!("Failed to bind socket: {}", e)))?;
            socket.connect(socket_address).map_err(|e| {
                LauncherError::Network(format!("Failed to connect to server: {}", e))
            })?;
            socket
                .set_read_timeout(Some(Duration::from_secs(QUERY_TIMEOUT_SECS)))
                .map_err(|e| {
                    LauncherError::Network(format!("Failed to set socket timeout: {}", e))
                })?;
            QuerySocket::Blocking(socket)
        } else {
            let socket = TokioUdpSocket::bind("0.0.0.0:0")
                .await
                .map_err(|e| LauncherError::Network(format!("Failed to bind socket: {}", e)))?;
            socket.connect(socket_address).await.map_err(|e| {
                LauncherError::Network(format!("Failed to connect to server: {}", e))
            })?;
            QuerySocket::Tokio(socket)
        };

        let data = Self {
            address: parsed_address,
            port,
            socket,
        };

        Ok(data)
    }

    pub async fn send(&self, query_type: char) -> Result<usize> {
        let mut packet: Vec<u8> = Vec::new();
        packet.extend_from_slice(SAMP_PACKET_HEADER);
        for i in 0..4 {
            packet.push(self.address.octets()[i]);
        }
        packet.push((self.port & 0xFF) as u8);
        packet.push((self.port >> 8 & 0xFF) as u8);
        packet.push(query_type as u8);

        if query_type == 'p' {
            let payload = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|duration| (duration.as_nanos() as u32).to_le_bytes())
                .unwrap_or([b'S', b'A', b'M', b'P']);
            packet.extend_from_slice(&payload);
        }

        let amt = match &self.socket {
            QuerySocket::Tokio(socket) => socket
                .send(&packet)
                .await
                .map_err(|e| LauncherError::Network(format!("Failed to send packet: {}", e)))?,
            QuerySocket::Blocking(socket) => socket
                .send(&packet)
                .map_err(|e| LauncherError::Network(format!("Failed to send packet: {}", e)))?,
        };
        Ok(amt)
    }

    pub async fn recv(&self, expected: char) -> Result<String> {
        // One deadline for the whole call; late or stale replies are skipped, not parsed.
        let deadline = Instant::now() + Duration::from_secs(QUERY_TIMEOUT_SECS);
        let (buf, amt) = match &self.socket {
            QuerySocket::Tokio(socket) => {
                let mut buf = [0; UDP_BUFFER_SIZE];
                let amt = loop {
                    let amt = match timeout_at(deadline, socket.recv(&mut buf))
                        .await
                        .map_err(|_| LauncherError::Network("Query timeout".to_string()))?
                    {
                        Ok(amt) => amt,
                        Err(error) => return Err(LauncherError::from(error)),
                    };
                    if is_expected_reply(&buf[..amt], expected) {
                        break amt;
                    }
                    log::debug!("[query] discarding unexpected reply (wanted '{}')", expected);
                };
                (buf, amt)
            }
            QuerySocket::Blocking(socket) => {
                // A blocking read on Tokio's blocking pool avoids Wine's UDP
                // readiness notifications repeatedly waking an async recv that
                // can only return WouldBlock. The read timeout bounds the task.
                let socket = socket.try_clone().map_err(|e| {
                    LauncherError::Network(format!("Failed to clone query socket: {}", e))
                })?;
                let deadline = deadline.into_std();
                let (buf, received) = tokio::task::spawn_blocking(move || {
                    let mut buf = [0; UDP_BUFFER_SIZE];
                    loop {
                        let remaining =
                            deadline.saturating_duration_since(std::time::Instant::now());
                        if remaining.is_zero() {
                            let timed_out = std::io::Error::from(std::io::ErrorKind::TimedOut);
                            return (buf, Err(timed_out));
                        }
                        // Shrink each read's timeout so the loop ends at the deadline.
                        if let Err(error) = socket.set_read_timeout(Some(remaining)) {
                            return (buf, Err(error));
                        }
                        match socket.recv(&mut buf) {
                            Ok(amt) if is_expected_reply(&buf[..amt], expected) => {
                                return (buf, Ok(amt))
                            }
                            Ok(_) => log::debug!(
                                "[query] discarding unexpected reply (wanted '{}')",
                                expected
                            ),
                            Err(error) => return (buf, Err(error)),
                        }
                    }
                })
                .await
                .map_err(|e| {
                    LauncherError::InternalError(format!("Query receive task failed: {}", e))
                })?;
                let amt = match received {
                    Ok(amt) => amt,
                    Err(error)
                        if matches!(
                            error.kind(),
                            std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
                        ) =>
                    {
                        return Err(LauncherError::Network("Query timeout".to_string()));
                    }
                    Err(error) => return Err(LauncherError::from(error)),
                };
                (buf, amt)
            }
        };

        let query_type = buf[10] as char;
        let packet = Cursor::new(buf[11..amt].to_vec());
        match query_type {
            QUERY_TYPE_INFO => Self::build_info_packet(packet),
            QUERY_TYPE_PLAYERS => Self::build_players_packet(packet),
            QUERY_TYPE_RULES => Self::build_rules_packet(packet),
            QUERY_TYPE_EXTRA_INFO => Self::build_extra_info_packet(packet),
            QUERY_TYPE_PING => Ok(String::from("pong")),
            _ => Err(LauncherError::Network("Unknown query type".to_string())),
        }
    }

    fn build_info_packet(mut packet: Cursor<Vec<u8>>) -> Result<String> {
        let password = packet
            .read_i8()
            .map_err(|e| LauncherError::Parse(format!("Failed to read password flag: {}", e)))?
            != 0;
        let players = packet
            .read_u16::<LittleEndian>()
            .map_err(|e| LauncherError::Parse(format!("Failed to read players count: {}", e)))?;
        let max_players = packet
            .read_u16::<LittleEndian>()
            .map_err(|e| LauncherError::Parse(format!("Failed to read max players: {}", e)))?;

        let mut data = InfoPacket {
            password,
            players,
            max_players,
            ..Default::default()
        };

        let hostname_len = packet
            .read_u32::<LittleEndian>()
            .map_err(|e| LauncherError::Parse(format!("Failed to read hostname length: {}", e)))?;
        if hostname_len > MAX_HOSTNAME_LENGTH {
            return Err(LauncherError::InvalidInput(
                "Hostname length exceeds maximum".to_string(),
            ));
        }
        let mut hostname_buf = vec![0u8; hostname_len as usize];
        packet
            .read_exact(&mut hostname_buf)
            .map_err(|e| LauncherError::Parse(format!("Failed to read hostname: {}", e)))?;
        data.hostname = helpers::decode_buffer(hostname_buf).0;

        let gamemode_len = packet
            .read_u32::<LittleEndian>()
            .map_err(|e| LauncherError::Parse(format!("Failed to read gamemode length: {}", e)))?;
        if gamemode_len > MAX_GAMEMODE_LENGTH {
            return Err(LauncherError::InvalidInput(
                "Gamemode length exceeds maximum".to_string(),
            ));
        }
        let mut gamemode_buf = vec![0u8; gamemode_len as usize];
        packet
            .read_exact(&mut gamemode_buf)
            .map_err(|e| LauncherError::Parse(format!("Failed to read gamemode: {}", e)))?;
        data.gamemode = helpers::decode_buffer(gamemode_buf).0;

        let language_len = packet
            .read_u32::<LittleEndian>()
            .map_err(|e| LauncherError::Parse(format!("Failed to read language length: {}", e)))?;
        if language_len > MAX_LANGUAGE_LENGTH {
            return Err(LauncherError::InvalidInput(
                "Language length exceeds maximum".to_string(),
            ));
        }
        let mut language_buf = vec![0u8; language_len as usize];
        packet
            .read_exact(&mut language_buf)
            .map_err(|e| LauncherError::Parse(format!("Failed to read language: {}", e)))?;
        data.language = helpers::decode_buffer(language_buf).0;

        serde_json::to_string(&data).map_err(|e| LauncherError::SerdeJson(e).into())
    }

    fn build_extra_info_packet(mut packet: Cursor<Vec<u8>>) -> Result<String> {
        let mut data = ExtraInfoPacket::default();

        let discord_link_len = packet.read_u32::<LittleEndian>().map_err(|e| {
            LauncherError::Parse(format!("Failed to read discord link length: {}", e))
        })?;
        if discord_link_len > MAX_DISCORD_LINK_LENGTH {
            return Err(LauncherError::InvalidInput(
                "Discord link length exceeds maximum".to_string(),
            ));
        }
        let mut discord_link_buf = vec![0u8; discord_link_len as usize];
        packet
            .read_exact(&mut discord_link_buf)
            .map_err(|e| LauncherError::Parse(format!("Failed to read discord link: {}", e)))?;
        data.discord_link = helpers::decode_buffer(discord_link_buf).0;

        let banner_url_len = packet.read_u32::<LittleEndian>().map_err(|e| {
            LauncherError::Parse(format!("Failed to read light banner URL length: {}", e))
        })?;
        if banner_url_len > MAX_BANNER_URL_LENGTH {
            return Err(LauncherError::InvalidInput(
                "Light banner URL length exceeds maximum".to_string(),
            ));
        }
        let mut banner_url_buf = vec![0u8; banner_url_len as usize];
        packet
            .read_exact(&mut banner_url_buf)
            .map_err(|e| LauncherError::Parse(format!("Failed to read light banner URL: {}", e)))?;
        data.light_banner_url = helpers::decode_buffer(banner_url_buf).0;

        let dark_banner_url_len = packet.read_u32::<LittleEndian>().map_err(|e| {
            LauncherError::Parse(format!("Failed to read dark banner URL length: {}", e))
        })?;
        if dark_banner_url_len > MAX_BANNER_URL_LENGTH {
            return Err(LauncherError::InvalidInput(
                "Dark banner URL length exceeds maximum".to_string(),
            ));
        }
        let mut dark_banner_url_buf = vec![0u8; dark_banner_url_len as usize];
        packet
            .read_exact(&mut dark_banner_url_buf)
            .map_err(|e| LauncherError::Parse(format!("Failed to read dark banner URL: {}", e)))?;
        data.dark_banner_url = helpers::decode_buffer(dark_banner_url_buf).0;

        if packet.remaining() > 4 {
            let logo_url_len = packet.read_u32::<LittleEndian>().map_err(|e| {
                LauncherError::Parse(format!("Failed to read logo URL length: {}", e))
            })?;
            if logo_url_len > MAX_LOGO_URL_LENGTH {
                return Err(LauncherError::InvalidInput(
                    "Logo URL length exceeds maximum".to_string(),
                ));
            }
            if packet.remaining() >= logo_url_len as usize {
                let mut logo_url_buf = vec![0u8; logo_url_len as usize];
                packet
                    .read_exact(&mut logo_url_buf)
                    .map_err(|e| LauncherError::Parse(format!("Failed to read logo URL: {}", e)))?;
                data.logo_url = helpers::decode_buffer(logo_url_buf).0;
            }
        }

        serde_json::to_string(&data).map_err(|e| LauncherError::SerdeJson(e).into())
    }

    fn build_players_packet(mut packet: Cursor<Vec<u8>>) -> Result<String> {
        let player_count = packet
            .read_u16::<LittleEndian>()
            .map_err(|e| LauncherError::Parse(format!("Failed to read player count: {}", e)))?;

        if player_count > MAX_PLAYER_COUNT {
            return Err(LauncherError::InvalidInput(
                "Player count exceeds maximum".to_string(),
            ));
        }

        let default_player = Player::default();
        let mut players = vec![default_player; player_count as usize];
        let mut name_bufs: Vec<Vec<u8>> = Vec::with_capacity(player_count as usize);

        for i in 0..player_count {
            let player = &mut players[i as usize];

            let player_name_len = packet.read_u8().map_err(|e| {
                LauncherError::Parse(format!(
                    "Failed to read player name length for player {}: {}",
                    i, e
                ))
            })?;
            if player_name_len > MAX_PLAYER_NAME_LENGTH {
                return Err(LauncherError::InvalidInput(
                    "Player name length exceeds maximum".to_string(),
                ));
            }

            let mut player_name_buf = vec![0u8; player_name_len as usize];
            packet.read_exact(&mut player_name_buf).map_err(|e| {
                LauncherError::Parse(format!(
                    "Failed to read player name for player {}: {}",
                    i, e
                ))
            })?;
            name_bufs.push(player_name_buf);

            player.score = packet.read_i32::<LittleEndian>().map_err(|e| {
                LauncherError::Parse(format!("Failed to read score for player {}: {}", i, e))
            })?;
        }

        // Detect once over all names: tiny per-name inputs give inconsistent guesses and cost CPU.
        if !name_bufs.is_empty() {
            let encoding = helpers::detect_encoding(&name_bufs.concat());
            for (player, name_buf) in players.iter_mut().zip(&name_bufs) {
                player.name = encoding.decode(name_buf).0.into_owned();
            }
        }

        serde_json::to_string(&players).map_err(|e| LauncherError::SerdeJson(e).into())
    }

    fn build_rules_packet(mut packet: Cursor<Vec<u8>>) -> Result<String> {
        let rule_count = packet
            .read_u16::<LittleEndian>()
            .map_err(|e| LauncherError::Parse(format!("Failed to read rule count: {}", e)))?;

        if rule_count > MAX_RULE_COUNT {
            return Err(LauncherError::InvalidInput(
                "Rule count exceeds maximum".to_string(),
            ));
        }

        let mut rule_bufs: Vec<Vec<u8>> = Vec::with_capacity(rule_count as usize * 2);

        for i in 0..rule_count {

            let rule_name_len = packet.read_u8().map_err(|e| {
                LauncherError::Parse(format!(
                    "Failed to read rule name length for rule {}: {}",
                    i, e
                ))
            })?;
            if rule_name_len > MAX_RULE_NAME_LENGTH {
                return Err(LauncherError::InvalidInput(
                    "Rule name length exceeds maximum".to_string(),
                ));
            }

            let mut rule_name_buf = vec![0u8; rule_name_len as usize];
            packet.read_exact(&mut rule_name_buf).map_err(|e| {
                LauncherError::Parse(format!("Failed to read rule name for rule {}: {}", i, e))
            })?;
            rule_bufs.push(rule_name_buf);

            let rule_value_len = packet.read_u8().map_err(|e| {
                LauncherError::Parse(format!(
                    "Failed to read rule value length for rule {}: {}",
                    i, e
                ))
            })?;
            if rule_value_len > MAX_RULE_VALUE_LENGTH {
                return Err(LauncherError::InvalidInput(
                    "Rule value length exceeds maximum".to_string(),
                ));
            }

            let mut rule_value_buf = vec![0u8; rule_value_len as usize];
            packet.read_exact(&mut rule_value_buf).map_err(|e| {
                LauncherError::Parse(format!("Failed to read rule value for rule {}: {}", i, e))
            })?;
            rule_bufs.push(rule_value_buf);
        }

        // Same single detection as players: names and values interleaved, two per rule.
        let mut rules: Vec<Vec<String>> = Vec::new();
        if !rule_bufs.is_empty() {
            let encoding = helpers::detect_encoding(&rule_bufs.concat());
            rules = rule_bufs
                .chunks(2)
                .map(|pair| pair.iter().map(|b| encoding.decode(b).0.into_owned()).collect())
                .collect();
        }

        serde_json::to_string(&rules).map_err(|e| LauncherError::SerdeJson(e).into())
    }
}

#[tauri::command]
pub async fn query_server(
    ip: &str,
    port: i32,
    info: bool,
    extra_info: bool,
    players: bool,
    rules: bool,
    ping: bool,
) -> Result<String> {
    let now = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(duration) => duration.as_millis() as u64,
        Err(e) => {
            let error_details = ErrorResponse {
                error: true,
                info: format!("System time error: {}", e),
            };
            return Ok(serde_json::to_string(&error_details)
                .unwrap_or_else(|_| r#"{"error":true,"info":"System time error"}"#.to_string()));
        }
    };

    let key = format!("{}:{}", ip, port);
    let current_params = QueryParams {
        info,
        extra_info,
        players,
        rules,
        ping,
    };

    let should_allow = {
        let mut map = match QUERY_RATE_LIMIT_LIST.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        match map.get(&key) {
            Some(entry)
                if now - entry.timestamp < QUERY_RATE_LIMIT_MS
                    && entry.params == current_params =>
            {
                false
            }
            _ => {
                map.insert(
                    key.clone(),
                    RateLimitEntry {
                        timestamp: now,
                        params: current_params,
                    },
                );
                true
            }
        }
    };

    if !should_allow {
        let error_details = ErrorResponse {
            error: true,
            info: "Rate limit exceeded. Please wait before querying this server again.".to_string(),
        };
        return Ok(serde_json::to_string(&error_details)
            .unwrap_or_else(|_| r#"{"error":true,"info":"Rate limit exceeded"}""#.to_string()));
    }

    let q = {
        let mut cache = CACHED_QUERY.lock().await;

        let should_reuse = match cache.as_ref() {
            Some((_, cached_key)) => *cached_key == key,
            None => false,
        };

        if should_reuse {
            let (cached_query, _) = cache.take().unwrap();
            cached_query
        } else {
            Query::new(ip, port).await?
        }
    };

    let mut result = ServerQueryResponse {
        info: None,
        extra_info: None,
        players: None,
        rules: None,
        ping: None,
    };

    if info {
        let _ = q.send('i').await;
        result.info = Some(match q.recv('i').await {
            Ok(p) => format!("{}", p),
            Err(e) => {
                let error_details = ErrorResponse {
                    error: true,
                    info: e.to_string(),
                };

                serde_json::to_string(&error_details).unwrap_or_else(|_| {
                    r#"{"error":true,"info":"Server information query failed"}""#.to_string()
                })
            }
        });
    }

    if players {
        let _ = q.send('c').await;
        result.players = Some(match q.recv('c').await {
            Ok(p) => format!("{}", p),
            Err(e) => {
                let error_details = ErrorResponse {
                    error: true,
                    info: e.to_string(),
                };

                serde_json::to_string(&error_details).unwrap_or_else(|_| {
                    r#"{"error":true,"info":"Server players query failed"}""#.to_string()
                })
            }
        });
    }

    if rules {
        let _ = q.send('r').await;
        result.rules = Some(match q.recv('r').await {
            Ok(p) => format!("{}", p),
            Err(e) => {
                let error_details = ErrorResponse {
                    error: true,
                    info: e.to_string(),
                };

                serde_json::to_string(&error_details).unwrap_or_else(|_| {
                    r#"{"error":true,"info":"Server rules query failed"}""#.to_string()
                })
            }
        });
    }

    if extra_info {
        let now_secs = match SystemTime::now().duration_since(UNIX_EPOCH) {
            Ok(duration) => duration.as_secs(),
            Err(e) => {
                let error_details = ErrorResponse {
                    error: true,
                    info: format!("System time error: {}", e),
                };
                return Ok(serde_json::to_string(&error_details).unwrap_or_else(|_| {
                    r#"{"error":true,"info":"System time error"}"#.to_string()
                }));
            }
        };

        let key = format!("{}:{}", ip, port);

        let should_request = {
            let mut map = match OMP_EXTRA_INFO_LAST_UPDATE_LIST.lock() {
                Ok(guard) => guard,
                Err(poisoned) => {
                    // Recover from poisoned mutex by getting the data anyway
                    poisoned.into_inner()
                }
            };

            match map.get(&key) {
                Some(&last_time) if now_secs - last_time < OMP_EXTRA_INFO_UPDATE_COOLDOWN_SECS => {
                    false
                }
                _ => {
                    map.insert(key.clone(), now_secs);
                    true
                }
            }
        };

        if should_request {
            let _ = q.send('o').await;
            result.extra_info = Some(match q.recv('o').await {
                Ok(p) => format!("{}", p),
                Err(e) => {
                    let error_details = ErrorResponse {
                        error: true,
                        info: e.to_string(),
                    };

                    serde_json::to_string(&error_details).unwrap_or_else(|_| {
                        r#"{"error":true,"info":"Server open.mp information query failed"}""#
                            .to_string()
                    })
                }
            });
        }
    }

    if ping {
        let _ = q.send('p').await;
        let before = Instant::now();
        match q.recv('p').await {
            Ok(_p) => {
                result.ping = Some(before.elapsed().as_millis() as u32);
            }
            Err(_) => {
                result.ping = Some(PING_TIMEOUT);
            }
        }
    }

    // Store the query back in cache for next use
    {
        let mut cache = CACHED_QUERY.lock().await;
        *cache = Some((q, key));
    }

    let ret = serde_json::to_string(&result).unwrap_or_else(|_| {
        r#"{"error":true,"info":"Information serialization failed"}""#.to_string()
    });

    Ok(ret)
}

/// A reply is ours only if it carries the SA-MP header and echoes the opcode we sent.
fn is_expected_reply(buf: &[u8], expected: char) -> bool {
    buf.len() >= 11 && &buf[0..4] == SAMP_PACKET_HEADER && buf[10] as char == expected
}

#[cfg(test)]
mod tests {
    use super::{is_expected_reply, Query};
    use std::io::Cursor;

    fn lp32(s: &[u8]) -> Vec<u8> {
        let mut v = (s.len() as u32).to_le_bytes().to_vec();
        v.extend_from_slice(s);
        v
    }

    fn json(r: crate::errors::Result<String>) -> serde_json::Value {
        serde_json::from_str(&r.expect("valid packet")).unwrap()
    }

    fn info_bytes() -> Vec<u8> {
        let mut v = vec![1u8, 5, 0, 50, 0];
        v.extend(lp32(b"My Server"));
        v.extend(lp32(b"Freeroam"));
        v.extend(lp32(b"English"));
        v
    }

    fn players_bytes() -> Vec<u8> {
        let mut v = 2u16.to_le_bytes().to_vec();
        for (name, score) in [(&b"Alice"[..], 10i32), (&b"Bob"[..], -3)] {
            v.push(name.len() as u8);
            v.extend_from_slice(name);
            v.extend(score.to_le_bytes());
        }
        v
    }

    fn rules_bytes() -> Vec<u8> {
        let mut v = 1u16.to_le_bytes().to_vec();
        v.push(7);
        v.extend_from_slice(b"version");
        v.push(5);
        v.extend_from_slice(b"0.3.7");
        v
    }

    fn extra_bytes() -> Vec<u8> {
        let mut v = lp32(b"discord.gg/x");
        v.extend(lp32(b"https://l"));
        v.extend(lp32(b"https://d"));
        v.extend(lp32(b"https://logo"));
        v
    }

    type Builder = fn(Cursor<Vec<u8>>) -> crate::errors::Result<String>;

    fn all() -> [(&'static str, Builder, Vec<u8>); 4] {
        [
            ("info", Query::build_info_packet, info_bytes()),
            ("players", Query::build_players_packet, players_bytes()),
            ("rules", Query::build_rules_packet, rules_bytes()),
            ("extra_info", Query::build_extra_info_packet, extra_bytes()),
        ]
    }

    #[test]
    fn builders_parse_valid_packets() {
        let info = json(Query::build_info_packet(Cursor::new(info_bytes())));
        assert_eq!(info["password"], true);
        assert_eq!(info["players"], 5);
        assert_eq!(info["max_players"], 50);
        assert_eq!(info["hostname"], "My Server");
        assert_eq!(info["gamemode"], "Freeroam");
        assert_eq!(info["language"], "English");

        let players = json(Query::build_players_packet(Cursor::new(players_bytes())));
        assert_eq!(players[0]["name"], "Alice");
        assert_eq!(players[0]["score"], 10);
        assert_eq!(players[1]["name"], "Bob");
        assert_eq!(players[1]["score"], -3);

        let rules = json(Query::build_rules_packet(Cursor::new(rules_bytes())));
        assert_eq!(rules, serde_json::json!([["version", "0.3.7"]]));

        let extra = json(Query::build_extra_info_packet(Cursor::new(extra_bytes())));
        assert_eq!(extra["discord_link"], "discord.gg/x");
        assert_eq!(extra["light_banner_url"], "https://l");
        assert_eq!(extra["dark_banner_url"], "https://d");
        assert_eq!(extra["logo_url"], "https://logo");
    }

    #[test]
    fn builders_reject_truncated_packets() {
        for (name, build, bytes) in all() {
            // Every strict prefix cuts a count, a length field or a string body.
            // extra_info's logo URL is optional, so only prefixes before it must fail.
            let required = if name == "extra_info" { bytes.len() - 16 } else { bytes.len() };
            for cut in 0..required {
                assert!(
                    build(Cursor::new(bytes[..cut].to_vec())).is_err(),
                    "{name} accepted a packet truncated at {cut}"
                );
            }
        }
    }

    #[test]
    fn builders_reject_oversized_lengths() {
        use super::*;
        // Each case is well-formed except one field one past its cap, so only the cap can reject it.
        let over32 = |max: u32| lp32(&vec![b'a'; max as usize + 1]);
        let over8 = |max: u8| {
            let mut v = vec![max + 1];
            v.extend(vec![b'a'; max as usize + 1]);
            v
        };
        let entries = |count: u16, entry: &[u8]| {
            let mut v = count.to_le_bytes().to_vec();
            (0..count).for_each(|_| v.extend_from_slice(entry));
            v
        };

        let mut info = vec![0u8; 5];
        info.extend(over32(MAX_HOSTNAME_LENGTH));
        info.extend(lp32(b"g"));
        info.extend(lp32(b"l"));
        let mut info_gm = vec![0u8; 5];
        info_gm.extend(lp32(b"h"));
        info_gm.extend(over32(MAX_GAMEMODE_LENGTH));
        info_gm.extend(lp32(b"l"));
        let players_count = entries(MAX_PLAYER_COUNT + 1, &[1, b'a', 0, 0, 0, 0]);
        let mut player_name = 1u16.to_le_bytes().to_vec();
        player_name.extend(over8(MAX_PLAYER_NAME_LENGTH));
        player_name.extend(0i32.to_le_bytes());
        let rules_count = entries(MAX_RULE_COUNT + 1, &[1, b'a', 1, b'b']);
        let mut rule_value = 1u16.to_le_bytes().to_vec();
        rule_value.extend([1, b'a']);
        rule_value.extend(over8(MAX_RULE_VALUE_LENGTH));
        let mut extra_discord = over32(MAX_DISCORD_LINK_LENGTH);
        extra_discord.extend(lp32(b""));
        extra_discord.extend(lp32(b""));
        let mut extra_logo = lp32(b"");
        extra_logo.extend(lp32(b""));
        extra_logo.extend(lp32(b""));
        extra_logo.extend(over32(MAX_LOGO_URL_LENGTH));

        let cases: [(Builder, Vec<u8>); 8] = [
            (Query::build_info_packet, info),
            (Query::build_info_packet, info_gm),
            (Query::build_players_packet, players_count),
            (Query::build_players_packet, player_name),
            (Query::build_rules_packet, rules_count),
            (Query::build_rules_packet, rule_value),
            (Query::build_extra_info_packet, extra_discord),
            (Query::build_extra_info_packet, extra_logo),
        ];
        for (i, (build, bytes)) in cases.into_iter().enumerate() {
            assert!(build(Cursor::new(bytes)).is_err(), "case {i} accepted");
        }
    }

    #[test]
    fn is_expected_reply_checks_header_opcode_and_length() {
        let reply = b"SAMP\x7f\x00\x00\x01\x61\x1ei\x00";
        assert!(is_expected_reply(reply, 'i'));
        assert!(!is_expected_reply(reply, 'c'));
        let mut bad_header = reply.to_vec();
        bad_header[0] = b'X';
        assert!(!is_expected_reply(&bad_header, 'i'));
        assert!(!is_expected_reply(&reply[..10], 'i'));
        assert!(!is_expected_reply(b"", 'i'));
    }
}
