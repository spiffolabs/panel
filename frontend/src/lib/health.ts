import { i18n } from '@/i18n';
import type { HealthCheck } from '@/types/api';

const t = i18n.global.t;

const KNOWN_LABELS = new Set(['container', 'rcon', 'save', 'disk', 'backups', 'steam']);

export function healthCheckLabel(check: Pick<HealthCheck, 'key' | 'label'>): string {
  if (!KNOWN_LABELS.has(check.key)) return check.label;
  return t(`health.labels.${check.key}` as never);
}

export function healthCheckMessage(check: Pick<HealthCheck, 'key' | 'message'>): string {
  const message = check.message?.trim() ?? '';
  if (!message) return message;
  let match: RegExpMatchArray | null;

  if ((match = message.match(/^Running \((.+)\)$/))) {
    return t('health.messages.running', { uptime: match[1] });
  }
  if (message === 'Container is stopped') return t('health.messages.containerStopped');
  if (message === 'Authenticated and responsive') return t('health.messages.rconReady');
  if (message === 'RCON timed out') return t('health.messages.rconTimeout');
  if (message === 'Server is stopped') return t('health.messages.serverStopped');
  if (message === 'Save pipeline ready (save-before-stop enforced)') {
    return t('health.messages.saveReady');
  }
  if ((match = message.match(/^([\d.,]+) GB free on panel volume$/))) {
    return t('health.messages.freeOnVolume', { free: match[1] });
  }
  if ((match = message.match(/^Last backup (.+)$/))) {
    return t('health.messages.lastBackup', { uptime: match[1] });
  }
  if (message === 'No completed backups yet') return t('health.messages.noBackups');
  if (message === 'Steam API key configured') return t('health.messages.steamConfigured');
  if (message === 'No Steam API key; workshop search is disabled') {
    return t('health.messages.steamMissing');
  }

  // Mock runtime / fixture messages.
  if ((match = message.match(/^(.+) is stopped\.$/))) {
    return t('health.messages.stoppedMock', { container: match[1] });
  }
  if (message === 'Offline with the server.') return t('health.messages.offlineWithServer');
  if (message === 'Last save is intact.') return t('health.messages.lastSaveIntact');
  if ((match = message.match(/^([\d.,]+) GB volume mounted\.$/))) {
    return t('health.messages.volumeMounted', { size: match[1] });
  }
  if (message === 'Auto-backup armed.') return t('health.messages.autoBackupArmed');
  if (message === 'Auto-backup is off.') return t('health.messages.autoBackupOff');
  if (message === 'Workshop metadata available.') return t('health.messages.workshopAvailable');
  if (message === 'No API key configured.') return t('health.messages.noApiKey');
  if ((match = message.match(/^Up (.+) · healthy$/))) {
    return t('health.messages.upHealthy', { uptime: match[1] });
  }
  if (message === 'Answering commands.') return t('health.messages.answering');
  if ((match = message.match(/^Saved (.+) ago\.$/))) {
    return t('health.messages.savedAgo', { time: match[1] });
  }
  if ((match = message.match(/^([\d.,]+) of ([\d.,]+) GB used\.$/))) {
    return t('health.messages.usedOf', { used: match[1], total: match[2] });
  }
  if ((match = message.match(/^Last archive (.+) ago\.$/))) {
    return t('health.messages.lastArchive', { time: match[1] });
  }
  if (message === 'Workshop metadata cached.') return t('health.messages.workshopCached');
  if (message === 'No Steam API key configured.') return t('health.messages.noSteamKey');

  return check.message;
}
