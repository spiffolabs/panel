<script setup lang="ts">
import { computed, onMounted, reactive, ref, watch } from 'vue';
import { useRouter } from 'vue-router';
import {
  Activity,
  AlertTriangle,
  BookOpen,
  Check,
  ChevronLeft,
  ChevronRight,
  ClipboardCheck,
  Container,
  Copy,
  Cpu,
  Database,
  ExternalLink,
  HardDrive,
  KeyRound,
  RefreshCw,
  ServerCog,
  ShieldCheck,
  Terminal,
} from 'lucide-vue-next';
import PageHeader from '@/components/ui/PageHeader.vue';
import Panel from '@/components/ui/Panel.vue';
import Button from '@/components/ui/Button.vue';
import IconButton from '@/components/ui/IconButton.vue';
import Badge from '@/components/ui/Badge.vue';
import StatusPill from '@/components/ui/StatusPill.vue';
import Input from '@/components/ui/Input.vue';
import Select from '@/components/ui/Select.vue';
import CopyButton from '@/components/ui/CopyButton.vue';
import DataTable from '@/components/ui/DataTable.vue';
import type { TableColumn } from '@/components/ui/types';
import Skeleton from '@/components/ui/Skeleton.vue';
import { api, humanizeError } from '@/lib/api';
import { useServersStore } from '@/stores/servers';
import { useUiStore } from '@/stores/ui';
import { useAuthStore } from '@/stores/auth';
import { humanizeAction } from '@/stores/events';
import {
  formatBytes,
  formatDate,
  formatNumber,
  formatPercent,
  formatRelative,
  formatUptime,
} from '@/lib/format';
import type { AuditEvent, AuditResponse, Compression, Settings, SystemInfo } from '@/types/api';

const router = useRouter();
const servers = useServersStore();
const ui = useUiStore();
const auth = useAuthStore();

const system = ref<SystemInfo | null>(null);
const settings = ref<Settings | null>(null);
const systemLoading = ref(true);
const settingsLoading = ref(true);
const systemError = ref('');
const settingsError = ref('');
const refreshing = ref(false);

const panelName = ref('');
const timezone = ref('UTC');
const steamKey = ref('');
const backupDays = ref(14);
const backupMax = ref(20);
const backupInterval = ref(6);
const backupCompression = ref<Compression>('zstd');
const settingsInitial = ref('');
const savingSettings = ref(false);
const formErrors = ref<Record<string, string>>({});

const audit = ref<AuditEvent[]>([]);
const auditTotal = ref(0);
const auditPage = ref(1);
const auditPerPage = 25;
const auditLoading = ref(true);
const auditError = ref('');

const auditColumns: TableColumn[] = [
  { key: 'time', label: 'Time', width: '15%' },
  { key: 'actor', label: 'Actor', width: '11%' },
  { key: 'action', label: 'Action', width: '20%' },
  { key: 'target', label: 'Target', width: '16%' },
  { key: 'status', label: 'Status', width: '9%' },
  { key: 'details', label: 'Details', width: '21%' },
  { key: 'ip', label: 'IP', width: '10%', hideBelow: 'xl' },
];

const timezoneOptions = computed(() => {
  const base = [
    'UTC',
    'Etc/UTC',
    'Europe/London',
    'Europe/Berlin',
    'Europe/Warsaw',
    'America/New_York',
    'America/Chicago',
    'America/Denver',
    'America/Los_Angeles',
    'Australia/Sydney',
    'Asia/Tokyo',
  ];
  const current = settings.value?.timezone;
  const list = current && !base.includes(current) ? [current, ...base] : base;
  return list.map((entry) => ({ label: entry, value: entry }));
});

const auditPageCount = computed(() => Math.max(1, Math.ceil(auditTotal.value / auditPerPage)));
const auditStart = computed(() => (auditTotal.value === 0 ? 0 : (auditPage.value - 1) * auditPerPage + 1));
const auditEnd = computed(() => Math.min(auditTotal.value, auditPage.value * auditPerPage));

const settingsDirty = computed(() => {
  if (!settings.value) return false;
  const snapshot = JSON.stringify({
    panelName: panelName.value,
    timezone: timezone.value,
    backupDays: backupDays.value,
    backupMax: backupMax.value,
    backupInterval: backupInterval.value,
    backupCompression: backupCompression.value,
    steamKey: steamKey.value,
  });
  return snapshot !== settingsInitial.value;
});

const storageUsed = computed(() => {
  if (!system.value) return 0;
  return Math.max(0, system.value.storage.totalGb - system.value.storage.freeGb);
});
const storagePercent = computed(() =>
  system.value && system.value.storage.totalGb > 0
    ? (storageUsed.value / system.value.storage.totalGb) * 100
    : 0,
);
const backupsPercent = computed(() =>
  system.value && system.value.storage.totalGb > 0
    ? (system.value.storage.backupsGb / system.value.storage.totalGb) * 100
    : 0,
);
const usedByOther = computed(() => Math.max(0, storageUsed.value - (system.value?.storage.backupsGb ?? 0)));

function applySettings(target: Settings) {
  settings.value = target;
  panelName.value = target.panelName;
  timezone.value = target.timezone;
  backupDays.value = target.backupDefaults.retentionDays;
  backupMax.value = target.backupDefaults.maxCount;
  backupInterval.value = target.backupDefaults.intervalHours;
  backupCompression.value = target.backupDefaults.compression;
  auth.setPanelIdentity(target.panelName, target.timezone);
  steamKey.value = '';
  settingsInitial.value = JSON.stringify({
    panelName: panelName.value,
    timezone: timezone.value,
    backupDays: backupDays.value,
    backupMax: backupMax.value,
    backupInterval: backupInterval.value,
    backupCompression: backupCompression.value,
    steamKey: steamKey.value,
  });
  formErrors.value = {};
}

async function loadSystem(quiet = false) {
  if (!quiet) systemLoading.value = true;
  systemError.value = '';
  try {
    system.value = await api.system();
  } catch (err) {
    systemError.value = humanizeError(err, 'Could not read runtime diagnostics.');
  } finally {
    systemLoading.value = false;
  }
}

async function loadSettings(quiet = false) {
  if (!quiet) settingsLoading.value = true;
  settingsError.value = '';
  try {
    const result = await api.settings();
    applySettings(result);
  } catch (err) {
    settingsError.value = humanizeError(err, 'Could not load panel settings.');
  } finally {
    settingsLoading.value = false;
  }
}

async function loadAudit() {
  auditLoading.value = true;
  auditError.value = '';
  try {
    const result: AuditResponse = await api.audit(auditPage.value, auditPerPage);
    audit.value = result.items;
    auditTotal.value = result.total;
    if (result.page !== auditPage.value) auditPage.value = result.page;
  } catch (err) {
    auditError.value = humanizeError(err, 'Could not load the audit log.');
  } finally {
    auditLoading.value = false;
  }
}

function validateSettings(): boolean {
  const next: Record<string, string> = {};
  if (!panelName.value.trim()) next.panelName = 'Panel name cannot be empty.';
  if (backupDays.value < 1 || backupDays.value > 365) next.backupDays = 'Between 1 and 365 days.';
  if (backupMax.value < 1 || backupMax.value > 200) next.backupMax = 'Between 1 and 200 archives.';
  if (backupInterval.value < 1 || backupInterval.value > 168) next.backupInterval = 'Between 1 and 168 hours.';
  formErrors.value = next;
  return Object.keys(next).length === 0;
}

async function saveSettings() {
  if (!settings.value || savingSettings.value) return;
  if (!validateSettings()) return;
  savingSettings.value = true;
  try {
    const result = await api.updateSettings({
      panelName: panelName.value.trim(),
      timezone: timezone.value,
      steamApiKey: steamKey.value.trim() || undefined,
      backupDefaults: {
        retentionDays: backupDays.value,
        maxCount: backupMax.value,
        intervalHours: backupInterval.value,
        compression: backupCompression.value,
      },
    });
    applySettings(result);
    ui.success('Panel settings saved', steamKey.value.trim() ? 'Steam API key stored. It will never be shown again.' : 'Runtime settings updated.');
    await loadSystem(true);
  } catch (err) {
    ui.error('Could not save panel settings', humanizeError(err));
  } finally {
    savingSettings.value = false;
  }
}

function resetSettingsForm() {
  if (settings.value) applySettings(settings.value);
}

async function refreshAll() {
  refreshing.value = true;
  await Promise.allSettled([loadSystem(true), loadSettings(true), loadAudit()]);
  refreshing.value = false;
}

function goAuditPage(page: number) {
  if (page < 1 || page > auditPageCount.value || page === auditPage.value) return;
  auditPage.value = page;
  void loadAudit();
}

async function copyDiagnostics() {
  if (!system.value) return;
  const diagnostic = {
    panel: {
      version: system.value.version,
      runtime: system.value.runtime,
      uptimeSec: system.value.uptimeSec,
      panelName: settings.value?.panelName ?? null,
    },
    docker: system.value.docker,
    storage: system.value.storage,
    steamConfigured: system.value.steam.configured,
    generatedAt: new Date().toISOString(),
  };
  try {
    await navigator.clipboard.writeText(JSON.stringify(diagnostic, null, 2));
    ui.success('Diagnostics copied', 'Secrets are excluded from the snapshot.');
  } catch {
    ui.error('Could not copy diagnostics', 'Clipboard access was denied by the browser.');
  }
}

async function copyCommand(command: string, label: string) {
  try {
    await navigator.clipboard.writeText(command);
    ui.success(`${label} copied`, command);
  } catch {
    ui.error('Could not copy command', 'Clipboard access was denied by the browser.');
  }
}

watch(
  () => auditPage.value,
  () => {
    /* loading is triggered by goAuditPage */
  },
);

onMounted(() => {
  void loadSystem();
  void loadSettings();
  void loadAudit();
});
</script>

<template>
  <div>
    <PageHeader
      eyebrow="Panel & runtime"
      title="System"
      description="Docker, host storage, Steam metadata, panel policy and the full audit trail. Everything stays on this machine."
    >
      <template #actions>
        <Button variant="ghost" size="sm" @click="copyDiagnostics">
          <template #icon><ClipboardCheck :size="13" /></template>
          Copy diagnostics
        </Button>
        <Button variant="secondary" size="sm" :loading="refreshing" @click="refreshAll">
          <template #icon><RefreshCw :size="13" /></template>
          Refresh
        </Button>
      </template>
    </PageHeader>

    <div
      v-if="systemError"
      class="mb-4 flex flex-wrap items-center justify-between gap-3 rounded-md border border-red/30 bg-red/[0.06] px-4 py-3"
      role="alert"
    >
      <p class="flex items-center gap-2 text-[11.5px] text-red">
        <AlertTriangle :size="13" />
        {{ systemError }}
      </p>
      <Button variant="ghost" size="sm" @click="loadSystem()">Try again</Button>
    </div>

    <!-- Runtime summary -->
    <div class="mb-4 overflow-hidden rounded-lg border border-line bg-panel shadow-card">
      <div v-if="systemLoading && !system" class="grid grid-cols-2 divide-x divide-y divide-line/60 md:grid-cols-4 md:divide-y-0">
        <div v-for="n in 4" :key="n" class="p-4">
          <Skeleton class="h-3 w-16" />
          <Skeleton class="mt-3 h-6 w-24" />
          <Skeleton class="mt-2 h-3 w-20" />
        </div>
      </div>
      <div v-else-if="system" class="grid grid-cols-2 divide-x divide-y divide-line/60 md:grid-cols-4 md:divide-y-0">
        <div class="p-4">
          <div class="flex items-center justify-between">
            <p class="font-mono text-[8px] uppercase tracking-[0.15em] text-faint">Panel</p>
            <Activity :size="12" class="text-cyan" />
          </div>
          <p class="mt-2 flex items-baseline gap-1.5">
            <span class="text-[20px] font-semibold leading-none tracking-tight text-ink">v{{ system.version }}</span>
            <Badge :tone="system.runtime === 'mock' ? 'cyan' : 'lime'">{{ system.runtime }}</Badge>
          </p>
          <p class="mt-1.5 font-mono text-[9px] uppercase tracking-wider text-faint">uptime {{ formatUptime(system.uptimeSec) }}</p>
        </div>
        <div class="p-4">
          <div class="flex items-center justify-between">
            <p class="font-mono text-[8px] uppercase tracking-[0.15em] text-faint">Docker</p>
            <Container :size="12" :class="system.docker.available ? 'text-lime' : 'text-red'" />
          </div>
          <p class="mt-2 flex items-baseline gap-1.5">
            <span class="text-[20px] font-semibold leading-none tracking-tight" :class="system.docker.available ? 'text-lime' : 'text-red'">
              {{ system.docker.available ? 'Online' : 'Offline' }}
            </span>
            <span class="font-mono text-[9px] text-faint">{{ system.docker.serverVersion ?? 'no version' }}</span>
          </p>
          <p class="mt-1.5 flex items-center gap-1.5 font-mono text-[9px] uppercase tracking-wider text-faint">
            {{ system.docker.containers }} containers
            <Badge v-if="system.docker.isDind" tone="violet">DinD</Badge>
          </p>
        </div>
        <div class="p-4">
          <div class="flex items-center justify-between">
            <p class="font-mono text-[8px] uppercase tracking-[0.15em] text-faint">Storage</p>
            <HardDrive :size="12" class="text-orange" />
          </div>
          <p class="mt-2 flex items-baseline gap-1.5">
            <span class="text-[20px] font-semibold leading-none tracking-tight text-ink">{{ storageUsed.toFixed(1) }}</span>
            <span class="font-mono text-[9px] text-faint">/ {{ system.storage.totalGb }} GB</span>
          </p>
          <div class="mt-2 flex h-1 overflow-hidden rounded-full bg-[#0a100d]">
            <div class="h-full bg-orange/80" :style="{ width: `${Math.min(100, usedByOther / system.storage.totalGb * 100)}%` }" />
            <div class="h-full bg-lime/70" :style="{ width: `${Math.min(100, backupsPercent)}%` }" />
          </div>
          <p class="mt-1 font-mono text-[9px] uppercase tracking-wider text-faint">{{ system.storage.freeGb }} GB free</p>
        </div>
        <div class="p-4">
          <div class="flex items-center justify-between">
            <p class="font-mono text-[8px] uppercase tracking-[0.15em] text-faint">Steam</p>
            <KeyRound :size="12" :class="system.steam.configured ? 'text-lime' : 'text-amber'" />
          </div>
          <p class="mt-2 flex items-baseline gap-1.5">
            <span class="text-[20px] font-semibold leading-none tracking-tight" :class="system.steam.configured ? 'text-lime' : 'text-amber'">
              {{ system.steam.configured ? 'Connected' : 'No key' }}
            </span>
          </p>
          <p class="mt-1.5 font-mono text-[9px] uppercase tracking-wider text-faint">
            {{ system.steam.configured ? 'workshop metadata online' : 'id-only workshop fallback' }}
          </p>
        </div>
      </div>
    </div>

    <div class="grid gap-4 lg:grid-cols-[minmax(0,1.25fr)_minmax(0,1fr)]">
      <div class="min-w-0 space-y-4">
        <!-- Docker -->
        <Panel title="Docker runtime" eyebrow="Container engine" :icon="Container">
          <template #actions>
            <StatusPill :status="system?.docker.available ? 'pass' : 'fail'" :label="system?.docker.available ? 'Reachable' : 'Unavailable'" />
          </template>
          <div v-if="systemLoading && !system" class="space-y-2">
            <Skeleton v-for="n in 5" :key="n" class="h-5" />
          </div>
          <div v-else-if="system" class="space-y-3">
            <div class="grid gap-2 sm:grid-cols-2">
              <div class="rounded border border-line bg-elev px-3 py-2.5">
                <p class="font-mono text-[8px] uppercase tracking-wider text-faint">Daemon host</p>
                <p class="mt-1 flex items-center gap-1 break-all font-mono text-[10px] text-ink">
                  {{ system.docker.host }}
                  <CopyButton :value="system.docker.host" label="Docker host" />
                </p>
              </div>
              <div class="rounded border border-line bg-elev px-3 py-2.5">
                <p class="font-mono text-[8px] uppercase tracking-wider text-faint">Engine version</p>
                <p class="mt-1 font-mono text-[10px] text-ink">{{ system.docker.serverVersion ?? 'not reported' }}</p>
              </div>
              <div class="rounded border border-line bg-elev px-3 py-2.5">
                <p class="font-mono text-[8px] uppercase tracking-wider text-faint">Mode</p>
                <p class="mt-1 flex items-center gap-1.5 font-mono text-[10px] text-ink">
                  {{ system.docker.isDind ? 'Docker-in-Docker' : 'Host socket' }}
                  <Badge :tone="system.docker.isDind ? 'violet' : 'muted'">{{ system.runtime }}</Badge>
                </p>
              </div>
              <div class="rounded border border-line bg-elev px-3 py-2.5">
                <p class="font-mono text-[8px] uppercase tracking-wider text-faint">Containers</p>
                <p class="mt-1 font-mono text-[10px] text-ink">{{ system.docker.containers }} managed</p>
              </div>
            </div>
            <div>
              <p class="mb-1.5 font-mono text-[8px] uppercase tracking-wider text-faint">Daemon limits</p>
              <div class="grid grid-cols-2 gap-2">
                <div class="flex items-center justify-between rounded border border-line bg-panel/60 px-3 py-2">
                  <span class="flex items-center gap-1.5 font-mono text-[9px] uppercase tracking-wider text-faint">
                    <Cpu :size="10" /> CPU
                  </span>
                  <span class="font-mono text-[11px] text-ink">{{ system.docker.limits.cpuCores ?? 'unlimited' }}</span>
                </div>
                <div class="flex items-center justify-between rounded border border-line bg-panel/60 px-3 py-2">
                  <span class="flex items-center gap-1.5 font-mono text-[9px] uppercase tracking-wider text-faint">
                    <Database :size="10" /> RAM
                  </span>
                  <span class="font-mono text-[11px] text-ink">{{ system.docker.limits.memoryMb ? `${system.docker.limits.memoryMb} MB` : 'unlimited' }}</span>
                </div>
              </div>
            </div>
            <p v-if="!system.docker.available" class="rounded border border-red/25 bg-red/[0.05] px-3 py-2.5 text-[10.5px] leading-relaxed text-red">
              Docker is not reachable. Game server controls will return 503 until the daemon or DinD
              container is running. Mock runtime is safe for demo only.
            </p>
            <div class="flex flex-wrap items-center gap-2 border-t border-line/60 pt-3">
              <code class="rounded border border-line bg-[#0a100f] px-2 py-1 font-mono text-[9px] text-muted">docker info</code>
              <button
                type="button"
                class="flex items-center gap-1 font-mono text-[9px] uppercase tracking-wider text-faint hover:text-ink"
                @click="copyCommand(`docker info --format '{{ .ServerVersion }}'`, 'Docker command')"
              >
                <Copy :size="10" />
                copy
              </button>
            </div>
          </div>
        </Panel>

        <!-- Storage -->
        <Panel title="Storage" eyebrow="Host volume" :icon="HardDrive">
          <div v-if="system" class="space-y-4">
            <div class="flex items-center justify-between gap-3 rounded border border-line bg-elev px-3 py-2.5">
              <div class="min-w-0">
                <p class="font-mono text-[8px] uppercase tracking-wider text-faint">Data directory</p>
                <p class="mt-1 truncate font-mono text-[10px] text-ink">{{ system.storage.dataDir }}</p>
              </div>
              <CopyButton :value="system.storage.dataDir" label="data directory" />
            </div>
            <div>
              <div class="mb-2 flex items-baseline justify-between">
                <span class="font-mono text-[9px] uppercase tracking-wider text-faint">Capacity</span>
                <span class="font-mono text-[10px] text-ink">
                  {{ storageUsed.toFixed(1) }} / {{ system.storage.totalGb }} GB
                  <span class="text-faint">· {{ formatPercent(storagePercent, 1) }}</span>
                </span>
              </div>
              <div class="flex h-2 overflow-hidden rounded-sm bg-[#0a100d]">
                <div class="h-full bg-orange/80" :style="{ width: `${Math.min(100, (usedByOther / system.storage.totalGb) * 100)}%` }" />
                <div class="h-full bg-lime/70" :style="{ width: `${Math.min(100, backupsPercent)}%` }" />
              </div>
              <div class="mt-2 flex flex-wrap items-center gap-3 font-mono text-[9px] uppercase tracking-wider text-faint">
                <span class="flex items-center gap-1"><span class="h-1.5 w-1.5 rounded-sm bg-orange/80" /> world & data</span>
                <span class="flex items-center gap-1"><span class="h-1.5 w-1.5 rounded-sm bg-lime/70" /> backups</span>
                <span class="ml-auto">{{ system.storage.freeGb }} GB free</span>
              </div>
            </div>
            <div class="grid grid-cols-2 gap-2">
              <div class="rounded border border-line bg-panel/60 px-3 py-2">
                <p class="font-mono text-[8px] uppercase tracking-wider text-faint">Backups</p>
                <p class="mt-1 font-mono text-[12px] text-ink">{{ system.storage.backupsGb.toFixed(1) }} GB</p>
              </div>
              <div class="rounded border border-line bg-panel/60 px-3 py-2">
                <p class="font-mono text-[8px] uppercase tracking-wider text-faint">Free</p>
                <p class="mt-1 font-mono text-[12px] text-lime">{{ system.storage.freeGb.toFixed(1) }} GB</p>
              </div>
            </div>
          </div>
          <div v-else class="space-y-2">
            <Skeleton v-for="n in 4" :key="n" class="h-6" />
          </div>
        </Panel>

        <!-- Steam -->
        <Panel title="Steam Web API" eyebrow="Workshop & avatars" :icon="KeyRound">
          <template #actions>
            <Badge :tone="system?.steam.configured ? 'lime' : 'amber'" dot>
              {{ system?.steam.configured ? 'configured' : 'not configured' }}
            </Badge>
          </template>
          <div class="space-y-3">
            <p class="text-[11px] leading-relaxed text-muted">
              The key unlocks workshop search, metadata refresh and player avatars. It is write-only:
              the panel never returns it, and it is stored server-side.
            </p>
            <div class="flex flex-wrap items-center gap-2">
              <a
                href="https://steamcommunity.com/dev/apikey"
                target="_blank"
                rel="noopener noreferrer"
                class="inline-flex items-center gap-1.5 font-mono text-[9px] uppercase tracking-wider text-orange hover:text-orange-hi"
              >
                Get a Steam Web API key
                <ExternalLink :size="10" />
              </a>
              <span class="h-3 w-px bg-line" />
              <code class="font-mono text-[9px] text-faint">SPIFFO_STEAM_API_KEY</code>
              <CopyButton value="SPIFFO_STEAM_API_KEY" label="Steam key variable" />
            </div>
            <div class="rounded border border-line bg-elev px-3 py-2.5">
              <p class="flex items-start gap-2 text-[10.5px] leading-relaxed text-muted">
                <ShieldCheck :size="13" class="mt-0.5 shrink-0 text-lime" />
                Without a key, workshop items can still be added by ID. Search and previews stay
                offline, and entries fall back to the numeric ID as their name.
              </p>
            </div>
          </div>
        </Panel>

        <!-- Docs hints -->
        <Panel title="Operator notes" eyebrow="Copyable hints" :icon="BookOpen">
          <div class="space-y-2">
            <div class="flex items-center justify-between gap-2 rounded border border-line bg-elev px-3 py-2">
              <code class="truncate font-mono text-[9.5px] text-muted">docker compose --profile dind up -d</code>
              <CopyButton :value="`docker compose --profile dind up -d`" label="DinD compose command" />
            </div>
            <div class="flex items-center justify-between gap-2 rounded border border-line bg-elev px-3 py-2">
              <code class="truncate font-mono text-[9.5px] text-muted">curl -s /api/v1/health</code>
              <CopyButton :value="'curl -s /api/v1/health'" label="health check" />
            </div>
            <a
              href="/api/v1/health"
              target="_blank"
              rel="noopener noreferrer"
              class="flex items-center justify-between gap-2 rounded border border-line bg-panel px-3 py-2 text-[10.5px] text-muted transition-colors hover:border-linehi hover:text-ink"
            >
              Open live health JSON
              <ExternalLink :size="11" class="text-faint" />
            </a>
            <p class="px-1 pt-1 font-mono text-[8.5px] uppercase leading-relaxed tracking-wider text-faint">
              Backend contract lives in docs/API.md · design system in docs/DESIGN.md · no telemetry
            </p>
          </div>
        </Panel>
      </div>

      <!-- Panel settings -->
      <div class="min-w-0 space-y-4">
        <Panel title="Panel settings" eyebrow="Control room identity" :icon="ServerCog">
          <div v-if="settingsLoading" class="space-y-3">
            <Skeleton v-for="n in 5" :key="n" class="h-9" />
          </div>
          <div v-else-if="settingsError" class="rounded border border-red/25 bg-red/[0.05] px-3 py-2.5 text-[11px] text-red">
            {{ settingsError }}
          </div>
          <div v-else class="space-y-4">
            <Input v-model="panelName" label="Panel name" :error="formErrors.panelName" />
            <Select v-model="timezone" label="Timezone" :options="timezoneOptions" hint="Absolute dates and timestamps across the panel render in this timezone. Server schedules are stored in UTC." />

            <div class="border-t border-line/60 pt-3">
              <div class="mb-2 flex items-center justify-between">
                <p class="text-[12px] font-medium text-ink">Steam API key</p>
                <Badge :tone="settings?.steamApiKeySet ? 'lime' : 'muted'" dot>
                  {{ settings?.steamApiKeySet ? 'configured' : 'empty' }}
                </Badge>
              </div>
              <Input
                v-model="steamKey"
                type="password"
                placeholder="Leave blank to keep the current key"
                autocomplete="off"
                revealable
                mono
                hint="Write-only. Saving a key replaces the stored value and enables workshop search."
              />
            </div>

            <div class="border-t border-line/60 pt-3">
              <p class="mb-2 text-[12px] font-medium text-ink">Default backup policy</p>
              <div class="grid grid-cols-2 gap-2.5">
                <Input
                  v-model="backupDays"
                  label="Retention"
                  type="number"
                  :min="1"
                  :max="365"
                  suffix="days"
                  :error="formErrors.backupDays"
                />
                <Input
                  v-model="backupMax"
                  label="Max archives"
                  type="number"
                  :min="1"
                  :max="200"
                  suffix="count"
                  :error="formErrors.backupMax"
                />
                <Input
                  v-model="backupInterval"
                  label="Interval"
                  type="number"
                  :min="1"
                  :max="168"
                  suffix="hours"
                  :error="formErrors.backupInterval"
                />
                <Select
                  v-model="backupCompression"
                  label="Compression"
                  :options="[
                    { value: 'zstd', label: 'zstd' },
                    { value: 'gzip', label: 'gzip' },
                  ]"
                />
              </div>
            </div>

            <div class="flex items-center justify-between gap-2 border-t border-line/60 pt-3">
              <span class="flex items-center gap-1.5 font-mono text-[9px] uppercase tracking-wider" :class="settingsDirty ? 'text-amber' : 'text-faint'">
                <span class="h-1.5 w-1.5 rounded-full" :class="settingsDirty ? 'bg-amber' : 'bg-lime/70'" />
                {{ settingsDirty ? 'unsaved changes' : 'all changes saved' }}
              </span>
              <div class="flex items-center gap-2">
                <Button v-if="settingsDirty" variant="ghost" size="sm" :disabled="savingSettings" @click="resetSettingsForm">Reset</Button>
                <Button variant="primary" size="sm" :loading="savingSettings" :disabled="!settingsDirty" @click="saveSettings">
                  <template #icon><Check :size="12" /></template>
                  Save settings
                </Button>
              </div>
            </div>
            <p class="font-mono text-[8.5px] uppercase tracking-wider text-faint">
              Last updated {{ formatRelative(settings?.updatedAt) }} · v{{ system?.version ?? '—' }}
            </p>
          </div>
        </Panel>

        <Panel title="Deployment facts" eyebrow="At a glance" :icon="Terminal">
          <div class="space-y-2.5">
            <div v-for="fact in [
              { label: 'Runtime', value: system?.runtime ?? '—' },
              { label: 'Version', value: system ? `v${system.version}` : '—' },
              { label: 'Uptime', value: system ? formatUptime(system.uptimeSec) : '—' },
              { label: 'Servers', value: String(servers.items.length) },
            ]" :key="fact.label" class="flex items-center justify-between gap-2">
              <span class="font-mono text-[9px] uppercase tracking-wider text-faint">{{ fact.label }}</span>
              <span class="font-mono text-[10px] uppercase text-ink">{{ fact.value }}</span>
            </div>
            <div class="flex items-center justify-between gap-2 border-t border-line/60 pt-2.5">
              <span class="font-mono text-[9px] uppercase tracking-wider text-faint">Health</span>
              <a href="/api/v1/health" target="_blank" rel="noopener noreferrer" class="flex items-center gap-1 font-mono text-[10px] text-orange hover:text-orange-hi">
                /api/v1/health
                <ExternalLink :size="9" />
              </a>
            </div>
            <p class="pt-1 text-[10px] leading-relaxed text-faint">
              For production, run the compose stack with the DinD profile and a persistent volume for
              <code class="font-mono text-muted">/data</code>. Mock runtime is for evaluation only.
            </p>
          </div>
        </Panel>
      </div>
    </div>

    <!-- Audit log -->
    <div class="mt-5">
      <div class="mb-2.5 flex flex-wrap items-end justify-between gap-2">
        <div>
          <p class="eyebrow">Accountability</p>
          <h2 class="mt-1 text-[16px] font-semibold tracking-[-0.01em] text-ink">Audit log</h2>
          <p class="mt-0.5 text-[11px] text-muted">Every mutating action is recorded. Secrets are never written. Times shown in {{ auth.timezone }}.</p>
        </div>
        <div class="flex items-center gap-2">
          <span class="font-mono text-[9px] uppercase tracking-wider text-faint">{{ formatNumber(auditTotal) }} events</span>
          <Button variant="ghost" size="sm" :loading="auditLoading" @click="loadAudit">Refresh log</Button>
        </div>
      </div>

      <div v-if="auditError" class="mb-3 flex items-center justify-between gap-3 rounded border border-red/30 bg-red/[0.06] px-4 py-2.5 text-[11px] text-red">
        <span>{{ auditError }}</span>
        <Button variant="ghost" size="sm" @click="loadAudit">Retry</Button>
      </div>

      <div class="overflow-hidden rounded-lg border border-line bg-panel shadow-card">
        <DataTable
          :columns="auditColumns"
          :rows="audit"
          :row-key="(event) => event.id"
          :loading="auditLoading"
          :skeleton-rows="8"
          :min-width="'980px'"
          aria-label="Audit log"
        >
          <template #cell-time="{ row }">
            <div class="font-mono text-[10px] leading-relaxed">
              <p class="text-muted">{{ formatRelative(row.ts) }}</p>
              <p class="text-[9px] text-faint">{{ formatDate(row.ts) }}</p>
            </div>
          </template>
          <template #cell-actor="{ row }">
            <span class="font-mono text-[10px]" :class="row.actor === 'scheduler' ? 'text-cyan' : 'text-ink'">{{ row.actor }}</span>
          </template>
          <template #cell-action="{ row }">
            <div>
              <p class="text-[11px] text-ink">{{ humanizeAction(row.action) }}</p>
              <p class="mt-0.5 font-mono text-[8px] text-faint">{{ row.action }}</p>
            </div>
          </template>
          <template #cell-target="{ row }">
            <span class="text-[11px] text-muted">{{ row.target }}</span>
          </template>
          <template #cell-status="{ row }">
            <StatusPill :status="row.status" compact />
          </template>
          <template #cell-details="{ row }">
            <span class="block max-w-[280px] truncate text-[10.5px] text-muted" :title="row.details ?? ''">
              {{ row.details ?? '—' }}
            </span>
          </template>
          <template #cell-ip="{ row }">
            <span class="font-mono text-[9px] text-faint">{{ row.ip ?? 'local' }}</span>
          </template>
          <template #empty>
            <div class="flex flex-col items-center py-4">
              <Terminal :size="22" class="mb-3 text-faint" :stroke-width="1.4" />
              <p class="text-[13px] font-medium text-ink">No audit events yet</p>
              <p class="mt-1 text-[11px] text-muted">Actions will appear as soon as the panel is used.</p>
            </div>
          </template>
        </DataTable>

        <div class="flex flex-wrap items-center justify-between gap-3 border-t border-line/70 bg-elev/40 px-4 py-3">
          <p class="font-mono text-[9px] uppercase tracking-wider text-faint">
            {{ auditStart }}–{{ auditEnd }} of {{ auditTotal }} · page {{ auditPage }}/{{ auditPageCount }}
          </p>
          <div class="flex items-center gap-1">
            <IconButton label="Previous audit page" size="sm" :disabled="auditPage <= 1 || auditLoading" @click="goAuditPage(auditPage - 1)">
              <ChevronLeft />
            </IconButton>
            <span class="px-2 font-mono text-[10px] text-muted">{{ auditPage }} / {{ auditPageCount }}</span>
            <IconButton label="Next audit page" size="sm" :disabled="auditPage >= auditPageCount || auditLoading" @click="goAuditPage(auditPage + 1)">
              <ChevronRight />
            </IconButton>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>