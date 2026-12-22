import { defineStore } from 'pinia';
import { computed, ref } from 'vue';
import { api, humanizeError, isAbortError } from '@/lib/api';
import { useEventsStore } from '@/stores/events';
import { i18n } from '@/i18n';
import type {
  Backup,
  BackupsResponse,
  Dashboard,
  DashboardServer,
  HistoryPoint,
  Metrics,
} from '@/types/api';

const t = i18n.global.t;

export const useDashboardStore = defineStore('dashboard', () => {
  const data = ref<Dashboard | null>(null);
  const metrics = ref<Metrics | null>(null);
  const history = ref<HistoryPoint[]>([]);
  const backups = ref<Backup[]>([]);
  const backupRetention = ref<BackupsResponse['retention'] | null>(null);
  const backupsTotalSize = ref(0);
  const loading = ref(false);
  const refreshing = ref(false);
  const error = ref('');
  const serverId = ref<string | null>(null);
  const lastLoadedAt = ref<number | null>(null);
  const events = useEventsStore();
  let loadGeneration = 0;
  let loadController: AbortController | null = null;
  let backupGeneration = 0;
  let backupController: AbortController | null = null;

  const selectedServer = computed<DashboardServer | null>(() => {
    if (!data.value) return null;
    if (!serverId.value) return data.value.servers[0] ?? null;
    return data.value.servers.find((server) => server.id === serverId.value) ?? null;
  });

  const recentBackups = computed(() =>
    [...backups.value]
      .sort((a, b) => new Date(b.createdAt).getTime() - new Date(a.createdAt).getTime())
      .slice(0, 5),
  );

  const cpuSeries = computed(() => history.value.map((point) => point.cpuPercent));
  const memorySeries = computed(() => history.value.map((point) => point.memoryMb));
  const playerSeries = computed(() => history.value.map((point) => point.playersOnline));
  const backupSeries = computed(() =>
    [...backups.value]
      .sort((a, b) => new Date(a.createdAt).getTime() - new Date(b.createdAt).getTime())
      .slice(-14)
      .map((backup) => backup.sizeBytes / (1024 * 1024)),
  );

  async function load(id: string, quiet = false): Promise<void> {
    const changed = serverId.value !== id;
    const request = ++loadGeneration;
    loadController?.abort();
    loadController = new AbortController();
    const signal = loadController.signal;
    serverId.value = id;
    if (changed) {
      data.value = null;
      metrics.value = null;
      history.value = [];
      backups.value = [];
      backupRetention.value = null;
      backupsTotalSize.value = 0;
      loading.value = true;
      refreshing.value = false;
    } else if (!quiet) {
      loading.value = true;
      refreshing.value = false;
    } else {
      refreshing.value = true;
    }
    error.value = '';

    const settled = await Promise.allSettled([
      api.dashboard(signal),
      api.metrics(id, signal),
      api.history(id, '24h', signal),
      api.backups(id, signal),
    ]);

    if (request !== loadGeneration || serverId.value !== id) return;

    const [dashboardResult, metricsResult, historyResult, backupsResult] = settled;

    if (dashboardResult.status === 'fulfilled') {
      data.value = dashboardResult.value;
      events.seedFromAudit(dashboardResult.value.recent);
    } else if (!isAbortError(dashboardResult.reason)) {
      error.value = humanizeError(
        dashboardResult.reason,
        t('stores.dashboard.loadFallback'),
      );
    }

    if (metricsResult.status === 'fulfilled') metrics.value = metricsResult.value;
    if (historyResult.status === 'fulfilled') history.value = historyResult.value.points;
    if (backupsResult.status === 'fulfilled') {
      backups.value = backupsResult.value.items;
      backupRetention.value = backupsResult.value.retention;
      backupsTotalSize.value = backupsResult.value.totalSizeBytes;
    }

    lastLoadedAt.value = Date.now();
    loading.value = false;
    refreshing.value = false;
  }

  async function refreshBackups(id?: string): Promise<void> {
    const target = id ?? serverId.value;
    if (!target || target !== serverId.value) return;
    const request = ++backupGeneration;
    backupController?.abort();
    backupController = new AbortController();
    try {
      const result = await api.backups(target, backupController.signal);
      if (request !== backupGeneration || serverId.value !== target) return;
      backups.value = result.items;
      backupRetention.value = result.retention;
      backupsTotalSize.value = result.totalSizeBytes;
    } catch {
      /* non-critical for the dashboard */
    }
  }

  function reset() {
    loadGeneration += 1;
    backupGeneration += 1;
    loadController?.abort();
    backupController?.abort();
    loadController = null;
    backupController = null;
    data.value = null;
    metrics.value = null;
    history.value = [];
    backups.value = [];
    backupRetention.value = null;
    backupsTotalSize.value = 0;
    error.value = '';
    serverId.value = null;
    loading.value = false;
    refreshing.value = false;
  }

  return {
    data,
    metrics,
    history,
    backups,
    backupRetention,
    backupsTotalSize,
    loading,
    refreshing,
    error,
    serverId,
    lastLoadedAt,
    selectedServer,
    recentBackups,
    cpuSeries,
    memorySeries,
    playerSeries,
    backupSeries,
    load,
    refreshBackups,
    reset,
  };
});