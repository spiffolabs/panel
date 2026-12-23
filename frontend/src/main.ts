import { createApp } from 'vue';
import { createPinia } from 'pinia';
import '@fontsource-variable/inter';
import '@fontsource-variable/space-grotesk';
import '@fontsource-variable/jetbrains-mono';
import './style.css';
import App from './App.vue';
import { i18n } from './i18n';
import { router } from './router';
import { useAuthStore } from '@/stores/auth';
import { useUiStore } from '@/stores/ui';
import { useEventsStore } from '@/stores/events';
import { useServersStore } from '@/stores/servers';
import { useLogsStore } from '@/stores/logs';
import { useDashboardStore } from '@/stores/dashboard';

async function bootstrap() {
  if (import.meta.env.DEV && import.meta.env.VITE_MOCK === '1') {
    const { installMockApi } = await import('./mocks');
    installMockApi();
  }

  const app = createApp(App);
  const pinia = createPinia();
  app.use(pinia);
  app.use(i18n);
  app.use(router);

  const auth = useAuthStore(pinia);
  const ui = useUiStore(pinia);
  let unauthorizedHandled = false;

  window.addEventListener('spiffo:unauthorized', () => {
    auth.clearSession();
    if (unauthorizedHandled) return;
    unauthorizedHandled = true;
    useEventsStore(pinia).clear();
    useServersStore(pinia).reset();
    useLogsStore(pinia).reset();
    useDashboardStore(pinia).reset();
    ui.warning(i18n.global.t('stores.auth.sessionExpiredTitle'), i18n.global.t('stores.auth.sessionExpiredMessage'));
    if (router.currentRoute.value.name !== 'login') {
      void router.replace({ name: 'login' });
    }
    window.setTimeout(() => {
      unauthorizedHandled = false;
    }, 2500);
  });

  await router.isReady();
  app.mount('#app');
}

void bootstrap();