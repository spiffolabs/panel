<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { useI18n } from 'vue-i18n';
import {
  AlertTriangle,
  Archive,
  CalendarClock,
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
import DataTable from '@/components/ui/DataTable.vue';
import type { TableColumn } from '@/components/ui/types';
import Button from '@/components/ui/Button.vue';
import IconButton from '@/components/ui/IconButton.vue';
import Badge from '@/components/ui/Badge.vue';
import InfoHint from '@/components/ui/InfoHint.vue';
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
const { t } = useI18n();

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
}
const restoreJob = ref<RestoreJob | null>(null);

const avgArchiveBytes = computed(() =>
  completed.value.length ? totalSize.value / completed.value.length : 0,
);

const columns = computed<TableColumn[]>(() => [
  { key: 'backup', label: t('backups.columns.archive'), width: '28%' },
  { key: 'created', label: t('backups.columns.created'), width: '15%' },
  { key: 'size', label: t('backups.columns.size'), width: '10%' },
  { key: 'compression', label: t('backups.columns.compression'), width: '11%' },
  { key: 'checksum', label: t('backups.columns.checksum'), width: '15%' },
  { key: 'status', label: t('backups.columns.status'), width: '10%' },
  { key: 'actions', label: '', width: '5%', align: 'right' },
]);

const completed = computed(() => backups.value.filter((backup) => backup.status === 'completed'));
const running = computed(() => backups.value.filter((backup) => backup.status === 'running'));
const latest = computed(() => backups.value[0] ?? null);
const storagePercent = computed(() =>
  pct(totalSize.value, (server.value?.resources.diskGb ?? 100) * 1024 ** 3),
);
const scheduleLabel = computed(() =>
  server.value?.autoBackup.enabled
    ? t('backups.scheduleEvery', { hours: server.value.autoBackup.intervalHours })
    : t('backups.scheduleAutoOff'),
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
    error.value = humanizeError(err, t('backups.loadError'));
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
      saveFirst: createSaveFirst.value,
      compression: createCompression.value,
    });
    if (serverId.value !== id) return;
    backups.value = [result.backup, ...backups.value.filter((backup) => backup.id !== result.backup.id)];
    createOpen.value = false;
    ui.success(t('backups.backupStartedTitle'), t('backups.backupStartedMessage'));
    ensurePolling();
  } catch (err) {
    createError.value = humanizeError(err, t('backups.createError'));
  } finally {
    creating.value = false;
  }
}

async function download(backup: Backup) {
  pendingDownload.value = backup.id;
  try {
    await downloadBackup(backup);
    ui.success(t('backups.downloadStarted'), backup.fileName);
  } catch (err) {
    ui.error(t('backups.downloadError'), humanizeError(err));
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

function finishRestore(message = t('backups.restoreComplete')) {
  const label = restoreJob.value?.label;
  stopRestorePolling();
  restoreJob.value = null;
  if (label) ui.success(message, t('backups.restoreCompleteMessage', { label }));
  void loadBackups(true);
  void servers.loadDetail(serverId.value, true);
}

function failRestore(message: string) {
  stopRestorePolling();
  restoreJob.value = null;
  ui.error(t('backups.restoreError'), message || t('backups.restoreComplete'));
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
  if (Date.now() - job.startedAt > 30 * 60_000) {
    stopRestorePolling();
    restoreJob.value = null;
    ui.warning(t('backups.restoreTimeoutTitle'), t('backups.restoreTimeoutMessage'));
    return;
  }
  try {
    const { job: status } = await api.restoreStatus(job.serverId);
    if (restoreJob.value?.backupId !== job.backupId) return;
    if (status?.status === 'completed') {
      finishRestore();
      return;
    }
    if (status?.status === 'failed') {
      failRestore(status.message ?? '');
      return;
    }
  } catch (err) {
    if (isAbortError(err)) return;
    // Transient polling errors should not abort an in-flight restore; surface
    // only after the timeout window above.
  }
  await servers.loadDetail(job.serverId, true).catch(() => undefined);
  await loadBackups(true);
}

function startRestorePolling(job: RestoreJob) {
  stopRestorePolling();
  restorePollTimer = window.setInterval(() => void pollRestore(), 2500);
}

async function submitRestore() {
  if (!restoreTarget.value) return;
  const target = restoreTarget.value;
  restoring.value = true;
  try {
    const result = await api.restoreBackup(target.id, restoreSafety.value);
    ui.success(t('backups.restoreStartedTitle'), result.message);
    restoreOpen.value = false;
    restoreJob.value = {
      backupId: target.id,
      serverId: serverId.value,
      label: target.label,
      fileName: target.fileName,
      startedAt: Date.now(),
    };
    await servers.loadDetail(serverId.value, true).catch(() => undefined);
    startRestorePolling(restoreJob.value);
  } catch (err) {
    ui.error(t('backups.restoreError'), humanizeError(err));
  } finally {
    restoring.value = false;
  }
}

async function deleteBackup(backup: Backup) {
  if (backup.status === 'running') {
    ui.warning(t('backups.runningDeleteTitle'), t('backups.runningDeleteMessage'));
    return;
  }
  const confirmed = await ui.confirm({
    title: t('backups.deleteTitle', { label: backup.label }),
    consequence: t('backups.deleteConsequence'),
    confirmLabel: t('backups.deleteConfirm'),
    tone: 'danger',
  });
  if (!confirmed) return;
  pendingDelete.value = backup.id;
  try {
    await api.deleteBackup(backup.id);
    backups.value = backups.value.filter((entry) => entry.id !== backup.id);
    if (backup.status === 'completed') totalSize.value = Math.max(0, totalSize.value - backup.sizeBytes);
    ui.success(t('backups.deletedTitle'), backup.fileName);
  } catch (err) {
    ui.error(t('backups.deleteError'), humanizeError(err));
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
    settingsError.value = t('backups.retentionError');
    return;
  }
  if (settingsAuto.value && (settingsInterval.value < 1 || settingsInterval.value > 168)) {
    settingsError.value = t('backups.intervalError');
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
    ui.success(
      t('backups.policySavedTitle'),
      t('backups.policySavedMessage', {
        auto: settingsAuto.value
          ? t('backups.policyAutoEvery', { hours: settingsInterval.value })
          : t('backups.policyAutoOff'),
        days: settingsDays.value,
        max: settingsMax.value,
      }),
    );
  } catch (err) {
    settingsError.value = humanizeError(err, t('backups.policySaveError'));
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
  if (serverId.value) {
    void api
      .restoreStatus(serverId.value)
      .then(({ job }) => {
        if (job?.status === 'running' && !restoreJob.value) {
          restoreJob.value = {
            backupId: job.backupId,
            serverId: job.serverId,
            label: job.label,
            fileName: job.fileName,
            startedAt: Date.parse(job.startedAt) || Date.now(),
          };
          startRestorePolling(restoreJob.value);
        }
      })
      .catch(() => undefined);
  }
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
    <PageHeader :title="t('backups.title')">
      <template #actions>
        <Button variant="ghost" size="sm" :loading="refreshing" @click="loadBackups(true)">
          <template #icon><RefreshCw :size="15" /></template>
          {{ t('backups.refresh') }}
        </Button>
        <Button variant="secondary" size="sm" @click="openSettings">
          <template #icon><Settings2 :size="15" /></template>
          {{ t('backups.policy') }}
        </Button>
        <Button variant="primary" size="sm" @click="openCreate">
          <template #icon><Archive :size="15" /></template>
          {{ t('backups.newBackup') }}
        </Button>
      </template>
    </PageHeader>

    <div
      v-if="running.length"
      class="relative mb-4 flex animate-incident-in flex-wrap items-center gap-3 overflow-hidden rounded-md border border-amber/35 bg-amber/[0.06] py-3.5 pl-5 pr-4"
      role="status"
    >
      <span class="control-rail bg-amber" aria-hidden="true" />
      <span class="relative flex h-2 w-2">
        <span class="absolute inset-0 animate-pulse-ring rounded-full bg-amber" />
        <span class="relative h-2 w-2 rounded-full bg-amber" />
      </span>
      <div class="min-w-0 flex-1">
        <p class="text-[14px] font-medium text-ink">
          {{ t('backups.runningCount', { count: running.length }, running.length) }}
        </p>
        <div class="mt-2 h-1.5 overflow-hidden rounded-full bg-amber/10">
          <div class="h-full w-1/3 animate-progress-indeterminate rounded-full bg-amber" />
        </div>
      </div>
      <span class="font-mono text-[12px] tracking-[0.02em] text-amber">{{ t('backups.liveViaSse') }}</span>
    </div>

    <div
      v-if="restoreJob"
      class="relative mb-4 flex animate-incident-in flex-wrap items-center gap-3 overflow-hidden rounded-md border border-blood/45 bg-blood-deep/30 py-3.5 pl-5 pr-4"
      role="status"
    >
      <span class="control-rail control-rail-blood" aria-hidden="true" />
      <span class="relative flex h-2.5 w-2.5">
        <span class="absolute inset-0 animate-pulse-ring rounded-full bg-blood-hi" />
        <span class="relative h-2.5 w-2.5 rounded-full bg-blood-hi" />
      </span>
      <div class="min-w-0 flex-1">
        <p class="text-[14px] font-semibold text-ink">{{ t('backups.restoringTitle', { label: restoreJob.label }) }}</p>
        <p class="mt-1 text-[13px] text-muted">
          {{ server?.status === 'restarting' || server?.status === 'starting' ? t('backups.restoringRestarting') : t('backups.restoringProgress') }}
        </p>
        <div class="mt-2 h-1.5 overflow-hidden rounded-full bg-blood/20">
          <div class="h-full w-1/3 animate-progress-indeterminate rounded-full bg-blood-hi" />
        </div>
      </div>
      <Button variant="ghost" size="sm" @click="pollRestore">
        <template #icon><RefreshCw :size="14" /></template>
        {{ t('backups.refreshState') }}
      </Button>
    </div>

    <div
      v-if="error"
      class="incident-band relative mb-4 flex animate-incident-in flex-wrap items-center justify-between gap-3 py-3 pl-5 pr-4"
      role="alert"
    >
      <span class="control-rail control-rail-blood" aria-hidden="true" />
      <p class="flex items-center gap-2.5 text-[14px] text-blood-hi">
        <AlertTriangle :size="16" />
        {{ error }}
      </p>
      <Button variant="ghost" size="sm" @click="loadBackups()">{{ t('common.tryAgain') }}</Button>
    </div>

    <!-- Summary -->
    <div class="mb-5 overflow-hidden rounded-lg border border-line bg-panel shadow-card">
      <div class="grid grid-cols-2 divide-x divide-y divide-line/60 md:grid-cols-4 md:divide-y-0">
        <div class="relative px-5 py-4">
          <span class="absolute inset-x-0 top-0 h-[3px] bg-blood" aria-hidden="true" />
          <p class="font-mono text-[12px] tracking-[0.02em] text-faint">{{ t('backups.summaryArchives') }}</p>
          <p class="mt-2 flex items-baseline gap-1.5">
            <span class="text-[20px] font-semibold leading-none tracking-tight text-ink sm:text-[24px]">{{ formatNumber(completed.length) }}</span>
            <span class="font-mono text-[12px] text-faint">{{ t('backups.summaryCompleted') }}</span>
          </p>
          <p class="mt-1.5 font-mono text-[12px] text-faint">{{ t('backups.summaryRunning', { count: running.length }) }}</p>
        </div>
        <div class="relative px-5 py-4">
          <span class="absolute inset-x-0 top-0 h-[3px] bg-cyan" aria-hidden="true" />
          <p class="font-mono text-[12px] tracking-[0.02em] text-faint">{{ t('backups.summaryStored') }}</p>
          <p class="mt-2 flex items-baseline gap-1.5">
            <span class="text-[20px] font-semibold leading-none tracking-tight text-ink sm:text-[24px]">{{ formatBytes(totalSize) }}</span>
          </p>
          <p class="mt-1.5 font-mono text-[12px] text-faint">
            {{ t('backups.summaryAvg', { avg: formatBytes(avgArchiveBytes), percent: formatPercent(storagePercent, 1) }) }}
          </p>
        </div>
        <div class="relative px-5 py-4">
          <span class="absolute inset-x-0 top-0 h-[3px] bg-violet" aria-hidden="true" />
          <p class="font-mono text-[12px] tracking-[0.02em] text-faint">{{ t('backups.summaryRetention') }}</p>
          <p class="mt-2 flex items-baseline gap-1.5">
            <span class="text-[20px] font-semibold leading-none tracking-tight text-ink sm:text-[24px]">{{ t('backups.daysShort', { days: retention.days }) }}</span>
            <span class="font-mono text-[12px] text-faint">{{ t('backups.summaryMax', { max: retention.maxCount }) }}</span>
          </p>
          <p class="mt-1.5 font-mono text-[12px] text-faint">{{ t('backups.summaryPruned') }}</p>
        </div>
        <div class="relative px-5 py-4">
          <span class="absolute inset-x-0 top-0 h-[3px] bg-olive" aria-hidden="true" />
          <p class="font-mono text-[12px] tracking-[0.02em] text-faint">{{ t('backups.summaryAuto') }}</p>
          <p class="mt-2 flex items-baseline gap-1.5">
            <span class="text-[20px] font-semibold leading-none tracking-tight sm:text-[24px]" :class="server?.autoBackup.enabled ? 'text-lime' : 'text-faint'">
              {{ scheduleLabel }}
            </span>
          </p>
          <p class="mt-1.5 flex items-center gap-1.5 font-mono text-[12px] text-faint">
            <History :size="12" />
            {{ t('backups.summaryLast', { time: latest ? formatRelative(latest.createdAt) : t('backups.summaryNever') }) }}
          </p>
        </div>
      </div>
      <div class="flex flex-wrap items-center justify-between gap-2 border-t border-blood/30 bg-blood/[0.06] px-5 py-3">
        <span class="flex items-center gap-2 font-mono text-[12px] tracking-[0.01em] text-muted">
          <ShieldCheck :size="14" class="text-blood-hi" />
          {{ t('backups.summarySafety') }}
        </span>
        <span class="font-mono text-[12px] tracking-[0.01em] text-faint">
          {{ t('backups.summaryVolume', { percent: formatPercent(storagePercent, 1), size: server?.resources.diskGb ?? 100 }) }}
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
        :aria-label="t('backups.tableLabel')"
      >
        <template #cell-backup="{ row }">
          <div class="flex min-w-0 items-start gap-3">
            <span
              class="mt-0.5 flex h-9 w-9 shrink-0 items-center justify-center rounded-md border"
              :class="row.status === 'completed' ? 'border-lime/25 bg-lime/[0.08] text-lime' : row.status === 'failed' ? 'border-blood/50 bg-blood/10 text-blood-hi' : 'border-amber/30 bg-amber/[0.08] text-amber'"
            >
              <Archive :size="15" />
            </span>
            <div class="min-w-0">
              <p class="truncate text-[14px] font-medium text-ink">{{ row.label }}</p>
              <p class="mt-0.5 truncate font-mono text-[12px] text-faint">{{ row.fileName }}</p>
              <p v-if="row.status === 'failed'" class="mt-1 truncate text-[12px] text-blood-hi">{{ row.error }}</p>
            </div>
          </div>
        </template>
        <template #cell-created="{ row }">
          <div class="font-mono text-[13px] leading-relaxed">
            <p class="text-muted">{{ formatRelative(row.createdAt) }}</p>
            <p class="text-[12px] text-faint">{{ formatDate(row.createdAt) }}</p>
          </div>
        </template>
        <template #cell-size="{ row }">
          <span class="font-mono text-[13px] text-muted">{{ row.status === 'running' ? '—' : formatBytes(row.sizeBytes) }}</span>
        </template>
        <template #cell-compression="{ row }">
          <Badge :tone="row.compression === 'zstd' ? 'cyan' : 'muted'">{{ row.compression }}</Badge>
        </template>
        <template #cell-checksum="{ row }">
          <div v-if="row.checksum" class="flex items-center gap-1">
            <span class="font-mono text-[13px] text-faint" :title="row.checksum">{{ row.checksum.slice(0, 10) }}…</span>
            <CopyButton :value="row.checksum" :label="t('backups.checksumCopy')" />
          </div>
          <span v-else class="font-mono text-[13px] text-faint">—</span>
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
                <IconButton :label="t('backups.backupActions')" size="sm" class="!h-10 !w-10" :active="open" @click.stop="toggle"><Settings2 /></IconButton>
              </template>
              <template #content>
                <button
                  type="button"
                  class="flex w-full items-center gap-2.5 rounded-md px-3 py-2.5 text-left text-[14px] text-muted transition-colors hover:bg-panel2 hover:text-ink disabled:opacity-40"
                  :disabled="row.status !== 'completed' || pendingDownload === row.id"
                  @click="download(row)"
                >
                  <Download :size="15" />
                  {{ pendingDownload === row.id ? t('backups.downloading') : t('backups.downloadArchive') }}
                </button>
                <button
                  type="button"
                  class="flex w-full items-center gap-2.5 rounded-md px-3 py-2.5 text-left text-[14px] text-muted transition-colors hover:bg-blood/15 hover:text-blood-hi disabled:opacity-40"
                  :disabled="row.status !== 'completed'"
                  @click="openRestore(row)"
                >
                  <RotateCcw :size="15" />
                  {{ t('backups.restoreWorld') }}
                </button>
                <div class="my-1 h-px bg-line" />
                <button
                  type="button"
                  class="flex w-full items-center gap-2.5 rounded-md px-3 py-2.5 text-left text-[14px] text-blood-hi transition-colors hover:bg-blood/15 disabled:opacity-40"
                  :disabled="row.status === 'running' || pendingDelete === row.id"
                  @click="deleteBackup(row)"
                >
                  <Trash2 :size="15" />
                  {{ row.status === 'running' ? t('backups.deleteWhenFinished') : t('backups.deleteArchive') }}
                </button>
              </template>
            </Dropdown>
          </div>
        </template>
        <template #empty>
          <div class="flex flex-col items-center py-4">
            <span class="mb-4 flex h-12 w-12 items-center justify-center rounded-lg border border-line bg-panel text-blood-hi"><Archive :size="24" :stroke-width="1.5" /></span>
            <p class="text-[16px] font-semibold text-ink">{{ t('backups.noArchivesTitle') }}</p>
            <p class="mt-2 max-w-md text-[14px] leading-relaxed text-muted">
              {{ t('backups.noArchivesDescription') }}
            </p>
            <Button variant="primary" size="sm" class="mt-4" @click="openCreate">
              <template #icon><Archive :size="15" /></template>
              {{ t('backups.createFirstBackup') }}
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
        <p class="text-[14px] font-medium text-ink">{{ t('backups.noArchivesTitle') }}</p>
        <p class="mt-1 text-[12px] text-muted">{{ t('backups.mobileNoArchivesDescription') }}</p>
        <Button variant="primary" size="sm" class="mt-4" @click="openCreate">{{ t('backups.createBackup') }}</Button>
      </div>
      <template v-else>
        <div
          v-for="backup in backups"
          :key="backup.id"
          class="rounded-lg border border-line bg-panel p-4 shadow-card"
        >
        <div class="flex items-start gap-2.5">
          <span
            class="mt-0.5 flex h-10 w-10 shrink-0 items-center justify-center rounded-md border"
            :class="backup.status === 'completed' ? 'border-lime/25 bg-lime/[0.08] text-lime' : backup.status === 'failed' ? 'border-blood/50 bg-blood/10 text-blood-hi' : 'border-amber/30 bg-amber/[0.08] text-amber'"
          >
            <Archive :size="16" />
          </span>
          <div class="min-w-0 flex-1">
            <div class="flex items-start justify-between gap-2">
              <div class="min-w-0">
                <p class="truncate text-[15px] font-medium text-ink">{{ backup.label }}</p>
                <p class="mt-0.5 truncate font-mono text-[12px] text-faint">{{ backup.fileName }}</p>
              </div>
              <StatusPill :status="backup.status" compact />
            </div>
            <p v-if="backup.status === 'failed'" class="mt-2 text-[13px] leading-relaxed text-blood-hi">{{ backup.error }}</p>
          </div>
        </div>
        <div class="mt-3.5 flex flex-wrap items-center gap-x-3 gap-y-1.5 border-t border-line/60 pt-3 font-mono text-[12px] text-faint">
          <span>{{ formatRelative(backup.createdAt) }}</span>
          <span class="text-linehi">·</span>
          <span>{{ backup.status === 'running' ? t('backups.writing') : formatBytes(backup.sizeBytes) }}</span>
          <span class="text-linehi">·</span>
          <Badge :tone="backup.compression === 'zstd' ? 'cyan' : 'muted'">{{ backup.compression }}</Badge>
          <span v-if="backup.checksum" class="ml-auto flex items-center gap-1">
            {{ backup.checksum.slice(0, 8) }}…
            <CopyButton :value="backup.checksum" :label="t('backups.checksumCopy')" />
          </span>
        </div>
        <div v-if="backup.status === 'running'" class="mt-2 h-0.5 overflow-hidden rounded-full bg-amber/10">
          <div class="h-full w-1/3 animate-progress-indeterminate bg-amber" />
        </div>
        <div class="mt-3.5 flex items-center gap-2">
          <Button
            variant="secondary"
            size="sm"
            :disabled="backup.status !== 'completed'"
            :loading="pendingDownload === backup.id"
            @click="download(backup)"
          >
            <template #icon><Download :size="14" /></template>
            {{ t('backups.download') }}
          </Button>
          <Button variant="danger-outline" size="sm" :disabled="backup.status !== 'completed'" @click="openRestore(backup)">
            <template #icon><RotateCcw :size="14" /></template>
            {{ t('backups.restore') }}
          </Button>
          <IconButton
            :label="t('backups.deleteBackup')"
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

    <!-- Create modal -->
    <Modal
      :open="createOpen"
      :title="t('backups.createModalTitle')"
      :description="t('backups.createModalDescription')"
      size="md"
      @close="createOpen = false"
    >
      <div class="space-y-4">
        <Input
          v-model="createLabel"
          :label="t('backups.labelField')"
          :placeholder="t('backups.labelPlaceholder')"
          :hint="t('backups.labelHint')"
          data-autofocus
          :error="createError"
        />
        <div class="rounded-md border border-line bg-inset p-3.5">
          <Toggle
            v-model="createSaveFirst"
            :label="t('backups.saveFirst')"
            :description="t('backups.saveFirstDescription')"
            :disabled="server?.status !== 'running'"
          />
          <p v-if="server?.status !== 'running'" class="mt-2 font-mono text-[12px] tracking-[0.02em] text-amber">
            {{ t('backups.serverStoppedNoSave') }}
          </p>
        </div>
        <div>
          <div class="mb-1.5 flex items-center gap-1">
            <label class="text-[14px] font-medium text-muted">{{ t('backups.compressionField') }}</label>
            <InfoHint :content="t('backups.archiveContents')" :label="t('common.moreInfo', { topic: t('backups.createModalTitle') })" />
          </div>
          <div class="grid grid-cols-2 gap-2.5">
            <button
              v-for="option in [
                { value: 'zstd' as const, label: 'zstd', description: t('backups.zstdDescription') },
                { value: 'gzip' as const, label: 'gzip', description: t('backups.gzipDescription') },
              ]"
              :key="option.value"
              type="button"
              class="rounded-md border p-3.5 text-left transition-colors"
              :class="createCompression === option.value ? 'border-blood/55 bg-blood/[0.12]' : 'border-line bg-panel hover:border-linehi'"
              @click="createCompression = option.value"
            >
              <p class="font-mono text-[13px] font-semibold" :class="createCompression === option.value ? 'text-blood-hi' : 'text-ink'">{{ option.label }}</p>
              <p class="mt-1.5 text-[13px] text-faint">{{ option.description }}</p>
            </button>
          </div>
        </div>
      </div>
      <template #footer>
        <Button variant="ghost" :disabled="creating" @click="createOpen = false">{{ t('common.cancel') }}</Button>
        <Button variant="primary" :loading="creating" @click="submitCreate">
          <template #icon><Archive :size="15" /></template>
          {{ t('backups.startBackup') }}
        </Button>
      </template>
    </Modal>

    <!-- Settings modal -->
    <Modal
      :open="settingsOpen"
      :title="t('backups.policyTitle')"
      :description="t('backups.policyDescription')"
      size="md"
      @close="settingsOpen = false"
    >
      <div class="space-y-4">
        <div class="rounded-md border border-line bg-inset p-3.5">
          <Toggle
            v-model="settingsAuto"
            :label="t('backups.automaticBackups')"
            :description="t('backups.automaticBackupsDescription')"
          />
        </div>
        <div class="grid grid-cols-2 gap-3">
          <Input
            v-model="settingsInterval"
            :label="t('backups.interval')"
            type="number"
            :min="1"
            :max="168"
            :suffix="t('backups.hoursSuffix')"
            :disabled="!settingsAuto"
          />
          <Input v-model="settingsDays" :label="t('backups.retention')" type="number" :min="1" :max="365" :suffix="t('backups.daysSuffix')" />
        </div>
        <div class="grid grid-cols-2 gap-3">
          <Input v-model="settingsMax" :label="t('backups.maxArchivesField')" type="number" :min="1" :max="200" :suffix="t('backups.countSuffix')" />
          <Select
            v-model="settingsCompression"
            :label="t('backups.compressionField')"
            :options="[
              { value: 'zstd', label: t('backups.compressionZstdRecommended') },
              { value: 'gzip', label: t('backups.compressionGzipCompatible') },
            ]"
          />
        </div>
        <div class="rounded-md border border-line bg-panel/60 px-3.5 py-3 font-mono text-[12px] leading-relaxed tracking-[0.02em] text-faint">
          {{ t('backups.currentStore', { size: formatBytes(totalSize), count: completed.length, percent: formatPercent(storagePercent, 1) }) }}
        </div>
        <p v-if="settingsError" class="flex items-start gap-2 text-[13px] text-blood-hi">
          <AlertTriangle :size="15" class="mt-0.5 shrink-0" />
          {{ settingsError }}
        </p>
      </div>
      <template #footer>
        <Button variant="ghost" :disabled="savingSettings" @click="settingsOpen = false">{{ t('common.cancel') }}</Button>
        <Button variant="primary" :loading="savingSettings" @click="saveSettings">
          <template #icon><Settings2 :size="15" /></template>
          {{ t('backups.savePolicy') }}
        </Button>
      </template>
    </Modal>

    <!-- Restore modal -->
    <Modal
      :open="restoreOpen"
      :title="t('backups.restoreModalTitle')"
      :description="restoreTarget?.fileName ?? ''"
      size="md"
      @close="restoreOpen = false"
    >
      <div v-if="restoreTarget" class="space-y-4">
        <div class="incident-band relative p-4 pl-5">
          <span class="control-rail control-rail-blood" aria-hidden="true" />
          <div class="flex items-start gap-2.5">
            <AlertTriangle :size="17" class="mt-0.5 shrink-0 text-blood-hi" />
            <div class="text-[13px] leading-relaxed text-ink/95">
              <p class="font-semibold text-blood-hi">{{ t('backups.restoreWarningTitle') }}</p>
              <p class="mt-1.5 text-muted">
                {{ t('backups.restoreWarningDescription') }}
              </p>
            </div>
          </div>
        </div>
        <div class="grid grid-cols-2 gap-2">
          <div class="rounded-md border border-line bg-inset px-3 py-2.5">
            <p class="font-mono text-[12px] tracking-[0.02em] text-faint">{{ t('backups.archiveLabel') }}</p>
            <p class="mt-1.5 truncate text-[13px] text-ink">{{ restoreTarget.label }}</p>
          </div>
          <div class="rounded-md border border-line bg-inset px-3 py-2.5">
            <p class="font-mono text-[12px] tracking-[0.02em] text-faint">{{ t('backups.captured') }}</p>
            <p class="mt-1.5 font-mono text-[13px] text-ink">{{ formatDate(restoreTarget.createdAt) }}</p>
          </div>
          <div class="rounded-md border border-line bg-inset px-3 py-2.5">
            <p class="font-mono text-[12px] tracking-[0.02em] text-faint">{{ t('backups.size') }}</p>
            <p class="mt-1.5 font-mono text-[13px] text-ink">{{ formatBytes(restoreTarget.sizeBytes) }}</p>
          </div>
          <div class="rounded-md border border-line bg-inset px-3 py-2.5">
            <p class="font-mono text-[12px] tracking-[0.02em] text-faint">{{ t('backups.checksum') }}</p>
            <p class="mt-1.5 flex items-center gap-1.5 font-mono text-[13px] text-ink">
              {{ restoreTarget.checksum?.slice(0, 12) ?? '—' }}…
              <CopyButton v-if="restoreTarget.checksum" :value="restoreTarget.checksum" :label="t('backups.checksumCopy')" />
            </p>
          </div>
        </div>
        <div class="rounded-md border border-lime/30 bg-olive/[0.06] p-3.5">
          <Toggle
            v-model="restoreSafety"
            :label="t('backups.safetyBackupLabel')"
            :description="t('backups.safetyBackupDescription')"
          />
        </div>
      </div>
      <template #footer>
        <Button variant="ghost" :disabled="restoring" @click="restoreOpen = false">{{ t('common.cancel') }}</Button>
        <Button variant="danger" :loading="restoring" @click="submitRestore">
          <template #icon><RotateCcw :size="15" /></template>
          {{ t('backups.restoreArchive') }}
        </Button>
      </template>
    </Modal>
  </div>
</template>