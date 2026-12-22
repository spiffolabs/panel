//! Minimal Source RCON client (TCP, little-endian, multipart responses).
//!
//! Reference protocol:
//!   size(int32 LE) | id(int32 LE) | type(int32 LE) | body | 0x00 0x00

use std::time::Duration;

use thiserror::Error;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

pub const SERVERDATA_AUTH: i32 = 3;
pub const SERVERDATA_AUTH_RESPONSE: i32 = 2;
pub const SERVERDATA_EXECCOMMAND: i32 = 2;
pub const SERVERDATA_RESPONSE_VALUE: i32 = 0;

const MAX_PACKET: usize = 4 * 1024 * 1024;
const MAX_BODY: usize = 4000;
pub const MAX_RESPONSE_BYTES: usize = 16 * 1024 * 1024;

pub fn response_budget_exceeded(current: usize, next: usize) -> bool {
    current.saturating_add(next) > MAX_RESPONSE_BYTES
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RconPacket {
    pub id: i32,
    pub kind: i32,
    pub body: String,
}

impl RconPacket {
    pub fn new(id: i32, kind: i32, body: impl Into<String>) -> Self {
        Self {
            id,
            kind,
            body: body.into(),
        }
    }

    pub fn encode(&self) -> Vec<u8> {
        let body = self.body.as_bytes();
        let size = 4 + 4 + body.len() + 2;
        let mut out = Vec::with_capacity(size + 4);
        out.extend_from_slice(&(size as i32).to_le_bytes());
        out.extend_from_slice(&self.id.to_le_bytes());
        out.extend_from_slice(&self.kind.to_le_bytes());
        out.extend_from_slice(body);
        out.push(0);
        out.push(0);
        out
    }

    /// Parse one packet from the front of `buf`; returns the packet and bytes consumed.
    pub fn decode(buf: &[u8]) -> Result<Option<(Self, usize)>, RconError> {
        if buf.len() < 4 {
            return Ok(None);
        }
        let size = i32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
        if size < 10 || size as usize > MAX_PACKET {
            return Err(RconError::Protocol(format!("invalid packet size {size}")));
        }
        let total = 4 + size as usize;
        if buf.len() < total {
            return Ok(None);
        }
        let id = i32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]);
        let kind = i32::from_le_bytes([buf[8], buf[9], buf[10], buf[11]]);
        let body_end = total - 2;
        let body = String::from_utf8_lossy(&buf[12..body_end]).to_string();
        Ok(Some((Self { id, kind, body }, total)))
    }
}

/// Decode a buffer that may contain several concatenated packets.
pub fn decode_packets(buf: &[u8]) -> Result<Vec<RconPacket>, RconError> {
    let mut packets = Vec::new();
    let mut offset = 0;
    while offset < buf.len() {
        match RconPacket::decode(&buf[offset..])? {
            Some((packet, consumed)) => {
                packets.push(packet);
                offset += consumed;
            }
            None => break,
        }
    }
    Ok(packets)
}

/// Combine multiple response packets. Source RCON chunks a single stream arbitrarily,
/// so chunks are concatenated without an added separator.
pub fn join_response(packets: &[RconPacket]) -> String {
    let mut out = String::new();
    for packet in packets {
        if packet.kind == SERVERDATA_RESPONSE_VALUE || packet.kind == SERVERDATA_AUTH_RESPONSE {
            out.push_str(&packet.body);
        }
    }
    out
}

#[derive(Debug, Error)]
pub enum RconError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("rcon timed out")]
    Timeout,
    #[error("rcon authentication failed")]
    Auth,
    #[error("rcon protocol error: {0}")]
    Protocol(String),
}

pub struct RconClient {
    stream: TcpStream,
    next_id: i32,
}

impl RconClient {
    pub async fn connect(
        host: &str,
        port: u16,
        password: &str,
        timeout: Duration,
    ) -> Result<Self, RconError> {
        if host.is_empty() || port == 0 {
            return Err(RconError::Protocol("invalid rcon endpoint".to_string()));
        }
        let stream = tokio::time::timeout(timeout, TcpStream::connect((host, port)))
            .await
            .map_err(|_| RconError::Timeout)??;
        let _ = stream.set_nodelay(true);
        let mut client = Self { stream, next_id: 1 };
        client.authenticate(password, timeout).await?;
        Ok(client)
    }

    async fn authenticate(&mut self, password: &str, timeout: Duration) -> Result<(), RconError> {
        let id = self.alloc_id();
        let packet = RconPacket::new(id, SERVERDATA_AUTH, password);
        self.write_packet(&packet, timeout).await?;
        let deadline = tokio::time::Instant::now() + timeout;
        loop {
            let packet = self
                .read_packet_until(deadline)
                .await?
                .ok_or(RconError::Timeout)?;
            if packet.kind == SERVERDATA_AUTH_RESPONSE || packet.kind == SERVERDATA_EXECCOMMAND {
                if packet.id == -1 {
                    return Err(RconError::Auth);
                }
                if packet.id == id || packet.kind == SERVERDATA_AUTH_RESPONSE {
                    return Ok(());
                }
            }
        }
    }

    fn alloc_id(&mut self) -> i32 {
        self.next_id = self.next_id.wrapping_add(1).max(1);
        self.next_id
    }

    async fn write_packet(
        &mut self,
        packet: &RconPacket,
        timeout: Duration,
    ) -> Result<(), RconError> {
        if packet.body.len() > MAX_BODY {
            return Err(RconError::Protocol("command too long".to_string()));
        }
        let bytes = packet.encode();
        tokio::time::timeout(timeout, self.stream.write_all(&bytes))
            .await
            .map_err(|_| RconError::Timeout)??;
        tokio::time::timeout(timeout, self.stream.flush())
            .await
            .map_err(|_| RconError::Timeout)??;
        Ok(())
    }

    async fn read_packet_until(
        &mut self,
        deadline: tokio::time::Instant,
    ) -> Result<Option<RconPacket>, RconError> {
        let mut len_buf = [0u8; 4];
        let now = tokio::time::Instant::now();
        if now >= deadline {
            return Ok(None);
        }
        match tokio::time::timeout(deadline - now, self.stream.read_exact(&mut len_buf)).await {
            Err(_) => return Ok(None),
            Ok(Err(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
            Ok(Err(e)) => return Err(e.into()),
            Ok(Ok(_)) => {}
        }
        let size = i32::from_le_bytes(len_buf);
        if size < 10 || size as usize > MAX_PACKET {
            return Err(RconError::Protocol(format!("invalid packet size {size}")));
        }
        let mut rest = vec![0u8; size as usize];
        let now = tokio::time::Instant::now();
        if now >= deadline {
            return Ok(None);
        }
        match tokio::time::timeout(deadline - now, self.stream.read_exact(&mut rest)).await {
            Err(_) => return Ok(None),
            Ok(Err(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
            Ok(Err(e)) => return Err(e.into()),
            Ok(Ok(_)) => {}
        }
        let id = i32::from_le_bytes([rest[0], rest[1], rest[2], rest[3]]);
        let kind = i32::from_le_bytes([rest[4], rest[5], rest[6], rest[7]]);
        let body_end = rest.len().saturating_sub(2);
        let body = String::from_utf8_lossy(&rest[8..body_end]).to_string();
        Ok(Some(RconPacket { id, kind, body }))
    }

    /// Execute a command, collecting all response packets until a short idle window.
    pub async fn exec_timeout(
        &mut self,
        command: &str,
        timeout: Duration,
    ) -> Result<String, RconError> {
        self.exec_timeout_with_idle(command, timeout, Duration::from_millis(750))
            .await
    }

    pub async fn exec_timeout_with_idle(
        &mut self,
        command: &str,
        timeout: Duration,
        idle: Duration,
    ) -> Result<String, RconError> {
        let command = command.trim();
        if command.is_empty() {
            return Ok(String::new());
        }
        let id = self.alloc_id();
        let packet = RconPacket::new(id, SERVERDATA_EXECCOMMAND, command);
        self.write_packet(&packet, timeout).await?;

        let first_deadline = tokio::time::Instant::now() + timeout;
        let mut packets = Vec::new();
        let mut total_bytes = 0usize;
        let mut first = true;
        loop {
            let deadline = if first {
                first_deadline
            } else {
                tokio::time::Instant::now() + idle
            };
            match self.read_packet_until(deadline).await? {
                Some(packet) => {
                    first = false;
                    let empty = packet.body.is_empty();
                    if packet.kind == SERVERDATA_RESPONSE_VALUE {
                        if !empty {
                            if response_budget_exceeded(total_bytes, packet.body.len()) {
                                return Err(RconError::Protocol(
                                    "rcon response exceeded 16 MiB".to_string(),
                                ));
                            }
                            total_bytes += packet.body.len();
                            packets.push(packet);
                        }
                        if packets.len() >= 256 {
                            break;
                        }
                    }
                    if empty && !packets.is_empty() {
                        break;
                    }
                }
                None => {
                    if first {
                        return Err(RconError::Timeout);
                    }
                    break;
                }
            }
        }
        Ok(join_response(&packets))
    }

    pub async fn exec(&mut self, command: &str) -> Result<String, RconError> {
        self.exec_timeout(command, Duration::from_secs(8)).await
    }
}

/// PZ `players` output parser. Handles common variants:
///   - "PlayerName (76561198000000000)"
///   - "- \"PlayerName\" (76561198000000000)"
///   - "PlayerName = 76561198000000000"
pub fn parse_player_output(raw: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for line in raw.lines() {
        let line = line.trim();
        if line.is_empty() || line.to_ascii_lowercase().contains("players connected") {
            continue;
        }
        let Some((start, id)) = longest_digit_run(line, 15) else {
            continue;
        };
        let mut name = line[..start].trim().to_string();
        name = name
            .trim_start_matches(['-', '*', ' '])
            .trim_end_matches(['=', ':', ' ', '(', '[', ','])
            .trim()
            .to_string();
        name = name.trim_matches('"').trim_matches('\'').trim().to_string();
        if name.is_empty() {
            continue;
        }
        if out.iter().any(|(_, existing)| existing == &id) {
            continue;
        }
        out.push((name, id));
    }
    out
}

fn longest_digit_run(line: &str, min: usize) -> Option<(usize, String)> {
    let mut best: Option<(usize, usize)> = None;
    let mut start: Option<usize> = None;
    for (idx, ch) in line.char_indices() {
        if ch.is_ascii_digit() {
            start.get_or_insert(idx);
        } else if let Some(s) = start.take() {
            if best.is_none_or(|(bs, be)| idx - s > be - bs) {
                best = Some((s, idx));
            }
        }
    }
    if let Some(s) = start {
        let end = line.len();
        if best.is_none_or(|(bs, be)| end - s > be - bs) {
            best = Some((s, end));
        }
    }
    let (s, e) = best?;
    if e - s < min {
        return None;
    }
    Some((s, line[s..e].to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packet_roundtrip() {
        let packet = RconPacket::new(42, SERVERDATA_EXECCOMMAND, "players");
        let bytes = packet.encode();
        assert_eq!(bytes.len(), 4 + 4 + 4 + 7 + 2);
        let (decoded, consumed) = RconPacket::decode(&bytes).unwrap().unwrap();
        assert_eq!(decoded, packet);
        assert_eq!(consumed, bytes.len());
    }

    #[test]
    fn multipart_responses_decode_and_join() {
        let a = RconPacket::new(5, SERVERDATA_RESPONSE_VALUE, "Players connected:\n");
        let b = RconPacket::new(
            5,
            SERVERDATA_RESPONSE_VALUE,
            "- \"Rick\" (76561198012345678)\n",
        );
        let c = RconPacket::new(5, SERVERDATA_RESPONSE_VALUE, "");
        let mut buf = Vec::new();
        for p in [&a, &b, &c] {
            buf.extend_from_slice(&p.encode());
        }
        let packets = decode_packets(&buf).unwrap();
        assert_eq!(packets.len(), 3);
        assert_eq!(
            join_response(&packets),
            "Players connected:\n- \"Rick\" (76561198012345678)\n"
        );
    }

    #[test]
    fn parses_player_variants() {
        let raw = "Players connected (2):\n\
                   - \"RiversideRick\" (76561198012345678)\n\
                   Kayla Quinn (76561198087654321)\n\
                   - Generic line without id\n\
                   Rick = 76561198012345678\n";
        let players = parse_player_output(raw);
        assert_eq!(players.len(), 2);
        assert_eq!(players[0].0, "RiversideRick");
        assert_eq!(players[0].1, "76561198012345678");
        assert_eq!(players[1].0, "Kayla Quinn");
    }

    #[test]
    fn response_budget_is_capped() {
        assert!(!response_budget_exceeded(0, 1024));
        assert!(response_budget_exceeded(MAX_RESPONSE_BYTES - 1, 2));
    }

    #[test]
    fn rejects_bad_packet_size() {
        let mut buf = vec![0u8; 12];
        buf[..4].copy_from_slice(&5i32.to_le_bytes());
        assert!(RconPacket::decode(&buf).is_err());
    }
}
