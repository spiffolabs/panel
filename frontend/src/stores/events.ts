import { defineStore } from 'pinia';
import { ref } from 'vue';
import type { AuditEvent, Backup, GlobalEventType } from '@/types/api';
import type { StreamStatus } from '@/composables/useEventStream';
import { useUiStore } from '@/stores/ui';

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

function humanizeAction(action: string): string {
  const map: Record<string, string> = {
    'server.start': 'Server started',
    'server.stop': 'Server stopped',
    'server.restart': 'Server restarted',
    'server.save': 'World saved',
    'server.create': 'Server created',
    'server.delete': 'Server deleted',
    'server.update': 'Server settings updated',
    'backup.create': 'Backup created',
    'backup.restore': 'Backup restored',
    'backup.delete': 'Backup deleted',
    'config.update': 'Configuration saved',
    'mods.add': 'Mods added',
    'mods.remove': 'Mod removed',
    'mods.reorder': 'Mod order updated',
    'player.ban': 'Player banned',
    'player.unban': 'Player unbanned',
    'player.kick': 'Player kicked',
    'player.whitelist_add': 'Player whitelisted',
    'player.whitelist_remove': 'Whitelist entry removed',
    'player.make_admin': 'Admin access granted',
    'player.remove_admin': 'Admin access removed',
    'auth.login': 'Admin signed in',
    'auth.logout': 'Admin signed out',
    'settings.update': 'Panel settings updated',
    'broadcast.send': 'Broadcast sent',
    'console.command': 'Console command',
  };
  return map[action] ?? action.replaceAll('.', ' ').replace(/^\w/, (c) => c.toUpperCase());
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
      const name = isRecord(payload) && typeof payload.name === 'string' ? payload.name : 'Server';
      pushActivity({
        id: `srv-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
        ts: new Date().toISOString(),
        title: 'Server state changed',
        detail: `${name} reported a new status.`,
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
          title: 'Backup completed',
          detail: `${backup.label} · ${backup.fileName}`,
          kind: 'backup',
          severity: 'info',
          serverId: backup.serverId,
        });
        ui.success('Backup complete', `${backup.label} is ready to download.`);
      } else if (backup?.status === 'failed') {
        pushActivity({
          id: `bak-fail-${backup.id}`,
          ts: new Date().toISOString(),
          title: 'Backup failed',
          detail: backup.error ?? backup.label,
          kind: 'backup',
          severity: 'critical',
          serverId: backup.serverId,
        });
        ui.error('Backup failed', backup.error || 'The archive could not be written.');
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
        title: alert?.title || 'New alert',
        detail: alert?.message || 'The panel reported a new alert.',
        kind: 'alert',
        severity,
        serverId: alert?.serverId,
      });
      if (severity === 'critical') ui.warning(alert?.title || 'Critical alert', alert?.message);
      return;
    }
    if (type === 'event') {
      const record = isRecord(payload) ? payload : {};
      const title =
        (typeof record.message === 'string' && record.message) ||
        (typeof record.title === 'string' && record.title) ||
        (typeof record.action === 'string' && humanizeAction(record.action)) ||
        'Panel activity';
      const detail =
        (typeof record.actor === 'string' && typeof record.target === 'string'
          ? `${record.actor} → ${record.target}`
          : undefined) ||
        (typeof record.details === 'string' ? record.details : 'Live event received.');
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