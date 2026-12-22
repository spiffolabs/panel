<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import {
  AlertTriangle,
  Archive,
  CalendarClock,
  Database,
  Download,
  HardDrive,
  History,
  RefreshCw,
  RotateCcw,
  Settings2,
  ShieldCheck,
  Trash2,
} from 'lucide-vue-next';
import PageHeader from '@/components/ui/PageHeader.vue';
import Panel from '@/components/ui/Panel.vue';
import DataTable from '@/components/ui/DataTable.vue';
import type { TableColumn } from '@/components/ui/types';
import Button from '@/components/ui/Button.vue';
import IconButton from '@/components/ui/IconButton.vue';
import Badge from '@/components/ui/Badge.vue';
import StatusPill from '@/components/ui/StatusPill.vue';
import Dropdown from '@/components/ui/Dropdown.vue';
import Modal from '@/components/ui/Modal.vue';
import Input from '@/components/ui/Input.vue';
import Select from '@/components/ui/Select.vue';
import Toggle from '@/components/ui/Toggle.vue';
import Skeleton from '@/components/ui/Skeleton.vue';
import CopyButton from '@/components/ui/CopyButton.vue';
import { api, downloadBackup, humanizeError, isAbortError } from '@/lib/api';
import { useServersStore } from '@/stores/servers';
import { useUiStore } from '@/stores/ui';
import { useEventsStore } from '@/stores/events';
import {
  formatBytes,
  formatDate,
  formatNumber,
  formatPercent,
  formatRelative,
  pct,
} from '@/lib/format';
import type { Backup, BackupsResponse, Compression } from '@/types/api';

const route = useRoute();
const router = useRouter();
const servers = useServersStore();
const ui = useUiStore();
const events = useEventsStore();

const serverId = computed(() => String(route.params.id ?? ''));
const server = computed(() => servers.current);

const backups = ref<Backup[]>([]);
const retention = ref<BackupsResponse['retention']>({ days: 14, maxCount: 20 });
const totalSize = ref(0);
const loading = ref(true);
const refreshing = ref(false);
const error = ref('');
const pendingDownload = ref<string | null>(null);
const pendingDelete = ref<string | null>(null);

const createOpen = ref(false);
const createLabel = ref('');
const createSaveFirst = ref(true);
const createCompression = ref<Compression>('zstd');
const creating = ref(false);
const createError = ref('');

const settingsOpen = ref(false);
const settingsAuto = ref(true);
const settingsInterval = ref(6);
const settingsDays = ref(14);
const settingsMax = ref(20);
const settingsCompression = ref<Compression>('zstd');
const savingSettings = ref(false);
const settingsError = ref('');

const restoreOpen = ref(false);
const restoreTarget = ref<Backup | null>(null);
const restoreSafety = ref(true);
const restoring = ref(false);

let pollTimer: number | undefined;
let loadGeneration = 0;
let loadController: AbortController | null = null;
let restorePollTimer: number | undefined;

interface RestoreJob {
  backupId: string;
  serverId: string;
  label: string;
  fileName: string;
  startedAt: number;
  wasRunning: boolean;
  sawTransition: boolean;
  pollCount: number;
}
const restoreJob = ref<RestoreJob | null>(null);

const avgArchiveBytes = computed(() =>
  completed.value.length ? totalSize.value / completed.value.length : 0,
);

const columns: TableColumn[] = [
  { key: 'backup', label: 'Archive', width: '28%' },
  { key: 'created', label: 'Created', width: '15%' },
  { key: 'size', label: 'Size', width: '10%' },
  { key: 'compression', label: 'Compression', width: '11%' },
  { key: 'checksum', label: 'Checksum', width: '15%' },
  { key: 'status', label: 'Status', width: '10%' },
  { key: 'actions', label: '', width: '5%', align: 'right' },
];

const completed = computed(() => backups.value.filter((backup) => backup.status === 'completed'));
const running = computed(() => backups.value.filter((backup) => backup.status === 'running'));
const latest = computed(() => backups.value[0] ?? null);
const storagePercent = computed(() =>
  pct(totalSize.value, (server.value?.resources.diskGb ?? 100) * 1024 ** 3),
);
const scheduleLabel = computed(() =>
  server.value?.autoBackup.enabled ? `Every ${server.value.autoBackup.intervalHours}h` : 'Auto off',
);

async function loadBackups(quiet = false) {
  const id = serverId.value;
  const request = ++loadGeneration;
  loadController?.abort();
  loadController = new AbortController();
  if (quiet) refreshing.value = true;
  else loading.value = true;
  error.value = '';
  try {
    const result = await api.backups(id, loadController.signal);
    if (request !== loadGeneration || serverId.value !== id) return;
    backups.value = result.items;
    retention.value = result.retention;
    totalSize.value = result.totalSizeBytes;
    ensurePolling();
  } catch (err) {
    if (isAbortError(err) || request !== loadGeneration || serverId.value !== id) return;
    error.value = humanizeError(err, 'Could not load backup archives.');
  } finally {
    if (request === loadGeneration) {
      loading.value = false;
      refreshing.value = false;
    }
  }
}

function ensurePolling() {
  const hasRunning = backups.value.some((backup) => backup.status === 'running');
  if (hasRunning && !pollTimer) {
    pollTimer = window.setInterval(() => void loadBackups(true), 4000);
  } else if (!hasRunning && pollTimer) {
    window.clearInterval(pollTimer);
    pollTimer = undefined;
  }
}

function openCreate() {
  createLabel.value = '';
  createSaveFirst.value = server.value?.status === 'running';
  createCompression.value = server.value?.autoBackup.compression ?? 'zstd';
  createError.value = '';
  createOpen.value = true;
}

async function submitCreate() {
  const id = serverId.value;
  creating.value = true;
  createError.value = '';
  try {
    const result = await api.createBackup(id, {
      label: createLabel.value.trim() || undefined,
      saveFirst: createSaveFirst.value || undefined,
      compression: createCompression.value,
    });
    if (serverId.value !== id) return;
    backups.value = [result.backup, ...backups.value.filter((backup) => backup.id !== result.backup.id)];
    createOpen.value = false;
    ui.success('Backup started', 'The archive is being written. Progress updates live.');
    ensurePolling();
  } catch (err) {
    createError.value = humanizeError(err, 'Could not start the backup.');
  } finally {
    creating.value = false;
  }
}

async function download(backup: Backup) {
  pendingDownload.value = backup.id;
  try {
    await downloadBackup(backup);
    ui.success('Download started', backup.fileName);
  } catch (err) {
    ui.error('Could not download backup', humanizeError(err));
  } finally {
    pendingDownload.value = null;
  }
}

function openRestore(backup: Backup) {
  restoreTarget.value = backup;
  restoreSafety.value = true;
  restoreOpen.value = true;
}

function stopRestorePolling() {
  if (restorePollTimer) window.clearInterval(restorePollTimer);
  restorePollTimer = undefined;
}

function finishRestore(message = 'Restore complete') {
  const label = restoreJob.value?.label;
  stopRestorePolling();
  restoreJob.value = null;
  if (label) ui.success(message, `${label} is now the active world.`);
  void loadBackups(true);
  void servers.loadDetail(serverId.value, true);
}

async function pollRestore() {
  const job = restoreJob.value;
  if (!job) {
    stopRestorePolling();
    return;
  }
  if (serverId.value !== job.serverId) {
    stopRestorePolling();
    restoreJob.value = null;
    return;
  }
  await servers.loadDetail(job.serverId, true);
  await loadBackups(true);
  job.pollCount += 1;
  const status = server.value?.status;
  if (status === 'stopping' || status === 'starting' || status === 'restarting') {
    job.sawTransition = true;
  }
  if (job.pollCount >= 2 && (!job.wasRunning || (job.sawTransition && status === 'running'))) {
    finishRestore();
    return;
  }
  if (job.pollCount >= 4 && job.wasRunning && status === 'running') {
    finishRestore();
    return;
  }
  if (Date.now() - job.startedAt > 45_000) {
    stopRestorePolling();
    restoreJob.value = null;
    ui.warning('Restore is taking longer than expected', 'Check the console and refresh the server state.');
  }
}

function startRestorePolling(job: RestoreJob) {
  stopRestorePolling();
  restorePollTimer = window.setInterval(() => void pollRestore(), 2500);
}

async function submitRestore() {
  if (!restoreTarget.value) return;
  const target = restoreTarget.value;
  const wasRunning = server.value?.status === 'running';
  restoring.value = true;
  try {
    const result = await api.restoreBackup(target.id, restoreSafety.value);
    ui.success('Restore started', result.message);
    restoreOpen.value = false;
    restoreJob.value = {
      backupId: target.id,
      serverId: serverId.value,
      label: target.label,
      fileName: target.fileName,
      startedAt: Date.now(),
      wasRunning,
      sawTransition: false,
      pollCount: 0,
    };
    await servers.loadDetail(serverId.value, true);
    startRestorePolling(restoreJob.value);
  } catch (err) {
    ui.error('Could not restore backup', humanizeError(err));
  } finally {
    restoring.value = false;
  }
}

async function deleteBackup(backup: Backup) {
  if (backup.status === 'running') {
    ui.warning('Backup is still running', 'Wait for the archive to finish before deleting it.');
    return;
  }
  const confirmed = await ui.confirm({
    title: `Delete “${backup.label}”?`,
    consequence:
      'The archive is removed from disk permanently. There is no recycle bin and this cannot be undone.',
    confirmLabel: 'Delete archive',
    tone: 'danger',
  });
  if (!confirmed) return;
  pendingDelete.value = backup.id;
  try {
    await api.deleteBackup(backup.id);
    backups.value = backups.value.filter((entry) => entry.id !== backup.id);
    if (backup.status === 'completed') totalSize.value = Math.max(0, totalSize.value - backup.sizeBytes);
    ui.success('Backup deleted', backup.fileName);
  } catch (err) {
    ui.error('Could not delete backup', humanizeError(err));
  } finally {
    pendingDelete.value = null;
  }
}

function openSettings() {
  const policy = server.value?.autoBackup;
  settingsAuto.value = policy?.enabled ?? true;
  settingsInterval.value = policy?.intervalHours ?? 6;
  settingsDays.value = retention.value.days;
  settingsMax.value = retention.value.maxCount;
  settingsCompression.value = policy?.compression ?? 'zstd';
  settingsError.value = '';
  settingsOpen.value = true;
}

async function saveSettings() {
  if (settingsDays.value < 1 || settingsMax.value < 1) {
    settingsError.value = 'Retention must keep at least one archive for at least one day.';
    return;
  }
  if (settingsAuto.value && (settingsInterval.value < 1 || settingsInterval.value > 168)) {
    settingsError.value = 'Auto-backup interval must be between 1 and 168 hours.';
    return;
  }
  savingSettings.value = true;
  settingsError.value = '';
  try {
    const result = await api.updateBackupSettings(serverId.value, {
      retentionDays: settingsDays.value,
      maxCount: settingsMax.value,
      autoEnabled: settingsAuto.value,
      intervalHours: settingsInterval.value,
      compression: settingsCompression.value,
    });
    retention.value = {
      days: result.autoBackup.retentionDays,
      maxCount: result.autoBackup.maxCount,
    };
    const target = servers.items.find((item) => item.id === serverId.value);
    if (target) target.autoBackup = result.autoBackup;
    settingsOpen.value = false;
    ui.success('Backup policy saved', `${settingsAuto.value ? `Auto every ${settingsInterval.value}h` : 'Auto-backup off'} · keep ${settingsDays.value}d / ${settingsMax.value} archives.`);
  } catch (err) {
    settingsError.value = humanizeError(err, 'Could not save backup settings.');
  } finally {
    savingSettings.value = false;
  }
}

watch(
  () => events.backupRevision,
  () => {
    if (serverId.value) void loadBackups(true);
  },
);

function onRouteQuery() {
  if (route.query.create === '1') {
    openCreate();
    const query = { ...route.query };
    delete query.create;
    void router.replace({ query });
  }
}

watch(() => route.query.create, onRouteQuery);

onMounted(() => {
  void loadBackups();
  onRouteQuery();
});

onBeforeUnmount(() => {
  if (pollTimer) window.clearInterval(pollTimer);
  stopRestorePolling();
  loadController?.abort();
  loadGeneration += 1;
});
</script>

<template>
  <div>
    <PageHeader
      eyebrow="Recovery vault"
      title="Backups"
      :description="`${completed.length} completed archives · ${formatBytes(totalSize)} stored · retention ${retention.days} days / ${retention.maxCount} archives.`"
    >
      <template #actions>
        <Button variant="ghost" size="sm" :loading="refreshing" @click="loadBackups(true)">
          <template #icon><RefreshCw :size="13" /></template>
          Refresh
        </Button>
        <Button variant="secondary" size="sm" @click="openSettings">
          <template #icon><Settings2 :size="13" /></template>
          Policy
        </Button>
        <Button variant="primary" size="sm" @click="openCreate">
          <template #icon><Archive :size="13" /></template>
          New backup
        </Button>
      </template>
    </PageHeader>

    <div
      v-if="running.length"
      class="mb-4 flex flex-wrap items-center gap-3 rounded-md border border-amber/25 bg-amber/[0.05] px-4 py-3"
      role="status"
    >
      <span class="relative flex h-2 w-2">
        <span class="absolute inset-0 animate-pulse-ring rounded-full bg-amber" />
        <span class="relative h-2 w-2 rounded-full bg-amber" />
      </span>
      <div class="min-w-0 flex-1">
        <p class="text-[11.5px] font-medium text-ink">
          {{ running.length }} archive{{ running.length === 1 ? '' : 's' }} running
        </p>
        <div class="mt-1.5 h-1 overflow-hidden rounded-full bg-amber/10">
          <div class="h-full w-1/3 animate-progress-indeterminate rounded-full bg-amber" />
        </div>
      </div>
      <span class="font-mono text-[9px] uppercase tracking-wider text-amber">live via SSE</span>
    </div>

    <div
      v-if="restoreJob"
      class="mb-4 flex flex-wrap items-center gap-3 rounded-md border border-cyan/25 bg-cyan/[0.05] px-4 py-3"
      role="status"
    >
      <span class="relative flex h-2 w-2">
        <span class="absolute inset-0 animate-pulse-ring rounded-full bg-cyan" />
        <span class="relative h-2 w-2 rounded-full bg-cyan" />
      </span>
      <div class="min-w-0 flex-1">
        <p class="text-[11.5px] font-medium text-ink">Restoring “{{ restoreJob.label }}”</p>
        <p class="mt-0.5 text-[10.5px] text-muted">
          {{ server?.status === 'restarting' || server?.status === 'starting' ? 'Server is restarting with the restored world.' : 'Stopping, creating the safety backup, replacing world data, then restarting if needed.' }}
        </p>
        <div class="mt-1.5 h-1 overflow-hidden rounded-full bg-cyan/10">
          <div class="h-full w-1/3 animate-progress-indeterminate rounded-full bg-cyan" />
        </div>
      </div>
      <Button variant="ghost" size="sm" @click="pollRestore">
        <template #icon><RefreshCw :size="12" /></template>
        Refresh state
      </Button>
    </div>

    <div
      v-if="error"
      class="mb-4 flex flex-wrap items-center justify-between gap-3 rounded-md border border-red/30 bg-red/[0.06] px-4 py-3"
      role="alert"
    >
      <p class="flex items-center gap-2 text-[11.5px] text-red">
        <AlertTriangle :size="13" />
        {{ error }}
      </p>
      <Button variant="ghost" size="sm" @click="loadBackups()">Try again</Button>
    </div>

    <!-- Summary -->
    <div class="mb-4 overflow-hidden rounded-lg border border-line bg-panel shadow-card">
      <div class="grid grid-cols-2 divide-x divide-y divide-line/60 md:grid-cols-4 md:divide-y-0">
        <div class="px-4 py-3.5">
          <p class="font-mono text-[8px] uppercase tracking-[0.15em] text-faint">Archives</p>
          <p class="mt-1.5 flex items-baseline gap-1.5">
            <span class="text-[20px] font-semibold leading-none tracking-tight text-ink">{{ formatNumber(completed.length) }}</span>
            <span class="font-mono text-[9px] text-faint">completed</span>
          </p>
          <p class="mt-1 font-mono text-[9px] text-faint">+{{ running.length }} running</p>
        </div>
        <div class="px-4 py-3.5">
          <p class="font-mono text-[8px] uppercase tracking-[0.15em] text-faint">Stored on disk</p>
          <p class="mt-1.5 flex items-baseline gap-1.5">
            <span class="text-[20px] font-semibold leading-none tracking-tight text-ink">{{ formatBytes(totalSize) }}</span>
          </p>
          <p class="mt-1 font-mono text-[9px] text-faint">
            avg {{ formatBytes(avgArchiveBytes) }} / archive · {{ formatPercent(storagePercent, 1) }} of volume
          </p>
        </div>
        <div class="px-4 py-3.5">
          <p class="font-mono text-[8px] uppercase tracking-[0.15em] text-faint">Retention</p>
          <p class="mt-1.5 flex items-baseline gap-1.5">
            <span class="text-[20px] font-semibold leading-none tracking-tight text-ink">{{ retention.days }}d</span>
            <span class="font-mono text-[9px] text-faint">/ {{ retention.maxCount }} max</span>
          </p>
          <p class="mt-1 font-mono text-[9px] text-faint">oldest pruned after each success</p>
        </div>
        <div class="px-4 py-3.5">
          <p class="font-mono text-[8px] uppercase tracking-[0.15em] text-faint">Auto-backup</p>
          <p class="mt-1.5 flex items-baseline gap-1.5">
            <span class="text-[20px] font-semibold leading-none tracking-tight" :class="server?.autoBackup.enabled ? 'text-lime' : 'text-faint'">
              {{ scheduleLabel }}
            </span>
          </p>
          <p class="mt-1 flex items-center gap-1 font-mono text-[9px] text-faint">
            <History :size="9" />
            last {{ latest ? formatRelative(latest.createdAt) : 'never' }}
          </p>
        </div>
      </div>
      <div class="flex flex-wrap items-center justify-between gap-2 border-t border-line/60 px-4 py-2">
        <span class="flex items-center gap-1.5 font-mono text-[9px] uppercase tracking-wider text-faint">
          <ShieldCheck :size="10" class="text-lime" />
          stop, restart and restore always save first
        </span>
        <span class="font-mono text-[9px] uppercase tracking-wider text-faint">
          {{ formatPercent(storagePercent, 1) }} of {{ server?.resources.diskGb ?? 100 }} GB volume
        </span>
      </div>
    </div>

    <!-- Desktop table -->
    <div class="hidden overflow-hidden rounded-lg border border-line bg-panel shadow-card md:block">
      <DataTable
        :columns="columns"
        :rows="backups"
        :row-key="(backup) => backup.id"
        :loading="loading"
        :skeleton-rows="5"
        :min-width="'980px'"
        aria-label="Backup archives"
      >
        <template #cell-backup="{ row }">
          <div class="flex min-w-0 items-start gap-2.5">
            <span
              class="mt-0.5 flex h-7 w-7 shrink-0 items-center justify-center rounded border"
              :class="row.status === 'completed' ? 'border-lime/20 bg-lime/[0.06] text-lime' : row.status === 'failed' ? 'border-red/20 bg-red/[0.06] text-red' : 'border-amber/20 bg-amber/[0.06] text-amber'"
            >
              <Archive :size="12" />
            </span>
            <div class="min-w-0">
              <p class="truncate text-[12px] font-medium text-ink">{{ row.label }}</p>
              <p class="mt-0.5 truncate font-mono text-[9px] text-faint">{{ row.fileName }}</p>
              <p v-if="row.status === 'failed'" class="mt-0.5 truncate text-[9px] text-red">{{ row.error }}</p>
            </div>
          </div>
        </template>
        <template #cell-created="{ row }">
          <div class="font-mono text-[10px] leading-relaxed">
            <p class="text-muted">{{ formatRelative(row.createdAt) }}</p>
            <p class="text-[9px] text-faint">{{ formatDate(row.createdAt) }}</p>
          </div>
        </template>
        <template #cell-size="{ row }">
          <span class="font-mono text-[10px] text-muted">{{ row.status === 'running' ? '—' : formatBytes(row.sizeBytes) }}</span>
        </template>
        <template #cell-compression="{ row }">
          <Badge :tone="row.compression === 'zstd' ? 'cyan' : 'muted'">{{ row.compression }}</Badge>
        </template>
        <template #cell-checksum="{ row }">
          <div v-if="row.checksum" class="flex items-center gap-1">
            <span class="font-mono text-[9px] text-faint" :title="row.checksum">{{ row.checksum.slice(0, 10) }}…</span>
            <CopyButton :value="row.checksum" label="checksum" />
          </div>
          <span v-else class="font-mono text-[9px] text-faint">—</span>
        </template>
        <template #cell-status="{ row }">
          <div>
            <StatusPill :status="row.status" compact />
            <div v-if="row.status === 'running'" class="mt-1.5 h-0.5 w-full overflow-hidden rounded-full bg-amber/10">
              <div class="h-full w-1/3 animate-progress-indeterminate bg-amber" />
            </div>
          </div>
        </template>
        <template #cell-actions="{ row }">
          <div class="flex justify-end" @click.stop>
            <Dropdown width="12rem">
              <template #trigger="{ toggle, open }">
                <IconButton label="Backup actions" size="sm" class="!h-10 !w-10" :active="open" @click.stop="toggle"><Settings2 /></IconButton>
              </template>
              <template #content>
                <button
                  type="button"
                  class="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-[12px] text-muted transition-colors hover:bg-panel2 hover:text-ink disabled:opacity-40"
                  :disabled="row.status !== 'completed' || pendingDownload === row.id"
                  @click="download(row)"
                >
                  <Download :size="13" />
                  {{ pendingDownload === row.id ? 'Downloading…' : 'Download archive' }}
                </button>
                <button
                  type="button"
                  class="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-[12px] text-muted transition-colors hover:bg-amber/10 hover:text-amber disabled:opacity-40"
                  :disabled="row.status !== 'completed'"
                  @click="openRestore(row)"
                >
                  <RotateCcw :size="13" />
                  Restore world
                </button>
                <div class="my-1 h-px bg-line" />
                <button
                  type="button"
                  class="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-[12px] text-red transition-colors hover:bg-red/10 disabled:opacity-40"
                  :disabled="row.status === 'running' || pendingDelete === row.id"
                  @click="deleteBackup(row)"
                >
                  <Trash2 :size="13" />
                  {{ row.status === 'running' ? 'Delete when finished' : 'Delete archive' }}
                </button>
              </template>
            </Dropdown>
          </div>
        </template>
        <template #empty>
          <div class="flex flex-col items-center py-4">
            <Archive :size="24" class="mb-3 text-faint" :stroke-width="1.3" />
            <p class="text-[13px] font-medium text-ink">No archives yet</p>
            <p class="mt-1 max-w-sm text-[11px] leading-relaxed text-muted">
              Save the world and write the first checksummed archive before your next restart.
            </p>
            <Button variant="primary" size="sm" class="mt-4" @click="openCreate">
              <template #icon><Archive :size="12" /></template>
              Create first backup
            </Button>
          </div>
        </template>
      </DataTable>
    </div>

    <!-- Mobile cards -->
    <div class="space-y-2.5 md:hidden">
      <div v-if="loading" class="space-y-2">
        <Skeleton v-for="n in 4" :key="n" class="h-32" />
      </div>
      <div v-else-if="!backups.length" class="rounded-lg border border-dashed border-line bg-panel/40 px-5 py-10 text-center">
        <Archive :size="22" class="mx-auto mb-3 text-faint" :stroke-width="1.4" />
        <p class="text-[13px] font-medium text-ink">No archives yet</p>
        <p class="mt-1 text-[11px] text-muted">Create the first backup before your next restart.</p>
        <Button variant="primary" size="sm" class="mt-4" @click="openCreate">Create backup</Button>
      </div>
      <template v-else>
        <div
          v-for="backup in backups"
          :key="backup.id"
          class="rounded-lg border border-line bg-panel p-3.5 shadow-card"
        >
        <div class="flex items-start gap-2.5">
          <span
            class="mt-0.5 flex h-8 w-8 shrink-0 items-center justify-center rounded border"
            :class="backup.status === 'completed' ? 'border-lime/20 bg-lime/[0.06] text-lime' : backup.status === 'failed' ? 'border-red/20 bg-red/[0.06] text-red' : 'border-amber/20 bg-amber/[0.06] text-amber'"
          >
            <Archive :size="13" />
          </span>
          <div class="min-w-0 flex-1">
            <div class="flex items-start justify-between gap-2">
              <div class="min-w-0">
                <p class="truncate text-[12.5px] font-medium text-ink">{{ backup.label }}</p>
                <p class="mt-0.5 truncate font-mono text-[8.5px] text-faint">{{ backup.fileName }}</p>
              </div>
              <StatusPill :status="backup.status" compact />
            </div>
            <p v-if="backup.status === 'failed'" class="mt-1.5 text-[10px] leading-relaxed text-red">{{ backup.error }}</p>
          </div>
        </div>
        <div class="mt-3 flex flex-wrap items-center gap-x-3 gap-y-1 border-t border-line/60 pt-2.5 font-mono text-[9px] text-faint">
          <span>{{ formatRelative(backup.createdAt) }}</span>
          <span class="text-linehi">·</span>
          <span>{{ backup.status === 'running' ? 'writing…' : formatBytes(backup.sizeBytes) }}</span>
          <span class="text-linehi">·</span>
          <Badge :tone="backup.compression === 'zstd' ? 'cyan' : 'muted'">{{ backup.compression }}</Badge>
          <span v-if="backup.checksum" class="ml-auto flex items-center gap-1">
            {{ backup.checksum.slice(0, 8) }}…
            <CopyButton :value="backup.checksum" label="checksum" />
          </span>
        </div>
        <div v-if="backup.status === 'running'" class="mt-2 h-0.5 overflow-hidden rounded-full bg-amber/10">
          <div class="h-full w-1/3 animate-progress-indeterminate bg-amber" />
        </div>
        <div class="mt-2.5 flex items-center gap-1.5">
          <Button
            variant="secondary"
            size="sm"
            :disabled="backup.status !== 'completed'"
            :loading="pendingDownload === backup.id"
            @click="download(backup)"
          >
            <template #icon><Download :size="12" /></template>
            Download
          </Button>
          <Button variant="ghost" size="sm" :disabled="backup.status !== 'completed'" @click="openRestore(backup)">
            <template #icon><RotateCcw :size="12" /></template>
            Restore
          </Button>
          <IconButton
            label="Delete backup"
            size="sm"
            variant="danger"
            class="ml-auto"
            :disabled="backup.status === 'running' || pendingDelete === backup.id"
            @click="deleteBackup(backup)"
          >
            <Trash2 />
          </IconButton>
        </div>
        </div>
      </template>
    </div>

    <!-- Storage / safety context (keeps the vault useful at wide viewports) -->
    <div class="mt-4 grid gap-4 md:grid-cols-3">
      <Panel title="Retention rules" eyebrow="Automatic cleanup" :icon="Archive">
        <div class="space-y-2 font-mono text-[10px]">
          <div class="flex items-center justify-between">
            <span class="text-faint">KEEP FOR</span>
            <span class="text-ink">{{ retention.days }} days</span>
          </div>
          <div class="flex items-center justify-between">
            <span class="text-faint">MAX ARCHIVES</span>
            <span class="text-ink">{{ retention.maxCount }}</span>
          </div>
          <div class="flex items-center justify-between">
            <span class="text-faint">AUTO-BACKUP</span>
            <span :class="server?.autoBackup.enabled ? 'text-lime' : 'text-faint'">{{ scheduleLabel }}</span>
          </div>
          <div class="flex items-center justify-between">
            <span class="text-faint">COMPRESSION</span>
            <span class="uppercase text-ink">{{ server?.autoBackup.compression ?? 'zstd' }}</span>
          </div>
        </div>
        <Button variant="ghost" size="sm" class="mt-3" @click="openSettings">
          <template #icon><Settings2 :size="12" /></template>
          Edit policy
        </Button>
      </Panel>

      <Panel title="Restore safety" eyebrow="The recovery contract" :icon="ShieldCheck">
        <ol class="space-y-2 text-[10.5px] leading-relaxed text-muted">
          <li class="flex gap-2"><span class="font-mono text-cyan">01</span> Server stops and can no longer accept players.</li>
          <li class="flex gap-2"><span class="font-mono text-cyan">02</span> A safety archive captures the current world.</li>
          <li class="flex gap-2"><span class="font-mono text-cyan">03</span> World files are replaced from the chosen archive.</li>
          <li class="flex gap-2"><span class="font-mono text-cyan">04</span> The server restarts if it was running before.</li>
        </ol>
      </Panel>

      <Panel title="Downloads" eyebrow="Authenticated transfer" :icon="Download">
        <p class="text-[10.5px] leading-relaxed text-muted">
          Archive downloads require your bearer session, so the browser buffers the response
          before saving. Multi-GB archives can take a moment before the save dialog appears.
        </p>
        <div class="mt-3 flex items-center justify-between border-t border-line/60 pt-2.5 font-mono text-[9px]">
          <span class="text-faint">{{ completed.length }} archives · {{ formatBytes(totalSize) }}</span>
          <span class="text-faint">no signed URL endpoint</span>
        </div>
      </Panel>
    </div>

    <!-- Create modal -->
    <Modal
      :open="createOpen"
      title="Create backup"
      description="Archives are checksummed, compressed and written asynchronously."
      size="md"
      @close="createOpen = false"
    >
      <div class="space-y-4">
        <Input
          v-model="createLabel"
          label="Label"
          placeholder="e.g. Before the Louisville run"
          hint="Optional. Helps you find the archive later."
          data-autofocus
          :error="createError"
        />
        <div class="rounded border border-line bg-elev p-3">
          <Toggle
            v-model="createSaveFirst"
            label="Save the world first"
            description="Issues SAVE over RCON before archiving, so the snapshot matches the running world."
            :disabled="server?.status !== 'running'"
          />
          <p v-if="server?.status !== 'running'" class="mt-2 font-mono text-[9px] uppercase tracking-wider text-amber">
            Server is stopped — no live save will be issued
          </p>
        </div>
        <div>
          <label class="mb-1.5 block text-[12px] font-medium text-muted">Compression</label>
          <div class="grid grid-cols-2 gap-2">
            <button
              v-for="option in [
                { value: 'zstd' as const, label: 'zstd', description: 'Faster, smaller, recommended' },
                { value: 'gzip' as const, label: 'gzip', description: 'Maximum compatibility' },
              ]"
              :key="option.value"
              type="button"
              class="rounded border p-3 text-left transition-colors"
              :class="createCompression === option.value ? 'border-orange/40 bg-orange/[0.06]' : 'border-line bg-panel hover:border-linehi'"
              @click="createCompression = option.value"
            >
              <p class="font-mono text-[11px] uppercase" :class="createCompression === option.value ? 'text-orange' : 'text-ink'">{{ option.label }}</p>
              <p class="mt-1 text-[10px] text-faint">{{ option.description }}</p>
            </button>
          </div>
        </div>
        <div class="flex items-start gap-2 rounded border border-line bg-elev px-3 py-2.5">
          <Database :size="13" class="mt-0.5 shrink-0 text-cyan" />
          <p class="text-[10.5px] leading-relaxed text-muted">
            The archive includes world data, saves and server configuration. Retention prunes old archives after success.
          </p>
        </div>
      </div>
      <template #footer>
        <Button variant="ghost" :disabled="creating" @click="createOpen = false">Cancel</Button>
        <Button variant="primary" :loading="creating" @click="submitCreate">
          <template #icon><Archive :size="13" /></template>
          Start backup
        </Button>
      </template>
    </Modal>

    <!-- Settings modal -->
    <Modal
      :open="settingsOpen"
      title="Backup policy"
      description="Retention runs after each successful archive. Auto-backup uses the scheduler and always saves first."
      size="md"
      @close="settingsOpen = false"
    >
      <div class="space-y-4">
        <div class="rounded border border-line bg-elev p-3">
          <Toggle
            v-model="settingsAuto"
            label="Automatic backups"
            description="Run on a fixed interval while the server is running."
          />
        </div>
        <div class="grid grid-cols-2 gap-3">
          <Input
            v-model="settingsInterval"
            label="Interval"
            type="number"
            :min="1"
            :max="168"
            suffix="hours"
            :disabled="!settingsAuto"
          />
          <Input v-model="settingsDays" label="Retention" type="number" :min="1" :max="365" suffix="days" />
        </div>
        <div class="grid grid-cols-2 gap-3">
          <Input v-model="settingsMax" label="Max archives" type="number" :min="1" :max="200" suffix="count" />
          <Select
            v-model="settingsCompression"
            label="Compression"
            :options="[
              { value: 'zstd', label: 'zstd · recommended' },
              { value: 'gzip', label: 'gzip · compatible' },
            ]"
          />
        </div>
        <div class="rounded border border-line bg-panel/60 px-3 py-2.5 font-mono text-[9px] uppercase leading-relaxed tracking-wider text-faint">
          Current store: {{ formatBytes(totalSize) }} · {{ completed.length }} archives · disk
          {{ formatPercent(storagePercent, 1) }} of volume
        </div>
        <p v-if="settingsError" class="flex items-start gap-1.5 text-[11px] text-red">
          <AlertTriangle :size="12" class="mt-0.5 shrink-0" />
          {{ settingsError }}
        </p>
      </div>
      <template #footer>
        <Button variant="ghost" :disabled="savingSettings" @click="settingsOpen = false">Cancel</Button>
        <Button variant="primary" :loading="savingSettings" @click="saveSettings">
          <template #icon><Settings2 :size="13" /></template>
          Save policy
        </Button>
      </template>
    </Modal>

    <!-- Restore modal -->
    <Modal
      :open="restoreOpen"
      title="Restore world from archive"
      :description="restoreTarget?.fileName ?? ''"
      size="md"
      @close="restoreOpen = false"
    >
      <div v-if="restoreTarget" class="space-y-4">
        <div class="rounded border border-red/25 bg-red/[0.06] p-3.5">
          <div class="flex items-start gap-2.5">
            <AlertTriangle :size="15" class="mt-0.5 shrink-0 text-red" />
            <div class="text-[11px] leading-relaxed text-ink/90">
              <p class="font-medium">This replaces the current world.</p>
              <p class="mt-1 text-muted">
                The server stops, a safety backup is created, world data is replaced, then the server
                restarts if it was running. Anything built or looted after this archive is lost.
              </p>
            </div>
          </div>
        </div>
        <div class="grid grid-cols-2 gap-2">
          <div class="rounded border border-line bg-elev px-3 py-2">
            <p class="font-mono text-[8px] uppercase tracking-wider text-faint">Archive</p>
            <p class="mt-1 truncate text-[11px] text-ink">{{ restoreTarget.label }}</p>
          </div>
          <div class="rounded border border-line bg-elev px-3 py-2">
            <p class="font-mono text-[8px] uppercase tracking-wider text-faint">Captured</p>
            <p class="mt-1 font-mono text-[10px] text-ink">{{ formatDate(restoreTarget.createdAt) }}</p>
          </div>
          <div class="rounded border border-line bg-elev px-3 py-2">
            <p class="font-mono text-[8px] uppercase tracking-wider text-faint">Size</p>
            <p class="mt-1 font-mono text-[10px] text-ink">{{ formatBytes(restoreTarget.sizeBytes) }}</p>
          </div>
          <div class="rounded border border-line bg-elev px-3 py-2">
            <p class="font-mono text-[8px] uppercase tracking-wider text-faint">Checksum</p>
            <p class="mt-1 flex items-center gap-1 font-mono text-[9px] text-ink">
              {{ restoreTarget.checksum?.slice(0, 12) ?? '—' }}…
              <CopyButton v-if="restoreTarget.checksum" :value="restoreTarget.checksum" label="checksum" />
            </p>
          </div>
        </div>
        <div class="rounded border border-lime/20 bg-lime/[0.04] p-3">
          <Toggle
            v-model="restoreSafety"
            label="Create a safety backup first"
            description="Recommended. Captures the current world before it is replaced, so a restore can be undone."
          />
        </div>
      </div>
      <template #footer>
        <Button variant="ghost" :disabled="restoring" @click="restoreOpen = false">Cancel</Button>
        <Button variant="danger" :loading="restoring" @click="submitRestore">
          <template #icon><RotateCcw :size="13" /></template>
          Restore archive
        </Button>
      </template>
    </Modal>
  </div>
</template>