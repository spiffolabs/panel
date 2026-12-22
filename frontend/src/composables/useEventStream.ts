import { onScopeDispose, ref, type Ref } from 'vue';

export type StreamStatus = 'idle' | 'connecting' | 'connected' | 'reconnecting' | 'offline';

interface UseEventStreamOptions {
  url: () => string | null | Promise<string | null>;
  events: string[];
  handlers: Record<string, (payload: unknown, envelope: { type: string; ts: string }) => void>;
  onStatus?: (status: StreamStatus) => void;
  onOpen?: () => void;
  autoReconnect?: boolean;
}

export interface EventStreamHandle {
  status: Ref<StreamStatus>;
  attempts: Ref<number>;
  lastEventAt: Ref<number | null>;
  connect: () => void;
  disconnect: () => void;
  retryNow: () => void;
}

const MAX_BACKOFF = 15000;
const DEDUPE_TTL_MS = 45_000;
const DEDUPE_LIMIT = 256;

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null;
}

function payloadHash(payload: unknown): string {
  let source = '';
  try {
    source = JSON.stringify(payload) ?? '';
  } catch {
    source = String(payload);
  }
  let hash = 2166136261;
  for (let index = 0; index < source.length; index += 1) {
    hash ^= source.charCodeAt(index);
    hash = Math.imul(hash, 16777619);
  }
  return (hash >>> 0).toString(36);
}

export function useEventStream(options: UseEventStreamOptions): EventStreamHandle {
  const status = ref<StreamStatus>('idle');
  const attempts = ref(0);
  const lastEventAt = ref<number | null>(null);
  let source: EventSource | null = null;
  let connectSeq = 0;
  let retryTimer: number | undefined;
  let closedByUser = false;
  let listeners: Array<{ type: string; handler: EventListener }> = [];
  const seen = new Map<string, number>();
  const recentlySeenPayloads = new Map<string, number>();
  const knownEvents = new Set(options.events.filter((type) => type !== 'ping'));

  function setStatus(next: StreamStatus) {
    status.value = next;
    options.onStatus?.(next);
  }

  function clearTimer() {
    if (retryTimer) window.clearTimeout(retryTimer);
    retryTimer = undefined;
  }

  function disposeSource() {
    listeners.forEach(({ type, handler }) => source?.removeEventListener(type, handler));
    listeners = [];
    if (source) {
      source.onopen = null;
      source.onerror = null;
      source.onmessage = null;
      source.close();
      source = null;
    }
  }

  function pruneDedupe(now: number) {
    for (const [key, timestamp] of seen) {
      if (now - timestamp > DEDUPE_TTL_MS) seen.delete(key);
      else break;
    }
    for (const [key, timestamp] of recentlySeenPayloads) {
      if (now - timestamp > 3000) recentlySeenPayloads.delete(key);
      else break;
    }
    while (seen.size > DEDUPE_LIMIT) {
      const oldest = seen.keys().next().value;
      if (typeof oldest === 'string') seen.delete(oldest);
      else break;
    }
    while (recentlySeenPayloads.size > DEDUPE_LIMIT) {
      const oldest = recentlySeenPayloads.keys().next().value;
      if (typeof oldest === 'string') recentlySeenPayloads.delete(oldest);
      else break;
    }
  }

  /**
   * Accept both transport shapes:
   *  - named SSE events: `event: backup.updated\ndata: {...payload...}\n\n`
   *  - unnamed frames:   `data: {"type":"backup.updated","payload":{},"ts":"..."}\n\n`
   * Envelopes around named payloads are also accepted. Frames are deduplicated so
   * a backend that emits both shapes cannot double-apply an update.
   */
  function ingest(namedType: string | null, rawData: unknown) {
    if (typeof rawData !== 'string' || rawData.length === 0) return;
    let parsed: unknown;
    try {
      parsed = JSON.parse(rawData);
    } catch {
      // Ignore non-JSON frames; never surface raw transport data as an event.
      return;
    }
    if (!isRecord(parsed)) return;

    let type = namedType;
    let payload: unknown = parsed;
    let ts = new Date().toISOString();

    const hasEnvelope =
      typeof parsed.type === 'string' &&
      Object.prototype.hasOwnProperty.call(parsed, 'payload') &&
      parsed.payload !== undefined;

    if (hasEnvelope) {
      type = parsed.type as string;
      payload = parsed.payload;
      if (typeof parsed.ts === 'string') ts = parsed.ts;
    } else if (namedType === null) {
      // Some streams use unnamed frames with the bare event payload. This is only
      // unambiguous for a single-event stream (for example the log tail).
      if (options.events.length === 1) type = options.events[0];
      else return;
    }

    if (!type || !knownEvents.has(type)) return;
    if (payload === undefined || payload === null) return;

    const now = Date.now();
    pruneDedupe(now);
    const hash = payloadHash(payload);
    const fingerprint = `${type}:${ts}:${hash}`;
    const payloadFingerprint = `${type}:${hash}`;
    // Suppress exact transport duplicates and the same payload arriving once as
    // an unnamed envelope and once as a named event with a separately stamped ts.
    if (seen.has(fingerprint) || recentlySeenPayloads.has(payloadFingerprint)) return;
    seen.set(fingerprint, now);
    recentlySeenPayloads.set(payloadFingerprint, now);

    lastEventAt.value = now;
    options.handlers[type]?.(payload, { type, ts });
  }

  function scheduleReconnect() {
    if (closedByUser || options.autoReconnect === false) {
      setStatus('offline');
      return;
    }
    attempts.value += 1;
    const base = Math.min(MAX_BACKOFF, 1000 * 2 ** Math.min(attempts.value - 1, 4));
    const jitter = Math.round(base * 0.2 * Math.random());
    setStatus('reconnecting');
    clearTimer();
    retryTimer = window.setTimeout(() => connect(), base + jitter);
  }

  function openSource(target: string) {
    try {
      source = new EventSource(target);
    } catch {
      scheduleReconnect();
      return;
    }

    source.onopen = () => {
      attempts.value = 0;
      setStatus('connected');
      options.onOpen?.();
    };

    source.onerror = () => {
      disposeSource();
      scheduleReconnect();
    };

    // Real backend currently emits unnamed `data:` frames carrying the envelope.
    source.onmessage = (event: MessageEvent) => ingest(null, event.data);

    for (const type of options.events) {
      if (type === 'ping') continue;
      const handler = ((event: MessageEvent) => ingest(type, event.data)) as EventListener;
      source.addEventListener(type, handler);
      listeners.push({ type, handler });
    }

    const pingHandler = (() => {
      lastEventAt.value = Date.now();
    }) as EventListener;
    source.addEventListener('ping', pingHandler);
    listeners.push({ type: 'ping', handler: pingHandler });
  }

  function connect() {
    closedByUser = false;
    const seq = ++connectSeq;
    clearTimer();
    disposeSource();
    setStatus(attempts.value > 0 ? 'reconnecting' : 'connecting');

    let pending: string | null | Promise<string | null>;
    try {
      pending = options.url();
    } catch {
      if (seq === connectSeq) scheduleReconnect();
      return;
    }
    Promise.resolve(pending)
      .then((target) => {
        if (closedByUser || seq !== connectSeq) return;
        if (!target) {
          setStatus('idle');
          return;
        }
        openSource(target);
      })
      .catch(() => {
        if (!closedByUser && seq === connectSeq) scheduleReconnect();
      });
  }

  function disconnect() {
    closedByUser = true;
    connectSeq += 1;
    clearTimer();
    disposeSource();
    setStatus('idle');
  }

  function retryNow() {
    attempts.value = 0;
    connect();
  }

  function onOnline() {
    if (closedByUser) return;
    if (status.value === 'offline' || status.value === 'reconnecting') {
      attempts.value = 0;
      connect();
    }
  }

  window.addEventListener('online', onOnline);

  onScopeDispose(() => {
    window.removeEventListener('online', onOnline);
    disconnect();
  });

  return { status, attempts, lastEventAt, connect, disconnect, retryNow };
}