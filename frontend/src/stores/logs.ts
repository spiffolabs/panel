import { defineStore } from 'pinia';
import { computed, ref } from 'vue';
import { api, ApiError, humanizeError, isAbortError } from '@/lib/api';
import type { ConsoleResponse, LogLevel, LogLine, LogSource } from '@/types/api';
import { i18n } from '@/i18n';

const t = i18n.global.t;

const MAX_LINES = 2000;

export interface LogFilters {
  levels?: LogLevel[];
  sources?: LogSource[];
  search?: string;
}

function isLogLine(value: unknown): value is LogLine {
  return (
    typeof value === 'object' &&
    value !== null &&
    typeof (value as LogLine).id === 'number' &&
    typeof (value as LogLine).message === 'string' &&
    typeof (value as LogLine).ts === 'string'
  );
}

function mergeById(current: LogLine[], incoming: LogLine[]): LogLine[] {
  if (!incoming.length) return current;
  const map = new Map<number, LogLine>();
  for (const line of current) map.set(line.id, line);
  for (const line of incoming) map.set(line.id, line);
  return [...map.values()].sort((a, b) => {
    const byTime = new Date(a.ts).getTime() - new Date(b.ts).getTime();
    return byTime !== 0 ? byTime : a.id - b.id;
  });
}

export const useLogsStore = defineStore('logs', () => {
  const serverId = ref<string | null>(null);
  const lines = ref<LogLine[]>([]);
  const loading = ref(false);
  const loadingMore = ref(false);
  const filtering = ref(false);
  const error = ref('');
  const nextCursor = ref<string | null>(null);
  const buffer = ref<LogLine[]>([]);
  const paused = ref(false);
  const droppedCount = ref(0);

  let generation = 0;
  let loadController: AbortController | null = null;
  let olderController: AbortController | null = null;
  let filterController: AbortController | null = null;
  let sourcesSupported = true;

  async function requestLogs(
    id: string,
    params: {
      limit?: number;
      before?: string;
      levels?: LogLevel[];
      sources?: LogSource[];
      search?: string;
    },
    signal: AbortSignal,
  ) {
    const withSources = sourcesSupported && params.sources?.length ? params.sources : undefined;
    try {
      return await api.logs(id, { ...params, sources: withSources }, signal);
    } catch (err) {
      if (
        withSources &&
        err instanceof ApiError &&
        (err.status === 400 || err.status === 422)
      ) {
        // Older backends may reject the undocumented `sources` query. Retry the
        // documented level/search filters; client-side source filtering still applies.
        sourcesSupported = false;
        return await api.logs(id, { ...params, sources: undefined }, signal);
      }
      throw err;
    }
  }

  const lineCount = computed(() => lines.value.length);

  function cap() {
    if (lines.value.length > MAX_LINES) {
      const overflow = lines.value.length - MAX_LINES;
      lines.value.splice(0, overflow);
      droppedCount.value += overflow;
    }
  }

  function addLine(line: LogLine) {
    if (!isLogLine(line)) return;
    if (paused.value) {
      buffer.value.push(line);
      if (buffer.value.length > 500) {
        buffer.value.shift();
        droppedCount.value += 1;
      }
      return;
    }
    if (lines.value.some((item) => item.id === line.id)) return;
    lines.value.push(line);
    cap();
  }

  function resume() {
    paused.value = false;
    if (buffer.value.length) {
      lines.value = mergeById(lines.value, buffer.value);
      buffer.value = [];
      cap();
    }
  }

  function pause() {
    paused.value = true;
  }

  function cancelRequests() {
    loadController?.abort();
    olderController?.abort();
    filterController?.abort();
    loadController = null;
    olderController = null;
    filterController = null;
  }

  async function load(id: string, limit = 250): Promise<void> {
    generation += 1;
    const requestGeneration = generation;
    cancelRequests();
    serverId.value = id;
    loading.value = true;
    error.value = '';
    buffer.value = [];
    lines.value = [];
    droppedCount.value = 0;
    nextCursor.value = null;
    loadController = new AbortController();
    const controller = loadController;
    try {
      const result = await api.logs(id, { limit }, controller.signal);
      if (requestGeneration !== generation || serverId.value !== id) return;
      lines.value = mergeById(result.items, lines.value).slice(-MAX_LINES);
      nextCursor.value = result.nextCursor;
    } catch (err) {
      if (isAbortError(err)) return;
      if (requestGeneration !== generation || serverId.value !== id) return;
      error.value = humanizeError(err, t('stores.logs.loadHistory'));
      throw err;
    } finally {
      if (requestGeneration === generation && serverId.value === id) loading.value = false;
    }
  }

  /**
   * Fetch a server-filtered slice and merge it into the live buffer. This lets
   * operators reach older matching lines without replacing the SSE tail. If a
   * backend ignores `sources`, the client-side filter still applies.
   */
  async function loadFiltered(filters: LogFilters, limit = 250): Promise<void> {
    const id = serverId.value;
    if (!id) return;
    const requestGeneration = generation;
    filterController?.abort();
    filterController = new AbortController();
    const controller = filterController;
    filtering.value = true;
    try {
      const result = await requestLogs(
        id,
        {
          limit,
          levels: filters.levels,
          sources: filters.sources,
          search: filters.search,
        },
        controller.signal,
      );
      if (requestGeneration !== generation || serverId.value !== id) return;
      lines.value = mergeById(lines.value, result.items).slice(-MAX_LINES);
    } catch (err) {
      if (!isAbortError(err) && requestGeneration === generation) {
        // Filter enrichment is best-effort; do not replace the console with an error banner.
      }
    } finally {
      if (requestGeneration === generation && controller === filterController && serverId.value === id) filtering.value = false;
    }
  }

  async function loadOlder(filters?: LogFilters): Promise<void> {
    const id = serverId.value;
    if (!id || !nextCursor.value || loadingMore.value) return;
    const requestGeneration = generation;
    const cursor = nextCursor.value;
    olderController?.abort();
    olderController = new AbortController();
    const controller = olderController;
    loadingMore.value = true;
    try {
      const result = await requestLogs(
        id,
        {
          limit: 250,
          before: cursor,
          levels: filters?.levels,
          sources: filters?.sources,
          search: filters?.search,
        },
        controller.signal,
      );
      if (requestGeneration !== generation || serverId.value !== id) return;
      lines.value = mergeById(result.items, lines.value).slice(-MAX_LINES);
      nextCursor.value = result.nextCursor;
    } catch (err) {
      if (isAbortError(err)) return;
      if (requestGeneration !== generation) return;
      error.value = humanizeError(err, t('stores.logs.loadOlder'));
    } finally {
      if (requestGeneration === generation && controller === olderController && serverId.value === id) loadingMore.value = false;
    }
  }

  async function runCommand(command: string): Promise<ConsoleResponse> {
    const id = serverId.value;
    if (!id) throw new Error(t('stores.logs.noServer'));
    const result = await api.console(id, command);
    if (serverId.value !== id) return result;
    const known = new Set(lines.value.map((line) => line.id));
    for (const line of result.lines ?? []) {
      if (!known.has(line.id)) {
        lines.value.push(line);
        known.add(line.id);
      }
    }
    cap();
    return result;
  }

  async function clearHistory(): Promise<void> {
    const id = serverId.value;
    if (!id) return;
    await api.clearLogs(id);
    if (serverId.value !== id) return;
    lines.value = [];
    buffer.value = [];
    droppedCount.value = 0;
    nextCursor.value = null;
  }

  function appendLocal(line: LogLine) {
    lines.value.push(line);
    cap();
  }

  function reset() {
    generation += 1;
    cancelRequests();
    serverId.value = null;
    lines.value = [];
    buffer.value = [];
    error.value = '';
    loading.value = false;
    loadingMore.value = false;
    filtering.value = false;
    sourcesSupported = true;
    nextCursor.value = null;
    paused.value = false;
    droppedCount.value = 0;
  }

  return {
    serverId,
    lines,
    loading,
    loadingMore,
    filtering,
    error,
    nextCursor,
    buffer,
    paused,
    droppedCount,
    lineCount,
    cap,
    addLine,
    pause,
    resume,
    load,
    loadFiltered,
    loadOlder,
    runCommand,
    clearHistory,
    appendLocal,
    reset,
  };
});