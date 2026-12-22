import { defineStore } from 'pinia';
import { computed, ref } from 'vue';
import { api, ApiError, humanizeError } from '@/lib/api';
import { getToken, setToken } from '@/lib/session';
import { isValidTimezone, setDisplayTimezone } from '@/lib/timezone';
import type { Health, SetupPayload, User } from '@/types/api';
import { i18n } from '@/i18n';

const t = i18n.global.t;

export const useAuthStore = defineStore('auth', () => {
  const user = ref<User | null>(null);
  const token = ref<string | null>(getToken());
  const health = ref<Health | null>(null);
  const needsSetup = ref(false);
  const initialized = ref(false);
  const loading = ref(false);
  const error = ref('');
  const retryAfter = ref<number | null>(null);
  const panelName = ref('Spiffo Panel');
  const timezone = ref('UTC');
  const panelIdentityLoaded = ref(false);

  const isAuthenticated = computed(() => Boolean(token.value && user.value));

  let initPromise: Promise<void> | null = null;

  function setSession(nextToken: string, nextUser: User) {
    token.value = nextToken;
    user.value = nextUser;
    setToken(nextToken);
  }

  function clearSession() {
    token.value = null;
    user.value = null;
    panelIdentityLoaded.value = false;
    panelName.value = 'Spiffo Panel';
    timezone.value = 'UTC';
    setDisplayTimezone(undefined);
    setToken(null);
  }

  function setPanelIdentity(nextPanelName?: string, nextTimezone?: string) {
    if (nextPanelName?.trim()) panelName.value = nextPanelName.trim();
    if (nextTimezone) timezone.value = nextTimezone;
    const formatterZone = nextTimezone || timezone.value;
    setDisplayTimezone(isValidTimezone(formatterZone) ? formatterZone : undefined);
  }

  async function loadPanelIdentity(force = false): Promise<void> {
    if (panelIdentityLoaded.value && !force) return;
    try {
      const settings = await api.settings();
      setPanelIdentity(settings.panelName, settings.timezone);
      panelIdentityLoaded.value = true;
    } catch {
      // Branding/timezone are cosmetic; never block a session on this request.
    }
  }

  async function loadHealth() {
    try {
      health.value = await api.health();
    } catch {
      health.value = null;
    }
  }

  async function initialize(force = false): Promise<void> {
    if (initialized.value && !force) return;
    if (initPromise && !force) return initPromise;

    initPromise = (async () => {
      loading.value = true;
      const setupReq = api
        .setupStatus()
        .then((result) => {
          needsSetup.value = result.needsSetup;
        })
        .catch(() => {
          needsSetup.value = false;
        });
      const healthReq = loadHealth();
      await Promise.allSettled([setupReq, healthReq]);

      if (token.value && needsSetup.value === false) {
        try {
          const result = await api.me();
          user.value = result.user;
        } catch (err) {
          if (err instanceof ApiError && err.status === 401) {
            clearSession();
          } else if (!(err instanceof ApiError && err.status === 401)) {
            // Keep the token on transient network errors so a retry can succeed.
            user.value = null;
          }
        }
      } else if (needsSetup.value) {
        user.value = null;
      }

      initialized.value = true;
      loading.value = false;
    })();

    try {
      await initPromise;
    } finally {
      initPromise = null;
    }
  }

  async function login(username: string, password: string): Promise<void> {
    loading.value = true;
    error.value = '';
    retryAfter.value = null;
    try {
      const result = await api.login(username.trim(), password);
      setSession(result.token, result.user);
      needsSetup.value = false;
    } catch (err) {
      error.value = humanizeError(err, t('stores.auth.loginFallback'));
      if (err instanceof ApiError) {
        retryAfter.value = err.code === 'RATE_LIMITED' ? (err.retryAfter ?? 30) : err.retryAfter;
      }
      throw err;
    } finally {
      loading.value = false;
    }
  }

  async function setup(payload: SetupPayload): Promise<void> {
    loading.value = true;
    error.value = '';
    try {
      const result = await api.setup(payload);
      setSession(result.token, result.user);
      setPanelIdentity(payload.panelName || 'Spiffo Panel');
      needsSetup.value = false;
    } catch (err) {
      error.value = humanizeError(err, t('stores.auth.setupFallback'));
      throw err;
    } finally {
      loading.value = false;
    }
  }

  async function logout(): Promise<void> {
    try {
      if (token.value) await api.logout();
    } catch {
      /* logout is best-effort; local session always clears */
    } finally {
      clearSession();
      error.value = '';
    }
  }

  function onUnauthorized() {
    clearSession();
  }

  return {
    user,
    token,
    health,
    needsSetup,
    initialized,
    loading,
    error,
    retryAfter,
    panelName,
    timezone,
    panelIdentityLoaded,
    isAuthenticated,
    initialize,
    login,
    setup,
    logout,
    clearSession,
    onUnauthorized,
    loadHealth,
    setPanelIdentity,
    loadPanelIdentity,
  };
});