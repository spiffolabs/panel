import { defineStore } from 'pinia';
import { ref } from 'vue';
import type { AuditEvent, Backup, GlobalEventType } from '@/types/api';
import type { StreamStatus } from '@/composables/useEventStream';
import { useUiStore } from '@/stores/ui';
import { i18n } from '@/i18n';

const t = i18n.global.t;

export interface ActivityEntry {
  id: string;
  ts: string;
  title: string;
  detail: string;
  kind: 'server' | 'backup' | 'alert' | 'audit' | 'info';
  severity: 'info' | 'warning' | 'critical';
  serverId?: string;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null;
}

const KNOWN_ACTIONS = new Set([
  'server.start',
  'server.stop',
  'server.restart',
  'server.save',
  'server.create',
  'server.delete',
  'server.update',
  'server.broadcast',
  'server.console',
  'backup.create',
  'backup.restore',
  'backup.restore.complete',
  'backup.delete',
  'backup.failed',
  'backup.settings',
  'config.update',
  'config.update_raw',
  'logs.clear',
  'mods.add',
  'mods.remove',
  'mods.reorder',
  'mods.enable',
  'mods.disable',
  'mods.refresh',
  'player.action',
  'player.ban',
  'player.unban',
  'player.kick',
  'player.whitelist_add',
  'player.whitelist_remove',
  'player.make_admin',
  'player.remove_admin',
  'auth.setup',
  'auth.login',
  'auth.logout',
  'settings.update',
  'broadcast.send',
  'console.command',
  'console.clear',
]);

const ACTION_ALIASES: Record<string, string> = {
  'backup.restore.complete': 'backup.restore',
  'backup.completed': 'backup.restore',
};

function humanizeAction(action: string): string {
  const key = ACTION_ALIASES[action] ?? action;
  if (KNOWN_ACTIONS.has(action)) {
    return t(`stores.events.actions.${key}` as never);
  }
  return action.replaceAll('.', ' ').replace(/^\w/, (c) => c.toUpperCase());
}

export const useEventsStore = defineStore('events', () => {
  const status = ref<StreamStatus>('idle');
  const activity = ref<ActivityEntry[]>([]);
  const serverRevision = ref(0);
  const backupRevision = ref(0);
  const alertRevision = ref(0);
  const lastBackup = ref<Backup | null>(null);
  const connectedAt = ref<number | null>(null);
  const lastEventAt = ref<string | null>(null);
  const seeded = ref(false);
  const ui = useUiStore();

  function pushActivity(entry: ActivityEntry) {
    activity.value = [entry, ...activity.value].slice(0, 60);
  }

  function seedFromAudit(events: AuditEvent[]) {
    if (seeded.value) return;
    const mapped = events.map<ActivityEntry>((event) => ({
      id: `audit-${event.id}`,
      ts: event.ts,
      title: humanizeAction(event.action),
      detail: event.details || `${event.actor} · ${event.target}`,
      kind: 'audit',
      severity: 'info',
    }));
    activity.value = [...activity.value, ...mapped].slice(0, 60);
    seeded.value = true;
  }

  function setStatus(next: StreamStatus) {
    status.value = next;
    if (next === 'connected') connectedAt.value = Date.now();
  }

  function handle(type: GlobalEventType, payload: unknown) {
    lastEventAt.value = new Date().toISOString();
    if (type === 'server.updated') {
      serverRevision.value += 1;
      const name = isRecord(payload) && typeof payload.name === 'string' ? payload.name : t('common.server');
      pushActivity({
        id: `srv-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
        ts: new Date().toISOString(),
        title: t('stores.events.serverStateChanged'),
        detail: t('stores.events.serverStateDetail', { name }),
        kind: 'server',
        severity: 'info',
        serverId: isRecord(payload) && typeof payload.id === 'string' ? payload.id : undefined,
      });
      return;
    }
    if (type === 'backup.updated') {
      backupRevision.value += 1;
      const backup = payload as Backup;
      lastBackup.value = backup;
      if (backup?.status === 'completed') {
        pushActivity({
          id: `bak-${backup.id}`,
          ts: backup.completedAt ?? new Date().toISOString(),
          title: t('stores.events.backupCompleted'),
          detail: `${backup.label} · ${backup.fileName}`,
          kind: 'backup',
          severity: 'info',
          serverId: backup.serverId,
        });
        ui.success(t('stores.events.backupCompleteToast'), t('stores.events.backupReadyMessage', { label: backup.label }));
      } else if (backup?.status === 'failed') {
        pushActivity({
          id: `bak-fail-${backup.id}`,
          ts: new Date().toISOString(),
          title: t('stores.events.backupFailed'),
          detail: backup.error ?? backup.label,
          kind: 'backup',
          severity: 'critical',
          serverId: backup.serverId,
        });
        ui.error(t('stores.events.backupFailed'), backup.error || t('stores.events.backupFailedMessage'));
      }
      return;
    }
    if (type === 'alert') {
      alertRevision.value += 1;
      const alert = payload as { title?: string; message?: string; severity?: string; serverId?: string };
      const severity =
        alert?.severity === 'critical' ? 'critical' : alert?.severity === 'warning' ? 'warning' : 'info';
      pushActivity({
        id: `alert-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
        ts: new Date().toISOString(),
        title: alert?.title || t('stores.events.newAlert'),
        detail: alert?.message || t('stores.events.newAlertDetail'),
        kind: 'alert',
        severity,
        serverId: alert?.serverId,
      });
      if (severity === 'critical') ui.warning(alert?.title || t('stores.events.criticalAlert'), alert?.message);
      return;
    }
    if (type === 'event') {
      const record = isRecord(payload) ? payload : {};
      const title =
        (typeof record.message === 'string' && record.message) ||
        (typeof record.title === 'string' && record.title) ||
        (typeof record.action === 'string' && humanizeAction(record.action)) ||
        t('stores.events.panelActivity');
      const detail =
        (typeof record.actor === 'string' && typeof record.target === 'string'
          ? `${record.actor} → ${record.target}`
          : undefined) ||
        (typeof record.details === 'string' ? record.details : t('stores.events.liveEventReceived'));
      pushActivity({
        id: `evt-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
        ts: new Date().toISOString(),
        title,
        detail,
        kind: 'info',
        severity: 'info',
        serverId: typeof record.serverId === 'string' ? record.serverId : undefined,
      });
    }
  }

  function setLastEventAt(value: number | null) {
    lastEventAt.value = value ? new Date(value).toISOString() : null;
  }

  function clear() {
    activity.value = [];
    seeded.value = false;
    status.value = 'idle';
    connectedAt.value = null;
    lastEventAt.value = null;
  }

  return {
    status,
    activity,
    serverRevision,
    backupRevision,
    alertRevision,
    lastBackup,
    connectedAt,
    lastEventAt,
    setStatus,
    setLastEventAt,
    handle,
    seedFromAudit,
    clear,
  };
});

export { humanizeAction };