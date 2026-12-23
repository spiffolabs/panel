<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue';
import { onBeforeRouteLeave, useRouter } from 'vue-router';
import { useI18n } from 'vue-i18n';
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
  Terminal,
} from 'lucide-vue-next';
import PageHeader from '@/components/ui/PageHeader.vue';
import Panel from '@/components/ui/Panel.vue';
import Button from '@/components/ui/Button.vue';
import IconButton from '@/components/ui/IconButton.vue';
import Badge from '@/components/ui/Badge.vue';
import InfoHint from '@/components/ui/InfoHint.vue';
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
const { t } = useI18n();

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
let auditGeneration = 0;
let auditController: AbortController | null = null;

const auditColumns = computed<TableColumn[]>(() => [
  { key: 'time', label: t('system.columns.time'), width: '15%' },
  { key: 'actor', label: t('system.columns.actor'), width: '11%' },
  { key: 'action', label: t('system.columns.action'), width: '20%' },
  { key: 'target', label: t('system.columns.target'), width: '16%' },
  { key: 'status', label: t('system.columns.status'), width: '9%' },
  { key: 'details', label: t('system.columns.details'), width: '21%' },
  { key: 'ip', label: t('system.columns.ip'), width: '10%', hideBelow: 'xl' },
]);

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
    systemError.value = humanizeError(err, t('system.runtimeError'));
  } finally {
    systemLoading.value = false;
  }
}

async function loadSettings(quiet = false, force = false) {
  if (!quiet) settingsLoading.value = true;
  settingsError.value = '';
  try {
    const result = await api.settings();
    if (force || !settingsDirty.value) applySettings(result);
  } catch (err) {
    settingsError.value = humanizeError(err, t('system.settingsError'));
  } finally {
    settingsLoading.value = false;
  }
}

async function loadAudit() {
  const request = ++auditGeneration;
  auditController?.abort();
  auditController = new AbortController();
  auditLoading.value = true;
  auditError.value = '';
  try {
    const result: AuditResponse = await api.audit(auditPage.value, auditPerPage, auditController.signal);
    if (request !== auditGeneration) return;
    audit.value = result.items;
    auditTotal.value = result.total;
    if (result.page !== auditPage.value) auditPage.value = result.page;
  } catch (err) {
    if (request !== auditGeneration) return;
    auditError.value = humanizeError(err, t('system.auditError'));
  } finally {
    if (request === auditGeneration) auditLoading.value = false;
  }
}

function validateSettings(): boolean {
  const next: Record<string, string> = {};
  if (!panelName.value.trim()) next.panelName = t('system.validation.panelName');
  if (backupDays.value < 1 || backupDays.value > 3650) next.backupDays = t('system.validation.backupDays');
  if (backupMax.value < 1 || backupMax.value > 1000) next.backupMax = t('system.validation.backupMax');
  if (backupInterval.value < 1 || backupInterval.value > 168) next.backupInterval = t('system.validation.backupInterval');
  formErrors.value = next;
  return Object.keys(next).length === 0;
}

async function saveSettings() {
  if (!settings.value || savingSettings.value) return;
  if (!validateSettings()) return;
  savingSettings.value = true;
  try {
    const hadKey = Boolean(steamKey.value.trim());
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
    ui.success(
      t('system.settingsSavedTitle'),
      hadKey ? t('system.settingsSavedKeyMessage') : t('system.settingsSavedMessage'),
    );
    await loadSystem(true);
  } catch (err) {
    ui.error(t('system.settingsSaveError'), humanizeError(err));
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
    ui.success(t('system.diagnosticsCopiedTitle'), t('system.diagnosticsCopiedMessage'));
  } catch {
    ui.error(t('system.diagnosticsCopyError'), t('system.clipboardDenied'));
  }
}

async function copyCommand(command: string, label: string) {
  try {
    await navigator.clipboard.writeText(command);
    ui.success(t('system.commandCopiedTitle', { label }), command);
  } catch {
    ui.error(t('system.commandCopyError'), t('system.clipboardDenied'));
  }
}

function onBeforeUnload(event: BeforeUnloadEvent) {
  if (!settingsDirty.value) return;
  event.preventDefault();
  event.returnValue = '';
}

watch(
  settingsDirty,
  (dirty) => {
    if (dirty) window.addEventListener('beforeunload', onBeforeUnload);
    else window.removeEventListener('beforeunload', onBeforeUnload);
  },
  { immediate: true },
);

onBeforeRouteLeave(async () => {
  if (!settingsDirty.value) return true;
  return await ui.confirm({
    title: t('config.leaveTitle'),
    consequence: t('config.leaveConsequence', { message: t('system.unsavedChanges', { count: 1 }, 1) }),
    confirmLabel: t('config.discardLeave'),
    tone: 'warning',
  });
});

onMounted(() => {
  void loadSystem();
  void loadSettings();
  void loadAudit();
});

onBeforeUnmount(() => {
  window.removeEventListener('beforeunload', onBeforeUnload);
  auditGeneration += 1;
  auditController?.abort();
});
</script>

<template>
  <div>
    <PageHeader :title="t('system.title')">
      <template #actions>
        <Button variant="ghost" size="sm" @click="copyDiagnostics">
          <template #icon><ClipboardCheck :size="13" /></template>
          {{ t('system.copyDiagnostics') }}
        </Button>
        <Button variant="secondary" size="sm" :loading="refreshing" @click="refreshAll">
          <template #icon><RefreshCw :size="13" /></template>
          {{ t('system.refresh') }}
        </Button>
      </template>
    </PageHeader>

    <div
      v-if="systemError"
      class="mb-4 flex flex-wrap items-center justify-between gap-3 rounded-md border border-red/30 bg-red/[0.06] px-4 py-3"
      role="alert"
    >
      <p class="flex items-center gap-2 text-[12px] text-red-hi">
        <AlertTriangle :size="13" />
        {{ systemError }}
      </p>
      <Button variant="ghost" size="sm" @click="loadSystem()">{{ t('common.tryAgain') }}</Button>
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
            <p class="font-mono text-[11px] tracking-[0.08em] text-faint">{{ t('system.summaryPanel') }}</p>
            <Activity :size="12" class="text-cyan" />
          </div>
          <p class="mt-2 flex items-baseline gap-1.5">
            <span class="text-[20px] font-semibold leading-none tracking-tight text-ink">v{{ system.version }}</span>
            <Badge :tone="system.runtime === 'mock' ? 'cyan' : 'lime'">{{ system.runtime }}</Badge>
          </p>
          <p class="mt-1.5 font-mono text-[11px] tracking-[0.06em] text-faint">{{ t('system.summaryUptime', { time: formatUptime(system.uptimeSec) }) }}</p>
        </div>
        <div class="p-4">
          <div class="flex items-center justify-between">
            <p class="font-mono text-[11px] tracking-[0.08em] text-faint">{{ t('system.summaryDocker') }}</p>
            <Container :size="12" :class="system.docker.available ? 'text-lime' : 'text-red-hi'" />
          </div>
          <p class="mt-2 flex items-baseline gap-1.5">
            <span class="text-[20px] font-semibold leading-none tracking-tight" :class="system.docker.available ? 'text-lime' : 'text-red-hi'">
              {{ system.docker.available ? t('system.summaryOnline') : t('system.summaryOffline') }}
            </span>
            <span class="font-mono text-[11px] text-faint">{{ system.docker.serverVersion ?? t('system.noVersion') }}</span>
          </p>
          <p class="mt-1.5 flex items-center gap-1.5 font-mono text-[11px] tracking-[0.06em] text-faint">
            {{ t('system.containersCount', { count: system.docker.containers }) }}
            <Badge v-if="system.docker.isDind" tone="violet">DinD</Badge>
          </p>
        </div>
        <div class="p-4">
          <div class="flex items-center justify-between">
            <p class="font-mono text-[11px] tracking-[0.08em] text-faint">{{ t('system.summaryStorage') }}</p>
            <HardDrive :size="12" class="text-orange" />
          </div>
          <p class="mt-2 flex items-baseline gap-1.5">
            <span class="text-[20px] font-semibold leading-none tracking-tight text-ink">{{ storageUsed.toFixed(1) }}</span>
            <span class="font-mono text-[11px] text-faint">/ {{ system.storage.totalGb.toFixed(1) }} {{ t('units.gb') }}</span>
          </p>
          <div class="mt-2 flex h-1 overflow-hidden rounded-full bg-inset">
            <div class="h-full bg-orange/80" :style="{ width: `${Math.min(100, usedByOther / system.storage.totalGb * 100)}%` }" />
            <div class="h-full bg-lime/70" :style="{ width: `${Math.min(100, backupsPercent)}%` }" />
          </div>
          <p class="mt-1 font-mono text-[11px] tracking-[0.06em] text-faint">{{ t('system.freeGb', { size: system.storage.freeGb.toFixed(1) }) }}</p>
        </div>
        <div class="p-4">
          <div class="flex items-center justify-between">
            <p class="font-mono text-[11px] tracking-[0.08em] text-faint">{{ t('system.summarySteam') }}</p>
            <KeyRound :size="12" :class="system.steam.configured ? 'text-lime' : 'text-amber'" />
          </div>
          <p class="mt-2 flex items-baseline gap-1.5">
            <span class="text-[20px] font-semibold leading-none tracking-tight" :class="system.steam.configured ? 'text-lime' : 'text-amber'">
              {{ system.steam.configured ? t('system.summaryConnected') : t('system.summaryNoKey') }}
            </span>
          </p>
          <p class="mt-1.5 font-mono text-[11px] tracking-[0.06em] text-faint">
            {{ system.steam.configured ? t('system.workshopOnline') : t('system.workshopFallback') }}
          </p>
        </div>
      </div>
    </div>

    <div class="grid gap-4 lg:grid-cols-[minmax(0,1.25fr)_minmax(0,1fr)]">
      <div class="min-w-0 space-y-4">
        <!-- Docker -->
        <Panel :title="t('system.dockerTitle')" :eyebrow="t('system.dockerEyebrow')" :icon="Container">
          <template #actions>
            <StatusPill :status="system?.docker.available ? 'pass' : 'fail'" :label="system?.docker.available ? t('system.reachable') : t('system.unavailable')" />
          </template>
          <div v-if="systemLoading && !system" class="space-y-2">
            <Skeleton v-for="n in 5" :key="n" class="h-5" />
          </div>
          <div v-else-if="system" class="space-y-3">
            <div class="grid gap-2 sm:grid-cols-2">
              <div class="rounded border border-line bg-elev px-3 py-2.5">
                <p class="font-mono text-[11px] tracking-[0.06em] text-faint">{{ t('system.daemonHost') }}</p>
                <p class="mt-1 flex items-center gap-1 break-all font-mono text-[11px] text-ink">
                  {{ system.docker.host }}
                  <CopyButton :value="system.docker.host" :label="t('system.dockerHost')" />
                </p>
              </div>
              <div class="rounded border border-line bg-elev px-3 py-2.5">
                <p class="font-mono text-[11px] tracking-[0.06em] text-faint">{{ t('system.engineVersion') }}</p>
                <p class="mt-1 font-mono text-[11px] text-ink">{{ system.docker.serverVersion ?? t('system.notReported') }}</p>
              </div>
              <div class="rounded border border-line bg-elev px-3 py-2.5">
                <p class="font-mono text-[11px] tracking-[0.06em] text-faint">{{ t('system.mode') }}</p>
                <p class="mt-1 flex items-center gap-1.5 font-mono text-[11px] text-ink">
                  {{ system.docker.isDind ? t('system.dockerInDocker') : t('system.hostSocket') }}
                  <Badge :tone="system.docker.isDind ? 'violet' : 'muted'">{{ system.runtime }}</Badge>
                </p>
              </div>
              <div class="rounded border border-line bg-elev px-3 py-2.5">
                <p class="font-mono text-[11px] tracking-[0.06em] text-faint">{{ t('system.containers') }}</p>
                <p class="mt-1 font-mono text-[11px] text-ink">{{ t('system.managedCount', { count: system.docker.containers }) }}</p>
              </div>
            </div>
            <div>
              <p class="mb-1.5 font-mono text-[11px] tracking-[0.06em] text-faint">{{ t('system.daemonLimits') }}</p>
              <div class="grid grid-cols-2 gap-2">
                <div class="flex items-center justify-between rounded border border-line bg-panel/60 px-3 py-2">
                  <span class="flex items-center gap-1.5 font-mono text-[11px] tracking-[0.06em] text-faint">
                    <Cpu :size="10" /> {{ t('system.cpu') }}
                  </span>
                  <span class="font-mono text-[11px] text-ink">{{ system.docker.limits.cpuCores ?? t('system.unlimited') }}</span>
                </div>
                <div class="flex items-center justify-between rounded border border-line bg-panel/60 px-3 py-2">
                  <span class="flex items-center gap-1.5 font-mono text-[11px] tracking-[0.06em] text-faint">
                    <Database :size="10" /> {{ t('system.ram') }}
                  </span>
                  <span class="font-mono text-[11px] text-ink">{{ system.docker.limits.memoryMb ? `${system.docker.limits.memoryMb} MB` : t('system.unlimited') }}</span>
                </div>
              </div>
            </div>
            <p v-if="!system.docker.available" class="rounded border border-red/25 bg-red/[0.05] px-3 py-2.5 text-[11px] leading-relaxed text-red-hi">
              {{ t('system.dockerUnavailableNote') }}
            </p>
            <div class="flex flex-wrap items-center gap-2 border-t border-line/60 pt-3">
              <code class="rounded border border-line bg-bg px-2 py-1 font-mono text-[11px] text-muted">docker info</code>
              <button
                type="button"
                class="flex items-center gap-1 font-mono text-[11px] tracking-[0.06em] text-faint hover:text-ink"
                @click="copyCommand(`docker info --format '{{ .ServerVersion }}'`, t('system.dockerCommand'))"
              >
                <Copy :size="10" />
                {{ t('system.copy') }}
              </button>
            </div>
          </div>
        </Panel>

        <!-- Storage -->
        <Panel :title="t('system.storageTitle')" :eyebrow="t('system.storageEyebrow')" :icon="HardDrive">
          <div v-if="system" class="space-y-4">
            <div class="flex items-center justify-between gap-3 rounded border border-line bg-elev px-3 py-2.5">
              <div class="min-w-0">
                <p class="font-mono text-[11px] tracking-[0.06em] text-faint">{{ t('system.dataDirectory') }}</p>
                <p class="mt-1 truncate font-mono text-[11px] text-ink">{{ system.storage.dataDir }}</p>
              </div>
              <CopyButton :value="system.storage.dataDir" :label="t('system.dataDirCopy')" />
            </div>
            <div>
              <div class="mb-2 flex items-baseline justify-between">
                <span class="font-mono text-[11px] tracking-[0.06em] text-faint">{{ t('system.capacity') }}</span>
                <span class="font-mono text-[11px] text-ink">
                  {{ storageUsed.toFixed(1) }} / {{ system.storage.totalGb.toFixed(1) }} {{ t('units.gb') }}
                  <span class="text-faint">· {{ formatPercent(storagePercent, 1) }}</span>
                </span>
              </div>
              <div class="flex h-2 overflow-hidden rounded-sm bg-inset">
                <div class="h-full bg-orange/80" :style="{ width: `${Math.min(100, (usedByOther / system.storage.totalGb) * 100)}%` }" />
                <div class="h-full bg-lime/70" :style="{ width: `${Math.min(100, backupsPercent)}%` }" />
              </div>
              <div class="mt-2 flex flex-wrap items-center gap-3 font-mono text-[11px] tracking-[0.06em] text-faint">
                <span class="flex items-center gap-1"><span class="h-1.5 w-1.5 rounded-sm bg-orange/80" /> {{ t('system.worldAndData') }}</span>
                <span class="flex items-center gap-1"><span class="h-1.5 w-1.5 rounded-sm bg-lime/70" /> {{ t('system.backups') }}</span>
                <span class="ml-auto">{{ t('system.freeGb', { size: system.storage.freeGb.toFixed(1) }) }}</span>
              </div>
            </div>
            <div class="grid grid-cols-2 gap-2">
              <div class="rounded border border-line bg-panel/60 px-3 py-2">
                <p class="font-mono text-[11px] tracking-[0.06em] text-faint">{{ t('system.backups') }}</p>
                <p class="mt-1 font-mono text-[12px] text-ink">{{ system.storage.backupsGb.toFixed(1) }} {{ t('units.gb') }}</p>
              </div>
              <div class="rounded border border-line bg-panel/60 px-3 py-2">
                <p class="font-mono text-[11px] tracking-[0.06em] text-faint">{{ t('system.free') }}</p>
                <p class="mt-1 font-mono text-[12px] text-lime">{{ system.storage.freeGb.toFixed(1) }} {{ t('units.gb') }}</p>
              </div>
            </div>
          </div>
          <div v-else class="space-y-2">
            <Skeleton v-for="n in 4" :key="n" class="h-6" />
          </div>
        </Panel>

        <!-- Steam -->
        <Panel :title="t('system.steamTitle')" :eyebrow="t('system.steamEyebrow')" :icon="KeyRound">
          <template #actions>
            <InfoHint
              :content="`${t('system.steamDescription')}\n\n${t('system.steamWithoutKey')}`"
              :label="t('common.moreInfo', { topic: t('system.steamTitle') })"
            />
            <Badge :tone="system?.steam.configured ? 'lime' : 'amber'" dot>
              {{ system?.steam.configured ? t('system.configured') : t('system.notConfigured') }}
            </Badge>
          </template>
          <div class="space-y-3">
            <div class="flex flex-wrap items-center gap-2">
              <a
                href="https://steamcommunity.com/dev/apikey"
                target="_blank"
                rel="noopener noreferrer"
                class="inline-flex items-center gap-1.5 font-mono text-[11px] tracking-[0.06em] text-orange hover:text-orange-hi"
              >
                {{ t('system.getSteamKey') }}
                <ExternalLink :size="10" />
              </a>
              <span class="h-3 w-px bg-line" />
              <code class="font-mono text-[11px] text-faint">SPIFFO_STEAM_API_KEY</code>
              <CopyButton value="SPIFFO_STEAM_API_KEY" :label="t('system.steamKeyVariable')" />
            </div>
          </div>
        </Panel>

        <!-- Docs hints -->
        <Panel :title="t('system.operatorNotes')" :eyebrow="t('system.operatorNotesEyebrow')" :icon="BookOpen">
          <div class="space-y-2">
            <div class="flex items-center justify-between gap-2 rounded border border-line bg-elev px-3 py-2">
              <code class="truncate font-mono text-[11px] text-muted">docker compose --profile dind up -d</code>
              <CopyButton :value="`docker compose --profile dind up -d`" :label="t('system.dindCommandCopy')" />
            </div>
            <div class="flex items-center justify-between gap-2 rounded border border-line bg-elev px-3 py-2">
              <code class="truncate font-mono text-[11px] text-muted">curl -s /api/v1/health</code>
              <CopyButton :value="'curl -s /api/v1/health'" :label="t('system.healthCheckCopy')" />
            </div>
            <a
              href="/api/v1/health"
              target="_blank"
              rel="noopener noreferrer"
              class="flex items-center justify-between gap-2 rounded border border-line bg-panel px-3 py-2 text-[11px] text-muted transition-colors hover:border-linehi hover:text-ink"
            >
              {{ t('system.openHealthJson') }}
              <ExternalLink :size="11" class="text-faint" />
            </a>
          </div>
        </Panel>
      </div>

      <!-- Panel settings -->
      <div class="min-w-0 space-y-4">
        <Panel :title="t('system.panelSettings')" :eyebrow="t('system.panelSettingsEyebrow')" :icon="ServerCog">
          <div v-if="settingsLoading" class="space-y-3">
            <Skeleton v-for="n in 5" :key="n" class="h-9" />
          </div>
          <div v-else-if="settingsError" class="rounded border border-red/25 bg-red/[0.05] px-3 py-2.5 text-[11px] text-red-hi">
            {{ settingsError }}
          </div>
          <div v-else class="space-y-4">
            <Input v-model="panelName" :label="t('system.panelName')" :error="formErrors.panelName" />
            <Select v-model="timezone" :label="t('system.timezone')" :options="timezoneOptions" :hint="t('system.timezoneHint')" />

            <div class="border-t border-line/60 pt-3">
              <div class="mb-2 flex items-center justify-between">
                <p class="text-[12px] font-medium text-ink">{{ t('system.steamApiKey') }}</p>
                <Badge :tone="settings?.steamApiKeySet ? 'lime' : 'muted'" dot>
                  {{ settings?.steamApiKeySet ? t('system.configuredBadge') : t('system.emptyBadge') }}
                </Badge>
              </div>
              <Input
                v-model="steamKey"
                type="password"
                :placeholder="t('system.steamKeyPlaceholder')"
                autocomplete="off"
                revealable
                mono
                :hint="t('system.steamKeyHint')"
              />
            </div>

            <div class="border-t border-line/60 pt-3">
              <p class="mb-2 text-[12px] font-medium text-ink">{{ t('system.defaultBackupPolicy') }}</p>
              <div class="grid grid-cols-2 gap-2.5">
                <Input
                  v-model="backupDays"
                  :label="t('system.retention')"
                  type="number"
                  :min="1"
                  :max="3650"
                  :suffix="t('system.daysSuffix')"
                  :error="formErrors.backupDays"
                />
                <Input
                  v-model="backupMax"
                  :label="t('system.maxArchives')"
                  type="number"
                  :min="1"
                  :max="1000"
                  :suffix="t('system.countSuffix')"
                  :error="formErrors.backupMax"
                />
                <Input
                  v-model="backupInterval"
                  :label="t('system.interval')"
                  type="number"
                  :min="1"
                  :max="168"
                  :suffix="t('system.hoursSuffix')"
                  :error="formErrors.backupInterval"
                />
                <Select
                  v-model="backupCompression"
                  :label="t('system.compression')"
                  :options="[
                    { value: 'zstd', label: 'zstd' },
                    { value: 'gzip', label: 'gzip' },
                  ]"
                />
              </div>
            </div>

            <div class="flex items-center justify-between gap-2 border-t border-line/60 pt-3">
              <span class="flex items-center gap-1.5 font-mono text-[11px] tracking-[0.06em]" :class="settingsDirty ? 'text-amber' : 'text-faint'">
                <span class="h-1.5 w-1.5 rounded-full" :class="settingsDirty ? 'bg-amber' : 'bg-lime/70'" />
                {{ settingsDirty ? t('system.unsavedChanges') : t('system.allSaved') }}
              </span>
              <div class="flex items-center gap-2">
                <Button v-if="settingsDirty" variant="ghost" size="sm" :disabled="savingSettings" @click="resetSettingsForm">{{ t('system.reset') }}</Button>
                <Button variant="primary" size="sm" :loading="savingSettings" :disabled="!settingsDirty" @click="saveSettings">
                  <template #icon><Check :size="12" /></template>
                  {{ t('system.saveSettings') }}
                </Button>
              </div>
            </div>
            <p class="font-mono text-[11px] tracking-[0.06em] text-faint">
              {{ t('system.lastUpdated', { time: formatRelative(settings?.updatedAt), version: system?.version ?? '—' }) }}
            </p>
          </div>
        </Panel>

        <Panel :title="t('system.deploymentFacts')" :eyebrow="t('system.deploymentFactsEyebrow')" :icon="Terminal">
          <div class="space-y-2.5">
            <div v-for="fact in [
              { label: t('system.factRuntime'), value: system?.runtime ?? '—' },
              { label: t('system.factVersion'), value: system ? `v${system.version}` : '—' },
              { label: t('system.factUptime'), value: system ? formatUptime(system.uptimeSec) : '—' },
              { label: t('system.factServers'), value: String(servers.items.length) },
            ]" :key="fact.label" class="flex items-center justify-between gap-2">
              <span class="font-mono text-[11px] tracking-[0.06em] text-faint">{{ fact.label }}</span>
              <span class="font-mono text-[11px] text-ink">{{ fact.value }}</span>
            </div>
            <div class="flex items-center justify-between gap-2 border-t border-line/60 pt-2.5">
              <span class="font-mono text-[11px] tracking-[0.06em] text-faint">{{ t('system.factHealth') }}</span>
              <a href="/api/v1/health" target="_blank" rel="noopener noreferrer" class="flex items-center gap-1 font-mono text-[11px] text-orange hover:text-orange-hi">
                /api/v1/health
                <ExternalLink :size="9" />
              </a>
            </div>
          </div>
        </Panel>
      </div>
    </div>

    <!-- Audit log -->
    <div class="mt-5">
      <div class="mb-2.5 flex flex-wrap items-end justify-between gap-2">
        <div>
          <h2 class="mt-1 text-[16px] font-semibold tracking-[-0.01em] text-ink">{{ t('system.auditLog') }}</h2>
          <p class="mt-0.5 text-[11px] text-muted">{{ t('system.auditDescription', { timezone: auth.timezone }) }}</p>
        </div>
        <div class="flex items-center gap-2">
          <span class="font-mono text-[11px] tracking-[0.06em] text-faint">{{ t('system.eventsCount', { count: formatNumber(auditTotal) }) }}</span>
          <Button variant="ghost" size="sm" :loading="auditLoading" @click="loadAudit">{{ t('system.refreshLog') }}</Button>
        </div>
      </div>

      <div v-if="auditError" class="mb-3 flex items-center justify-between gap-3 rounded border border-red/30 bg-red/[0.06] px-4 py-2.5 text-[11px] text-red-hi">
        <span>{{ auditError }}</span>
        <Button variant="ghost" size="sm" @click="loadAudit">{{ t('system.retry') }}</Button>
      </div>

      <div class="overflow-hidden rounded-lg border border-line bg-panel shadow-card">
        <DataTable
          :columns="auditColumns"
          :rows="audit"
          :row-key="(event) => event.id"
          :loading="auditLoading"
          :skeleton-rows="8"
          :min-width="'980px'"
          :aria-label="t('system.tableLabel')"
        >
          <template #cell-time="{ row }">
            <div class="font-mono text-[11px] leading-relaxed">
              <p class="text-muted">{{ formatRelative(row.ts) }}</p>
              <p class="text-[11px] text-faint">{{ formatDate(row.ts) }}</p>
            </div>
          </template>
          <template #cell-actor="{ row }">
            <span class="font-mono text-[11px]" :class="row.actor === 'scheduler' ? 'text-cyan' : 'text-ink'">{{ row.actor }}</span>
          </template>
          <template #cell-action="{ row }">
            <div>
              <p class="text-[11px] text-ink">{{ humanizeAction(row.action) }}</p>
              <p class="mt-0.5 font-mono text-[11px] text-faint">{{ row.action }}</p>
            </div>
          </template>
          <template #cell-target="{ row }">
            <span class="text-[11px] text-muted">{{ row.target }}</span>
          </template>
          <template #cell-status="{ row }">
            <StatusPill :status="row.status" compact />
          </template>
          <template #cell-details="{ row }">
            <span class="block max-w-[280px] truncate text-[11px] text-muted" :title="row.details ?? ''">
              {{ row.details ?? '—' }}
            </span>
          </template>
          <template #cell-ip="{ row }">
            <span class="font-mono text-[11px] text-faint">{{ row.ip ?? t('system.localActor') }}</span>
          </template>
          <template #empty>
            <div class="flex flex-col items-center py-4">
              <Terminal :size="22" class="mb-3 text-faint" :stroke-width="1.4" />
              <p class="text-[13px] font-medium text-ink">{{ t('system.noAuditTitle') }}</p>
              <p class="mt-1 text-[11px] text-muted">{{ t('system.noAuditDescription') }}</p>
            </div>
          </template>
        </DataTable>

        <div class="flex flex-wrap items-center justify-between gap-3 border-t border-line/70 bg-elev/40 px-4 py-3">
          <p class="font-mono text-[11px] tracking-[0.06em] text-faint">
            {{ t('system.pageSummary', { start: auditStart, end: auditEnd, total: auditTotal, page: auditPage, pages: auditPageCount }) }}
          </p>
          <div class="flex items-center gap-1">
            <IconButton :label="t('system.previousPage')" size="sm" :disabled="auditPage <= 1 || auditLoading" @click="goAuditPage(auditPage - 1)">
              <ChevronLeft />
            </IconButton>
            <span class="px-2 font-mono text-[11px] text-muted">{{ auditPage }} / {{ auditPageCount }}</span>
            <IconButton :label="t('system.nextPage')" size="sm" :disabled="auditPage >= auditPageCount || auditLoading" @click="goAuditPage(auditPage + 1)">
              <ChevronRight />
            </IconButton>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>