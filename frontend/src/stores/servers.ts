import { defineStore } from 'pinia';
import { computed, ref } from 'vue';
import { api, humanizeError, isAbortError } from '@/lib/api';
import { getStoredServerId, setStoredServerId } from '@/lib/session';
import { i18n } from '@/i18n';
import type {
  ActionResponse,
  CreateServer,
  HealthCheck,
  Server,
  ServerAction,
  Stats,
  UpdateServer,
} from '@/types/api';

const t = i18n.global.t;

export const useServersStore = defineStore('servers', () => {
  const items = ref<Server[]>([]);
  const currentId = ref<string | null>(getStoredServerId());
  const stats = ref<Stats | null>(null);
  const health = ref<HealthCheck[]>([]);
  const loading = ref(false);
  const detailLoading = ref(false);
  const error = ref('');
  const actionLoading = ref<ServerAction | null>(null);
  const lastLoadedAt = ref<number | null>(null);

  let pollTimer: number | undefined;
  let detailGeneration = 0;
  let listGeneration = 0;
  let detailController: AbortController | null = null;
  let listController: AbortController | null = null;

  const current = computed<Server | null>(
    () => items.value.find((server) => server.id === currentId.value) ?? null,
  );

  const hasServers = computed(() => items.value.length > 0);

  function applyServer(server: Server) {
    const index = items.value.findIndex((item) => item.id === server.id);
    if (index >= 0) items.value[index] = server;
    else items.value.push(server);
  }

  function clearDetail() {
    detailGeneration += 1;
    detailController?.abort();
    detailController = null;
    stats.value = null;
    health.value = [];
    lastLoadedAt.value = null;
  }

  async function loadServers(force = false): Promise<Server[]> {
    if (!force && items.value.length > 0) return items.value;
    const request = ++listGeneration;
    listController?.abort();
    listController = new AbortController();
    loading.value = true;
    error.value = '';
    try {
      const result = await api.servers(listController.signal);
      if (request !== listGeneration) return items.value;
      items.value = result.items;
      if (!currentId.value || !items.value.some((server) => server.id === currentId.value)) {
        currentId.value = items.value[0]?.id ?? null;
        setStoredServerId(currentId.value);
        clearDetail();
      }
      return items.value;
    } catch (err) {
      if (isAbortError(err)) return items.value;
      if (request === listGeneration) error.value = humanizeError(err, t('stores.servers.loadServers'));
      throw err;
    } finally {
      if (request === listGeneration) loading.value = false;
    }
  }

  async function loadDetail(id: string, quiet = false): Promise<void> {
    if (currentId.value !== id) return;
    const request = ++detailGeneration;
    detailController?.abort();
    detailController = new AbortController();
    if (!quiet) detailLoading.value = true;
    try {
      const detail = await api.server(id, detailController.signal);
      if (request !== detailGeneration || currentId.value !== id) return;
      applyServer(detail.server);
      stats.value = detail.stats;
      health.value = detail.health;
      lastLoadedAt.value = Date.now();
      error.value = '';
    } catch (err) {
      if (isAbortError(err)) return;
      if (request !== detailGeneration || currentId.value !== id) return;
      if (!quiet) {
        error.value = humanizeError(err, t('stores.servers.loadServer'));
        throw err;
      }
    } finally {
      if (request === detailGeneration) detailLoading.value = false;
    }
  }

  async function selectServer(id: string): Promise<void> {
    if (currentId.value === id) {
      await loadDetail(id, true);
      return;
    }
    const previous = currentId.value;
    currentId.value = id;
    clearDetail();
    setStoredServerId(id);
    try {
      await loadDetail(id);
    } catch (err) {
      currentId.value = previous;
      setStoredServerId(previous);
      clearDetail();
      if (previous) await loadDetail(previous, true).catch(() => undefined);
      throw err;
    }
  }

  async function syncFromRoute(id: string): Promise<void> {
    if (items.value.length === 0) await loadServers();
    if (!items.value.some((server) => server.id === id)) return;
    if (currentId.value !== id) {
      currentId.value = id;
      clearDetail();
      setStoredServerId(id);
    }
    await loadDetail(id, Boolean(stats.value));
  }

  async function act(action: ServerAction): Promise<ActionResponse> {
    const id = currentId.value;
    if (!id) throw new Error(t('stores.servers.noServerSelected'));
    actionLoading.value = action;
    error.value = '';
    try {
      const response = await api.serverAction(id, action);
      applyServer(response.server);
      if (currentId.value === id) await loadDetail(id, true);
      return response;
    } catch (err) {
      error.value = humanizeError(err, t('stores.servers.actionFallback', { action: t(`stores.servers.actionNames.${action}` as never) }));
      throw err;
    } finally {
      actionLoading.value = null;
    }
  }

  async function create(payload: CreateServer): Promise<Server> {
    const server = await api.createServer(payload);
    items.value.push(server);
    currentId.value = server.id;
    clearDetail();
    setStoredServerId(server.id);
    await loadDetail(server.id).catch(() => undefined);
    return server;
  }

  async function update(id: string, payload: UpdateServer): Promise<Server> {
    const server = await api.updateServer(id, payload);
    applyServer(server);
    if (currentId.value === id) await loadDetail(id, true);
    return server;
  }

  async function remove(id: string, force = false): Promise<void> {
    await api.deleteServer(id, force);
    items.value = items.value.filter((server) => server.id !== id);
    if (currentId.value === id) {
      currentId.value = items.value[0]?.id ?? null;
      setStoredServerId(currentId.value);
      clearDetail();
      if (currentId.value) await loadDetail(currentId.value, true);
    }
  }

  function startPolling() {
    stopPolling();
    pollTimer = window.setInterval(() => {
      if (document.visibilityState === 'visible' && currentId.value) {
        void loadDetail(currentId.value, true);
      }
    }, 20000);
  }

  function stopPolling() {
    if (pollTimer) window.clearInterval(pollTimer);
    pollTimer = undefined;
  }

  function reset() {
    stopPolling();
    listGeneration += 1;
    listController?.abort();
    clearDetail();
    items.value = [];
    currentId.value = null;
    stats.value = null;
    health.value = [];
    error.value = '';
    loading.value = false;
    detailLoading.value = false;
    actionLoading.value = null;
    lastLoadedAt.value = null;
  }

  return {
    items,
    currentId,
    current,
    stats,
    health,
    loading,
    detailLoading,
    error,
    actionLoading,
    lastLoadedAt,
    hasServers,
    loadServers,
    loadDetail,
    selectServer,
    syncFromRoute,
    act,
    create,
    update,
    remove,
    startPolling,
    stopPolling,
    reset,
  };
});