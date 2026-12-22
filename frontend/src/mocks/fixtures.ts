import type {
  AuditEvent,
  AutoBackup,
  AutoRestart,
  Backup,
  ConfigField,
  ConfigFile,
  ConfigValue,
  HealthCheck,
  HistoryPoint,
  LogLevel,
  LogLine,
  LogSource,
  Mod,
  Player,
  Server,
  Settings,
  Stats,
  WorkshopItem,
} from '@/types/api';

export const SERVER_RIVERSIDE = '1f0f6e3a-8a3e-4a95-9d6f-4b1f7a8e2c01';
export const SERVER_FORT = '2b7c4d1e-5f6a-4b82-8c93-6d2e5f7a9b03';

export const iso = (date: Date) => date.toISOString();
export const nowIso = () => new Date().toISOString();
export const minsAgo = (minutes: number) => new Date(Date.now() - minutes * 60_000).toISOString();
export const hoursAgo = (hours: number) => new Date(Date.now() - hours * 3_600_000).toISOString();
export const daysAgo = (days: number) => new Date(Date.now() - days * 86_400_000).toISOString();

export function mulberry32(seed: number) {
  let a = seed;
  return () => {
    a |= 0;
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const defaultAutoBackup: AutoBackup = {
  enabled: true,
  intervalHours: 6,
  retentionDays: 14,
  maxCount: 20,
  compression: 'zstd',
};

const defaultAutoRestart: AutoRestart = {
  enabled: true,
  dailyAt: '04:30',
  saveFirst: true,
};

export function seedServers(): Server[] {
  return [
    {
      id: SERVER_RIVERSIDE,
      name: 'Riverside Requiem',
      slug: 'riverside-requiem',
      description:
        'Hardcore survival on the Ohio river. Two-hour days, scarce ammo, no mercy. Whitelist enforced.',
      runtime: 'mock',
      containerName: 'spiffo-pz-riverside-requiem',
      image: 'spiffo/pz-server:41.78.16',
      status: 'running',
      health: 'healthy',
      game: {
        serverName: 'servertest',
        publicName: 'Riverside Requiem [EU]',
        port: 16261,
        udpPort: 16262,
        rconPort: 27015,
        maxPlayers: 32,
        playersOnline: 5,
        mapName: 'Muldraugh, KY',
        version: '41.78.16',
        pvp: false,
        passwordProtected: true,
        modsCount: 3,
      },
      resources: { cpuCores: 4, memoryMb: 8192, diskGb: 100 },
      autoBackup: { ...defaultAutoBackup },
      autoRestart: { ...defaultAutoRestart },
      createdAt: daysAgo(21),
      updatedAt: hoursAgo(2),
      lastStartedAt: daysAgo(3),
    },
    {
      id: SERVER_FORT,
      name: 'Fort Redstone',
      slug: 'fort-redstone',
      description: 'Weekend PvP scrim server. Vanilla-plus mods, fast nights, loot turned up.',
      runtime: 'mock',
      containerName: 'spiffo-pz-fort-redstone',
      image: 'spiffo/pz-server:41.78.16',
      status: 'stopped',
      health: 'unknown',
      game: {
        serverName: 'fortredstone',
        publicName: 'Fort Redstone — Weekends',
        port: 16271,
        udpPort: 16272,
        rconPort: 27025,
        maxPlayers: 24,
        playersOnline: 0,
        mapName: 'West Point, KY',
        version: '41.78.16',
        pvp: true,
        passwordProtected: true,
        modsCount: 1,
      },
      resources: { cpuCores: 2, memoryMb: 4096, diskGb: 50 },
      autoBackup: { ...defaultAutoBackup, enabled: false, intervalHours: 12, retentionDays: 7, maxCount: 10 },
      autoRestart: { ...defaultAutoRestart, enabled: false, dailyAt: '05:00' },
      createdAt: daysAgo(9),
      updatedAt: hoursAgo(5),
      lastStartedAt: daysAgo(2),
    },
  ];
}

export function makeStats(server: Server, seed: number): Stats {
  const rand = mulberry32(seed + server.id.charCodeAt(1));
  const running = server.status === 'running' || server.status === 'starting' || server.status === 'restarting';
  const cpu = running ? 24 + rand() * 26 : 0;
  const memory = running ? 4200 + rand() * 1400 : 0;
  const disk = server.id === SERVER_RIVERSIDE ? 18.4 : 7.2;
  const uptime = running
    ? Math.max(60, Math.floor((Date.now() - new Date(server.lastStartedAt ?? Date.now()).getTime()) / 1000))
    : 0;
  return {
    cpuPercent: Number(cpu.toFixed(1)),
    memoryUsedMb: Math.round(memory),
    memoryLimitMb: server.resources.memoryMb,
    diskUsedGb: disk,
    diskLimitGb: server.resources.diskGb,
    uptimeSec: uptime,
    networkRxMb: running ? 18_420 : 0,
    networkTxMb: running ? 9_318 : 0,
    playersOnline: running ? server.game.playersOnline : 0,
    sampledAt: nowIso(),
  };
}

export function makeHistory(server: Server, range: '1h' | '24h' = '24h'): HistoryPoint[] {
  const rand = mulberry32(server.id === SERVER_RIVERSIDE ? 7412 : 9183);
  const points = range === '1h' ? 12 : 24;
  const interval = range === '1h' ? 5 * 60_000 : 60 * 60_000;
  const running = server.status === 'running';
  return Array.from({ length: points }, (_, index) => {
    const ts = new Date(Date.now() - (points - 1 - index) * interval);
    const wave = Math.sin(index / 2.4) * 12;
    return {
      ts: iso(ts),
      cpuPercent: Number((running ? 32 + wave + rand() * 10 : 0).toFixed(1)),
      memoryMb: Math.round(running ? 4700 + wave * 24 + rand() * 320 : 0),
      playersOnline: running ? Math.max(1, Math.min(8, Math.round(4 + Math.sin(index / 3) * 2 + rand()))) : 0,
      diskGb: Number((server.id === SERVER_RIVERSIDE ? 17.8 + index * 0.025 : 7.2).toFixed(2)),
    };
  });
}

export function makeHealth(server: Server, steamConfigured: boolean): HealthCheck[] {
  const running = server.status === 'running';
  if (!running) {
    return [
      {
        key: 'container',
        label: 'Container',
        status: 'warn',
        message: `${server.containerName} is stopped.`,
        latencyMs: null,
      },
      { key: 'rcon', label: 'RCON', status: 'unknown', message: 'Offline with the server.', latencyMs: null },
      { key: 'save', label: 'World save', status: 'pass', message: 'Last save is intact.', latencyMs: null },
      {
        key: 'disk',
        label: 'Disk',
        status: 'pass',
        message: `${server.resources.diskGb} GB volume mounted.`,
        latencyMs: null,
      },
      {
        key: 'backups',
        label: 'Backups',
        status: server.autoBackup.enabled ? 'pass' : 'warn',
        message: server.autoBackup.enabled ? 'Auto-backup armed.' : 'Auto-backup is off.',
        latencyMs: null,
      },
      {
        key: 'steam',
        label: 'Steam',
        status: steamConfigured ? 'pass' : 'warn',
        message: steamConfigured ? 'Workshop metadata available.' : 'No API key configured.',
        latencyMs: null,
      },
    ];
  }
  return [
    { key: 'container', label: 'Container', status: 'pass', message: 'Up 3d 08h · healthy', latencyMs: null },
    { key: 'rcon', label: 'RCON', status: 'pass', message: 'Answering commands.', latencyMs: 18 },
    { key: 'save', label: 'World save', status: 'pass', message: 'Saved 4 minutes ago.', latencyMs: null },
    {
      key: 'disk',
      label: 'Disk',
      status: 'pass',
      message: `${server.id === SERVER_RIVERSIDE ? '18.4' : '7.2'} of ${server.resources.diskGb} GB used.`,
      latencyMs: null,
    },
    { key: 'backups', label: 'Backups', status: 'pass', message: 'Last archive 3 hours ago.', latencyMs: null },
    {
      key: 'steam',
      label: 'Steam',
      status: steamConfigured ? 'pass' : 'warn',
      message: steamConfigured ? 'Workshop metadata cached.' : 'No Steam API key configured.',
      latencyMs: null,
    },
  ];
}

/* ------------------------------------------------------------------ */
/* Logs                                                               */
/* ------------------------------------------------------------------ */

const logTemplates: Array<{ level: LogLevel; source: LogSource; message: string }> = [
  { level: 'info', source: 'server', message: 'Connected new player "Mara Voss" (Steam: 76561198044123712)' },
  { level: 'info', source: 'server', message: 'Connected new player "Bishop" (Steam: 76561198112094773)' },
  { level: 'chat', source: 'rcon', message: '"Mara Voss": anyone got a spare axe? at the warehouse' },
  { level: 'chat', source: 'rcon', message: '"Bishop": zeds on the main street, stay off the road' },
  { level: 'chat', source: 'rcon', message: '"Scrap": found a working van behind the motel. keys are in it' },
  { level: 'info', source: 'server', message: 'Saving world (Muldraugh, KY)' },
  { level: 'info', source: 'server', message: 'World save complete · 214 ms' },
  { level: 'debug', source: 'server', message: 'Zombie population density recalculated for cell 33,22' },
  { level: 'debug', source: 'server', message: 'Lighting update: 06:12 → 06:18 (fog 0.22)' },
  { level: 'warn', source: 'server', message: 'Lua: MoreTraits has no version marker; loading anyway' },
  { level: 'warn', source: 'rcon', message: 'RCON response took 184 ms (threshold 150 ms)' },
  { level: 'error', source: 'server', message: 'Workshop metadata request timed out; using cached copy for FRUsedCars' },
  { level: 'system', source: 'panel', message: 'RCON session opened on 127.0.0.1:27015' },
  { level: 'system', source: 'panel', message: 'Container health probe passed · 11 ms' },
  { level: 'admin', source: 'panel', message: 'Broadcast queued: "Server restarts in 10 minutes. Find a bed."' },
  { level: 'admin', source: 'rcon', message: '[admin] Rusty: teleported Mara Voss to Riverside safehouse' },
  { level: 'info', source: 'rcon', message: 'Player "Dr. Wren" disinfected a wound (alcohol wipe)' },
  { level: 'info', source: 'rcon', message: 'Zombie killed: 1,204 total this session' },
  { level: 'debug', source: 'rcon', message: 'Inventory sync: 5 players · 268 items tracked' },
  { level: 'info', source: 'server', message: 'Weather: heavy rain easing, temperature 11°C' },
  { level: 'info', source: 'server', message: 'Vehicle "Chevalier Dart" started by Trucker Dan' },
  { level: 'info', source: 'server', message: 'Connected new player "Nora Quinn" (Steam: 76561198220031104)' },
  { level: 'info', source: 'server', message: 'Player "Nora Quinn" disconnected' },
  { level: 'warn', source: 'server', message: '"Scrap" moved 46 tiles in one tick; position corrected' },
  { level: 'chat', source: 'rcon', message: '"Dr. Wren": clinic is open. bring bandages, not bites' },
  { level: 'system', source: 'panel', message: 'Backup archive verified · checksum OK' },
  { level: 'info', source: 'server', message: 'Lua: loaded 43 mods, 3 workshop subscriptions active' },
  { level: 'debug', source: 'server', message: 'Chunk (33,21) loaded in 6.4 ms' },
  { level: 'info', source: 'rcon', message: 'Player "Scrap" repaired a generator (Electronics 4)' },
  { level: 'admin', source: 'panel', message: '[admin] Rusty: whitelisted "Cass" for the weekend' },
  { level: 'info', source: 'server', message: 'Rain collector filled · 4 units of tainted water' },
  { level: 'debug', source: 'server', message: 'Pathfinding cache hit ratio 0.94' },
  { level: 'chat', source: 'rcon', message: '"Bishop": power is out on the west side. generator at the school' },
  { level: 'warn', source: 'panel', message: 'Storage crossing 60% threshold (18.4 / 30 GB world volume)' },
  { level: 'info', source: 'server', message: 'Helicopter event scheduled for day 34 · 09:40' },
  { level: 'system', source: 'panel', message: 'Metrics sample written (cpu 41%, mem 5.1 GB)' },
  { level: 'info', source: 'server', message: 'Player "Mara Voss" read a skill book (Carpentry 2 → 3)' },
  { level: 'debug', source: 'rcon', message: 'Safehouse grid refreshed · 2 claimed buildings' },
  { level: 'error', source: 'server', message: 'Failed to resolve Steam avatar for 76561198220031104 (offline cache miss)' },
  { level: 'info', source: 'server', message: 'Fully connected to Steam. Public name registered.' },
];

export function seedLogs(server: Server): LogLine[] {
  if (server.id !== SERVER_RIVERSIDE) {
    return [
      {
        id: 1,
        ts: daysAgo(2),
        level: 'system',
        source: 'panel',
        message: 'Server stopped by scheduler (daily restart).',
        serverId: server.id,
      },
      {
        id: 2,
        ts: daysAgo(2),
        level: 'info',
        source: 'server',
        message: 'World save complete in 188 ms.',
        serverId: server.id,
      },
      {
        id: 3,
        ts: daysAgo(2),
        level: 'info',
        source: 'panel',
        message: 'Container spiffo-pz-fort-redstone stopped cleanly.',
        serverId: server.id,
      },
    ];
  }
  const rand = mulberry32(20261222);
  const total = 260;
  const lines: LogLine[] = [];
  let at = Date.now() - 46 * 60_000;
  for (let index = 0; index < total; index += 1) {
    const template = logTemplates[Math.floor(rand() * logTemplates.length)];
    at += Math.floor(3000 + rand() * 12000);
    lines.push({
      id: index + 1,
      ts: iso(new Date(Math.min(at, Date.now() - 500))),
      level: template.level,
      source: template.source,
      message: template.message,
      serverId: server.id,
    });
  }
  return lines;
}

export type LogTemplate = (typeof logTemplates)[number];
export { logTemplates };

/* ------------------------------------------------------------------ */
/* Players                                                            */
/* ------------------------------------------------------------------ */

const traits = {
  survivor: ['Brave', 'Organized', 'Keen Hearing'],
  mechanic: ['Handy', 'Amateur Mechanic', 'Slow Healer'],
  medic: ['First Aider', 'Fast Learner', 'Weak Stomach'],
  scout: ['Outdoorsman', 'Eagle Eyed', 'Short Sighted'],
  cook: ['Cook', 'Gardener', 'Overweight'],
  brawler: ['Strong', 'Axeman', 'Hemophobic'],
  thief: ['Burglar', 'Dextrous', 'Greedy'],
  farmer: ['Angler', 'Gardener', 'Inconspicuous'],
};

export function seedPlayers(): Player[] {
  const base: Player[] = [
    {
      steamId: '76561198044123712',
      name: 'Mara Voss',
      username: 'maravoss',
      online: true,
      accessLevel: 'user',
      banned: false,
      whitelisted: true,
      lastSeen: minsAgo(2),
      joinedAt: daysAgo(92),
      playtimeSec: 486_240,
      steamAvatarUrl: null,
      ip: '203.0.113.42',
      position: { x: 10_842.4, y: 9_722.1, z: 0 },
      profession: 'Veteran',
      traits: traits.survivor,
    },
    {
      steamId: '76561198112094773',
      name: 'Bishop',
      username: 'bishop_pz',
      online: true,
      accessLevel: 'moderator',
      banned: false,
      whitelisted: true,
      lastSeen: minsAgo(1),
      joinedAt: daysAgo(148),
      playtimeSec: 802_800,
      steamAvatarUrl: null,
      ip: '198.51.100.17',
      position: { x: 10_821.1, y: 9_690.5, z: 0 },
      profession: 'Police Officer',
      traits: ['Keen Hearing', 'Night Owl', 'Weak Stomach'],
    },
    {
      steamId: '76561198077664218',
      name: 'Rusty Nails',
      username: 'rustynails',
      online: true,
      accessLevel: 'admin',
      banned: false,
      whitelisted: true,
      lastSeen: minsAgo(3),
      joinedAt: daysAgo(210),
      playtimeSec: 1_242_600,
      steamAvatarUrl: null,
      ip: '198.51.100.88',
      position: { x: 10_910.8, y: 9_841.2, z: 1 },
      profession: 'Mechanic',
      traits: traits.mechanic,
    },
    {
      steamId: '76561198220031104',
      name: 'Dr. Wren',
      username: 'drwren',
      online: true,
      accessLevel: 'user',
      banned: false,
      whitelisted: true,
      lastSeen: minsAgo(1),
      joinedAt: daysAgo(64),
      playtimeSec: 271_800,
      steamAvatarUrl: null,
      ip: '203.0.113.91',
      position: { x: 10_788.3, y: 9_912.6, z: 0 },
      profession: 'Doctor',
      traits: traits.medic,
    },
    {
      steamId: '76561198334412076',
      name: 'Scrap',
      username: 'scrapheap',
      online: true,
      accessLevel: 'user',
      banned: false,
      whitelisted: true,
      lastSeen: minsAgo(4),
      joinedAt: daysAgo(37),
      playtimeSec: 194_400,
      steamAvatarUrl: null,
      ip: '198.51.100.204',
      position: { x: 10_612.9, y: 9_760.4, z: 0 },
      profession: 'Unemployed',
      traits: ['Lucky', 'Greedy', 'Smoker'],
    },
    {
      steamId: '76561198091220113',
      name: 'Nora Quinn',
      username: 'noraq',
      online: false,
      accessLevel: 'user',
      banned: false,
      whitelisted: true,
      lastSeen: hoursAgo(6),
      joinedAt: daysAgo(120),
      playtimeSec: 338_400,
      steamAvatarUrl: null,
      ip: '203.0.113.60',
      position: null,
      profession: 'Fire Officer',
      traits: ['Brave', 'Athletic', 'Smoker'],
    },
    {
      steamId: '76561198155823940',
      name: 'Trucker Dan',
      username: 'diesel_dan',
      online: false,
      accessLevel: 'user',
      banned: false,
      whitelisted: true,
      lastSeen: hoursAgo(19),
      joinedAt: daysAgo(203),
      playtimeSec: 1_024_200,
      steamAvatarUrl: null,
      ip: '198.51.100.31',
      position: null,
      profession: 'Truck Driver',
      traits: ['Outdoorsman', 'Slow Reader', 'Stout'],
    },
    {
      steamId: '76561198033111882',
      name: 'Wendy',
      username: 'wendy_ashes',
      online: false,
      accessLevel: 'banned',
      banned: true,
      whitelisted: false,
      lastSeen: daysAgo(9),
      joinedAt: daysAgo(52),
      playtimeSec: 61_200,
      steamAvatarUrl: null,
      ip: '203.0.113.144',
      position: null,
      profession: 'Chef',
      traits: traits.cook,
    },
    {
      steamId: '76561198286770041',
      name: 'Ghost',
      username: 'ghost_pz',
      online: false,
      accessLevel: 'user',
      banned: false,
      whitelisted: false,
      lastSeen: daysAgo(3),
      joinedAt: null,
      playtimeSec: 4_320,
      steamAvatarUrl: null,
      ip: '198.51.100.172',
      position: null,
      profession: 'Burglar',
      traits: traits.thief,
    },
    {
      steamId: '76561198044209128',
      name: 'Cass',
      username: 'cass_yard',
      online: false,
      accessLevel: 'moderator',
      banned: false,
      whitelisted: true,
      lastSeen: hoursAgo(31),
      joinedAt: daysAgo(170),
      playtimeSec: 612_600,
      steamAvatarUrl: null,
      ip: '203.0.113.11',
      position: null,
      profession: 'Farmer',
      traits: traits.farmer,
    },
    {
      steamId: '76561198173390257',
      name: 'Old Man Hemlock',
      username: 'hemlock',
      online: false,
      accessLevel: 'user',
      banned: false,
      whitelisted: true,
      lastSeen: daysAgo(2),
      joinedAt: daysAgo(300),
      playtimeSec: 1_871_100,
      steamAvatarUrl: null,
      ip: '198.51.100.9',
      position: null,
      profession: 'Carpenter',
      traits: ['Handy', 'Slow Healer', 'Keen Hearing'],
    },
    {
      steamId: '76561198401238811',
      name: 'Pike',
      username: 'pike_73',
      online: false,
      accessLevel: 'user',
      banned: false,
      whitelisted: true,
      lastSeen: daysAgo(5),
      joinedAt: daysAgo(73),
      playtimeSec: 118_800,
      steamAvatarUrl: null,
      ip: '203.0.113.201',
      position: null,
      profession: 'Nurse',
      traits: ['First Aider', 'Weak', 'Fast Learner'],
    },
  ];
  return base;
}

export function seedFortPlayers(): Player[] {
  return [
    {
      steamId: '76561198199114403',
      name: 'Kilo',
      username: 'kilo_actual',
      online: false,
      accessLevel: 'admin',
      banned: false,
      whitelisted: true,
      lastSeen: daysAgo(2),
      joinedAt: daysAgo(80),
      playtimeSec: 302_400,
      steamAvatarUrl: null,
      ip: '198.51.100.64',
      position: null,
      profession: 'Police Officer',
      traits: ['Brave', 'Marksman', 'Smoker'],
    },
    {
      steamId: '76561198011227735',
      name: 'Redline',
      username: 'redline',
      online: false,
      accessLevel: 'user',
      banned: false,
      whitelisted: true,
      lastSeen: daysAgo(2),
      joinedAt: daysAgo(41),
      playtimeSec: 82_800,
      steamAvatarUrl: null,
      ip: '203.0.113.77',
      position: null,
      profession: 'Mechanic',
      traits: ['Handy', 'Greedy', 'Short Sighted'],
    },
    {
      steamId: '76561198221119903',
      name: 'Tamsin',
      username: 'tamsin',
      online: false,
      accessLevel: 'user',
      banned: false,
      whitelisted: true,
      lastSeen: daysAgo(3),
      joinedAt: daysAgo(32),
      playtimeSec: 60_000,
      steamAvatarUrl: null,
      ip: '198.51.100.120',
      position: null,
      profession: 'Veteran',
      traits: ['Strong', 'Slow Healer', 'Night Owl'],
    },
  ];
}

/* ------------------------------------------------------------------ */
/* Mods                                                               */
/* ------------------------------------------------------------------ */

export const workshopCatalog: WorkshopItem[] = [
  {
    id: '2169435993',
    title: 'Craft Helper',
    description:
      'Inspect any recipe, ingredient chain and workstation requirement without leaving the crafting menu. Searchable, collapsible and built for large mod packs.',
    previewUrl: '/mock/mods/craft-helper.svg',
    creator: 'The Indie Stone Community',
    subscriptions: 184_320,
    fileSize: 8_932_112,
    updatedAt: daysAgo(14),
    tags: ['UI', 'Crafting', 'Quality of Life'],
  },
  {
    id: '2616986064',
    title: 'More Traits',
    description:
      'Forty-plus balanced traits for new and veteran survivors, with proper occupation synergies and sandbox toggles.',
    previewUrl: '/mock/mods/more-traits.svg',
    creator: 'Braven',
    subscriptions: 142_880,
    fileSize: 2_104_112,
    updatedAt: daysAgo(31),
    tags: ['Traits', 'Character', 'Balanced'],
  },
  {
    id: '2897447222',
    title: "Filibuster Rhymes' Used Cars",
    description:
      "A scrapyard's worth of driveable, repairable and gloriously rusty vehicles. Adds parts, mechanics and spawn tables to the vanilla game.",
    previewUrl: '/mock/mods/used-cars.svg',
    creator: 'Filibuster Rhymes',
    subscriptions: 96_540,
    fileSize: 156_234_567,
    updatedAt: daysAgo(7),
    tags: ['Vehicles', 'Mechanics', 'Build 41'],
  },
  {
    id: '2155633528',
    title: 'Superb Survivors!',
    description:
      'Adds friendly and hostile NPC survivors with schedules, factions, barter and a hostile takeover event. Highly configurable.',
    previewUrl: null,
    creator: 'NoMiS',
    subscriptions: 88_210,
    fileSize: 112_441_600,
    updatedAt: daysAgo(45),
    tags: ['NPCs', 'AI', 'Events'],
  },
  {
    id: '2757712193',
    title: 'Expanded Helicopter Events',
    description:
      'More helicopter event types, realistic approaches, extraction opportunities and loot drops. Configurable per sandbox preset.',
    previewUrl: null,
    creator: 'Daddy Diesel',
    subscriptions: 73_480,
    fileSize: 19_442_000,
    updatedAt: daysAgo(19),
    tags: ['Events', 'Loot', 'Expansion'],
  },
  {
    id: '2200143430',
    title: "Brita's Weapon Pack",
    description:
      'Two hundred firearms, attachments and melee options with tuned spawns. Includes a full sandbox menu and vanilla-friendly balancing.',
    previewUrl: null,
    creator: 'Brita',
    subscriptions: 126_770,
    fileSize: 245_112_400,
    updatedAt: daysAgo(90),
    tags: ['Weapons', 'Loot', 'Sandbox'],
  },
  {
    id: '2685168362',
    title: 'Autotsar Trailers',
    description:
      'Towable trailers with real physics, storage compartments and crafting benches. Find them on rural roads and mechanic lots.',
    previewUrl: null,
    creator: 'Autotsar',
    subscriptions: 54_990,
    fileSize: 44_218_000,
    updatedAt: daysAgo(26),
    tags: ['Vehicles', 'Storage', 'Quality of Life'],
  },
];

export function seedFortMods(): Mod[] {
  const item = workshopCatalog.find((entry) => entry.id === '2685168362') ?? workshopCatalog[0];
  return [
    {
      workshopId: item.id,
      modId: 'AutotsarTrailers',
      name: item.title,
      author: item.creator,
      description: item.description,
      previewUrl: item.previewUrl,
      version: '1.2.6',
      enabled: true,
      order: 0,
      sizeBytes: item.fileSize,
      updatedAt: item.updatedAt,
    },
  ];
}

export function seedMods(): Mod[] {
  return workshopCatalog.slice(0, 3).map((item, index) => ({
    workshopId: item.id,
    modId:
      item.id === '2169435993'
        ? 'CraftHelperContinued'
        : item.id === '2616986064'
          ? 'MoreTraits'
          : 'FRUsedCars',
    name: item.title,
    author: item.creator,
    description: item.description,
    previewUrl: item.previewUrl,
    version: item.id === '2169435993' ? '1.4.2' : item.id === '2616986064' ? '2.1.0' : '3.9.1',
    enabled: true,
    order: index,
    sizeBytes: item.fileSize,
    updatedAt: item.updatedAt,
  }));
}

/* ------------------------------------------------------------------ */
/* Configuration                                                      */
/* ------------------------------------------------------------------ */

type FieldSpec = Omit<ConfigField, 'value'> & { value: ConfigValue };

function iniSpecs(server: Server): FieldSpec[] {
  return [
    {
      key: 'PublicName',
      label: 'Public server name',
      type: 'string',
      value: server.game.publicName,
      category: 'Network',
      description: 'Shown in the public server browser. Keep it recognisable.',
      advanced: false,
    },
    {
      key: 'ServerName',
      label: 'Internal server name',
      type: 'string',
      value: server.game.serverName,
      category: 'Network',
      description: 'Used for save folders and configuration files. Changing it starts a new world.',
      advanced: true,
    },
    {
      key: 'PublicPort',
      label: 'Public port',
      type: 'number',
      value: server.game.port,
      category: 'Network',
      description: 'UDP port advertised to the server browser.',
      min: 1024,
      max: 65535,
      advanced: false,
    },
    {
      key: 'RCONPort',
      label: 'RCON port',
      type: 'number',
      value: server.game.rconPort,
      category: 'RCON',
      description: 'Source RCON listener used by Spiffo for commands and player actions.',
      min: 1024,
      max: 65535,
      advanced: false,
    },
    {
      key: 'RCONPassword',
      label: 'RCON password',
      type: 'string',
      value: 'riverside-rcon-2026',
      category: 'RCON',
      description: 'Shared secret for RCON. Rotate it if it has ever been exposed.',
      advanced: false,
    },
    {
      key: 'MaxPlayers',
      label: 'Max players',
      type: 'number',
      value: server.game.maxPlayers,
      category: 'Players',
      description: 'Hard cap on simultaneous survivors. Restart required.',
      min: 1,
      max: 100,
      unit: 'players',
      advanced: false,
    },
    {
      key: 'Open',
      label: 'Open server',
      type: 'boolean',
      value: true,
      category: 'Players',
      description: 'Allow connections without a whitelist entry.',
      advanced: false,
    },
    {
      key: 'PauseEmpty',
      label: 'Pause when empty',
      type: 'boolean',
      value: true,
      category: 'Players',
      description: 'Freeze time and zombies while nobody is online.',
      advanced: false,
    },
    {
      key: 'PVP',
      label: 'Player versus player',
      type: 'boolean',
      value: server.game.pvp,
      category: 'PvP',
      description: 'Allow survivors to damage each other. Use with a clear server rule.',
      advanced: false,
    },
    {
      key: 'SafetySystem',
      label: 'Safety system',
      type: 'boolean',
      value: true,
      category: 'Safety',
      description: 'Require players to toggle PvP intent before combat.',
      advanced: false,
    },
    {
      key: 'ShowSafety',
      label: 'Show safety indicator',
      type: 'boolean',
      value: true,
      category: 'Safety',
      description: 'Display the skull/peace icon beside player names.',
      advanced: false,
    },
    {
      key: 'SafetyToggleTimer',
      label: 'Safety toggle delay',
      type: 'number',
      value: 2,
      category: 'Safety',
      description: 'Seconds before a safety switch takes effect.',
      min: 0,
      max: 30,
      unit: 'sec',
      advanced: true,
    },
    {
      key: 'GlobalChat',
      label: 'Global chat',
      type: 'boolean',
      value: true,
      category: 'Chat',
      description: 'Let survivors talk across the whole map.',
      advanced: false,
    },
    {
      key: 'ChatStreams',
      label: 'Chat streams',
      type: 'list',
      value: 's,r,a,w,y,z',
      category: 'Chat',
      description: 'Comma-separated chat channels relayed to the console (say, radio, admin, whisper, yell, safehouse).',
      advanced: true,
    },
    {
      key: 'ServerWelcomeMessage',
      label: 'Welcome message',
      type: 'multiline',
      value: 'Welcome to Riverside Requiem.\nWhitelist is enforced. Do not build on the main road.\nRestarts daily at 04:30 UTC.',
      category: 'Network',
      description: 'Shown in the chat window after a player connects.',
      advanced: true,
    },
    {
      key: 'PlayerSaveOnDamage',
      label: 'Save on damage',
      type: 'boolean',
      value: true,
      category: 'Players',
      description: 'Flush player state whenever they take damage.',
      advanced: true,
    },
    {
      key: 'UPnP',
      label: 'UPnP port mapping',
      type: 'boolean',
      value: false,
      category: 'Network',
      description: 'Ask the router to map the game port automatically.',
      advanced: true,
    },
    {
      key: 'AntiCheatProtectionType1',
      label: 'Anti-cheat: speed',
      type: 'boolean',
      value: true,
      category: 'Other',
      description: 'Reject impossible movement deltas. Exposed without curation.',
      advanced: true,
    },
    {
      key: 'AntiCheatProtectionType2',
      label: 'Anti-cheat: combat',
      type: 'boolean',
      value: true,
      category: 'Other',
      description: 'Sanity-check hit distance and fire rate.',
      advanced: true,
    },
    {
      key: 'ServerPlayerID',
      label: 'Server player ID',
      type: 'number',
      value: 8_412_970,
      category: 'Other',
      description: 'Legacy identifier used by some mods. Usually leave untouched.',
      advanced: true,
    },
    {
      key: 'ClientCommandFilter',
      label: 'Client command filter',
      type: 'string',
      value: '-vehicle.request.*;-claim.*',
      category: 'Other',
      description: 'Commands blocked from client Lua.',
      advanced: true,
    },
    {
      key: 'WorkshopItems',
      label: 'Workshop subscriptions',
      type: 'list',
      value:
        server.id === SERVER_RIVERSIDE ? '2169435993;2616986064;2897447222' : '2685168362',
      category: 'Other',
      description: 'Steam Workshop IDs subscribed by the server. Managed from the Mods screen.',
      advanced: true,
    },
    {
      key: 'Mods',
      label: 'Active mod IDs',
      type: 'list',
      value: server.id === SERVER_RIVERSIDE ? 'CraftHelperContinued;MoreTraits;FRUsedCars' : 'AutotsarTrailers',
      category: 'Other',
      description: 'Load order of active mods. Disabled mods stay subscribed but are removed from this list.',
      advanced: true,
    },
  ];
}

function sandboxSpecs(server: Server): FieldSpec[] {
  return [
    {
      key: 'ZombieCount',
      label: 'Zombie population',
      type: 'enum',
      value: 'Normal',
      category: 'Zombies',
      description: 'Overall zombie density across the map.',
      options: ['Insane', 'Very High', 'High', 'Normal', 'Low', 'Very Low', 'None'],
      advanced: false,
    },
    {
      key: 'ZombieSpeed',
      label: 'Zombie speed',
      type: 'enum',
      value: 'Random',
      category: 'Zombies',
      description: 'Movement speed of the horde. Random mixes shamblers and sprinters.',
      options: ['Sprinters', 'Fast Shamblers', 'Shamblers', 'Random'],
      advanced: false,
    },
    {
      key: 'ZombieStrength',
      label: 'Zombie strength',
      type: 'enum',
      value: 'Normal',
      category: 'Zombies',
      description: 'How hard zombies hit and how much they can drag you down.',
      options: ['Superhuman', 'Strong', 'Normal', 'Weak'],
      advanced: false,
    },
    {
      key: 'ZombieVulnerability',
      label: 'Zombie toughness',
      type: 'enum',
      value: 'Normal',
      category: 'Zombies',
      description: 'Hit points and resistance to melee damage.',
      options: ['Tough', 'Normal', 'Fragile'],
      advanced: true,
    },
    {
      key: 'ZombieLore',
      label: 'Zombie lore',
      type: 'enum',
      value: 'Proper Zombies',
      category: 'Zombies',
      description: 'Behaviour package. Proper Zombies use classic slow infection.',
      options: ['Proper Zombies', 'Fast Zombies', 'Night Sprinter', 'Feral'],
      advanced: true,
    },
    {
      key: 'LootRarity',
      label: 'Loot rarity',
      type: 'enum',
      value: 'Rare',
      category: 'Loot',
      description: 'Global multiplier for container loot.',
      options: ['Abundant', 'Common', 'Normal', 'Rare', 'Scarce', 'Very Scarce'],
      advanced: false,
    },
    {
      key: 'FoodLoot',
      label: 'Food loot',
      type: 'enum',
      value: 'Scarce',
      category: 'Loot',
      description: 'Chance of food in residential and commercial containers.',
      options: ['Abundant', 'Common', 'Normal', 'Rare', 'Scarce'],
      advanced: false,
    },
    {
      key: 'WeaponLoot',
      label: 'Weapon loot',
      type: 'enum',
      value: 'Rare',
      category: 'Loot',
      description: 'Firearm and melee spawn frequency.',
      options: ['Abundant', 'Common', 'Normal', 'Rare', 'Very Rare'],
      advanced: false,
    },
    {
      key: 'MedicalLoot',
      label: 'Medical loot',
      type: 'enum',
      value: 'Normal',
      category: 'Loot',
      description: 'Bandages, pills and surgical supplies in clinics and bathrooms.',
      options: ['Abundant', 'Common', 'Normal', 'Rare', 'Scarce'],
      advanced: true,
    },
    {
      key: 'DayLength',
      label: 'Day length',
      type: 'number',
      value: 2,
      category: 'Time',
      description: 'Real-world hours per in-game day.',
      min: 1,
      max: 24,
      unit: 'hours',
      advanced: false,
    },
    {
      key: 'StartMonth',
      label: 'Start month',
      type: 'number',
      value: 7,
      category: 'Time',
      description: 'Month the apocalypse begins (1–12).',
      min: 1,
      max: 12,
      advanced: true,
    },
    {
      key: 'StartDay',
      label: 'Start day',
      type: 'number',
      value: 9,
      category: 'Time',
      description: 'Day of the month the apocalypse begins.',
      min: 1,
      max: 28,
      advanced: true,
    },
    {
      key: 'GlobalTemperature',
      label: 'Global temperature',
      type: 'number',
      value: 11,
      category: 'Weather',
      description: 'Baseline temperature in Celsius. Weather shifts around it.',
      min: -30,
      max: 45,
      unit: '°C',
      advanced: false,
    },
    {
      key: 'RainChance',
      label: 'Rain chance',
      type: 'number',
      value: 35,
      category: 'Weather',
      description: 'Chance of rain per weather roll.',
      min: 0,
      max: 100,
      unit: '%',
      advanced: true,
    },
    {
      key: 'FogChance',
      label: 'Fog chance',
      type: 'number',
      value: 18,
      category: 'Weather',
      description: 'Chance of morning fog. Reduces vision at range.',
      min: 0,
      max: 100,
      unit: '%',
      advanced: true,
    },
    {
      key: 'FarmingSpeed',
      label: 'Farming speed',
      type: 'enum',
      value: 'Normal',
      category: 'Farming',
      description: 'Crop growth multiplier.',
      options: ['Very Fast', 'Fast', 'Normal', 'Slow', 'Very Slow'],
      advanced: false,
    },
    {
      key: 'PlantResilience',
      label: 'Plant resilience',
      type: 'enum',
      value: 'Normal',
      category: 'Farming',
      description: 'How well crops survive neglect and disease.',
      options: ['Very Resilient', 'Resilient', 'Normal', 'Fragile'],
      advanced: true,
    },
    {
      key: 'MeleeWeaponDamage',
      label: 'Melee damage',
      type: 'number',
      value: 1.2,
      category: 'Combat',
      description: 'Multiplier applied to all melee weapons.',
      min: 0.2,
      max: 3,
      unit: '×',
      advanced: false,
    },
    {
      key: 'FireSpread',
      label: 'Fire spread',
      type: 'boolean',
      value: true,
      category: 'Combat',
      description: 'Let fire jump between flammable tiles and buildings.',
      advanced: true,
    },
    {
      key: 'VehicleEasyUse',
      label: 'Easy vehicle use',
      type: 'boolean',
      value: false,
      category: 'Vehicles',
      description: 'Skip the key requirement for entering and starting vehicles.',
      advanced: false,
    },
    {
      key: 'CarGasConsumption',
      label: 'Fuel consumption',
      type: 'number',
      value: 1,
      category: 'Vehicles',
      description: 'Multiplier for vehicle fuel burn.',
      min: 0.1,
      max: 3,
      unit: '×',
      advanced: true,
    },
    {
      key: 'VehicleRough',
      label: 'Rough vehicle spawns',
      type: 'list',
      value: 'Chevalier Dart,Chevalier Step Van,Valuline',
      category: 'Vehicles',
      description: 'Vehicles that may spawn heavily damaged. Edit as a comma list.',
      advanced: true,
    },
    {
      key: 'SandboxZombies2PlayerDamage',
      label: 'Zombie damage to players',
      type: 'number',
      value: 1,
      category: 'Combat',
      description: 'Advanced multiplier from the raw sandbox table.',
      min: 0,
      max: 4,
      unit: '×',
      advanced: true,
    },
    {
      key: 'WaterShutModifier',
      label: 'Water shutoff (days)',
      type: 'number',
      value: 14,
      category: 'Other',
      description: 'Days until the water utility fails. -1 disables shutoff.',
      min: -1,
      max: 365,
      advanced: true,
    },
    {
      key: 'ElecShutModifier',
      label: 'Power shutoff (days)',
      type: 'number',
      value: 21,
      category: 'Other',
      description: 'Days until the power grid fails. -1 disables shutoff.',
      min: -1,
      max: 365,
      advanced: true,
    },
    {
      key: 'AlarmDecay',
      label: 'Alarm decay',
      type: 'number',
      value: 1,
      category: 'Other',
      description: 'How quickly house alarms lose battery.',
      min: 0,
      max: 5,
      unit: '×',
      advanced: true,
    },
  ];
}

function valueToIni(value: ConfigValue): string {
  if (typeof value === 'boolean') return value ? 'true' : 'false';
  return String(value);
}

function buildIniRaw(fields: ConfigField[]): string {
  const header = [
    '# Project Zomboid server configuration',
    '# Managed by Spiffo Panel — edits here are applied on save.',
    '',
  ];
  return [
    ...header,
    ...fields.map((field) =>
      field.type === 'multiline'
        ? `${field.key}=${String(field.value).replaceAll('\n', '\\n')}`
        : `${field.key}=${valueToIni(field.value)}`,
    ),
  ].join('\n');
}

function luaValue(value: ConfigValue): string {
  if (typeof value === 'string') return JSON.stringify(value);
  return valueToIni(value);
}

function buildSandboxRaw(fields: ConfigField[], server: Server): string {
  return [
    `-- ${server.game.serverName}_SandboxVars.lua`,
    '-- Generated from the curated sandbox table. Comments are preserved on save.',
    '',
    'SandboxVars = {',
    ...fields.map((field) => `    ${field.key} = ${luaValue(field.value)},`),
    '}',
  ].join('\n');
}

export function buildConfig(server: Server): { ini: ConfigFile; sandbox: ConfigFile } {
  const makeFields = (specs: FieldSpec[]): ConfigField[] => specs.map((spec) => ({ ...spec }));
  const iniFields = makeFields(iniSpecs(server));
  const sandboxFields = makeFields(sandboxSpecs(server));
  return {
    ini: {
      file: 'ini',
      path: `/data/servers/${server.slug}/${server.game.serverName}.ini`,
      raw: buildIniRaw(iniFields),
      values: Object.fromEntries(iniFields.map((field) => [field.key, field.value])),
      fields: iniFields,
    },
    sandbox: {
      file: 'sandbox',
      path: `/data/servers/${server.slug}/${server.game.serverName}_SandboxVars.lua`,
      raw: buildSandboxRaw(sandboxFields, server),
      values: Object.fromEntries(sandboxFields.map((field) => [field.key, field.value])),
      fields: sandboxFields,
    },
  };
}

export function refreshConfigRaw(server: Server, config: { ini: ConfigFile; sandbox: ConfigFile }): void {
  config.ini.values = Object.fromEntries(config.ini.fields.map((field) => [field.key, field.value]));
  config.sandbox.values = Object.fromEntries(config.sandbox.fields.map((field) => [field.key, field.value]));
  config.ini.raw = buildIniRaw(config.ini.fields);
  config.sandbox.raw = buildSandboxRaw(config.sandbox.fields, server);
}

/* ------------------------------------------------------------------ */
/* Backups                                                            */
/* ------------------------------------------------------------------ */

const checksumA = '9c41b2e07d8a6f35b1c4e02a7f9d3b6e5a8c1d2f4e7b9a0c3d5f6e8a1b2c4d70';
const checksumB = '4f7e9a1c3d5b8e0f2a6c8d1b4e7f9a3c5d8e1b6f0a2c4e7d9b1f3a5c8e0d2b64';
const checksumC = 'b6d8f0a2c4e7b9d1f3a5c8e0b2d4f6a8c1e3b5d7f9a0c2e4b6d8f0a1c3e5b7d9';

function yearDay(daysBack: number): string {
  return new Date(Date.now() - daysBack * 86_400_000).toISOString().slice(0, 10);
}

export function seedBackups(): Backup[] {
  return [
    {
      id: '6f8d2c1a-43b7-4a90-b2e5-1f7c9d0e3a11',
      serverId: SERVER_RIVERSIDE,
      label: 'Scheduled · nightly',
      fileName: `riverside-requiem-${yearDay(0)}-0312.tar.zst`,
      sizeBytes: 2_481_233_920,
      compression: 'zstd',
      status: 'completed',
      includesWorld: true,
      checksum: checksumA,
      error: null,
      createdAt: minsAgo(512),
      completedAt: minsAgo(510),
    },
    {
      id: '7a9e3d2b-54c8-4b01-83f6-2a8d0e1f4b22',
      serverId: SERVER_RIVERSIDE,
      label: 'Pre-restart checkpoint',
      fileName: `riverside-requiem-${yearDay(0)}-1540.tar.zst`,
      sizeBytes: 2_449_331_200,
      compression: 'zstd',
      status: 'completed',
      includesWorld: true,
      checksum: checksumB,
      error: null,
      createdAt: minsAgo(1030),
      completedAt: minsAgo(1028),
    },
    {
      id: '8b0f4e3c-65d9-4c12-9407-3b9e1f2a5c33',
      serverId: SERVER_RIVERSIDE,
      label: 'Scheduled · nightly',
      fileName: `riverside-requiem-${yearDay(1)}-0312.tar.zst`,
      sizeBytes: 2_405_584_512,
      compression: 'zstd',
      status: 'completed',
      includesWorld: true,
      checksum: checksumC,
      error: null,
      createdAt: minsAgo(1568),
      completedAt: minsAgo(1566),
    },
    {
      id: '9c1a5f4d-76e0-4d23-a518-4c0f2a3b6d44',
      serverId: SERVER_RIVERSIDE,
      label: 'Before mod update',
      fileName: `riverside-requiem-${yearDay(2)}-1918.tar.zst`,
      sizeBytes: 2_337_017_856,
      compression: 'gzip',
      status: 'completed',
      includesWorld: true,
      checksum: checksumA,
      error: null,
      createdAt: hoursAgo(55),
      completedAt: hoursAgo(55),
    },
    {
      id: 'ad2b6a5e-87f1-4e34-b629-5d1a3b4c7e55',
      serverId: SERVER_RIVERSIDE,
      label: 'Scheduled · nightly',
      fileName: `riverside-requiem-${yearDay(3)}-0312.tar.zst`,
      sizeBytes: 2_184_396_800,
      compression: 'zstd',
      status: 'completed',
      includesWorld: true,
      checksum: checksumB,
      error: null,
      createdAt: hoursAgo(79),
      completedAt: hoursAgo(79),
    },
    {
      id: 'be3c7b6f-98a2-4f45-c73a-6e2b4c5d8f66',
      serverId: SERVER_RIVERSIDE,
      label: 'Scheduled · nightly',
      fileName: `riverside-requiem-${yearDay(4)}-0312.tar.zst`,
      sizeBytes: 0,
      compression: 'zstd',
      status: 'failed',
      includesWorld: true,
      checksum: null,
      error: 'Archive stream ended before the checksum was written.',
      createdAt: hoursAgo(103),
      completedAt: null,
    },
    {
      id: 'cf4d8c70-a9b3-4056-d84b-7f3c5d6e9a77',
      serverId: SERVER_FORT,
      label: 'Before weekend event',
      fileName: `fort-redstone-${yearDay(2)}-1804.tar.zst`,
      sizeBytes: 812_449_792,
      compression: 'zstd',
      status: 'completed',
      includesWorld: true,
      checksum: checksumC,
      error: null,
      createdAt: hoursAgo(53),
      completedAt: hoursAgo(53),
    },
    {
      id: 'd05e9d81-bac4-4167-e95c-804d6e7f0b88',
      serverId: SERVER_FORT,
      label: 'Scheduled · weekly',
      fileName: `fort-redstone-${yearDay(6)}-0500.tar.zst`,
      sizeBytes: 790_102_016,
      compression: 'gzip',
      status: 'completed',
      includesWorld: true,
      checksum: checksumB,
      error: null,
      createdAt: hoursAgo(149),
      completedAt: hoursAgo(149),
    },
  ];
}

/* ------------------------------------------------------------------ */
/* Audit / alerts / settings                                          */
/* ------------------------------------------------------------------ */

export function seedAudit(): AuditEvent[] {
  const specs: Array<[string, string, string, string | null, 'success' | 'failure']> = [
    ['admin', 'server.save', 'Riverside Requiem', 'Manual save via dashboard', 'success'],
    ['admin', 'backup.create', 'Riverside Requiem', 'Pre-restart checkpoint · 2.45 GB', 'success'],
    ['admin', 'config.update', 'Riverside Requiem', 'Changed MaxPlayers 24 → 32', 'success'],
    ['scheduler', 'backup.create', 'Riverside Requiem', 'Scheduled nightly archive', 'success'],
    ['admin', 'player.ban', 'Wendy', 'Reason: wall glitching at the mall', 'success'],
    ['admin', 'mods.add', 'Riverside Requiem', 'Added 2897447222 (FRUsedCars)', 'success'],
    ['admin', 'server.restart', 'Riverside Requiem', 'Restart with save-first', 'success'],
    ['admin', 'auth.login', 'admin', 'Signed in from 198.51.100.2', 'success'],
    ['admin', 'player.whitelist_add', 'Cass', 'Weekend whitelist', 'success'],
    ['admin', 'settings.update', 'spiffo-panel', 'Updated backup retention', 'success'],
    ['scheduler', 'server.restart', 'Riverside Requiem', 'Daily 04:30 UTC restart', 'success'],
    ['admin', 'console.command', 'Riverside Requiem', 'servermsg "Server restarts in 10 minutes"', 'success'],
    ['admin', 'backup.delete', 'Riverside Requiem', 'Removed archive from 12 Dec', 'success'],
    ['admin', 'player.kick', 'Ghost', 'Reason: idle at spawn', 'success'],
    ['admin', 'config.update', 'Riverside Requiem', 'Changed LootRarity Normal → Rare', 'success'],
    ['admin', 'mods.reorder', 'Riverside Requiem', 'Moved Craft Helper to top', 'success'],
    ['admin', 'auth.login', 'admin', 'Rejected password', 'failure'],
    ['scheduler', 'backup.create', 'Riverside Requiem', 'Archive stream failed', 'failure'],
    ['admin', 'server.stop', 'Fort Redstone', 'Stopped after weekend event', 'success'],
    ['admin', 'player.make_admin', 'Rusty Nails', 'Granted local admin', 'success'],
    ['admin', 'player.unban', 'Wendy', 'Appeal accepted', 'success'],
    ['admin', 'settings.update', 'spiffo-panel', 'Steam API key rotated', 'success'],
    ['admin', 'server.start', 'Riverside Requiem', 'Start after maintenance', 'success'],
    ['admin', 'backup.restore', 'Riverside Requiem', 'Restored pre-mod checkpoint', 'success'],
    ['scheduler', 'server.restart', 'Fort Redstone', 'Skipped: server stopped', 'failure'],
    ['admin', 'player.whitelist_remove', 'Ghost', 'Removed stale whitelist entry', 'success'],
    ['admin', 'config.update', 'Fort Redstone', 'Enabled PvP for weekend', 'success'],
    ['admin', 'server.create', 'Fort Redstone', 'Created from server settings', 'success'],
    ['admin', 'backup.create', 'Fort Redstone', 'Before weekend event · 812 MB', 'success'],
    ['admin', 'auth.login', 'admin', 'Signed in from 198.51.100.2', 'success'],
  ];
  return specs.map((spec, index) => ({
    id: `aud-${String(index + 1).padStart(3, '0')}`,
    ts: hoursAgo(index * 2 + 1),
    actor: spec[0],
    action: spec[1],
    target: spec[2],
    status: spec[4],
    details: spec[3],
    ip: spec[0] === 'scheduler' ? null : '198.51.100.2',
  }));
}

export function seedSettings(): Settings {
  return {
    panelName: 'Spiffo Control',
    timezone: 'UTC',
    steamApiKeySet: true,
    backupDefaults: {
      retentionDays: 14,
      maxCount: 20,
      compression: 'zstd',
      intervalHours: 6,
    },
    updatedAt: hoursAgo(6),
  };
}

export const seedAlerts = [
  {
    id: 'alert-001',
    severity: 'warning' as const,
    title: 'Backup storage climbing',
    message: '11.4 GB across 8 archives. Retention keeps the newest 20 for 14 days.',
    ts: minsAgo(38),
    serverId: SERVER_RIVERSIDE,
  },
  {
    id: 'alert-002',
    severity: 'info' as const,
    title: 'Build 41.78.16 is current',
    message: 'No PZ image update available. Next check runs in 10 hours.',
    ts: hoursAgo(6),
  },
  {
    id: 'alert-003',
    severity: 'warning' as const,
    title: 'RCON latency briefly elevated',
    message: 'One command took 184 ms during the nightly save. No action needed.',
    ts: hoursAgo(9),
    serverId: SERVER_RIVERSIDE,
  },
];