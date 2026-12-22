<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, watch } from 'vue';
import { RouterLink, useRoute, useRouter } from 'vue-router';
import { useI18n } from 'vue-i18n';
import {
  Activity,
  AlertTriangle,
  Archive,
  ArrowRight,
  Check,
  CheckCircle2,
  Clock,
  Cpu,
  Database,
  HardDrive,
  Info,
  MemoryStick,
  Play,
  Radio,
  RefreshCw,
  RotateCw,
  Save,
  ServerCog,
  ShieldCheck,
  Square,
  Terminal,
  Users,
  XCircle,
  Zap,
} from 'lucide-vue-next';
import PageHeader from '@/components/ui/PageHeader.vue';
import Panel from '@/components/ui/Panel.vue';
import Button from '@/components/ui/Button.vue';
import IconButton from '@/components/ui/IconButton.vue';
import StatCard from '@/components/ui/StatCard.vue';
import StatusPill from '@/components/ui/StatusPill.vue';
import Badge from '@/components/ui/Badge.vue';
import Sparkline from '@/components/ui/Sparkline.vue';
import Skeleton from '@/components/ui/Skeleton.vue';
import EmptyState from '@/components/ui/EmptyState.vue';
import SpiffoMark from '@/components/brand/SpiffoMark.vue';
import Tooltip from '@/components/ui/Tooltip.vue';
import { useServersStore } from '@/stores/servers';
import { useDashboardStore } from '@/stores/dashboard';
import { useEventsStore, type ActivityEntry } from '@/stores/events';
import { useUiStore } from '@/stores/ui';
import { humanizeError } from '@/lib/api';
import { healthCheckLabel, healthCheckMessage } from '@/lib/health';
import {
  formatBytes,
  formatDuration,
  formatPercent,
  formatRelative,
  formatUptime,
  pct,
} from '@/lib/format';
import type { DashboardServer, ServerAction } from '@/types/api';

const route = useRoute();
const router = useRouter();
const servers = useServersStore();
const dashboard = useDashboardStore();
const events = useEventsStore();
const ui = useUiStore();
const { t } = useI18n();

const serverId = computed(() => String(route.params.id ?? ''));
const server = computed(() => servers.current);
const detail = computed(() => dashboard.selectedServer);
const stats = computed(() => servers.stats ?? detail.value?.stats ?? null);
const healthChecks = computed(() => servers.health);
const busy = computed(() => servers.actionLoading !== null);
const transitioning = computed(() =>
  ['starting', 'stopping', 'restarting'].includes(server.value?.status ?? ''),
);

const hero = computed(() => {
  const status = server.value?.status ?? 'unknown';
  const health = server.value?.health ?? 'unknown';
  if (status === 'running' && health === 'healthy') {
    return {
      title: t('dashboard.hero.operationalTitle'),
      sub: t('dashboard.hero.operationalSub'),
      tone: 'lime',
      text: 'text-lime',
      glow: 'bg-lime/10',
      bar: 'from-lime/70',
    };
  }
  if (status === 'running') {
    return {
      title: t('dashboard.hero.warningsTitle'),
      sub: t('dashboard.hero.warningsSub'),
      tone: 'amber',
      text: 'text-amber',
      glow: 'bg-amber/10',
      bar: 'from-amber/70',
    };
  }
  if (status === 'starting' || status === 'restarting') {
    return {
      title: t('dashboard.hero.bringingTitle'),
      sub: t('dashboard.hero.bringingSub'),
      tone: 'cyan',
      text: 'text-cyan',
      glow: 'bg-cyan/10',
      bar: 'from-cyan/70',
    };
  }
  if (status === 'stopping') {
    return {
      title: t('dashboard.hero.shuttingTitle'),
      sub: t('dashboard.hero.shuttingSub'),
      tone: 'amber',
      text: 'text-amber',
      glow: 'bg-amber/10',
      bar: 'from-amber/70',
    };
  }
  if (status === 'error') {
    return {
      title: t('dashboard.hero.errorTitle'),
      sub: t('dashboard.hero.errorSub'),
      tone: 'red',
      text: 'text-red',
      glow: 'bg-red/10',
      bar: 'from-red/70',
    };
  }
  return {
    title: t('dashboard.hero.standbyTitle'),
    sub: t('dashboard.hero.standbySub'),
    tone: 'muted',
    text: 'text-muted',
    glow: 'bg-white/[0.02]',
    bar: 'from-faint/60',
  };
});

const rconCheck = computed(() => healthChecks.value.find((check) => check.key === 'rcon'));
const saveCheck = computed(() => healthChecks.value.find((check) => check.key === 'save'));

const playerSeries = computed(() => dashboard.playerSeries);
const cpuSeries = computed(() => dashboard.cpuSeries);
const memorySeries = computed(() => dashboard.memorySeries);
const backupSeries = computed(() => dashboard.backupSeries);
const completedBackups = computed(() =>
  dashboard.backups.filter((backup) => backup.status === 'completed'),
);

const memoryGb = computed(() => (stats.value ? stats.value.memoryUsedMb / 1024 : 0));
const memoryLimitGb = computed(() => (stats.value ? stats.value.memoryLimitMb / 1024 : 8));
const diskPercent = computed(() =>
  stats.value ? pct(stats.value.diskUsedGb, stats.value.diskLimitGb) : 0,
);
const backupDiskGb = computed(() => dashboard.backupsTotalSize / 1024 ** 3);

const feed = computed(() => events.activity.slice(0, 8));
const recentBackups = computed(() => dashboard.recentBackups.slice(0, 4));
const alerts = computed(() => dashboard.data?.alerts ?? []);
const serverCards = computed(() => dashboard.data?.servers ?? []);

const activityIcon: Record<ActivityEntry['kind'], unknown> = {
  server: ServerCog,
  backup: Archive,
  alert: AlertTriangle,
  audit: Activity,
  info: Radio,
};

function statusText(status: string): string {
  const known = ['running', 'starting', 'stopping', 'restarting', 'error', 'stopped', 'unknown'];
  return known.includes(status) ? t(`status.${status}` as never) : status;
}

function lastUpdated(): string {
  return dashboard.lastLoadedAt ? formatRelative(new Date(dashboard.lastLoadedAt)) : t('dashboard.notYet');
}

async function act(action: ServerAction) {
  if (busy.value) return;
  if (action === 'stop' || action === 'restart') {
    const name = server.value?.name ?? '';
    const confirmed = await ui.confirm({
      title: action === 'stop'
        ? t('dashboard.confirmStopTitle', { name })
        : t('dashboard.confirmRestartTitle', { name }),
      consequence:
        action === 'stop'
          ? t('dashboard.confirmStopConsequence')
          : t('dashboard.confirmRestartConsequence'),
      confirmLabel: action === 'stop' ? t('dashboard.confirmStopLabel') : t('dashboard.confirmRestartLabel'),
      tone: 'warning',
    });
    if (!confirmed) return;
  }
  try {
    const response = await servers.act(action);
    ui.success(t(`dashboard.actionRequested.${action}` as never), response.message);
    await dashboard.load(serverId.value, true);
  } catch (error) {
    ui.error(t('dashboard.couldNotAct', { action: t(`stores.servers.actionNames.${action}` as never) }), humanizeError(error));
  }
}

async function refresh() {
  await dashboard.load(serverId.value, true);
  await servers.loadDetail(serverId.value, true);
}

async function openServer(target: DashboardServer) {
  if (target.id === serverId.value) return;
  try {
    await servers.selectServer(target.id);
    await router.push(`/servers/${target.id}/dashboard`);
  } catch (error) {
    ui.error(t('dashboard.couldNotSwitch'), humanizeError(error));
  }
}

function goNewBackup() {
  void router.push(`/servers/${serverId.value}/backups?create=1`);
}

let refreshTimer: number | undefined;
watch(
  () => [events.serverRevision, events.backupRevision],
  () => {
    window.clearTimeout(refreshTimer);
    refreshTimer = window.setTimeout(() => {
      if (serverId.value) void dashboard.load(serverId.value, true);
    }, 350);
  },
);

onMounted(async () => {
  if (!serverId.value) return;
  try {
    await dashboard.load(serverId.value);
  } catch {
    /* banner renders */
  }
});

onBeforeUnmount(() => window.clearTimeout(refreshTimer));
</script>

<template>
  <div>
    <PageHeader
      :eyebrow="t('dashboard.eyebrow')"
      :title="server?.name ?? t('common.server')"
      :description="
        server
          ? `${server.game.publicName} · ${server.game.mapName} · ${server.game.version}`
          : t('dashboard.loadingContext')
      "
    >
      <template #actions>
        <span class="mr-1 hidden font-mono text-[9px] uppercase tracking-wider text-faint sm:inline">
          {{ t('dashboard.synced', { time: lastUpdated() }) }}
        </span>
        <Button variant="ghost" size="sm" :loading="dashboard.refreshing" @click="refresh">
          <template #icon><RefreshCw :size="13" /></template>
          {{ t('dashboard.refresh') }}
        </Button>
        <Button variant="secondary" size="sm" @click="router.push(`/servers/${serverId}/console`)">
          <template #icon><Terminal :size="13" /></template>
          {{ t('dashboard.console') }}
        </Button>
        <Button variant="primary" size="sm" @click="goNewBackup">
          <template #icon><Archive :size="13" /></template>
          {{ t('dashboard.newBackup') }}
        </Button>
      </template>
    </PageHeader>

    <div
      v-if="dashboard.error"
      class="mb-5 flex flex-wrap items-start justify-between gap-3 rounded-md border border-red/30 bg-red/[0.06] px-4 py-3"
      role="alert"
    >
      <div class="flex items-start gap-2.5">
        <AlertTriangle :size="15" class="mt-0.5 shrink-0 text-red" />
        <div>
          <p class="text-[12px] font-medium text-ink">{{ t('dashboard.refreshFailedTitle') }}</p>
          <p class="mt-0.5 text-[11px] text-muted">{{ dashboard.error }}</p>
        </div>
      </div>
      <Button variant="ghost" size="sm" @click="refresh">{{ t('common.tryAgain') }}</Button>
    </div>

    <!-- Hero -->
    <section class="relative mb-5 overflow-hidden rounded-lg border border-line bg-panel shadow-card">
      <div class="h-px bg-gradient-to-r from-transparent via-orange/50 to-transparent" />
      <div
        class="pointer-events-none absolute inset-0 opacity-70"
        style="background-image: radial-gradient(ellipse 80% 120% at 90% -10%, rgba(255,107,44,0.07), transparent 60%)"
        aria-hidden="true"
      />
      <div class="pointer-events-none absolute inset-0 halftone opacity-[0.11]" aria-hidden="true" />
      <SpiffoMark
        :size="260"
        class="pointer-events-none absolute -bottom-20 -right-10 opacity-[0.035]"
        aria-hidden="true"
      />

      <div class="relative grid gap-6 p-5 sm:p-6 lg:grid-cols-[1.4fr_1fr] lg:items-center">
        <div class="min-w-0">
          <div class="flex flex-wrap items-center gap-2">
            <span class="eyebrow flex items-center gap-1.5 text-faint">
              <Radio :size="10" class="text-cyan" />
              {{ t('dashboard.allSystems') }}
            </span>
            <StatusPill v-if="server" :status="server.status" :pulse="server.status === 'running'" />
            <StatusPill v-if="server" :status="server.health" />
            <Badge v-if="server?.runtime === 'mock'" tone="cyan">{{ t('dashboard.mockRuntime') }}</Badge>
          </div>

          <h2
            v-if="!server"
            class="mt-3 text-[32px] font-semibold tracking-[-0.035em] text-ink"
          >
            {{ t('dashboard.findingServer') }}
          </h2>
          <h2
            v-else
            class="mt-2.5 text-[34px] font-semibold leading-none tracking-[-0.04em] sm:text-[42px]"
            :class="hero.text"
          >
            {{ hero.title }}
          </h2>
          <p class="mt-2 max-w-xl text-[12px] leading-relaxed text-muted">{{ hero.sub }}</p>

          <div class="mt-5 grid max-w-2xl grid-cols-2 gap-x-5 gap-y-3 border-t border-line/70 pt-4 sm:grid-cols-4">
            <div>
              <p class="font-mono text-[8px] uppercase tracking-[0.16em] text-faint">{{ t('dashboard.uptime') }}</p>
              <p class="mt-1 flex items-center gap-1.5 font-mono text-[12px] text-ink">
                <Clock :size="10" class="text-faint" />
                {{ stats ? formatUptime(stats.uptimeSec) : '—' }}
              </p>
            </div>
            <div>
              <p class="font-mono text-[8px] uppercase tracking-[0.16em] text-faint">{{ t('dashboard.survivors') }}</p>
              <p class="mt-1 flex items-center gap-1.5 font-mono text-[12px] text-ink">
                <Users :size="10" class="text-cyan" />
                {{ server?.game.playersOnline ?? 0 }}
                <span class="text-faint">/ {{ server?.game.maxPlayers ?? 0 }}</span>
              </p>
            </div>
            <div>
              <p class="font-mono text-[8px] uppercase tracking-[0.16em] text-faint">{{ t('dashboard.rcon') }}</p>
              <p class="mt-1 flex items-center gap-1.5 font-mono text-[12px]" :class="rconCheck?.status === 'pass' ? 'text-lime' : 'text-muted'">
                <Zap :size="10" />
                {{ rconCheck?.latencyMs ? `${rconCheck.latencyMs} ms` : rconCheck?.status === 'pass' ? t('dashboard.rconReady') : t('dashboard.rconOffline') }}
              </p>
            </div>
            <div>
              <p class="font-mono text-[8px] uppercase tracking-[0.16em] text-faint">{{ t('dashboard.worldSave') }}</p>
              <p class="mt-1 flex items-center gap-1.5 font-mono text-[12px] text-ink">
                <Save :size="10" class="text-faint" />
                {{ saveCheck?.status === 'pass' ? t('dashboard.saveHealthy') : t('dashboard.saveUnknown') }}
              </p>
            </div>
          </div>
        </div>

        <div class="lg:pl-6">
          <div class="rounded-md border border-line bg-elev/80 p-3">
            <div class="mb-2.5 flex items-center justify-between">
              <p class="font-mono text-[9px] uppercase tracking-[0.15em] text-faint">{{ t('dashboard.quickControls') }}</p>
              <span class="flex items-center gap-1 font-mono text-[8px] uppercase tracking-widest" :class="server?.status === 'running' ? 'text-lime' : 'text-faint'">
                <span class="h-1 w-1 rounded-full" :class="server?.status === 'running' ? 'animate-pulse bg-lime' : 'bg-faint'" />
                {{ server ? statusText(server.status) : t('dashboard.saveUnknown') }}
              </span>
            </div>
            <div class="grid grid-cols-2 gap-2">
              <Button
                :variant="server?.status === 'stopped' || server?.status === 'error' ? 'primary' : 'secondary'"
                size="sm"
                :disabled="busy || server?.status !== 'stopped' && server?.status !== 'error'"
                :loading="servers.actionLoading === 'start'"
                @click="act('start')"
              >
                <template #icon><Play :size="12" /></template>
                {{ t('dashboard.start') }}
              </Button>
              <Button
                variant="danger-outline"
                size="sm"
                :disabled="busy || server?.status !== 'running'"
                :loading="servers.actionLoading === 'stop'"
                @click="act('stop')"
              >
                <template #icon><Square :size="11" /></template>
                {{ t('dashboard.stop') }}
              </Button>
              <Button
                variant="secondary"
                size="sm"
                :disabled="busy || server?.status !== 'running'"
                :loading="servers.actionLoading === 'restart'"
                @click="act('restart')"
              >
                <template #icon><RotateCw :size="12" /></template>
                {{ t('dashboard.restart') }}
              </Button>
              <Button
                variant="secondary"
                size="sm"
                :disabled="busy || server?.status !== 'running'"
                :loading="servers.actionLoading === 'save'"
                @click="act('save')"
              >
                <template #icon><Save :size="12" /></template>
                {{ t('dashboard.save') }}
              </Button>
            </div>
            <div class="mt-2.5 flex items-center justify-between border-t border-line/60 pt-2 font-mono text-[8px] uppercase tracking-wider text-faint">
              <span>{{ t('dashboard.destructiveConfirm') }}</span>
              <span v-if="transitioning" class="flex items-center gap-1 text-amber">
                <span class="h-1 w-1 animate-pulse rounded-full bg-amber" />
                {{ t('dashboard.working') }}
              </span>
              <span v-else class="text-lime/70">{{ t('dashboard.ready') }}</span>
            </div>
          </div>
        </div>
      </div>
    </section>

    <!-- Stat row -->
    <div class="mb-5 grid grid-cols-2 gap-3 xl:grid-cols-4">
      <StatCard
        :label="t('dashboard.playersOnline')"
        :value="stats?.playersOnline ?? server?.game.playersOnline ?? 0"
        :unit="t('dashboard.ofMax', { max: server?.game.maxPlayers ?? 0 })"
        :icon="Users"
        tone="cyan"
        :sparkline="playerSeries"
        :footnote="t('dashboard.peak24h', { peak: Math.max(...playerSeries, server?.game.playersOnline ?? 0) })"
        :loading="dashboard.loading && !dashboard.data"
      />
      <StatCard
        :label="t('dashboard.cpuLoad')"
        :value="stats ? stats.cpuPercent.toFixed(0) : '—'"
        unit="%"
        :icon="Cpu"
        tone="orange"
        :sparkline="cpuSeries"
        :footnote="t('dashboard.coresAllocated', { count: server?.resources.cpuCores ?? 0 })"
        :loading="dashboard.loading && !dashboard.data"
      />
      <StatCard
        :label="t('dashboard.memory')"
        :value="memoryGb.toFixed(1)"
        :unit="`/ ${memoryLimitGb.toFixed(0)} ${t('units.gb')}`"
        :icon="MemoryStick"
        tone="violet"
        :sparkline="memorySeries"
        :footnote="t('dashboard.ofLimit', { percent: formatPercent(stats ? pct(stats.memoryUsedMb, stats.memoryLimitMb) : 0) })"
        :loading="dashboard.loading && !dashboard.data"
      />
      <StatCard
        :label="t('dashboard.backups')"
        :value="completedBackups.length"
        :unit="t('dashboard.archivesUnit')"
        :icon="Archive"
        tone="lime"
        :sparkline="backupSeries"
        :footnote="t('dashboard.stored', { size: formatBytes(dashboard.backupsTotalSize) })"
        :loading="dashboard.loading && !dashboard.data"
      />
    </div>

    <div class="grid gap-5 lg:grid-cols-[1.55fr_1fr]">
      <div class="min-w-0 space-y-5">
        <!-- Health -->
        <Panel :title="t('dashboard.healthChecklist')" :eyebrow="t('dashboard.runtimeProbes')" :icon="ShieldCheck">
          <template #actions>
            <span class="font-mono text-[9px] uppercase tracking-wider text-faint">
              {{ t('dashboard.passCount', { passed: healthChecks.filter((check) => check.status === 'pass').length, total: healthChecks.length }) }}
            </span>
          </template>
          <div v-if="servers.detailLoading && !healthChecks.length" class="grid gap-x-6 gap-y-2 sm:grid-cols-2">
            <Skeleton v-for="n in 6" :key="n" class="h-11" />
          </div>
          <div v-else-if="!healthChecks.length" class="py-4 text-center text-[12px] text-faint">
            {{ t('dashboard.healthWarming') }}
          </div>
          <div v-else class="grid gap-x-6 gap-y-1 sm:grid-cols-2">
            <div
              v-for="check in healthChecks"
              :key="check.key"
              class="flex items-start gap-2.5 border-b border-line/40 py-2.5 last:border-0"
            >
              <span
                class="mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded-full border"
                :class="{
                  'border-lime/25 bg-lime/[0.07] text-lime': check.status === 'pass',
                  'border-amber/25 bg-amber/[0.07] text-amber': check.status === 'warn',
                  'border-red/25 bg-red/[0.07] text-red': check.status === 'fail',
                  'border-line bg-elev text-faint': check.status === 'unknown',
                }"
              >
                <Check v-if="check.status === 'pass'" :size="10" :stroke-width="2.5" />
                <AlertTriangle v-else-if="check.status === 'warn'" :size="10" />
                <XCircle v-else-if="check.status === 'fail'" :size="10" />
                <Info v-else :size="10" />
              </span>
              <div class="min-w-0 flex-1">
                <div class="flex items-baseline justify-between gap-2">
                  <p class="text-[11.5px] font-medium text-ink">{{ healthCheckLabel(check) }}</p>
                  <span v-if="check.latencyMs" class="font-mono text-[9px] text-faint">{{ check.latencyMs }} ms</span>
                </div>
                <p class="mt-0.5 text-[10.5px] leading-relaxed text-faint">{{ healthCheckMessage(check) }}</p>
              </div>
            </div>
          </div>
        </Panel>

        <!-- Activity -->
        <Panel :title="t('dashboard.liveActivity')" :eyebrow="t('dashboard.eventStream')" :icon="Activity">
          <template #actions>
            <span
              class="flex items-center gap-1.5 font-mono text-[8px] uppercase tracking-[0.15em]"
              :class="events.status === 'connected' ? 'text-lime' : 'text-amber'"
            >
              <span class="relative flex h-1.5 w-1.5">
                <span
                  v-if="events.status === 'connected'"
                  class="absolute inset-0 animate-pulse-ring rounded-full bg-lime"
                />
                <span
                  class="relative h-1.5 w-1.5 rounded-full"
                  :class="events.status === 'connected' ? 'bg-lime' : 'bg-amber'"
                />
              </span>
              {{ events.status === 'connected' ? t('dashboard.streaming') : t(`status.${events.status}` as never) }}
            </span>
          </template>
          <div v-if="!feed.length" class="py-6">
            <EmptyState
              compact
              :title="t('dashboard.listeningTitle')"
              :description="t('dashboard.listeningDescription')"
              :icon="Radio"
            />
          </div>
          <ol v-else class="relative space-y-0">
            <li
              v-for="(entry, index) in feed"
              :key="entry.id"
              class="relative flex gap-3 pb-3.5 last:pb-0"
            >
              <div class="relative flex w-5 shrink-0 justify-center">
                <span
                  v-if="index < feed.length - 1"
                  class="absolute bottom-[-8px] top-6 w-px bg-line"
                  aria-hidden="true"
                />
                <span
                  class="relative z-[1] mt-0.5 flex h-5 w-5 items-center justify-center rounded-full border bg-panel"
                  :class="{
                    'border-lime/25 text-lime': entry.severity === 'info' && entry.kind === 'backup',
                    'border-cyan/25 text-cyan': entry.severity === 'info' && entry.kind !== 'backup',
                    'border-amber/25 text-amber': entry.severity === 'warning',
                    'border-red/25 text-red': entry.severity === 'critical',
                  }"
                >
                  <component :is="activityIcon[entry.kind]" :size="9" />
                </span>
              </div>
              <div class="min-w-0 flex-1">
                <div class="flex items-baseline justify-between gap-3">
                  <p class="truncate text-[11.5px] font-medium text-ink">{{ entry.title }}</p>
                  <span class="shrink-0 font-mono text-[9px] text-faint">{{ formatRelative(entry.ts) }}</span>
                </div>
                <p class="mt-0.5 truncate text-[10.5px] text-muted">{{ entry.detail }}</p>
              </div>
            </li>
          </ol>
        </Panel>

        <!-- Server cards -->
        <div>
          <div class="mb-2.5 flex items-end justify-between">
            <div>
              <p class="eyebrow">{{ t('dashboard.fleet') }}</p>
              <h2 class="mt-1 text-[14px] font-semibold text-ink">{{ t('dashboard.serversUnderManagement') }}</h2>
            </div>
            <span class="font-mono text-[9px] uppercase tracking-wider text-faint">
              {{ t('dashboard.runningCount', { count: serverCards.filter((item) => item.status === 'running').length }) }}
            </span>
          </div>
          <div v-if="dashboard.loading && !serverCards.length" class="grid gap-3 md:grid-cols-2">
            <Skeleton v-for="n in 2" :key="n" class="h-36" />
          </div>
          <div v-else class="grid gap-3 md:grid-cols-2">
            <button
              v-for="card in serverCards"
              :key="card.id"
              type="button"
              class="group relative overflow-hidden rounded-lg border bg-panel p-4 text-left shadow-card transition-colors hover:border-linehi"
              :class="card.id === serverId ? 'border-orange/30' : 'border-line'"
              @click="openServer(card)"
            >
              <span
                v-if="card.id === serverId"
                class="absolute inset-y-0 left-0 w-[2px] bg-orange"
                aria-hidden="true"
              />
              <div class="flex items-start justify-between gap-3">
                <div class="min-w-0">
                  <div class="flex items-center gap-2">
                    <span
                      class="h-1.5 w-1.5 rounded-full"
                      :class="card.status === 'running' ? 'bg-lime shadow-[0_0_6px_rgba(184,243,74,0.6)]' : card.status === 'error' ? 'bg-red' : 'bg-faint'"
                    />
                    <p class="truncate text-[12.5px] font-medium text-ink">{{ card.name }}</p>
                  </div>
                  <p class="mt-1 truncate font-mono text-[9px] uppercase tracking-wide text-faint">
                    {{ card.game.mapName }} · {{ card.game.playersOnline }}/{{ card.game.maxPlayers }}
                  </p>
                </div>
                <StatusPill :status="card.status" compact />
              </div>
              <div class="mt-4 grid grid-cols-2 gap-3">
                <div>
                  <div class="flex justify-between font-mono text-[8px] uppercase tracking-wider text-faint">
                    <span>{{ t('dashboard.cpu') }}</span><span>{{ formatPercent(card.stats.cpuPercent) }}</span>
                  </div>
                  <div class="mt-1 h-1 rounded-full bg-[#0a100d]">
                    <div class="h-full rounded-full bg-orange" :style="{ width: `${Math.max(2, card.stats.cpuPercent)}%` }" />
                  </div>
                </div>
                <div>
                  <div class="flex justify-between font-mono text-[8px] uppercase tracking-wider text-faint">
                    <span>{{ t('dashboard.ram') }}</span>
                    <span>{{ (card.stats.memoryUsedMb / 1024).toFixed(1) }} GB</span>
                  </div>
                  <div class="mt-1 h-1 rounded-full bg-[#0a100d]">
                    <div class="h-full rounded-full bg-cyan" :style="{ width: `${Math.max(2, pct(card.stats.memoryUsedMb, card.stats.memoryLimitMb))}%` }" />
                  </div>
                </div>
              </div>
              <div class="mt-3 flex items-center justify-between border-t border-line/60 pt-2.5">
                <span class="font-mono text-[9px] uppercase tracking-wider text-faint">
                  {{ card.game.version }} · {{ card.resources.cpuCores }}c / {{ card.resources.memoryMb / 1024 }}GB
                </span>
                <span class="flex items-center gap-1 text-[10px] font-medium text-muted transition-colors group-hover:text-orange">
                  {{ card.id === serverId ? t('dashboard.current') : t('dashboard.open') }}
                  <ArrowRight :size="11" class="transition-transform group-hover:translate-x-0.5" />
                </span>
              </div>
            </button>
          </div>
        </div>
      </div>

      <div class="min-w-0 space-y-5">
        <!-- Storage -->
        <Panel :title="t('dashboard.storage')" :eyebrow="t('dashboard.hostVolume')" :icon="HardDrive">
          <div class="space-y-4">
            <div>
              <div class="mb-1.5 flex items-baseline justify-between">
                <span class="font-mono text-[9px] uppercase tracking-wider text-faint">{{ t('dashboard.worldData') }}</span>
                <span class="font-mono text-[10px] text-ink">
                  {{ stats ? stats.diskUsedGb.toFixed(1) : '—' }}
                  <span class="text-faint">/ {{ stats?.diskLimitGb ?? server?.resources.diskGb ?? 0 }} GB</span>
                </span>
              </div>
              <div class="h-2 overflow-hidden rounded-sm bg-[#0a100d]">
                <div
                  class="h-full rounded-sm bg-gradient-to-r from-orange/80 to-orange transition-all duration-700"
                  :style="{ width: `${Math.max(2, diskPercent)}%` }"
                />
              </div>
              <p class="mt-1 text-right font-mono text-[9px] text-faint">{{ t('dashboard.used', { percent: formatPercent(diskPercent) }) }}</p>
            </div>
            <div>
              <div class="mb-1.5 flex items-baseline justify-between">
                <span class="font-mono text-[9px] uppercase tracking-wider text-faint">{{ t('dashboard.backups') }}</span>
                <span class="font-mono text-[10px] text-ink">{{ formatBytes(dashboard.backupsTotalSize) }}</span>
              </div>
              <div class="h-2 overflow-hidden rounded-sm bg-[#0a100d]">
                <div
                  class="h-full rounded-sm bg-gradient-to-r from-lime/70 to-lime"
                  :style="{ width: `${Math.min(100, Math.max(3, (backupDiskGb / Math.max(1, stats?.diskLimitGb ?? 100)) * 100))}%` }"
                />
              </div>
              <p class="mt-1 flex justify-between font-mono text-[9px] text-faint">
                <span>{{ t('dashboard.completedArchives', { count: completedBackups.length }) }}</span>
                <span>{{ t('dashboard.retentionShort', { days: dashboard.backupRetention?.days ?? server?.autoBackup.retentionDays ?? 0 }) }}</span>
              </p>
            </div>
            <div class="grid grid-cols-2 gap-2 border-t border-line/60 pt-3">
              <div class="rounded border border-line bg-elev px-2.5 py-2">
                <p class="font-mono text-[8px] uppercase tracking-wider text-faint">{{ t('dashboard.volumeFree') }}</p>
                <p class="mt-1 font-mono text-[12px] text-ink">
                  {{ stats ? Math.max(0, stats.diskLimitGb - stats.diskUsedGb).toFixed(1) : '—' }} GB
                </p>
              </div>
              <div class="rounded border border-line bg-elev px-2.5 py-2">
                <p class="font-mono text-[8px] uppercase tracking-wider text-faint">{{ t('dashboard.compression') }}</p>
                <p class="mt-1 font-mono text-[12px] uppercase text-ink">{{ server?.autoBackup.compression ?? 'zstd' }}</p>
              </div>
            </div>
          </div>
        </Panel>

        <!-- Recent backups -->
        <Panel :title="t('dashboard.recentBackups')" :eyebrow="t('dashboard.archives')" :icon="Database">
          <template #actions>
            <RouterLink
              :to="`/servers/${serverId}/backups`"
              class="font-mono text-[9px] uppercase tracking-wider text-orange transition-colors hover:text-orange-hi"
            >
              {{ t('common.viewAll') }}
            </RouterLink>
          </template>
          <div v-if="!recentBackups.length" class="py-3">
            <EmptyState compact :title="t('dashboard.noArchivesTitle')" :description="t('dashboard.noArchivesDescription')" :icon="Archive" />
          </div>
          <ul v-else class="divide-y divide-line/50">
            <li v-for="backup in recentBackups" :key="backup.id" class="flex items-center gap-2.5 py-2.5 first:pt-0 last:pb-0">
              <span
                class="flex h-6 w-6 shrink-0 items-center justify-center rounded border"
                :class="backup.status === 'completed' ? 'border-lime/20 bg-lime/[0.06] text-lime' : backup.status === 'failed' ? 'border-red/20 bg-red/[0.06] text-red' : 'border-amber/20 bg-amber/[0.06] text-amber'"
              >
                <Archive :size="11" />
              </span>
              <div class="min-w-0 flex-1">
                <p class="truncate text-[11px] font-medium text-ink">{{ backup.label }}</p>
                <p class="mt-0.5 font-mono text-[9px] text-faint">
                  {{ formatBytes(backup.sizeBytes) }} · {{ formatRelative(backup.createdAt) }}
                </p>
              </div>
              <StatusPill :status="backup.status" compact />
            </li>
          </ul>
        </Panel>

        <!-- Alerts -->
        <Panel :title="t('dashboard.alerts')" :eyebrow="t('dashboard.needsLook')" :icon="AlertTriangle">
          <template #actions>
            <Badge :tone="alerts.length ? 'amber' : 'lime'">{{ t('dashboard.openAlerts', { count: alerts.length }) }}</Badge>
          </template>
          <div v-if="!alerts.length" class="py-3 text-center text-[11px] text-faint">
            {{ t('dashboard.noAlerts') }}
          </div>
          <ul v-else class="space-y-2.5">
            <li
              v-for="alert in alerts"
              :key="alert.id"
              class="rounded border px-3 py-2.5"
              :class="{
                'border-amber/20 bg-amber/[0.04]': alert.severity === 'warning',
                'border-red/20 bg-red/[0.04]': alert.severity === 'critical',
                'border-line bg-elev/60': alert.severity === 'info',
              }"
            >
              <div class="flex items-start gap-2">
                <AlertTriangle v-if="alert.severity !== 'info'" :size="12" class="mt-0.5 shrink-0" :class="alert.severity === 'critical' ? 'text-red' : 'text-amber'" />
                <Info v-else :size="12" class="mt-0.5 shrink-0 text-cyan" />
                <div class="min-w-0">
                  <p class="text-[11px] font-medium text-ink">{{ alert.title }}</p>
                  <p class="mt-0.5 text-[10px] leading-relaxed text-muted">{{ alert.message }}</p>
                  <p class="mt-1 font-mono text-[8px] uppercase tracking-wider text-faint">{{ formatRelative(alert.ts) }}</p>
                </div>
              </div>
            </li>
          </ul>
        </Panel>

        <div class="rounded-md border border-line bg-panel/50 px-4 py-3">
          <div class="flex items-center gap-2">
            <CheckCircle2 :size="12" class="text-lime" />
            <p class="text-[10.5px] text-muted">
              {{ t('dashboard.safetyNote') }}
            </p>
          </div>
          <div class="mt-1.5 flex items-center gap-2">
            <Tooltip :content="t('dashboard.safetyTooltip')" side="top">
              <span class="font-mono text-[9px] uppercase tracking-wider text-faint underline decoration-dotted underline-offset-2">
                {{ t('dashboard.safetyContract') }}
              </span>
            </Tooltip>
            <span class="h-2.5 w-px bg-line" />
            <span class="font-mono text-[9px] uppercase tracking-wider text-faint">v{{ dashboard.data?.system.version ?? '0.1.0' }}</span>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>