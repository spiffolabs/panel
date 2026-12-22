-- Spiffo Panel schema (SQLite)
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS users (
    id TEXT PRIMARY KEY NOT NULL,
    username TEXT NOT NULL UNIQUE,
    password_hash TEXT NOT NULL,
    role TEXT NOT NULL DEFAULT 'admin',
    token_version INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS servers (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    slug TEXT NOT NULL UNIQUE,
    description TEXT NOT NULL DEFAULT '',
    runtime TEXT NOT NULL DEFAULT 'mock',
    container_name TEXT NOT NULL,
    image TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'stopped',
    health TEXT NOT NULL DEFAULT 'unknown',
    server_name TEXT NOT NULL,
    public_name TEXT NOT NULL,
    port INTEGER NOT NULL,
    udp_port INTEGER NOT NULL,
    rcon_port INTEGER NOT NULL,
    rcon_password TEXT NOT NULL,
    admin_password TEXT NOT NULL,
    max_players INTEGER NOT NULL DEFAULT 16,
    map_name TEXT NOT NULL DEFAULT 'Riverside, KY',
    version TEXT NOT NULL DEFAULT '41.78.16',
    pvp INTEGER NOT NULL DEFAULT 0,
    password_protected INTEGER NOT NULL DEFAULT 0,
    public_listing INTEGER NOT NULL DEFAULT 1,
    cpu_cores REAL NOT NULL DEFAULT 2.0,
    memory_mb INTEGER NOT NULL DEFAULT 4096,
    disk_gb INTEGER NOT NULL DEFAULT 20,
    auto_backup_enabled INTEGER NOT NULL DEFAULT 1,
    auto_backup_interval_hours INTEGER NOT NULL DEFAULT 24,
    auto_backup_retention_days INTEGER NOT NULL DEFAULT 14,
    auto_backup_max_count INTEGER NOT NULL DEFAULT 10,
    auto_backup_compression TEXT NOT NULL DEFAULT 'zstd',
    auto_restart_enabled INTEGER NOT NULL DEFAULT 0,
    auto_restart_daily_at TEXT NOT NULL DEFAULT '04:30',
    auto_restart_save_first INTEGER NOT NULL DEFAULT 1,
    restart_required INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    last_started_at TEXT,
    last_auto_backup_at TEXT,
    last_auto_restart_date TEXT
);

CREATE INDEX IF NOT EXISTS idx_servers_slug ON servers(slug);
CREATE UNIQUE INDEX IF NOT EXISTS idx_servers_port_unique ON servers(port);
CREATE UNIQUE INDEX IF NOT EXISTS idx_servers_udp_port_unique ON servers(udp_port);
CREATE UNIQUE INDEX IF NOT EXISTS idx_servers_rcon_port_unique ON servers(rcon_port);

CREATE TABLE IF NOT EXISTS players (
    server_id TEXT NOT NULL REFERENCES servers(id) ON DELETE CASCADE,
    steam_id TEXT NOT NULL,
    name TEXT NOT NULL,
    username TEXT,
    online INTEGER NOT NULL DEFAULT 0,
    access_level TEXT NOT NULL DEFAULT 'user',
    banned INTEGER NOT NULL DEFAULT 0,
    whitelisted INTEGER NOT NULL DEFAULT 0,
    last_seen TEXT,
    joined_at TEXT,
    playtime_sec INTEGER NOT NULL DEFAULT 0,
    ip TEXT,
    position TEXT,
    profession TEXT,
    traits TEXT NOT NULL DEFAULT '[]',
    avatar_url TEXT,
    ban_reason TEXT,
    prior_access_level TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (server_id, steam_id)
);

CREATE INDEX IF NOT EXISTS idx_players_server_name ON players(server_id, name);
CREATE INDEX IF NOT EXISTS idx_players_online ON players(server_id, online);

CREATE TABLE IF NOT EXISTS mods (
    server_id TEXT NOT NULL REFERENCES servers(id) ON DELETE CASCADE,
    workshop_id TEXT NOT NULL,
    mod_id TEXT NOT NULL DEFAULT '',
    name TEXT NOT NULL,
    author TEXT NOT NULL DEFAULT '',
    description TEXT NOT NULL DEFAULT '',
    preview_url TEXT,
    version TEXT NOT NULL DEFAULT '',
    enabled INTEGER NOT NULL DEFAULT 1,
    sort_order INTEGER NOT NULL DEFAULT 0,
    size_bytes INTEGER,
    updated_at TEXT,
    fetched_at TEXT,
    PRIMARY KEY (server_id, workshop_id)
);

CREATE TABLE IF NOT EXISTS mods_cache (
    workshop_id TEXT PRIMARY KEY NOT NULL,
    json TEXT NOT NULL,
    fetched_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS backups (
    id TEXT PRIMARY KEY NOT NULL,
    server_id TEXT NOT NULL REFERENCES servers(id) ON DELETE CASCADE,
    label TEXT NOT NULL DEFAULT '',
    file_name TEXT NOT NULL,
    size_bytes INTEGER NOT NULL DEFAULT 0,
    compression TEXT NOT NULL DEFAULT 'zstd',
    status TEXT NOT NULL DEFAULT 'running',
    includes_world INTEGER NOT NULL DEFAULT 1,
    save_first INTEGER NOT NULL DEFAULT 1,
    checksum TEXT,
    error TEXT,
    created_at TEXT NOT NULL,
    completed_at TEXT
);

CREATE INDEX IF NOT EXISTS idx_backups_server ON backups(server_id, created_at DESC);

CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS audit_events (
    id TEXT PRIMARY KEY NOT NULL,
    ts TEXT NOT NULL,
    actor TEXT NOT NULL,
    action TEXT NOT NULL,
    target TEXT NOT NULL,
    status TEXT NOT NULL,
    details TEXT,
    ip TEXT
);

CREATE INDEX IF NOT EXISTS idx_audit_ts ON audit_events(ts DESC);