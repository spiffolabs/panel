<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue';
import { onBeforeRouteLeave, useRoute, useRouter } from 'vue-router';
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
  if (form.name.trim().length < 3) next.name = 'Server name must be at least 3 characters.';
  if (!form.publicName.trim()) next.publicName = 'Give the public server browser a name.';
  if (!form.image.trim()) next.image = 'Container image is required.';
  if (!Number.isFinite(form.cpuCores) || form.cpuCores < 1 || form.cpuCores > 64) {
    next.cpuCores = 'Between 1 and 64 cores.';
  }
  if (!Number.isFinite(form.memoryMb) || form.memoryMb < 512 || form.memoryMb > 131072) {
    next.memoryMb = 'Between 512 and 131072 MB.';
  }
  if (!Number.isFinite(form.diskGb) || form.diskGb < 5 || form.diskGb > 10000) {
    next.diskGb = 'Between 5 and 10000 GB.';
  }
  if (form.autoBackupInterval < 1 || form.autoBackupInterval > 168) {
    next.autoBackupInterval = 'Between 1 and 168 hours.';
  }
  if (form.autoBackupRetention < 1 || form.autoBackupRetention > 365) {
    next.autoBackupRetention = 'Between 1 and 365 days.';
  }
  if (form.autoBackupMaxCount < 1 || form.autoBackupMaxCount > 200) {
    next.autoBackupMaxCount = 'Between 1 and 200 archives.';
  }
  if (!/^([01]\d|2[0-3]):[0-5]\d$/.test(form.autoRestartAt)) {
    next.autoRestartAt = 'Use a 24-hour time, e.g. 04:30.';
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
    ui.warning('Server must be running', 'Start the server before using save & restart.');
    return;
  }
  if (restart) {
    const confirmed = await ui.confirm({
      title: `Save and restart ${server.value?.name ?? 'server'}?`,
      consequence:
        'Server metadata and container limits are written, then the world is saved and the server restarts. Everyone online is briefly disconnected.',
      confirmLabel: 'Save & restart',
      tone: 'warning',
    });
    if (!confirmed) return;
  }
  savingMode.value = restart ? 'restart' : 'save';
  try {
    const updated = await servers.update(serverId.value, buildPayload());
    resetForm(updated);
    ui.success(restart ? 'Saved · restart requested' : 'Server settings saved', restart ? 'The container is restarting with the new limits.' : 'Changes are applied to the panel record.');
    if (restart) {
      try {
        const response = await servers.act('restart');
        ui.success('Restart requested', response.message);
      } catch (err) {
        ui.error('Saved, but restart failed', humanizeError(err));
      }
    }
  } catch (err) {
    ui.error('Could not save server settings', humanizeError(err));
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
    rconError.value = 'RCON secret could not be read from the server config.';
    rconSecret.value = null;
  } finally {
    rconLoading.value = false;
  }
}

async function act(action: ServerAction) {
  if (actionBusy.value) return;
  if (action === 'stop' || action === 'restart') {
    const confirmed = await ui.confirm({
      title: `${action === 'stop' ? 'Stop' : 'Restart'} ${server.value?.name}?`,
      consequence:
        action === 'stop'
          ? 'The world is saved, then the container stops. Everyone online is disconnected.'
          : 'The world is saved, then the server restarts. RCON reconnects automatically.',
      confirmLabel: action === 'stop' ? 'Stop server' : 'Restart server',
      tone: 'warning',
    });
    if (!confirmed) return;
  }
  try {
    const response = await servers.act(action);
    ui.success(`${action === 'save' ? 'World saved' : action === 'start' ? 'Start requested' : action === 'stop' ? 'Stop requested' : 'Restart requested'}`, response.message);
    if (server.value && !dirty.value) resetForm(server.value);
  } catch (err) {
    ui.error(`Could not ${action} the server`, humanizeError(err));
  }
}

async function deleteServer() {
  if (!server.value || serverRunning.value) return;
  const confirmed = await ui.confirm({
    title: `Delete “${server.value.name}”?`,
    consequence:
      'The server record, container and panel-side configuration are removed. Backups and world volumes are not automatically kept. This cannot be undone.',
    confirmLabel: 'Delete server',
    tone: 'danger',
    requireText: server.value.name,
    requireLabel: `Type “${server.value.name}” to confirm`,
  });
  if (!confirmed) return;
  deleting.value = true;
  try {
    const name = server.value.name;
    allowLeave = true;
    await servers.remove(serverId.value);
    ui.success('Server deleted', `${name} is gone.`);
    const remaining = servers.currentId;
    if (remaining) await router.replace(`/servers/${remaining}/dashboard`);
    else await router.replace('/welcome');
  } catch (err) {
    ui.error('Could not delete server', humanizeError(err));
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
    title: 'Leave server settings?',
    consequence: 'Identity, limits and schedule edits are not saved. Leaving now discards them.',
    confirmLabel: 'Discard & leave',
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
      eyebrow="Server control"
      title="Server settings"
      :description="`Identity, container limits and schedules for ${server?.name ?? 'this server'}. Network ports are fixed at provisioning.`"
    >
      <template #actions>
        <Button variant="ghost" size="sm" :loading="refreshing" @click="refresh">
          <template #icon><RefreshCw :size="13" /></template>
          Refresh
        </Button>
        <Button variant="secondary" size="sm" @click="router.push(`/servers/${serverId}/config`)">
          <template #icon><Settings2 :size="13" /></template>
          Game config
        </Button>
        <Button variant="secondary" size="sm" @click="router.push(`/servers/${serverId}/console`)">
          <template #icon><Terminal :size="13" /></template>
          Console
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
          uptime {{ servers.stats ? formatUptime(servers.stats.uptimeSec) : '—' }}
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
          Start
        </Button>
        <Button
          variant="danger-outline"
          size="sm"
          :disabled="actionBusy || !serverRunning"
          :loading="servers.actionLoading === 'stop'"
          @click="act('stop')"
        >
          <template #icon><Square :size="11" /></template>
          Stop
        </Button>
        <Button
          variant="secondary"
          size="sm"
          :disabled="actionBusy || !serverRunning"
          :loading="servers.actionLoading === 'restart'"
          @click="act('restart')"
        >
          <template #icon><RotateCw :size="12" /></template>
          Restart
        </Button>
        <Button
          variant="ghost"
          size="sm"
          :disabled="actionBusy || !serverRunning"
          :loading="servers.actionLoading === 'save'"
          @click="act('save')"
        >
          <template #icon><Save :size="12" /></template>
          Save world
        </Button>
      </div>
    </div>

    <div class="grid gap-4 lg:grid-cols-[minmax(0,1.6fr)_minmax(0,1fr)]">
      <div class="min-w-0 space-y-4">
        <!-- Identity -->
        <Panel title="Identity" eyebrow="Public-facing metadata" :icon="ServerCog">
          <div class="space-y-4">
            <div class="grid gap-3 sm:grid-cols-2">
              <Input v-model="form.name" label="Panel server name" required :error="errors.name" />
              <Input
                v-model="form.publicName"
                label="Public server name"
                hint="Shown in the PZ server browser."
                required
                :error="errors.publicName"
              />
            </div>
            <Textarea
              v-model="form.description"
              label="Description"
              :rows="3"
              hint="Internal notes for your panel. Not shown to players."
            />
            <div>
              <Input
                v-model="form.image"
                label="Container image"
                mono
                :error="errors.image"
                hint="Changing the image pulls the new tag on the next restart."
              />
              <p v-if="form.image !== server?.image" class="mt-1.5 flex items-center gap-1.5 font-mono text-[9px] uppercase tracking-wider text-amber">
                <RotateCw :size="10" />
                image change requires a restart
              </p>
            </div>
          </div>
        </Panel>

        <!-- Resources -->
        <Panel title="Resource limits" eyebrow="Container envelope" :icon="Cpu">
          <div class="space-y-4">
            <div class="grid gap-3 sm:grid-cols-3">
              <div>
                <Input
                  v-model="form.cpuCores"
                  label="CPU cores"
                  type="number"
                  :min="1"
                  :max="64"
                  suffix="cores"
                  mono
                  :error="errors.cpuCores"
                />
                <div class="mt-1.5 flex items-center gap-1 font-mono text-[8px] uppercase tracking-wider text-faint">
                  <Cpu :size="9" />
                  hard cgroup limit
                </div>
              </div>
              <div>
                <Input
                  v-model="form.memoryMb"
                  label="Memory"
                  type="number"
                  :min="512"
                  :max="131072"
                  suffix="MB"
                  mono
                  :error="errors.memoryMb"
                />
                <div class="mt-1.5 flex items-center gap-1 font-mono text-[8px] uppercase tracking-wider text-faint">
                  <MemoryStick :size="9" />
                  {{ (form.memoryMb / 1024).toFixed(0) }} GB
                </div>
              </div>
              <div>
                <Input
                  v-model="form.diskGb"
                  label="World disk"
                  type="number"
                  :min="5"
                  :max="10000"
                  suffix="GB"
                  mono
                  :error="errors.diskGb"
                />
                <div class="mt-1.5 flex items-center gap-1 font-mono text-[8px] uppercase tracking-wider text-faint">
                  <HardDrive :size="9" />
                  volume quota
                </div>
              </div>
            </div>
            <div class="flex items-start gap-2 rounded border border-amber/15 bg-amber/[0.035] px-3 py-2.5">
              <AlertTriangle :size="12" class="mt-0.5 shrink-0 text-amber/70" />
              <p class="text-[10.5px] leading-relaxed text-muted">
                CPU, memory and disk limits apply when the container is recreated on the next
                restart. Save & restart to apply them immediately.
              </p>
            </div>
          </div>
        </Panel>

        <!-- Automation -->
        <Panel title="Automation" eyebrow="Backups & restarts" :icon="Archive">
          <div class="space-y-5">
            <div class="rounded border border-line bg-elev/60 p-3">
              <Toggle
                v-model="form.autoBackupEnabled"
                label="Automatic backups"
                description="Scheduled archives run through the panel scheduler and always save first."
              />
              <div class="mt-3 grid grid-cols-2 gap-2.5 border-t border-line/60 pt-3 sm:grid-cols-4">
                <Input
                  v-model="form.autoBackupInterval"
                  label="Every"
                  type="number"
                  :min="1"
                  :max="168"
                  suffix="h"
                  :disabled="!form.autoBackupEnabled"
                  :error="errors.autoBackupInterval"
                />
                <Input
                  v-model="form.autoBackupRetention"
                  label="Keep"
                  type="number"
                  :min="1"
                  :max="365"
                  suffix="d"
                  :disabled="!form.autoBackupEnabled"
                  :error="errors.autoBackupRetention"
                />
                <Input
                  v-model="form.autoBackupMaxCount"
                  label="Max count"
                  type="number"
                  :min="1"
                  :max="200"
                  suffix="arch"
                  :disabled="!form.autoBackupEnabled"
                  :error="errors.autoBackupMaxCount"
                />
                <Select
                  v-model="form.autoBackupCompression"
                  label="Compression"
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
                label="Daily restart"
                description="One scheduled restart per day. The scheduler saves the world first."
              />
              <div class="mt-3 grid gap-2.5 border-t border-line/60 pt-3 sm:grid-cols-2">
                <Input
                  v-model="form.autoRestartAt"
                  label="Restart at (UTC)"
                  type="time"
                  :disabled="!form.autoRestartEnabled"
                  :error="errors.autoRestartAt"
                />
                <div class="flex items-end pb-1">
                  <Toggle
                    v-model="form.autoRestartSaveFirst"
                    label="Save before restart"
                    description="Additional save even if the world was just flushed."
                    :disabled="!form.autoRestartEnabled"
                  />
                </div>
              </div>
            </div>

            <p class="flex items-center gap-1.5 font-mono text-[9px] uppercase tracking-wider text-faint">
              <Archive :size="10" />
              schedule changes apply immediately · no restart required
            </p>
          </div>
        </Panel>
      </div>

      <div class="min-w-0 space-y-4">
        <!-- Network & RCON -->
        <Panel title="Network & RCON" eyebrow="Allocated at provisioning" :icon="Wifi">
          <div class="space-y-3">
            <div class="grid grid-cols-2 gap-2">
              <div class="rounded border border-line bg-elev px-2.5 py-2">
                <p class="font-mono text-[8px] uppercase tracking-wider text-faint">Game port</p>
                <p class="mt-1 flex items-center gap-1 font-mono text-[11px] text-ink">
                  {{ server?.game.port ?? '—' }}
                  <CopyButton v-if="server" :value="String(server.game.port)" label="game port" />
                </p>
              </div>
              <div class="rounded border border-line bg-elev px-2.5 py-2">
                <p class="font-mono text-[8px] uppercase tracking-wider text-faint">UDP query</p>
                <p class="mt-1 flex items-center gap-1 font-mono text-[11px] text-ink">
                  {{ server?.game.udpPort ?? '—' }}
                  <CopyButton v-if="server" :value="String(server.game.udpPort)" label="UDP port" />
                </p>
              </div>
              <div class="rounded border border-line bg-elev px-2.5 py-2">
                <p class="font-mono text-[8px] uppercase tracking-wider text-faint">RCON port</p>
                <p class="mt-1 flex items-center gap-1 font-mono text-[11px] text-ink">
                  {{ server?.game.rconPort ?? '—' }}
                  <CopyButton v-if="server" :value="String(server.game.rconPort)" label="RCON port" />
                </p>
              </div>
              <div class="rounded border border-line bg-elev px-2.5 py-2">
                <p class="font-mono text-[8px] uppercase tracking-wider text-faint">Access</p>
                <p class="mt-1 font-mono text-[10px] uppercase" :class="server?.game.passwordProtected ? 'text-amber' : 'text-lime'">
                  {{ server?.game.passwordProtected ? 'password' : 'open' }}
                </p>
              </div>
            </div>

            <div class="rounded border border-line bg-elev p-2.5">
              <div class="flex items-center justify-between gap-2">
                <p class="flex items-center gap-1.5 font-mono text-[8px] uppercase tracking-wider text-faint">
                  <KeyRound :size="10" />
                  RCON secret
                </p>
                <div class="flex items-center gap-1">
                  <button
                    type="button"
                    class="flex h-5 w-5 items-center justify-center rounded text-faint transition-colors hover:text-ink"
                    :aria-label="rconRevealed ? 'Hide RCON secret' : 'Reveal RCON secret'"
                    @click="rconRevealed = !rconRevealed"
                  >
                    <EyeOff v-if="rconRevealed" :size="12" />
                    <Eye v-else :size="12" />
                  </button>
                  <CopyButton v-if="rconSecret" :value="rconSecret" label="RCON secret" />
                </div>
              </div>
              <p v-if="rconLoading" class="mt-1.5 font-mono text-[11px] text-faint">reading config…</p>
              <p v-else-if="rconSecret" class="mt-1.5 break-all font-mono text-[11px] text-ink">
                {{ rconRevealed ? rconSecret : '••••••••••••••••' }}
              </p>
              <p v-else class="mt-1.5 text-[10.5px] leading-relaxed text-faint">
                {{ rconError || 'No RCONPassword field found. Set one in the raw INI editor.' }}
              </p>
            </div>

            <p class="text-[10px] leading-relaxed text-faint">
              Ports are allocated when the server is provisioned. Changing mappings requires
              recreating the container from deployment, not a PATCH.
            </p>
            <div class="flex items-center gap-1.5">
              <Badge tone="muted">read-only</Badge>
              <Button variant="ghost" size="sm" @click="router.push(`/servers/${serverId}/config`)">
                Edit INI
              </Button>
            </div>
          </div>
        </Panel>

        <!-- Server record -->
        <Panel title="Server record" eyebrow="Panel bookkeeping" :icon="Database">
          <dl class="space-y-2.5">
            <div class="flex items-center justify-between gap-2">
              <dt class="font-mono text-[9px] uppercase tracking-wider text-faint">Slug</dt>
              <dd class="flex items-center gap-1 font-mono text-[10px] text-ink">
                {{ server?.slug ?? '—' }}
                <CopyButton v-if="server" :value="server.slug" label="slug" />
              </dd>
            </div>
            <div class="flex items-center justify-between gap-2">
              <dt class="font-mono text-[9px] uppercase tracking-wider text-faint">Runtime</dt>
              <dd class="font-mono text-[10px] uppercase text-ink">{{ server?.runtime ?? '—' }}</dd>
            </div>
            <div class="flex items-center justify-between gap-2">
              <dt class="font-mono text-[9px] uppercase tracking-wider text-faint">Build</dt>
              <dd class="font-mono text-[10px] text-ink">{{ server?.game.version ?? '—' }}</dd>
            </div>
            <div class="flex items-center justify-between gap-2">
              <dt class="font-mono text-[9px] uppercase tracking-wider text-faint">Created</dt>
              <dd class="font-mono text-[10px] text-ink">{{ server ? formatDate(server.createdAt) : '—' }}</dd>
            </div>
            <div class="flex items-center justify-between gap-2">
              <dt class="font-mono text-[9px] uppercase tracking-wider text-faint">Last started</dt>
              <dd class="font-mono text-[10px] text-ink">{{ formatRelative(server?.lastStartedAt) }}</dd>
            </div>
          </dl>
        </Panel>

        <!-- Danger zone -->
        <Panel title="Danger zone" eyebrow="Irreversible" :icon="AlertTriangle" class="!border-red/25">
          <div class="space-y-3">
            <p class="text-[11px] leading-relaxed text-muted">
              Deleting removes the server record and container. Stop the server first; the panel
              refuses to delete a running container without force.
            </p>
            <div
              v-if="serverRunning"
              class="rounded border border-amber/20 bg-amber/[0.05] px-3 py-2 font-mono text-[9px] uppercase tracking-wider text-amber"
            >
              Stop the server before deleting
            </div>
            <Tooltip v-if="serverRunning" content="Stop the server from the runtime strip above." side="top">
              <span>
                <Button variant="danger-outline" size="sm" disabled>
                  <template #icon><Trash2 :size="12" /></template>
                  Delete server
                </Button>
              </span>
            </Tooltip>
            <Button v-else variant="danger-outline" size="sm" :loading="deleting" @click="deleteServer">
              <template #icon><Trash2 :size="12" /></template>
              Delete server
            </Button>
            <p class="font-mono text-[8px] uppercase tracking-wider text-faint">
              Requires typing the server name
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
            <p class="text-[11.5px] font-medium text-ink">Unsaved server changes</p>
            <p class="mt-0.5 font-mono text-[9px] uppercase tracking-wider" :class="restartNeeded ? 'text-amber' : 'text-faint'">
              {{ restartNeeded ? 'resource or image changes require a restart' : 'metadata and schedules save immediately' }}
            </p>
          </div>
          <div class="flex flex-wrap items-center gap-2">
            <Button variant="ghost" size="sm" :disabled="savingMode !== null" @click="discardChanges">Discard</Button>
            <Button variant="secondary" size="sm" :loading="savingMode === 'save'" :disabled="savingMode !== null" @click="save(false)">
              <template #icon><Save :size="12" /></template>
              Save
            </Button>
            <Button
              variant="primary"
              size="sm"
              :loading="savingMode === 'restart'"
              :disabled="savingMode !== null || !serverRunning"
              :title="!serverRunning ? 'Start the server to use save & restart' : undefined"
              @click="save(true)"
            >
              <template #icon><RotateCw :size="12" /></template>
              Save & restart
            </Button>
          </div>
        </div>
      </div>
    </Transition>
  </div>
</template>