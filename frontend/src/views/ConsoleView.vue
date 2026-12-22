<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { useI18n } from 'vue-i18n';
import {
  AlertTriangle,
  ArrowDownToLine,
  ArrowUpToLine,
  ChevronRight,
  CircleSlash,
  Download,
  Pause,
  Play,
  RefreshCw,
  Search,
  Send,
  Terminal,
  Trash2,
  X,
} from 'lucide-vue-next';
import PageHeader from '@/components/ui/PageHeader.vue';
import Button from '@/components/ui/Button.vue';
import IconButton from '@/components/ui/IconButton.vue';
import Select from '@/components/ui/Select.vue';
import StatusPill from '@/components/ui/StatusPill.vue';
import Spinner from '@/components/ui/Skeleton.vue';
import { useLogsStore } from '@/stores/logs';
import { useServersStore } from '@/stores/servers';
import { useUiStore } from '@/stores/ui';
import { useEventStream, type StreamStatus } from '@/composables/useEventStream';
import { humanizeError, logsStreamUrl } from '@/lib/api';
import { formatClock } from '@/lib/format';
import type { LogLevel, LogLine, LogSource } from '@/types/api';

const route = useRoute();
const router = useRouter();
const logs = useLogsStore();
const servers = useServersStore();
const ui = useUiStore();
const { t } = useI18n();

const serverId = computed(() => String(route.params.id ?? ''));
const server = computed(() => servers.current);
const commandInput = ref('');
const commandRunning = ref(false);
const commands = ref<string[]>([]);
const historyIndex = ref(-1);
const historyDraft = ref('');
const lastResult = ref<{ ok: boolean; text: string } | null>(null);
const search = ref('');
const source = ref<'all' | LogSource>('all');
const selectedLevels = ref<Set<LogLevel>>(new Set<LogLevel>(['debug', 'info', 'warn', 'error', 'chat', 'admin', 'system']));
const autoscroll = ref(true);
const scrollEl = ref<HTMLElement | null>(null);
const commandEl = ref<HTMLInputElement | null>(null);
const streamStatus = ref<StreamStatus>('idle');
let filterTimer: number | undefined;

const levels = computed<Array<{ value: LogLevel; label: string; dot: string; text: string; border: string; bg: string }>>(() => [
  { value: 'debug', label: t('console.levelLabels.debug'), dot: 'bg-faint', text: 'text-faint', border: 'border-faint/40', bg: 'bg-faint/10' },
  { value: 'info', label: t('console.levelLabels.info'), dot: 'bg-cyan', text: 'text-cyan', border: 'border-cyan/40', bg: 'bg-cyan/10' },
  { value: 'warn', label: t('console.levelLabels.warn'), dot: 'bg-amber', text: 'text-amber', border: 'border-amber/40', bg: 'bg-amber/10' },
  { value: 'error', label: t('console.levelLabels.error'), dot: 'bg-red', text: 'text-red', border: 'border-red/40', bg: 'bg-red/10' },
  { value: 'chat', label: t('console.levelLabels.chat'), dot: 'bg-lime', text: 'text-lime', border: 'border-lime/40', bg: 'bg-lime/10' },
  { value: 'admin', label: t('console.levelLabels.admin'), dot: 'bg-violet', text: 'text-violet', border: 'border-violet/40', bg: 'bg-violet/10' },
  { value: 'system', label: t('console.levelLabels.system'), dot: 'bg-muted', text: 'text-muted', border: 'border-linehi', bg: 'bg-panel2' },
]);

const levelCounts = computed(() => {
  const counts: Record<string, number> = {};
  for (const line of logs.lines) counts[line.level] = (counts[line.level] ?? 0) + 1;
  return counts;
});

const allLevels = computed(() => selectedLevels.value.size === levels.value.length);

const filtered = computed(() => {
  const needle = search.value.trim().toLowerCase();
  return logs.lines.filter((line) => {
    if (!selectedLevels.value.has(line.level)) return false;
    if (source.value !== 'all' && line.source !== source.value) return false;
    if (needle && !line.message.toLowerCase().includes(needle)) return false;
    return true;
  });
});

function currentFilters() {
  return {
    levels: [...selectedLevels.value],
    sources: source.value === 'all' ? undefined : [source.value],
    search: search.value.trim() || undefined,
  };
}

const selectedLevelKey = computed(() => [...selectedLevels.value].sort().join(','));

const sourceOptions = computed(() => [
  { value: 'all', label: t('console.sources.all') },
  { value: 'server', label: t('console.sources.server') },
  { value: 'rcon', label: t('console.sources.rcon') },
  { value: 'panel', label: t('console.sources.panel') },
]);

const connectionLabel = computed(() => {
  if (logs.paused) return t('console.connection.paused');
  if (streamStatus.value === 'connected') return t('console.connection.live');
  if (streamStatus.value === 'reconnecting') return t('console.connection.reconnecting');
  if (streamStatus.value === 'connecting') return t('console.connection.connecting');
  return t('console.connection.offline');
});

const canCommand = computed(() => server.value?.status === 'running');

const sse = useEventStream({
  url: () => logsStreamUrl(serverId.value),
  events: ['log'],
  handlers: {
    log: (payload) => {
      const line = payload as LogLine;
      if (
        line &&
        typeof line === 'object' &&
        typeof line.id === 'number' &&
        typeof line.message === 'string'
      ) {
        logs.addLine(line);
      }
    },
  },
  onStatus: (status) => {
    streamStatus.value = status;
  },
});

function toggleLevel(level: LogLevel) {
  const next = new Set(selectedLevels.value);
  if (next.has(level)) next.delete(level);
  else next.add(level);
  selectedLevels.value = next;
}

function selectAllLevels() {
  selectedLevels.value = new Set(levels.value.map((level) => level.value));
}

function scrollToBottom(behavior: ScrollBehavior = 'auto') {
  nextTick(() => {
    if (!scrollEl.value) return;
    scrollEl.value.scrollTo({ top: scrollEl.value.scrollHeight, behavior });
  });
}

function onScroll() {
  const el = scrollEl.value;
  if (!el) return;
  const distance = el.scrollHeight - el.scrollTop - el.clientHeight;
  autoscroll.value = distance < 60;
}

function toggleAutoscroll() {
  autoscroll.value = !autoscroll.value;
  if (autoscroll.value) scrollToBottom('smooth');
}

function togglePause() {
  if (logs.paused) {
    logs.resume();
    autoscroll.value = true;
    scrollToBottom();
  } else {
    logs.pause();
  }
}

function highlight(message: string): Array<{ text: string; match: boolean }> {
  const needle = search.value.trim();
  if (!needle) return [{ text: message, match: false }];
  const escaped = needle.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const parts = message.split(new RegExp(`(${escaped})`, 'gi'));
  return parts.map((part) => ({ text: part, match: part.toLowerCase() === needle.toLowerCase() }));
}

function levelClass(level: LogLevel): string {
  return levels.value.find((item) => item.value === level)?.text ?? 'text-muted';
}

function rowTint(line: LogLine): string {
  if (line.level === 'error') return 'log-row-error';
  if (line.level === 'warn') return 'log-row-warn';
  return '';
}

function formatLine(line: LogLine): string {
  return `${line.ts} [${line.level.toUpperCase()}] [${line.source}] ${line.message}`;
}

function downloadLog() {
  const content = filtered.value.map(formatLine).join('\n');
  const blob = new Blob([content || `${t('console.downloadEmpty')}\n`], {
    type: 'text/plain;charset=utf-8',
  });
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement('a');
  const stamp = new Date().toISOString().slice(0, 16).replace(/[:T]/g, '-');
  anchor.href = url;
  anchor.download = `${server.value?.slug ?? t('common.server')}-console-${stamp}.log`;
  document.body.appendChild(anchor);
  anchor.click();
  anchor.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 1500);
  ui.success(t('console.downloadTitle'), t('console.downloadMessage', { count: filtered.value.length }));
}

async function clearConsole() {
  const confirmed = await ui.confirm({
    title: t('console.clearTitle'),
    consequence: t('console.clearConsequence'),
    confirmLabel: t('console.clearConfirm'),
    tone: 'danger',
  });
  if (!confirmed) return;
  try {
    await logs.clearHistory();
    ui.success(t('console.clearedTitle'), t('console.clearedMessage'));
  } catch (error) {
    ui.error(t('console.clearError'), humanizeError(error));
  }
}

function onCommandKeydown(event: KeyboardEvent) {
  if (event.key === 'ArrowUp') {
    event.preventDefault();
    if (!commands.value.length) return;
    if (historyIndex.value === -1) {
      historyDraft.value = commandInput.value;
      historyIndex.value = commands.value.length - 1;
    } else if (historyIndex.value > 0) {
      historyIndex.value -= 1;
    }
    commandInput.value = commands.value[historyIndex.value] ?? '';
  } else if (event.key === 'ArrowDown') {
    event.preventDefault();
    if (historyIndex.value === -1) return;
    if (historyIndex.value < commands.value.length - 1) {
      historyIndex.value += 1;
      commandInput.value = commands.value[historyIndex.value] ?? '';
    } else {
      historyIndex.value = -1;
      commandInput.value = historyDraft.value;
    }
  }
}

async function sendCommand(raw?: string) {
  const command = (raw ?? commandInput.value).trim();
  if (!command || commandRunning.value) return;
  if (!canCommand.value) {
    ui.warning(t('console.serverOfflineTitle'), t('console.serverOfflineMessage'));
    return;
  }
  commandRunning.value = true;
  lastResult.value = null;
  try {
    const result = await logs.runCommand(command);
    const first = result.output.split('\n').filter(Boolean)[0] ?? t('console.commandAccepted');
    lastResult.value = { ok: result.ok, text: first };
    if (!result.ok) {
      ui.warning(t('console.commandErrorTitle'), first);
    } else if (['save', 'servermsg', 'kickuser', 'banuser', 'unbanuser', 'quit'].includes(command.split(/\s+/)[0])) {
      ui.success(t('console.commandSentTitle'), first);
    }
    if (commands.value[commands.value.length - 1] !== command) commands.value.push(command);
    if (commands.value.length > 60) commands.value.shift();
    historyIndex.value = -1;
    commandInput.value = '';
    autoscroll.value = true;
    scrollToBottom('smooth');
  } catch (error) {
    lastResult.value = { ok: false, text: humanizeError(error) };
    ui.error(t('console.commandFailed'), humanizeError(error));
  } finally {
    commandRunning.value = false;
    nextTick(() => commandEl.value?.focus());
  }
}

async function quickCommand(command: string) {
  if (command === 'servermsg') {
    commandInput.value = 'servermsg ';
    commandEl.value?.focus();
    return;
  }
  if (command === 'quit') {
    const confirmed = await ui.confirm({
      title: t('console.quitTitle'),
      consequence: t('console.quitConsequence'),
      confirmLabel: t('console.quitConfirm'),
      tone: 'danger',
    });
    if (!confirmed) return;
  }
  await sendCommand(command);
}

watch(
  () => filtered.value.length,
  () => {
    if (autoscroll.value && !logs.paused) scrollToBottom();
  },
);

watch(
  [selectedLevelKey, source, search],
  () => {
    window.clearTimeout(filterTimer);
    filterTimer = window.setTimeout(() => {
      if (!logs.loading && logs.lines.length) void logs.loadFiltered(currentFilters());
    }, 350);
  },
);

watch(
  () => logs.paused,
  (paused) => {
    if (!paused) {
      autoscroll.value = true;
      scrollToBottom();
    }
  },
);

onMounted(async () => {
  logs.reset();
  try {
    await logs.load(serverId.value);
    scrollToBottom();
  } catch {
    /* banner */
  }
  sse.connect();
});

onBeforeUnmount(() => {
  window.clearTimeout(filterTimer);
  sse.disconnect();
  logs.resume();
});
</script>

<template>
  <div>
    <PageHeader
      :eyebrow="t('console.eyebrow')"
      :title="t('console.title')"
      :description="t('console.description', { count: logs.lines.length.toLocaleString() })"
    >
      <template #actions>
        <Button
          variant="secondary"
          size="sm"
          :disabled="!filtered.length"
          @click="downloadLog"
        >
          <template #icon><Download :size="13" /></template>
          {{ t('console.downloadLog') }}
        </Button>
        <Button variant="ghost" size="sm" :disabled="!logs.lines.length" @click="clearConsole">
          <template #icon><Trash2 :size="13" /></template>
          {{ t('console.clear') }}
        </Button>
        <Button variant="ghost" size="sm" @click="router.push(`/servers/${serverId}/dashboard`)">
          <template #icon><ArrowUpToLine :size="13" /></template>
          {{ t('console.dashboard') }}
        </Button>
      </template>
    </PageHeader>

    <div
      v-if="logs.error"
      class="mb-3 flex flex-wrap items-center justify-between gap-3 rounded-md border border-red/30 bg-red/[0.06] px-4 py-2.5"
      role="alert"
    >
      <p class="flex items-center gap-2 text-[11.5px] text-red">
        <AlertTriangle :size="13" />
        {{ logs.error }}
      </p>
      <Button variant="ghost" size="sm" @click="logs.load(serverId)">{{ t('console.retryHistory') }}</Button>
    </div>

    <section class="overflow-hidden rounded-lg border border-line bg-panel shadow-card">
      <!-- Terminal chrome -->
      <div class="flex flex-wrap items-center justify-between gap-2 border-b border-line bg-elev/80 px-3 py-2">
        <div class="flex min-w-0 items-center gap-2.5">
          <div class="flex items-center gap-1">
            <span class="h-2 w-2 rounded-full bg-orange/80" />
            <span class="h-2 w-2 rounded-full bg-amber/50" />
            <span class="h-2 w-2 rounded-full bg-lime/50" />
          </div>
          <div class="h-3 w-px bg-line" />
          <p class="truncate font-mono text-[10px] text-muted">
            pz://{{ server?.slug ?? t('common.server') }}/console
          </p>
          <span class="hidden font-mono text-[9px] text-faint sm:inline">
            · {{ server?.game.serverName ?? 'servertest' }}
          </span>
        </div>
        <div class="flex items-center gap-2">
          <span
            class="flex items-center gap-1.5 rounded border px-1.5 py-0.5 font-mono text-[9px] uppercase tracking-[0.08em]"
            :class="{
              'border-lime/25 bg-lime/[0.06] text-lime': streamStatus === 'connected' && !logs.paused,
              'border-amber/25 bg-amber/[0.06] text-amber': streamStatus === 'reconnecting' || streamStatus === 'connecting' || logs.paused,
              'border-red/25 bg-red/[0.06] text-red': streamStatus === 'offline',
              'border-line bg-elev text-faint': streamStatus === 'idle',
            }"
          >
            <span class="relative flex h-1 w-1">
              <span
                v-if="streamStatus === 'connected' && !logs.paused"
                class="absolute inset-0 animate-pulse-ring rounded-full bg-lime"
              />
              <span
                class="relative h-1 w-1 rounded-full"
                :class="streamStatus === 'connected' && !logs.paused ? 'bg-lime' : streamStatus === 'offline' ? 'bg-red' : 'bg-amber'"
              />
            </span>
            {{ connectionLabel }}
          </span>
          <button
            v-if="streamStatus === 'offline' || streamStatus === 'reconnecting'"
            type="button"
            class="flex h-5 w-5 items-center justify-center rounded border border-amber/25 bg-amber/[0.06] text-amber hover:text-amber-hi"
            :aria-label="t('console.reconnectLiveTail')"
            :title="t('console.reconnectLiveTail')"
            @click="sse.retryNow()"
          >
            <RefreshCw :size="10" />
          </button>
          <button
            type="button"
            class="flex items-center gap-1.5 rounded border px-1.5 py-0.5 font-mono text-[9px] uppercase tracking-wider transition-colors"
            :class="autoscroll ? 'border-cyan/25 bg-cyan/[0.05] text-cyan' : 'border-line bg-elev text-faint hover:text-muted'"
            :aria-pressed="autoscroll"
            @click="toggleAutoscroll"
          >
            <ArrowDownToLine :size="10" />
            {{ t('console.autoscroll') }}
          </button>
          <button
            type="button"
            class="flex items-center gap-1.5 rounded border px-1.5 py-0.5 font-mono text-[9px] uppercase tracking-wider transition-colors"
            :class="logs.paused ? 'border-amber/30 bg-amber/[0.07] text-amber' : 'border-line bg-elev text-faint hover:text-muted'"
            :aria-pressed="logs.paused"
            @click="togglePause"
          >
            <Play v-if="logs.paused" :size="10" />
            <Pause v-else :size="10" />
            {{ logs.paused ? (logs.buffer.length ? t('console.resumeWithCount', { count: logs.buffer.length }) : t('console.resume')) : t('console.pause') }}
          </button>
        </div>
      </div>

      <!-- Filters -->
      <div class="border-b border-line bg-[#0c1210] px-3 py-2.5">
        <div class="flex flex-col gap-2 xl:flex-row xl:items-center xl:justify-between">
          <div class="flex min-w-0 items-center gap-1 overflow-x-auto pb-0.5 scroll-thin">
            <button
              type="button"
              class="flex min-h-10 shrink-0 items-center rounded border px-2 py-1 font-mono text-[9px] uppercase tracking-wider transition-colors sm:min-h-0 sm:px-1.5 sm:py-0.5"
              :class="allLevels ? 'border-orange/35 bg-orange/[0.08] text-orange' : 'border-line bg-panel text-faint hover:text-muted'"
              @click="selectAllLevels"
            >
              {{ t('common.all') }}
              <span class="ml-0.5 text-current">{{ logs.lines.length }}</span>
            </button>
            <button
              v-for="level in levels"
              :key="level.value"
              type="button"
              class="flex min-h-10 shrink-0 items-center gap-1.5 rounded border px-2 py-1 font-mono text-[9px] uppercase tracking-wider transition-colors sm:min-h-0 sm:px-1.5 sm:py-0.5"
              :class="
                selectedLevels.has(level.value)
                  ? `${level.border} ${level.bg} ${level.text}`
                  : 'border-line/70 bg-transparent text-faint hover:text-muted'
              "
              :aria-pressed="selectedLevels.has(level.value)"
              @click="toggleLevel(level.value)"
            >
              <span class="h-1 w-1 rounded-full" :class="level.dot" />
              {{ level.label }}
              <span class="text-current">{{ levelCounts[level.value] ?? 0 }}</span>
            </button>
          </div>

          <div class="flex items-center gap-2">
            <div class="w-32 shrink-0">
              <Select
                v-model="source"
                :options="sourceOptions"
                :aria-label="t('console.filterBySource')"
                class="!h-[30px] !py-0 !text-[11px]"
              />
            </div>
            <div class="relative min-w-0 flex-1 xl:w-56 xl:flex-none">
              <Search :size="12" class="pointer-events-none absolute left-2.5 top-1/2 -translate-y-1/2 text-faint" />
              <input
                v-model="search"
                type="text"
                data-search-input
                :placeholder="t('console.searchPlaceholder')"
                :aria-label="t('console.searchLabel')"
                class="h-[30px] w-full rounded border border-line bg-elev pl-8 pr-7 font-mono text-[11px] text-ink outline-none placeholder:text-faint focus:border-linehi focus:ring-1 focus:ring-orange/30"
              />
              <button
                v-if="search"
                type="button"
                class="absolute right-1.5 top-1/2 flex h-5 w-5 -translate-y-1/2 items-center justify-center rounded text-faint hover:text-ink"
                :aria-label="t('console.clearSearch')"
                @click="search = ''"
              >
                <X :size="11" />
              </button>
            </div>
          </div>
        </div>

        <div v-if="logs.paused" class="mt-2 flex items-center justify-between rounded border border-amber/20 bg-amber/[0.05] px-2 py-1">
          <p class="font-mono text-[9px] uppercase tracking-wider text-amber">
            {{ t('console.pausedBannerLines', { count: logs.buffer.length }, logs.buffer.length) }}
          </p>
          <button type="button" class="font-mono text-[9px] uppercase tracking-wider text-amber hover:text-amber-hi" @click="togglePause">
            {{ t('console.resumeTail') }}
          </button>
        </div>
      </div>

      <!-- Log stream -->
      <div
        ref="scrollEl"
        class="console-scroll relative overflow-y-auto bg-[#070b09] scroll-thin"
        role="log"
        aria-live="off"
        :aria-label="t('console.logLabel')"
        @scroll="onScroll"
      >
        <div v-if="logs.loading && !logs.lines.length" class="space-y-1 p-3">
          <Spinner v-for="n in 14" :key="n" class="h-4" :class="n % 4 === 0 ? 'w-2/3' : n % 3 === 0 ? 'w-5/6' : 'w-full'" />
        </div>

        <div
          v-else-if="!filtered.length"
          class="flex h-full min-h-[280px] flex-col items-center justify-center gap-2 px-6 text-center"
        >
          <CircleSlash :size="24" class="text-faint" :stroke-width="1.3" />
          <p class="text-[12px] font-medium text-muted">
            {{ logs.lines.length ? t('console.noMatches') : t('console.noHistory') }}
          </p>
          <p class="max-w-xs text-[10.5px] leading-relaxed text-faint">
            {{ logs.lines.length ? t('console.noMatchesHint') : t('console.noHistoryHint') }}
          </p>
          <button
            v-if="logs.lines.length"
            type="button"
            class="mt-1 font-mono text-[9px] uppercase tracking-wider text-orange hover:text-orange-hi"
            @click="search = ''; source = 'all'; selectAllLevels()"
          >
            {{ t('console.resetFilters') }}
          </button>
        </div>

        <div v-else class="min-w-full py-1 font-mono">
          <div
            v-if="logs.nextCursor"
            class="flex justify-center border-b border-line/50 py-1.5"
          >
            <button
              type="button"
              class="font-mono text-[9px] uppercase tracking-wider text-faint transition-colors hover:text-orange"
              :disabled="logs.loadingMore"
              @click="logs.loadOlder(currentFilters())"
            >
              {{ logs.loadingMore ? t('console.loadingOlder') : t('console.loadOlder') }}
            </button>
          </div>
          <div
            v-for="line in filtered"
            :key="line.id"
            class="log-line flex items-start gap-2 px-3 py-[3px] text-[11px] leading-[1.45] transition-colors hover:bg-white/[0.025]"
            :class="rowTint(line)"
          >
            <span class="w-[58px] shrink-0 select-none pt-px text-[9px] tabular-nums text-faint">{{ formatClock(line.ts) }}</span>
            <span class="w-[42px] shrink-0 pt-px text-[9px] uppercase tracking-wider" :class="levelClass(line.level)">
              {{ line.level }}
            </span>
            <span class="hidden w-[38px] shrink-0 pt-px text-[9px] uppercase text-faint sm:block">{{ line.source }}</span>
            <span class="min-w-0 flex-1 break-words text-[#c4d2c8]">
              <template v-for="(part, index) in highlight(line.message)" :key="index">
                <mark v-if="part.match" class="rounded-sm bg-orange/25 px-0.5 text-orange-hi">{{ part.text }}</mark>
                <template v-else>{{ part.text }}</template>
              </template>
            </span>
          </div>
        </div>
      </div>

      <!-- Command -->
      <div class="border-t border-line bg-[#0b110e]">
        <div class="flex items-center gap-2 px-3 py-2.5">
          <ChevronRight :size="14" :class="canCommand ? 'text-orange' : 'text-faint'" />
          <input
            ref="commandEl"
            v-model="commandInput"
            type="text"
            :disabled="!canCommand || commandRunning"
            :placeholder="canCommand ? t('console.commandPlaceholder') : t('console.commandDisabledPlaceholder')"
            :aria-label="t('console.commandLabel')"
            autocomplete="off"
            spellcheck="false"
            class="min-w-0 flex-1 bg-transparent font-mono text-[12px] text-ink outline-none placeholder:text-faint disabled:cursor-not-allowed"
            @keydown="onCommandKeydown"
            @keydown.enter.prevent="sendCommand()"
          />
          <span v-if="commandRunning" class="font-mono text-[9px] uppercase tracking-wider text-amber">{{ t('console.running') }}</span>
          <span v-else class="hidden font-mono text-[9px] uppercase tracking-wider text-faint sm:inline">{{ t('console.historyHint') }}</span>
          <IconButton
            :label="t('console.sendCommand')"
            variant="outline"
            size="sm"
            :disabled="!canCommand || !commandInput.trim() || commandRunning"
            @click="sendCommand()"
          >
            <Send :size="13" />
          </IconButton>
        </div>

        <div class="flex flex-wrap items-center gap-1.5 border-t border-line/60 px-3 py-2">
          <span class="mr-1 font-mono text-[9px] uppercase tracking-wider text-faint">{{ t('console.quick') }}</span>
          <button
            v-for="quick in [
              { cmd: 'save', label: 'save' },
              { cmd: 'players', label: 'players' },
              { cmd: 'servermsg', label: 'servermsg' },
              { cmd: 'help', label: 'help' },
              { cmd: 'quit', label: 'quit' },
            ]"
            :key="quick.cmd"
            type="button"
            class="min-h-9 rounded border px-2 py-1 font-mono text-[9px] transition-colors disabled:opacity-40 sm:min-h-0 sm:px-1.5 sm:py-0.5"
            :class="quick.cmd === 'quit' ? 'border-red/25 text-red/70 hover:bg-red/10 hover:text-red' : 'border-line text-faint hover:border-linehi hover:text-ink'"
            :disabled="!canCommand || commandRunning"
            @click="quickCommand(quick.cmd)"
          >
            {{ quick.label }}
          </button>
          <span
            v-if="lastResult"
            class="ml-auto flex max-w-full items-center gap-1 truncate font-mono text-[9px]"
            :class="lastResult.ok ? 'text-lime/80' : 'text-red'"
            role="status"
          >
            <span class="h-1 w-1 rounded-full" :class="lastResult.ok ? 'bg-lime' : 'bg-red'" />
            {{ lastResult.text }}
          </span>
          <span v-else class="ml-auto hidden items-center gap-1 font-mono text-[9px] text-faint sm:flex">
            <Terminal :size="9" />
            {{ t('console.sourceNote') }}
          </span>
        </div>
      </div>
    </section>

    <div class="mt-2.5 flex flex-wrap items-center justify-between gap-2 px-1 font-mono text-[9px] uppercase tracking-wider text-faint">
      <span>
        {{ t('console.showing', { shown: filtered.length.toLocaleString(), total: logs.lines.length.toLocaleString() }) }}
        <span class="mx-1 text-linehi">·</span>
        {{ t('console.lineCap') }}
        <span v-if="logs.droppedCount" class="ml-1 text-amber">· {{ t('console.trimmed', { count: logs.droppedCount }) }}</span>
      </span>
      <span class="flex items-center gap-2">
        <span>{{ t('console.sessionBuffer') }}</span>
        <span class="h-2.5 w-px bg-line" />
        <span>{{ streamStatus === 'connected' ? t('console.tailAttached') : t('console.tailDetached') }}</span>
      </span>
    </div>
  </div>
</template>

<style scoped>
.log-line {
  content-visibility: auto;
  contain-intrinsic-size: 22px;
}

.console-scroll {
  height: 40dvh;
  min-height: 280px;
}

@media (min-width: 1024px) {
  .console-scroll {
    height: clamp(340px, calc(100dvh - 27rem), 680px);
    min-height: 340px;
  }
}
</style>