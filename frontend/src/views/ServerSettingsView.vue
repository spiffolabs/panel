<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue';
import { onBeforeRouteLeave, useRoute, useRouter } from 'vue-router';
import { useI18n } from 'vue-i18n';
import {
  AlertTriangle,
  Archive,
  Cpu,
  Database,
  Eye,
  EyeOff,
  HardDrive,
  KeyRound,
  MemoryStick,
  Play,
  RefreshCw,
  RotateCw,
  Save,
  ServerCog,
  Settings2,
  Square,
  Terminal,
  Trash2,
  Wifi,
} from 'lucide-vue-next';
import PageHeader from '@/components/ui/PageHeader.vue';
import Panel from '@/components/ui/Panel.vue';
import Button from '@/components/ui/Button.vue';
import Badge from '@/components/ui/Badge.vue';
import StatusPill from '@/components/ui/StatusPill.vue';
import Input from '@/components/ui/Input.vue';
import Textarea from '@/components/ui/Textarea.vue';
import Toggle from '@/components/ui/Toggle.vue';
import Select from '@/components/ui/Select.vue';
import CopyButton from '@/components/ui/CopyButton.vue';
import Skeleton from '@/components/ui/Skeleton.vue';
import Tooltip from '@/components/ui/Tooltip.vue';
import { api, humanizeError } from '@/lib/api';
import { useServersStore } from '@/stores/servers';
import { useUiStore } from '@/stores/ui';
import { useEventsStore } from '@/stores/events';
import { formatDate, formatRelative, formatUptime } from '@/lib/format';
import type { Compression, Server, ServerAction, UpdateServer } from '@/types/api';

const route = useRoute();
const router = useRouter();
const servers = useServersStore();
const ui = useUiStore();
const events = useEventsStore();
const { t } = useI18n();

const serverId = computed(() => String(route.params.id ?? ''));
const server = computed(() => servers.current);
const serverRunning = computed(() => server.value?.status === 'running');

const form = reactive({
  name: '',
  publicName: '',
  description: '',
  image: '',
  cpuCores: 4,
  memoryMb: 8192,
  diskGb: 100,
  autoBackupEnabled: true,
  autoBackupInterval: 6,
  autoBackupRetention: 14,
  autoBackupMaxCount: 20,
  autoBackupCompression: 'zstd' as Compression,
  autoRestartEnabled: true,
  autoRestartAt: '04:30',
  autoRestartSaveFirst: true,
});

const initial = ref('');
const loaded = ref(false);
const errors = ref<Record<string, string>>({});
const savingMode = ref<'save' | 'restart' | null>(null);
const refreshing = ref(false);
const actionBusy = computed(() => servers.actionLoading !== null);

const rconSecret = ref<string | null>(null);
const rconLoading = ref(true);
const rconError = ref('');
const rconRevealed = ref(false);

const deleting = ref(false);
let allowLeave = false;

const containerFacts = computed(() => server.value);

function snapshot(): string {
  return JSON.stringify(form);
}

function resetForm(target: Server) {
  form.name = target.name;
  form.publicName = target.game.publicName;
  form.description = target.description;
  form.image = target.image;
  form.cpuCores = target.resources.cpuCores;
  form.memoryMb = target.resources.memoryMb;
  form.diskGb = target.resources.diskGb;
  form.autoBackupEnabled = target.autoBackup.enabled;
  form.autoBackupInterval = target.autoBackup.intervalHours;
  form.autoBackupRetention = target.autoBackup.retentionDays;
  form.autoBackupMaxCount = target.autoBackup.maxCount;
  form.autoBackupCompression = target.autoBackup.compression;
  form.autoRestartEnabled = target.autoRestart.enabled;
  form.autoRestartAt = target.autoRestart.dailyAt;
  form.autoRestartSaveFirst = target.autoRestart.saveFirst;
  initial.value = snapshot();
  errors.value = {};
  loaded.value = true;
}

const dirty = computed(() => loaded.value && snapshot() !== initial.value);

const restartNeeded = computed(() => {
  if (!server.value) return false;
  return (
    form.image !== server.value.image ||
    form.cpuCores !== server.value.resources.cpuCores ||
    form.memoryMb !== server.value.resources.memoryMb ||
    form.diskGb !== server.value.resources.diskGb
  );
});

function validate(): boolean {
  const next: Record<string, string> = {};
  if (form.name.trim().length < 3) next.name = t('serverSettings.validation.name');
  if (!form.publicName.trim()) next.publicName = t('serverSettings.validation.publicName');
  if (!form.image.trim()) next.image = t('serverSettings.validation.image');
  if (!Number.isFinite(form.cpuCores) || form.cpuCores < 1 || form.cpuCores > 64) {
    next.cpuCores = t('serverSettings.validation.cpuCores');
  }
  if (!Number.isFinite(form.memoryMb) || form.memoryMb < 512 || form.memoryMb > 131072) {
    next.memoryMb = t('serverSettings.validation.memoryMb');
  }
  if (!Number.isFinite(form.diskGb) || form.diskGb < 5 || form.diskGb > 10000) {
    next.diskGb = t('serverSettings.validation.diskGb');
  }
  if (form.autoBackupInterval < 1 || form.autoBackupInterval > 168) {
    next.autoBackupInterval = t('serverSettings.validation.autoBackupInterval');
  }
  if (form.autoBackupRetention < 1 || form.autoBackupRetention > 365) {
    next.autoBackupRetention = t('serverSettings.validation.autoBackupRetention');
  }
  if (form.autoBackupMaxCount < 1 || form.autoBackupMaxCount > 200) {
    next.autoBackupMaxCount = t('serverSettings.validation.autoBackupMaxCount');
  }
  if (!/^([01]\d|2[0-3]):[0-5]\d$/.test(form.autoRestartAt)) {
    next.autoRestartAt = t('serverSettings.validation.autoRestartAt');
  }
  errors.value = next;
  return Object.keys(next).length === 0;
}

function buildPayload(): UpdateServer {
  const target = server.value;
  if (!target) return {};
  const payload: UpdateServer = {};
  if (form.name.trim() !== target.name) payload.name = form.name.trim();
  if (form.publicName.trim() !== target.game.publicName) payload.publicName = form.publicName.trim();
  if (form.description !== target.description) payload.description = form.description;
  if (form.image !== target.image) payload.image = form.image;
  if (
    form.cpuCores !== target.resources.cpuCores ||
    form.memoryMb !== target.resources.memoryMb ||
    form.diskGb !== target.resources.diskGb
  ) {
    payload.resources = {
      cpuCores: form.cpuCores,
      memoryMb: form.memoryMb,
      diskGb: form.diskGb,
    };
  }
  if (
    form.autoBackupEnabled !== target.autoBackup.enabled ||
    form.autoBackupInterval !== target.autoBackup.intervalHours ||
    form.autoBackupRetention !== target.autoBackup.retentionDays ||
    form.autoBackupMaxCount !== target.autoBackup.maxCount ||
    form.autoBackupCompression !== target.autoBackup.compression
  ) {
    payload.autoBackup = {
      enabled: form.autoBackupEnabled,
      intervalHours: form.autoBackupInterval,
      retentionDays: form.autoBackupRetention,
      maxCount: form.autoBackupMaxCount,
      compression: form.autoBackupCompression,
    };
  }
  if (
    form.autoRestartEnabled !== target.autoRestart.enabled ||
    form.autoRestartAt !== target.autoRestart.dailyAt ||
    form.autoRestartSaveFirst !== target.autoRestart.saveFirst
  ) {
    payload.autoRestart = {
      enabled: form.autoRestartEnabled,
      dailyAt: form.autoRestartAt,
      saveFirst: form.autoRestartSaveFirst,
    };
  }
  return payload;
}

async function save(restart: boolean) {
  if (savingMode.value || !dirty.value) return;
  if (!validate()) return;
  if (restart && !serverRunning.value) {
    ui.warning(t('serverSettings.serverMustRunTitle'), t('serverSettings.serverMustRunMessage'));
    return;
  }
  if (restart) {
    const confirmed = await ui.confirm({
      title: t('serverSettings.saveRestartTitle', { name: server.value?.name ?? t('common.server') }),
      consequence: t('serverSettings.saveRestartConsequence'),
      confirmLabel: t('serverSettings.saveAndRestartConfirm'),
      tone: 'warning',
    });
    if (!confirmed) return;
  }
  savingMode.value = restart ? 'restart' : 'save';
  try {
    const updated = await servers.update(serverId.value, buildPayload());
    resetForm(updated);
    ui.success(
      restart ? t('serverSettings.savedRestartTitle') : t('serverSettings.savedTitle'),
      restart ? t('serverSettings.savedRestartMessage') : t('serverSettings.savedMessage'),
    );
    if (restart) {
      try {
        const response = await servers.act('restart');
        ui.success(t('serverSettings.restartRequested'), response.message);
      } catch (err) {
        ui.error(t('serverSettings.restartFailed'), humanizeError(err));
      }
    }
  } catch (err) {
    ui.error(t('serverSettings.saveFailed'), humanizeError(err));
  } finally {
    savingMode.value = null;
  }
}

async function refresh() {
  refreshing.value = true;
  try {
    await servers.loadDetail(serverId.value);
    if (server.value && !dirty.value) resetForm(server.value);
    await loadRcon();
  } finally {
    refreshing.value = false;
  }
}

async function loadRcon() {
  rconLoading.value = true;
  rconError.value = '';
  try {
    const config = await api.config(serverId.value);
    const field =
      config.ini.fields.find((entry) => entry.key.toLowerCase() === 'rconpassword') ??
      config.ini.fields.find((entry) => entry.key.toLowerCase().includes('rcon'));
    rconSecret.value = field ? String(field.value) : null;
  } catch {
    rconError.value = t('serverSettings.rconReadError');
    rconSecret.value = null;
  } finally {
    rconLoading.value = false;
  }
}

async function act(action: ServerAction) {
  if (actionBusy.value) return;
  if (action === 'stop' || action === 'restart') {
    const confirmed = await ui.confirm({
      title: action === 'stop'
        ? t('serverSettings.confirmStopTitle', { name: server.value?.name ?? t('common.server') })
        : t('serverSettings.confirmRestartTitle', { name: server.value?.name ?? t('common.server') }),
      consequence:
        action === 'stop'
          ? t('serverSettings.confirmStopConsequence')
          : t('serverSettings.confirmRestartConsequence'),
      confirmLabel: action === 'stop' ? t('serverSettings.confirmStopLabel') : t('serverSettings.confirmRestartLabel'),
      tone: 'warning',
    });
    if (!confirmed) return;
  }
  try {
    const response = await servers.act(action);
    ui.success(t(`serverSettings.actionRequested.${action}` as never), response.message);
    if (server.value && !dirty.value) resetForm(server.value);
  } catch (err) {
    ui.error(t('serverSettings.couldNotAct', { action: t(`stores.servers.actionNames.${action}` as never) }), humanizeError(err));
  }
}

async function deleteServer() {
  if (!server.value || serverRunning.value) return;
  const confirmed = await ui.confirm({
    title: t('serverSettings.deleteTitle', { name: server.value.name }),
    consequence: t('serverSettings.deleteConsequence'),
    confirmLabel: t('serverSettings.deleteConfirm'),
    tone: 'danger',
    requireText: server.value.name,
    requireLabel: t('serverSettings.typeToConfirm', { name: server.value.name }),
  });
  if (!confirmed) return;
  deleting.value = true;
  try {
    const name = server.value.name;
    allowLeave = true;
    await servers.remove(serverId.value);
    ui.success(t('serverSettings.deletedTitle'), t('serverSettings.deletedMessage', { name }));
    const remaining = servers.currentId;
    if (remaining) await router.replace(`/servers/${remaining}/dashboard`);
    else await router.replace('/welcome');
  } catch (err) {
    ui.error(t('serverSettings.deleteError'), humanizeError(err));
  } finally {
    deleting.value = false;
  }
}

function discardChanges() {
  if (server.value) resetForm(server.value);
}

watch(
  () => servers.current,
  (target) => {
    if (!target) return;
    if (!loaded.value || !dirty.value) resetForm(target);
  },
  { immediate: true },
);

watch(
  () => events.serverRevision,
  () => {
    if (serverId.value) void servers.loadDetail(serverId.value, true);
  },
);

watch(
  dirty,
  (visible) => ui.setBottomActionBar(visible),
  { immediate: true },
);

onMounted(() => {
  void loadRcon();
  if (server.value && !loaded.value) resetForm(server.value);
});

function onBeforeUnload(event: BeforeUnloadEvent) {
  event.preventDefault();
  event.returnValue = '';
}

watch(
  dirty,
  (value) => {
    if (value) window.addEventListener('beforeunload', onBeforeUnload);
    else window.removeEventListener('beforeunload', onBeforeUnload);
  },
  { immediate: true },
);

onBeforeRouteLeave(async (to) => {
  if (allowLeave || !dirty.value || to.name === 'login') return true;
  return await ui.confirm({
    title: t('serverSettings.leaveTitle'),
    consequence: t('serverSettings.leaveConsequence'),
    confirmLabel: t('serverSettings.discardLeave'),
    tone: 'warning',
  });
});

onBeforeUnmount(() => {
  window.removeEventListener('beforeunload', onBeforeUnload);
  ui.setBottomActionBar(false);
});
</script>

<template>
  <div :class="dirty ? 'pb-24' : ''">
    <PageHeader
      :eyebrow="t('serverSettings.eyebrow')"
      :title="t('serverSettings.title')"
      :description="t('serverSettings.description', { name: server?.name ?? t('common.thisServer') })"
    >
      <template #actions>
        <Button variant="ghost" size="sm" :loading="refreshing" @click="refresh">
          <template #icon><RefreshCw :size="13" /></template>
          {{ t('serverSettings.refresh') }}
        </Button>
        <Button variant="secondary" size="sm" @click="router.push(`/servers/${serverId}/config`)">
          <template #icon><Settings2 :size="13" /></template>
          {{ t('serverSettings.gameConfig') }}
        </Button>
        <Button variant="secondary" size="sm" @click="router.push(`/servers/${serverId}/console`)">
          <template #icon><Terminal :size="13" /></template>
          {{ t('serverSettings.console') }}
        </Button>
      </template>
    </PageHeader>

    <!-- Runtime strip -->
    <div class="mb-4 flex flex-col gap-3 rounded-lg border border-line bg-panel p-3 shadow-card sm:flex-row sm:items-center sm:justify-between">
      <div class="flex min-w-0 flex-wrap items-center gap-2.5">
        <StatusPill v-if="server" :status="server.status" :pulse="serverRunning" />
        <StatusPill v-if="server" :status="server.health" />
        <span class="font-mono text-[9px] uppercase tracking-wider text-faint">
          {{ server?.containerName ?? '—' }}
        </span>
        <span class="hidden h-3 w-px bg-line sm:block" />
        <span class="font-mono text-[9px] uppercase tracking-wider text-faint">
          {{ t('serverSettings.uptime', { time: servers.stats ? formatUptime(servers.stats.uptimeSec) : '—' }) }}
        </span>
      </div>
      <div class="flex flex-wrap items-center gap-1.5">
        <Button
          v-if="server?.status === 'stopped' || server?.status === 'error'"
          variant="primary"
          size="sm"
          :loading="servers.actionLoading === 'start'"
          :disabled="actionBusy"
          @click="act('start')"
        >
          <template #icon><Play :size="12" /></template>
          {{ t('serverSettings.start') }}
        </Button>
        <Button
          variant="danger-outline"
          size="sm"
          :disabled="actionBusy || !serverRunning"
          :loading="servers.actionLoading === 'stop'"
          @click="act('stop')"
        >
          <template #icon><Square :size="11" /></template>
          {{ t('serverSettings.stop') }}
        </Button>
        <Button
          variant="secondary"
          size="sm"
          :disabled="actionBusy || !serverRunning"
          :loading="servers.actionLoading === 'restart'"
          @click="act('restart')"
        >
          <template #icon><RotateCw :size="12" /></template>
          {{ t('serverSettings.restart') }}
        </Button>
        <Button
          variant="ghost"
          size="sm"
          :disabled="actionBusy || !serverRunning"
          :loading="servers.actionLoading === 'save'"
          @click="act('save')"
        >
          <template #icon><Save :size="12" /></template>
          {{ t('serverSettings.saveWorld') }}
        </Button>
      </div>
    </div>

    <div class="grid gap-4 lg:grid-cols-[minmax(0,1.6fr)_minmax(0,1fr)]">
      <div class="min-w-0 space-y-4">
        <!-- Identity -->
        <Panel :title="t('serverSettings.identity')" :eyebrow="t('serverSettings.identityEyebrow')" :icon="ServerCog">
          <div class="space-y-4">
            <div class="grid gap-3 sm:grid-cols-2">
              <Input v-model="form.name" :label="t('serverSettings.panelServerName')" required :error="errors.name" />
              <Input
                v-model="form.publicName"
                :label="t('serverSettings.publicServerName')"
                :hint="t('serverSettings.publicServerNameHint')"
                required
                :error="errors.publicName"
              />
            </div>
            <Textarea
              v-model="form.description"
              :label="t('serverSettings.descriptionLabel')"
              :rows="3"
              :hint="t('serverSettings.descriptionHint')"
            />
            <div>
              <Input
                v-model="form.image"
                :label="t('serverSettings.containerImage')"
                mono
                :error="errors.image"
                :hint="t('serverSettings.containerImageHint')"
              />
              <p v-if="form.image !== server?.image" class="mt-1.5 flex items-center gap-1.5 font-mono text-[9px] uppercase tracking-wider text-amber">
                <RotateCw :size="10" />
                {{ t('serverSettings.imageRestartRequired') }}
              </p>
            </div>
          </div>
        </Panel>

        <!-- Resources -->
        <Panel :title="t('serverSettings.resourceLimits')" :eyebrow="t('serverSettings.resourceLimitsEyebrow')" :icon="Cpu">
          <div class="space-y-4">
            <div class="grid gap-3 sm:grid-cols-3">
              <div>
                <Input
                  v-model="form.cpuCores"
                  :label="t('serverSettings.cpuCores')"
                  type="number"
                  :min="1"
                  :max="64"
                  :suffix="t('units.cores')"
                  mono
                  :error="errors.cpuCores"
                />
                <div class="mt-1.5 flex items-center gap-1 font-mono text-[8px] uppercase tracking-wider text-faint">
                  <Cpu :size="9" />
                  {{ t('serverSettings.hardCgroupLimit') }}
                </div>
              </div>
              <div>
                <Input
                  v-model="form.memoryMb"
                  :label="t('serverSettings.memory')"
                  type="number"
                  :min="512"
                  :max="131072"
                  :suffix="t('units.mb')"
                  mono
                  :error="errors.memoryMb"
                />
                <div class="mt-1.5 flex items-center gap-1 font-mono text-[8px] uppercase tracking-wider text-faint">
                  <MemoryStick :size="9" />
                  {{ (form.memoryMb / 1024).toFixed(0) }} {{ t('units.gb') }}
                </div>
              </div>
              <div>
                <Input
                  v-model="form.diskGb"
                  :label="t('serverSettings.worldDisk')"
                  type="number"
                  :min="5"
                  :max="10000"
                  :suffix="t('units.gb')"
                  mono
                  :error="errors.diskGb"
                />
                <div class="mt-1.5 flex items-center gap-1 font-mono text-[8px] uppercase tracking-wider text-faint">
                  <HardDrive :size="9" />
                  {{ t('serverSettings.volumeQuota') }}
                </div>
              </div>
            </div>
            <div class="flex items-start gap-2 rounded border border-amber/15 bg-amber/[0.035] px-3 py-2.5">
              <AlertTriangle :size="12" class="mt-0.5 shrink-0 text-amber/70" />
              <p class="text-[10.5px] leading-relaxed text-muted">
                {{ t('serverSettings.resourceNote') }}
              </p>
            </div>
          </div>
        </Panel>

        <!-- Automation -->
        <Panel :title="t('serverSettings.automation')" :eyebrow="t('serverSettings.automationEyebrow')" :icon="Archive">
          <div class="space-y-5">
            <div class="rounded border border-line bg-elev/60 p-3">
              <Toggle
                v-model="form.autoBackupEnabled"
                :label="t('serverSettings.automaticBackups')"
                :description="t('serverSettings.automaticBackupsDescription')"
              />
              <div class="mt-3 grid grid-cols-2 gap-2.5 border-t border-line/60 pt-3 sm:grid-cols-4">
                <Input
                  v-model="form.autoBackupInterval"
                  :label="t('serverSettings.every')"
                  type="number"
                  :min="1"
                  :max="168"
                  :suffix="t('units.shortHours')"
                  :disabled="!form.autoBackupEnabled"
                  :error="errors.autoBackupInterval"
                />
                <Input
                  v-model="form.autoBackupRetention"
                  :label="t('serverSettings.keep')"
                  type="number"
                  :min="1"
                  :max="365"
                  :suffix="t('units.shortDays')"
                  :disabled="!form.autoBackupEnabled"
                  :error="errors.autoBackupRetention"
                />
                <Input
                  v-model="form.autoBackupMaxCount"
                  :label="t('serverSettings.maxCount')"
                  type="number"
                  :min="1"
                  :max="200"
                  :suffix="t('units.shortArchives')"
                  :disabled="!form.autoBackupEnabled"
                  :error="errors.autoBackupMaxCount"
                />
                <Select
                  v-model="form.autoBackupCompression"
                  :label="t('serverSettings.compression')"
                  :options="[
                    { value: 'zstd', label: 'zstd' },
                    { value: 'gzip', label: 'gzip' },
                  ]"
                  :disabled="!form.autoBackupEnabled"
                />
              </div>
            </div>

            <div class="rounded border border-line bg-elev/60 p-3">
              <Toggle
                v-model="form.autoRestartEnabled"
                :label="t('serverSettings.dailyRestart')"
                :description="t('serverSettings.dailyRestartDescription')"
              />
              <div class="mt-3 grid gap-2.5 border-t border-line/60 pt-3 sm:grid-cols-2">
                <Input
                  v-model="form.autoRestartAt"
                  :label="t('serverSettings.restartAt')"
                  type="time"
                  :disabled="!form.autoRestartEnabled"
                  :error="errors.autoRestartAt"
                />
                <div class="flex items-end pb-1">
                  <Toggle
                    v-model="form.autoRestartSaveFirst"
                    :label="t('serverSettings.saveBeforeRestart')"
                    :description="t('serverSettings.saveBeforeRestartDescription')"
                    :disabled="!form.autoRestartEnabled"
                  />
                </div>
              </div>
            </div>

            <p class="flex items-center gap-1.5 font-mono text-[9px] uppercase tracking-wider text-faint">
              <Archive :size="10" />
              {{ t('serverSettings.scheduleNote') }}
            </p>
          </div>
        </Panel>
      </div>

      <div class="min-w-0 space-y-4">
        <!-- Network & RCON -->
        <Panel :title="t('serverSettings.networkRcon')" :eyebrow="t('serverSettings.networkRconEyebrow')" :icon="Wifi">
          <div class="space-y-3">
            <div class="grid grid-cols-2 gap-2">
              <div class="rounded border border-line bg-elev px-2.5 py-2">
                <p class="font-mono text-[8px] uppercase tracking-wider text-faint">{{ t('serverSettings.gamePort') }}</p>
                <p class="mt-1 flex items-center gap-1 font-mono text-[11px] text-ink">
                  {{ server?.game.port ?? '—' }}
                  <CopyButton v-if="server" :value="String(server.game.port)" :label="t('serverSettings.copyGamePort')" />
                </p>
              </div>
              <div class="rounded border border-line bg-elev px-2.5 py-2">
                <p class="font-mono text-[8px] uppercase tracking-wider text-faint">{{ t('serverSettings.udpQuery') }}</p>
                <p class="mt-1 flex items-center gap-1 font-mono text-[11px] text-ink">
                  {{ server?.game.udpPort ?? '—' }}
                  <CopyButton v-if="server" :value="String(server.game.udpPort)" :label="t('serverSettings.copyUdpPort')" />
                </p>
              </div>
              <div class="rounded border border-line bg-elev px-2.5 py-2">
                <p class="font-mono text-[8px] uppercase tracking-wider text-faint">{{ t('serverSettings.rconPort') }}</p>
                <p class="mt-1 flex items-center gap-1 font-mono text-[11px] text-ink">
                  {{ server?.game.rconPort ?? '—' }}
                  <CopyButton v-if="server" :value="String(server.game.rconPort)" :label="t('serverSettings.copyRconPort')" />
                </p>
              </div>
              <div class="rounded border border-line bg-elev px-2.5 py-2">
                <p class="font-mono text-[8px] uppercase tracking-wider text-faint">{{ t('serverSettings.access') }}</p>
                <p class="mt-1 font-mono text-[10px] uppercase" :class="server?.game.passwordProtected ? 'text-amber' : 'text-lime'">
                  {{ server?.game.passwordProtected ? t('serverSettings.password') : t('serverSettings.open') }}
                </p>
              </div>
            </div>

            <div class="rounded border border-line bg-elev p-2.5">
              <div class="flex items-center justify-between gap-2">
                <p class="flex items-center gap-1.5 font-mono text-[8px] uppercase tracking-wider text-faint">
                  <KeyRound :size="10" />
                  {{ t('serverSettings.rconSecret') }}
                </p>
                <div class="flex items-center gap-1">
                  <button
                    type="button"
                    class="flex h-5 w-5 items-center justify-center rounded text-faint transition-colors hover:text-ink"
                    :aria-label="rconRevealed ? t('serverSettings.hideRconSecret') : t('serverSettings.revealRconSecret')"
                    @click="rconRevealed = !rconRevealed"
                  >
                    <EyeOff v-if="rconRevealed" :size="12" />
                    <Eye v-else :size="12" />
                  </button>
                  <CopyButton v-if="rconSecret" :value="rconSecret" :label="t('serverSettings.copyRconSecret')" />
                </div>
              </div>
              <p v-if="rconLoading" class="mt-1.5 font-mono text-[11px] text-faint">{{ t('serverSettings.readingConfig') }}</p>
              <p v-else-if="rconSecret" class="mt-1.5 break-all font-mono text-[11px] text-ink">
                {{ rconRevealed ? rconSecret : '••••••••••••••••' }}
              </p>
              <p v-else class="mt-1.5 text-[10.5px] leading-relaxed text-faint">
                {{ rconError || t('serverSettings.noRconPassword') }}
              </p>
            </div>

            <p class="text-[10px] leading-relaxed text-faint">
              {{ t('serverSettings.portsNote') }}
            </p>
            <div class="flex items-center gap-1.5">
              <Badge tone="muted">{{ t('serverSettings.readOnly') }}</Badge>
              <Button variant="ghost" size="sm" @click="router.push(`/servers/${serverId}/config`)">
                {{ t('serverSettings.editIni') }}
              </Button>
            </div>
          </div>
        </Panel>

        <!-- Server record -->
        <Panel :title="t('serverSettings.serverRecord')" :eyebrow="t('serverSettings.serverRecordEyebrow')" :icon="Database">
          <dl class="space-y-2.5">
            <div class="flex items-center justify-between gap-2">
              <dt class="font-mono text-[9px] uppercase tracking-wider text-faint">{{ t('serverSettings.slug') }}</dt>
              <dd class="flex items-center gap-1 font-mono text-[10px] text-ink">
                {{ server?.slug ?? '—' }}
                <CopyButton v-if="server" :value="server.slug" :label="t('serverSettings.copySlug')" />
              </dd>
            </div>
            <div class="flex items-center justify-between gap-2">
              <dt class="font-mono text-[9px] uppercase tracking-wider text-faint">{{ t('serverSettings.runtime') }}</dt>
              <dd class="font-mono text-[10px] uppercase text-ink">{{ server?.runtime ?? '—' }}</dd>
            </div>
            <div class="flex items-center justify-between gap-2">
              <dt class="font-mono text-[9px] uppercase tracking-wider text-faint">{{ t('serverSettings.build') }}</dt>
              <dd class="font-mono text-[10px] text-ink">{{ server?.game.version ?? '—' }}</dd>
            </div>
            <div class="flex items-center justify-between gap-2">
              <dt class="font-mono text-[9px] uppercase tracking-wider text-faint">{{ t('serverSettings.created') }}</dt>
              <dd class="font-mono text-[10px] text-ink">{{ server ? formatDate(server.createdAt) : '—' }}</dd>
            </div>
            <div class="flex items-center justify-between gap-2">
              <dt class="font-mono text-[9px] uppercase tracking-wider text-faint">{{ t('serverSettings.lastStarted') }}</dt>
              <dd class="font-mono text-[10px] text-ink">{{ formatRelative(server?.lastStartedAt) }}</dd>
            </div>
          </dl>
        </Panel>

        <!-- Danger zone -->
        <Panel :title="t('serverSettings.dangerZone')" :eyebrow="t('serverSettings.dangerEyebrow')" :icon="AlertTriangle" class="!border-red/25">
          <div class="space-y-3">
            <p class="text-[11px] leading-relaxed text-muted">
              {{ t('serverSettings.dangerDescription') }}
            </p>
            <div
              v-if="serverRunning"
              class="rounded border border-amber/20 bg-amber/[0.05] px-3 py-2 font-mono text-[9px] uppercase tracking-wider text-amber"
            >
              {{ t('serverSettings.stopBeforeDelete') }}
            </div>
            <Tooltip v-if="serverRunning" :content="t('serverSettings.deleteTooltip')" side="top">
              <span>
                <Button variant="danger-outline" size="sm" disabled>
                  <template #icon><Trash2 :size="12" /></template>
                  {{ t('serverSettings.deleteServer') }}
                </Button>
              </span>
            </Tooltip>
            <Button v-else variant="danger-outline" size="sm" :loading="deleting" @click="deleteServer">
              <template #icon><Trash2 :size="12" /></template>
              {{ t('serverSettings.deleteServer') }}
            </Button>
            <p class="font-mono text-[8px] uppercase tracking-wider text-faint">
              {{ t('serverSettings.requiresTypingName') }}
            </p>
          </div>
        </Panel>
      </div>
    </div>

    <!-- Sticky save bar -->
    <Transition
      enter-active-class="transition duration-150 ease-out"
      enter-from-class="translate-y-2 opacity-0"
      leave-active-class="transition duration-100 ease-in"
      leave-to-class="translate-y-2 opacity-0"
    >
      <div v-if="dirty" class="fixed inset-x-3 bottom-3 z-40 lg:left-[248px] lg:right-6">
        <div class="mx-auto flex max-w-[1392px] flex-wrap items-center gap-2 rounded-lg border border-orange/30 bg-[#121a16]/95 p-2.5 shadow-lift backdrop-blur">
          <span class="ml-1 flex h-5 w-5 items-center justify-center rounded-full bg-orange/15">
            <span class="h-1.5 w-1.5 animate-pulse rounded-full bg-orange" />
          </span>
          <div class="min-w-0 flex-1">
            <p class="text-[11.5px] font-medium text-ink">{{ t('serverSettings.unsavedTitle') }}</p>
            <p class="mt-0.5 font-mono text-[9px] uppercase tracking-wider" :class="restartNeeded ? 'text-amber' : 'text-faint'">
              {{ restartNeeded ? t('serverSettings.dirtyRestartNeeded') : t('serverSettings.dirtySaveImmediate') }}
            </p>
          </div>
          <div class="flex flex-wrap items-center gap-2">
            <Button variant="ghost" size="sm" :disabled="savingMode !== null" @click="discardChanges">{{ t('serverSettings.discard') }}</Button>
            <Button variant="secondary" size="sm" :loading="savingMode === 'save'" :disabled="savingMode !== null" @click="save(false)">
              <template #icon><Save :size="12" /></template>
              {{ t('serverSettings.save') }}
            </Button>
            <Button
              variant="primary"
              size="sm"
              :loading="savingMode === 'restart'"
              :disabled="savingMode !== null || !serverRunning"
              :title="!serverRunning ? t('serverSettings.startForSaveRestart') : undefined"
              @click="save(true)"
            >
              <template #icon><RotateCw :size="12" /></template>
              {{ t('serverSettings.saveAndRestart') }}
            </Button>
          </div>
        </div>
      </div>
    </Transition>
  </div>
</template>