import { getDisplayTimezone } from '@/lib/timezone';
import { getLocale, i18n } from '@/i18n';

const t = i18n.global.t;
const BYTE_UNIT_KEYS = ['units.byte', 'units.kb', 'units.mb', 'units.gb', 'units.tb'] as const;

function intlLocale(): string {
  return getLocale() === 'ru' ? 'ru-RU' : 'en-US';
}

function timeZoneOption(): { timeZone?: string } {
  const timeZone = getDisplayTimezone();
  return timeZone ? { timeZone } : {};
}

export function formatBytes(bytes: number | null | undefined, digits = 1): string {
  if (bytes === null || bytes === undefined || !Number.isFinite(bytes)) return '—';
  if (bytes <= 0) return `0 ${t('units.byte')}`;
  const exponent = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), BYTE_UNIT_KEYS.length - 1);
  const value = bytes / 1024 ** exponent;
  const decimals = value >= 100 || exponent === 0 ? 0 : digits;
  return `${value.toFixed(decimals)} ${t(BYTE_UNIT_KEYS[exponent])}`;
}

export function formatNumber(value: number | null | undefined): string {
  if (value === null || value === undefined || !Number.isFinite(value)) return '—';
  return new Intl.NumberFormat(intlLocale()).format(value);
}

export function formatCompact(value: number | null | undefined): string {
  if (value === null || value === undefined || !Number.isFinite(value)) return '—';
  return new Intl.NumberFormat(intlLocale(), { notation: 'compact', maximumFractionDigits: 1 }).format(value);
}

export function formatPercent(value: number | null | undefined, digits = 0): string {
  if (value === null || value === undefined || !Number.isFinite(value)) return '—';
  return `${value.toFixed(digits)}%`;
}

export function formatDuration(seconds: number | null | undefined): string {
  if (seconds === null || seconds === undefined || !Number.isFinite(seconds) || seconds < 0) return '—';
  if (seconds < 60) return t('time.secondsShort', { n: Math.round(seconds) });
  const days = Math.floor(seconds / 86400);
  const hours = Math.floor((seconds % 86400) / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  if (days > 0) return t('time.daysHours', { d: days, h: hours });
  if (hours > 0) return t('time.hoursMinutes', { h: hours, m: minutes });
  return t('time.minutesOnly', { m: minutes });
}

export function formatUptime(seconds: number | null | undefined): string {
  if (seconds === null || seconds === undefined || !Number.isFinite(seconds) || seconds < 0) return '—';
  const days = Math.floor(seconds / 86400);
  const hours = Math.floor((seconds % 86400) / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  if (days > 0) return t('time.daysHoursPadded', { d: days, h: String(hours).padStart(2, '0') });
  return t('time.hoursMinutesPadded', {
    h: String(hours).padStart(2, '0'),
    m: String(minutes).padStart(2, '0'),
  });
}

export function formatPlaytime(seconds: number | null | undefined): string {
  if (seconds === null || seconds === undefined || !Number.isFinite(seconds) || seconds <= 0) return '—';
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  if (hours >= 100) return t('time.hoursOnly', { h: formatNumber(hours) });
  if (hours > 0) return t('time.hoursMinutes', { h: hours, m: minutes });
  return t('time.minutesOnly', { m: minutes });
}

export function formatRelative(input: string | Date | null | undefined): string {
  if (!input) return t('common.never');
  const date = input instanceof Date ? input : new Date(input);
  if (Number.isNaN(date.getTime())) return t('common.unknown');
  const diff = Math.round((Date.now() - date.getTime()) / 1000);
  if (diff < 0) {
    const future = Math.abs(diff);
    if (future < 90) return t('time.inAMoment');
    if (future < 3600) return t('time.inMinutes', { n: Math.round(future / 60) });
    if (future < 86400) return t('time.inHours', { n: Math.round(future / 3600) });
    return t('time.inDays', { n: Math.round(future / 86400) });
  }
  if (diff < 45) return t('time.justNow');
  if (diff < 3600) return t('time.minutesAgo', { n: Math.floor(diff / 60) });
  if (diff < 86400) return t('time.hoursAgo', { n: Math.floor(diff / 3600) });
  if (diff < 86400 * 7) return t('time.daysAgo', { n: Math.floor(diff / 86400) });
  return new Intl.DateTimeFormat(intlLocale(), { month: 'short', day: 'numeric', ...timeZoneOption() }).format(date);
}

export function formatDate(input: string | Date | null | undefined): string {
  if (!input) return '—';
  const date = input instanceof Date ? input : new Date(input);
  if (Number.isNaN(date.getTime())) return '—';
  return new Intl.DateTimeFormat(intlLocale(), {
    month: 'short',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
    hour12: false,
    ...timeZoneOption(),
  }).format(date);
}

export function formatDateFull(input: string | Date | null | undefined): string {
  if (!input) return '—';
  const date = input instanceof Date ? input : new Date(input);
  if (Number.isNaN(date.getTime())) return '—';
  return new Intl.DateTimeFormat(intlLocale(), {
    year: 'numeric',
    month: 'short',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
    hour12: false,
    ...timeZoneOption(),
  }).format(date);
}

export function formatClock(input: string | Date | null | undefined): string {
  if (!input) return '--:--:--';
  const date = input instanceof Date ? input : new Date(input);
  if (Number.isNaN(date.getTime())) return '--:--:--';
  return new Intl.DateTimeFormat(intlLocale(), {
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
    hour12: false,
    ...timeZoneOption(),
  }).format(date);
}

export function formatSchedule(dailyAt: string | null | undefined): string {
  if (!dailyAt) return '—';
  return t('time.utcSuffix', { time: dailyAt });
}

export function capitalize(value: string): string {
  if (!value) return value;
  return value.charAt(0).toUpperCase() + value.slice(1);
}

export function initials(name: string): string {
  const parts = name
    .replace(/[^\p{L}\p{N} _.-]/gu, '')
    .split(/[\s_.-]+/)
    .filter(Boolean);
  if (parts.length === 0) return '??';
  if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase();
  return `${parts[0][0]}${parts[parts.length - 1][0]}`.toUpperCase();
}

export function shortId(id: string | null | undefined, length = 8): string {
  if (!id) return '—';
  return id.length > length ? id.slice(0, length) : id;
}

export function pct(value: number, total: number): number {
  if (!Number.isFinite(value) || !Number.isFinite(total) || total <= 0) return 0;
  return Math.min(100, Math.max(0, (value / total) * 100));
}

export function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

export function pluralize(count: number, singular: string, plural = `${singular}s`): string {
  return `${formatNumber(count)} ${count === 1 ? singular : plural}`;
}

export function truncate(value: string, length: number): string {
  if (value.length <= length) return value;
  return `${value.slice(0, length - 1)}…`;
}

export function hostFromUrl(value: string): string {
  try {
    return new URL(value).host;
  } catch {
    return value;
  }
}

export function escapeHtml(value: string): string {
  return value
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;')
    .replaceAll("'", '&#039;');
}