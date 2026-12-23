<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { useRoute } from 'vue-router';
import { useI18n } from 'vue-i18n';
import {
  AlertTriangle,
  ArrowDownToLine,
  ChevronRight,
  CircleSlash,
  Download,
  History,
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
import Tooltip from '@/components/ui/Tooltip.vue';
import CommandInput from '@/components/console/CommandInput.vue';
import Spinner from '@/components/ui/Skeleton.vue';
import { useLogsStore } from '@/stores/logs';
import { useServersStore } from '@/stores/servers';
import { useUiStore } from '@/stores/ui';
import { useEventStream, type StreamStatus } from '@/composables/useEventStream';
import { humanizeError, logsStreamUrl } from '@/lib/api';
import { formatClock } from '@/lib/format';
import type { LogLevel, LogLine, LogSource } from '@/types/api';

const route = useRoute();
const logs = useLogsStore();
const servers = useServersStore();
const ui = useUiStore();
const { t, locale } = useI18n();

const serverId = computed(() => String(route.params.id ?? ''));
const server = computed(() => servers.current);
const commandInput = ref('');
const commandRunning = ref(false);
const commandHistory = ref<string[]>([]);
const historyIndex = ref(-1);
const historyDraft = ref('');
const lastResult = ref<{ ok: boolean; text: string } | null>(null);
const search = ref('');
const source = ref<'all' | LogSource>('all');
const selectedLevels = ref<Set<LogLevel>>(new Set<LogLevel>(['debug', 'info', 'warn', 'error', 'chat', 'admin', 'system']));
const autoscroll = ref(true);
const scrollEl = ref<HTMLElement | null>(null);
const commandInputRef = ref<InstanceType<typeof CommandInput> | null>(null);
const streamStatus = ref<StreamStatus>('idle');
const HISTORY_LIMIT = 60;
const liveIds = ref<Set<number>>(new Set());
const liveTimers = new Map<number, number>();
let filterTimer: number | undefined;

const historyStorageKey = computed(() => `spiffo.console.history.${serverId.value}`);

const levels = computed<Array<{ value: LogLevel; label: string; dot: string; text: string; border: string; bg: string }>>(() => [
  { value: 'debug', label: t('console.levelLabels.debug'), dot: 'bg-faint', text: 'text-faint', border: 'border-faint/40', bg: 'bg-faint/10' },
  { value: 'info', label: t('console.levelLabels.info'), dot: 'bg-cyan', text: 'text-cyan', border: 'border-cyan/40', bg: 'bg-cyan/10' },
  { value: 'warn', label: t('console.levelLabels.warn'), dot: 'bg-amber', text: 'text-amber', border: 'border-amber/40', bg: 'bg-amber/10' },
  { value: 'error', label: t('console.levelLabels.error'), dot: 'bg-red', text: 'text-red-hi', border: 'border-red/40', bg: 'bg-red/10' },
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
const errorCount = computed(() => levelCounts.value.error ?? 0);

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

const connectionTone = computed<'live' | 'pending' | 'offline' | 'idle'>(() => {
  if (streamStatus.value === 'connected' && !logs.paused) return 'live';
  if (streamStatus.value === 'offline') return 'offline';
  if (streamStatus.value === 'idle') return 'idle';
  return 'pending';
});

const pauseLabel = computed(() => {
  if (!logs.paused) return t('console.pause');
  return logs.buffer.length
    ? t('console.resumeWithCount', { count: logs.buffer.length })
    : t('console.resume');
});

const historyTooltip = computed(() =>
  t('console.historyTooltip', { count: commandHistory.value.length }),
);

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
        markLive(line.id);
      }
    },
  },
  onStatus: (status) => {
    streamStatus.value = status;
  },
});

function markLive(id: number) {
  if (!liveIds.value.has(id)) {
    liveIds.value = new Set([...liveIds.value, id]);
  }
  const existing = liveTimers.get(id);
  if (existing) window.clearTimeout(existing);
  const timer = window.setTimeout(() => {
    const next = new Set(liveIds.value);
    next.delete(id);
    liveIds.value = next;
    liveTimers.delete(id);
  }, 700);
  liveTimers.set(id, timer);
}

function toggleLevel(level: LogLevel) {
  const next = new Set(selectedLevels.value);
  if (next.has(level)) next.delete(level);
  else next.add(level);
  selectedLevels.value = next;
}

function selectAllLevels() {
  selectedLevels.value = new Set(levels.value.map((level) => level.value));
}

function showErrorsOnly() {
  selectedLevels.value = new Set<LogLevel>(['error']);
}

function scrollToBottom(behavior: ScrollBehavior = 'auto') {
  nextTick(() => {
    if (!scrollEl.value) return;
    const reduce = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    scrollEl.value.scrollTo({
      top: scrollEl.value.scrollHeight,
      behavior: reduce ? 'auto' : behavior,
    });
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

function loadCommandHistory() {
  historyIndex.value = -1;
  historyDraft.value = '';
  try {
    const raw = localStorage.getItem(historyStorageKey.value);
    const parsed: unknown = raw ? JSON.parse(raw) : [];
    commandHistory.value = Array.isArray(parsed)
      ? parsed
          .filter((item): item is string => typeof item === 'string' && item.trim().length > 0)
          .slice(-HISTORY_LIMIT)
      : [];
  } catch {
    commandHistory.value = [];
  }
}

function persistCommandHistory() {
  try {
    localStorage.setItem(
      historyStorageKey.value,
      JSON.stringify(commandHistory.value.slice(-HISTORY_LIMIT)),
    );
  } catch {
    /* storage may be unavailable in private modes */
  }
}

function rememberCommand(command: string) {
  if (commandHistory.value[commandHistory.value.length - 1] !== command) {
    commandHistory.value.push(command);
    if (commandHistory.value.length > HISTORY_LIMIT) {
      commandHistory.value = commandHistory.value.slice(-HISTORY_LIMIT);
    }
    persistCommandHistory();
  }
}

function historyPrev() {
  if (!commandHistory.value.length) return;
  if (historyIndex.value === -1) {
    historyDraft.value = commandInput.value;
    historyIndex.value = commandHistory.value.length - 1;
  } else if (historyIndex.value > 0) {
    historyIndex.value -= 1;
  }
  commandInput.value = commandHistory.value[historyIndex.value] ?? '';
}

function historyNext() {
  if (historyIndex.value === -1) return;
  if (historyIndex.value < commandHistory.value.length - 1) {
    historyIndex.value += 1;
    commandInput.value = commandHistory.value[historyIndex.value] ?? '';
  } else {
    historyIndex.value = -1;
    commandInput.value = historyDraft.value;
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
    rememberCommand(command);
    historyIndex.value = -1;
    commandInput.value = '';
    autoscroll.value = true;
    scrollToBottom('smooth');
  } catch (error) {
    lastResult.value = { ok: false, text: humanizeError(error) };
    ui.error(t('console.commandFailed'), humanizeError(error));
  } finally {
    commandRunning.value = false;
    nextTick(() => commandInputRef.value?.focus());
  }
}

async function quickCommand(command: string) {
  if (command === 'servermsg') {
    historyIndex.value = -1;
    commandInput.value = 'servermsg ';
    nextTick(() => commandInputRef.value?.focus());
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

watch(serverId, () => {
  loadCommandHistory();
});

async function reloadHistory() {
  try {
    await logs.load(serverId.value);
    scrollToBottom();
  } catch {
    /* banner */
  }
}

onMounted(async () => {
  loadCommandHistory();
  logs.reset();
  // Subscribe before the history snapshot; the store merges by id, so lines
  // arriving during the REST request are not lost.
  sse.connect();
  await reloadHistory();
});

onBeforeUnmount(() => {
  window.clearTimeout(filterTimer);
  for (const timer of liveTimers.values()) window.clearTimeout(timer);
  liveTimers.clear();
  sse.disconnect();
  logs.resume();
});
</script>

<template>
  <div>
    <PageHeader :title="t('console.title')" />

    <div
      v-if="logs.error"
      class="incident-band relative mb-4 flex animate-incident-in flex-wrap items-center justify-between gap-3 py-3 pl-5 pr-4"
      role="alert"
    >
      <span class="control-rail control-rail-blood" aria-hidden="true" />
      <p class="flex items-center gap-2.5 text-[14px] text-blood-hi">
        <AlertTriangle :size="16" />
        {{ logs.error }}
      </p>
      <Button variant="ghost" size="sm" @click="reloadHistory">{{ t('console.retryHistory') }}</Button>
    </div>

    <section class="flex flex-col overflow-hidden rounded-lg border border-line bg-panel shadow-card lg:h-[calc(100dvh-14rem)] lg:min-h-[560px]">
      <!-- Terminal chrome -->
      <div class="flex flex-wrap items-center justify-between gap-2 border-b border-line bg-elev/80 px-4 py-2">
        <div class="flex min-w-0 items-center gap-2.5">
          <Terminal :size="15" class="shrink-0 text-blood-hi" />
          <p class="truncate font-mono text-[13px] text-muted">
            pz://{{ server?.slug ?? t('common.server') }}/console
          </p>
          <span class="hidden font-mono text-[13px] text-faint sm:inline">
            · {{ server?.game.serverName ?? 'servertest' }}
          </span>
        </div>
        <div class="flex items-center gap-1">
          <span
            class="mr-1 flex items-center gap-2 whitespace-nowrap rounded-md border px-2.5 py-1.5 font-mono text-[12px] tracking-[0.03em]"
            :class="{
              'border-cyan/35 bg-cyan/[0.08] text-cyan': connectionTone === 'live',
              'border-amber/35 bg-amber/[0.08] text-amber': connectionTone === 'pending',
              'border-blood/50 bg-blood/[0.1] text-blood-hi': connectionTone === 'offline',
              'border-line bg-elev text-faint': connectionTone === 'idle',
            }"
          >
            <span class="relative flex h-2 w-2">
              <span
                v-if="connectionTone === 'live'"
                class="absolute inset-0 animate-pulse-ring rounded-full bg-cyan"
              />
              <span
                class="relative h-2 w-2 rounded-full"
                :class="
                  connectionTone === 'live'
                    ? 'bg-cyan'
                    : connectionTone === 'offline'
                      ? 'bg-blood-hi'
                      : connectionTone === 'idle'
                        ? 'bg-faint'
                        : 'bg-amber'
                "
              />
            </span>
            <span v-if="connectionTone === 'live'" :key="logs.lines.length" class="heartbeat-mark hidden sm:inline-block" aria-hidden="true" />
            {{ connectionLabel }}
          </span>
          <Tooltip
            v-if="streamStatus === 'offline' || streamStatus === 'reconnecting'"
            :content="t('console.reconnectLiveTail')"
          >
            <IconButton
              :label="t('console.reconnectLiveTail')"
              variant="outline"
              size="md"
              @click="sse.retryNow()"
            >
              <RefreshCw :size="15" />
            </IconButton>
          </Tooltip>
          <Tooltip :content="t('console.autoscrollHint')">
            <IconButton
              :label="t('console.autoscroll')"
              :variant="autoscroll ? 'outline' : 'ghost'"
              size="md"
              :active="autoscroll"
              :aria-pressed="autoscroll"
              @click="toggleAutoscroll"
            >
              <ArrowDownToLine :size="15" />
            </IconButton>
          </Tooltip>
          <Tooltip :content="logs.paused ? t('console.resumeHint') : t('console.pauseHint')">
            <IconButton
              :label="pauseLabel"
              :variant="logs.paused ? 'outline' : 'ghost'"
              size="md"
              :active="logs.paused"
              :aria-pressed="logs.paused"
              @click="togglePause"
            >
              <Play v-if="logs.paused" :size="15" />
              <Pause v-else :size="15" />
            </IconButton>
          </Tooltip>
          <Tooltip :content="t('console.downloadLog')">
            <IconButton
              :label="t('console.downloadLog')"
              variant="outline"
              size="md"
              :disabled="!filtered.length"
              @click="downloadLog"
            >
              <Download :size="15" />
            </IconButton>
          </Tooltip>
          <Tooltip :content="t('console.clearHint')">
            <IconButton
              :label="t('console.clear')"
              variant="danger"
              size="md"
              :disabled="!logs.lines.length"
              @click="clearConsole"
            >
              <Trash2 :size="15" />
            </IconButton>
          </Tooltip>
        </div>
      </div>

      <!-- Filters -->
      <div class="border-b border-line bg-inset/55 px-4 py-3">
        <div class="flex flex-col gap-3 xl:flex-row xl:items-center xl:justify-between">
          <div class="scroll-thin flex min-w-0 items-center gap-1.5 overflow-x-auto pb-1 xl:flex-wrap xl:overflow-visible xl:pb-0">
            <button
              type="button"
              class="flex min-h-9 shrink-0 items-center rounded-md border px-3 py-1 font-mono text-[12px] font-medium tracking-[0.02em] transition-colors"
              :class="allLevels ? 'border-blood/55 bg-blood/[0.14] text-ink' : 'border-line bg-panel text-faint hover:text-muted'"
              @click="selectAllLevels"
            >
              {{ t('common.all') }}
              <span class="ml-1.5 text-current opacity-80">{{ logs.lines.length }}</span>
            </button>
            <button
              v-for="level in levels"
              :key="level.value"
              type="button"
              class="flex min-h-9 shrink-0 items-center gap-2 rounded-md border px-3 py-1 font-mono text-[12px] font-medium tracking-[0.02em] transition-colors"
              :class="
                selectedLevels.has(level.value)
                  ? `${level.border} ${level.bg} ${level.text}`
                  : 'border-line/70 bg-transparent text-faint hover:text-muted'
              "
              :aria-pressed="selectedLevels.has(level.value)"
              @click="toggleLevel(level.value)"
            >
              <span class="h-1.5 w-1.5 rounded-full" :class="level.dot" />
              {{ level.label }}
              <span class="text-current opacity-80">{{ levelCounts[level.value] ?? 0 }}</span>
            </button>
          </div>

          <div class="flex flex-wrap items-center gap-2 sm:flex-nowrap">
            <div class="w-40 shrink-0">
              <Select
                v-model="source"
                :options="sourceOptions"
                :aria-label="t('console.filterBySource')"
                class="!h-11 !py-0 !text-[13px] sm:!h-10"
              />
            </div>
            <div class="relative min-w-0 flex-1 xl:w-64 xl:flex-none">
              <Search :size="15" class="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-faint" />
              <input
                v-model="search"
                type="text"
                data-search-input
                :placeholder="t('console.searchPlaceholder')"
                :aria-label="t('console.searchLabel')"
                class="h-11 w-full rounded-md border border-line bg-elev pl-9 pr-9 font-mono text-[14px] text-ink outline-none placeholder:text-faint focus:border-linehi focus:ring-2 focus:ring-orange/25 sm:h-10"
              />
              <button
                v-if="search"
                type="button"
                class="absolute right-2 top-1/2 flex h-8 w-8 -translate-y-1/2 items-center justify-center rounded text-faint hover:text-ink"
                :aria-label="t('console.clearSearch')"
                @click="search = ''"
              >
                <X :size="14" />
              </button>
            </div>
          </div>
        </div>

        <div v-if="logs.paused" class="mt-3 flex flex-wrap items-center justify-between gap-2 rounded-md border border-amber/30 bg-amber/[0.07] px-3 py-2">
          <p class="font-mono text-[12px] tracking-[0.02em] text-amber">
            {{ t('console.pausedBannerLines', { count: logs.buffer.length }, logs.buffer.length) }}
          </p>
          <button type="button" class="font-mono text-[12px] font-medium text-amber hover:text-amber-hi" @click="togglePause">
            {{ t('console.resumeTail') }}
          </button>
        </div>
      </div>

      <div
        v-if="errorCount"
        class="relative flex flex-wrap items-center justify-between gap-2 border-b border-blood/35 bg-blood-deep/30 py-2.5 pl-5 pr-4"
      >
        <span class="control-rail control-rail-blood" aria-hidden="true" />
        <p class="flex items-center gap-2 text-[13px] font-medium text-blood-hi">
          <AlertTriangle :size="15" />
          {{ t('console.errorStrip', { count: errorCount }) }}
        </p>
        <button
          type="button"
          class="font-mono text-[12px] font-medium text-blood-hi underline decoration-blood-hi/40 underline-offset-2 hover:decoration-blood-hi"
          @click="showErrorsOnly"
        >
          {{ t('console.showErrors') }}
        </button>
      </div>

      <!-- Log stream -->
      <div
        ref="scrollEl"
        class="scroll-thin relative h-[44dvh] min-h-[300px] shrink-0 overflow-y-auto bg-inset lg:h-auto lg:min-h-0 lg:flex-1 lg:shrink"
        role="log"
        aria-live="off"
        :aria-label="t('console.logLabel')"
        @scroll="onScroll"
      >
        <div v-if="logs.loading && !logs.lines.length" class="space-y-2 p-4">
          <Spinner v-for="n in 14" :key="n" class="h-4" :class="n % 4 === 0 ? 'w-2/3' : n % 3 === 0 ? 'w-5/6' : 'w-full'" />
        </div>

        <div
          v-else-if="!filtered.length"
          class="flex h-full min-h-[240px] flex-col items-center justify-center gap-2.5 px-6 text-center"
        >
          <CircleSlash :size="30" class="text-faint" :stroke-width="1.3" />
          <p class="text-[15px] font-medium text-muted">
            {{ logs.lines.length ? t('console.noMatches') : t('console.noHistory') }}
          </p>
          <p class="max-w-sm text-[13px] leading-relaxed text-faint">
            {{ logs.lines.length ? t('console.noMatchesHint') : t('console.noHistoryHint') }}
          </p>
          <button
            v-if="logs.lines.length"
            type="button"
            class="mt-1 font-mono text-[13px] text-blood-hi hover:text-orange-hi"
            @click="search = ''; source = 'all'; selectAllLevels()"
          >
            {{ t('console.resetFilters') }}
          </button>
        </div>

        <div v-else class="min-w-full py-1 font-mono">
          <div
            v-if="logs.nextCursor"
            class="flex justify-center border-b border-line/50 py-2"
          >
            <button
              type="button"
              class="font-mono text-[12px] tracking-[0.02em] text-faint transition-colors hover:text-orange"
              :disabled="logs.loadingMore"
              @click="logs.loadOlder(currentFilters())"
            >
              {{ logs.loadingMore ? t('console.loadingOlder') : t('console.loadOlder') }}
            </button>
          </div>
          <div
            v-for="line in filtered"
            :key="line.id"
            class="log-line flex items-start gap-3 px-4 py-1.5 text-[13px] leading-[1.55] transition-colors duration-150 hover:bg-white/[0.035]"
            :class="[rowTint(line), liveIds.has(line.id) ? 'log-line-live' : '']"
          >
            <span class="w-[72px] shrink-0 select-none pt-px text-[12px] tabular-nums text-faint">{{ formatClock(line.ts) }}</span>
            <span class="w-[56px] shrink-0 pt-px text-[12px] font-semibold tracking-[0.02em]" :class="levelClass(line.level)">
              {{ line.level }}
            </span>
            <span class="hidden w-[52px] shrink-0 pt-px text-[12px] text-faint sm:block">{{ line.source }}</span>
            <span class="min-w-0 flex-1 break-words text-ink">
              <template v-for="(part, index) in highlight(line.message)" :key="index">
                <mark v-if="part.match" class="rounded-sm bg-blood/35 px-0.5 text-blood-hi">{{ part.text }}</mark>
                <template v-else>{{ part.text }}</template>
              </template>
            </span>
          </div>
        </div>
      </div>

      <!-- Command -->
      <div class="border-t border-line bg-elev/60">
        <div class="flex items-center gap-2.5 px-4 py-3">
          <ChevronRight :size="18" class="shrink-0" :class="canCommand ? 'text-orange' : 'text-faint'" />
          <CommandInput
            ref="commandInputRef"
            v-model="commandInput"
            :disabled="!canCommand || commandRunning"
            :placeholder="canCommand ? t('console.commandPlaceholder') : t('console.commandDisabledPlaceholder')"
            :input-label="t('console.commandLabel')"
            :hint="t('console.commandHint')"
            @submit="sendCommand()"
            @history-prev="historyPrev"
            @history-next="historyNext"
          />
          <span v-if="commandRunning" class="shrink-0 font-mono text-[12px] tracking-[0.02em] text-amber">{{ t('console.running') }}</span>
          <Tooltip v-else :content="historyTooltip">
            <span
              tabindex="0"
              role="note"
              :aria-label="t('console.historyHintLabel')"
              class="inline-flex h-11 w-11 shrink-0 items-center justify-center rounded-md text-faint transition-colors hover:bg-panel2 hover:text-muted"
            >
              <History :size="16" />
            </span>
          </Tooltip>
          <Tooltip :content="t('console.sendCommand')">
            <IconButton
              :label="t('console.sendCommand')"
              variant="outline"
              size="md"
              class="!h-11 !w-11 !border-orange/60 !text-orange-hi"
              :disabled="!canCommand || !commandInput.trim() || commandRunning"
              @click="sendCommand()"
            >
              <Send :size="16" />
            </IconButton>
          </Tooltip>
        </div>

        <div class="flex flex-wrap items-center gap-1.5 border-t border-line/70 px-4 py-2.5">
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
            class="min-h-9 rounded-md border px-2.5 py-1 font-mono text-[12px] transition-colors disabled:opacity-40"
            :class="quick.cmd === 'quit' ? 'border-blood/45 text-blood-hi hover:bg-blood/15' : 'border-line text-muted hover:border-linehi hover:bg-panel2 hover:text-ink'"
            :disabled="!canCommand || commandRunning"
            @click="quickCommand(quick.cmd)"
          >
            {{ quick.label }}
          </button>
          <span
            v-if="lastResult"
            class="ml-auto flex max-w-full items-center gap-2 truncate font-mono text-[12px]"
            :class="lastResult.ok ? 'text-lime' : 'text-blood-hi'"
            role="status"
          >
            <span class="h-1.5 w-1.5 rounded-full" :class="lastResult.ok ? 'bg-lime' : 'bg-blood-hi'" />
            {{ lastResult.text }}
          </span>
        </div>

        <div class="flex flex-wrap items-center justify-between gap-2 border-t border-line/70 bg-inset/65 px-4 py-2 font-mono text-[12px] tracking-[0.02em] text-faint">
          <span>
            {{ t('console.showing', { shown: filtered.length.toLocaleString(locale === 'ru' ? 'ru-RU' : 'en-US'), total: logs.lines.length.toLocaleString(locale === 'ru' ? 'ru-RU' : 'en-US') }) }}
            <span class="mx-1.5 text-linehi">·</span>
            {{ t('console.lineCap') }}
            <span v-if="logs.droppedCount" class="ml-1.5 text-amber">· {{ t('console.trimmed', { count: logs.droppedCount }) }}</span>
          </span>
          <span class="flex items-center gap-2">
            <span>{{ t('console.sessionBuffer') }}</span>
            <span class="h-3 w-px bg-line" />
            <span>{{ streamStatus === 'connected' ? t('console.tailAttached') : t('console.tailDetached') }}</span>
          </span>
        </div>
      </div>
    </section>
  </div>
</template>

<style scoped>
.log-line {
  content-visibility: auto;
  contain-intrinsic-size: 26px;
}
</style>
