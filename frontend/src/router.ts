import { createRouter, createWebHistory, type RouteRecordRaw } from 'vue-router';
import { useAuthStore } from '@/stores/auth';
import { useServersStore } from '@/stores/servers';
import { i18n } from '@/i18n';

declare module 'vue-router' {
  interface RouteMeta {
    titleKey?: string;
    section?: string;
    public?: boolean;
  }
}

const sections = ['dashboard', 'console', 'players', 'mods', 'config', 'backups', 'settings'] as const;

const routes: RouteRecordRaw[] = [
  {
    path: '/login',
    name: 'login',
    component: () => import('@/views/LoginView.vue'),
    meta: { titleKey: 'router.signIn', public: true },
  },
  {
    path: '/setup',
    name: 'setup',
    component: () => import('@/views/SetupView.vue'),
    meta: { titleKey: 'router.createPanel', public: true },
  },
  {
    path: '/',
    component: () => import('@/components/layout/AppShell.vue'),
    children: [
      {
        path: '',
        name: 'home',
        component: () => import('@/views/HomeView.vue'),
        meta: { titleKey: 'router.dashboard' },
      },
      {
        path: 'servers/:id',
        redirect: (to) => ({ path: `/servers/${to.params.id}/dashboard` }),
      },
      {
        path: 'servers/:id/dashboard',
        name: 'dashboard',
        component: () => import('@/views/DashboardView.vue'),
        meta: { titleKey: 'router.dashboard', section: 'dashboard' },
      },
      {
        path: 'servers/:id/console',
        name: 'console',
        component: () => import('@/views/ConsoleView.vue'),
        meta: { titleKey: 'router.console', section: 'console' },
      },
      {
        path: 'servers/:id/players',
        name: 'players',
        component: () => import('@/views/PlayersView.vue'),
        meta: { titleKey: 'router.players', section: 'players' },
      },
      {
        path: 'servers/:id/mods',
        name: 'mods',
        component: () => import('@/views/ModsView.vue'),
        meta: { titleKey: 'router.mods', section: 'mods' },
      },
      {
        path: 'servers/:id/config',
        name: 'config',
        component: () => import('@/views/ConfigView.vue'),
        meta: { titleKey: 'router.configuration', section: 'config' },
      },
      {
        path: 'servers/:id/backups',
        name: 'backups',
        component: () => import('@/views/BackupsView.vue'),
        meta: { titleKey: 'router.backups', section: 'backups' },
      },
      {
        path: 'servers/:id/settings',
        name: 'server-settings',
        component: () => import('@/views/ServerSettingsView.vue'),
        meta: { titleKey: 'router.serverSettings', section: 'settings' },
      },
      {
        path: 'welcome',
        name: 'welcome',
        component: () => import('@/views/WelcomeView.vue'),
        meta: { titleKey: 'router.welcome', section: 'welcome' },
      },
      {
        path: 'system',
        name: 'system',
        component: () => import('@/views/SystemView.vue'),
        meta: { titleKey: 'router.system', section: 'system' },
      },
      {
        path: ':pathMatch(.*)*',
        name: 'not-found',
        component: () => import('@/views/NotFoundView.vue'),
        meta: { titleKey: 'router.blockedRoad' },
      },
    ],
  },
];

export const router = createRouter({
  history: createWebHistory(),
  routes,
  scrollBehavior(to, from, savedPosition) {
    if (savedPosition) return savedPosition;
    if (to.path !== from.path) return { top: 0, behavior: 'smooth' };
    return undefined;
  },
});

function serverSectionPath(serverId: string, section: string): string {
  return `/servers/${serverId}/${section}`;
}

router.beforeEach(async (to) => {
  const auth = useAuthStore();
  await auth.initialize();

  if (auth.needsSetup) {
    return to.name === 'setup' ? true : { name: 'setup' };
  }

  if (to.name === 'setup') {
    return { name: auth.isAuthenticated ? 'home' : 'login' };
  }

  if (!auth.isAuthenticated) {
    if (to.name === 'login') return true;
    return { name: 'login', query: to.fullPath !== '/' ? { redirect: to.fullPath } : undefined };
  }

  if (to.name === 'login') return { name: 'home' };

  const servers = useServersStore();
  try {
    await servers.loadServers();
  } catch {
    // Let pages render their own connection error state.
  }

  if (to.name === 'welcome') {
    const id = servers.currentId ?? servers.items[0]?.id;
    return id ? { path: serverSectionPath(id, 'dashboard') } : true;
  }

  if (to.name === 'home') {
    const id = servers.currentId;
    return id ? { path: serverSectionPath(id, 'dashboard') } : { name: 'welcome' };
  }

  if (to.name === 'dashboard' || to.name === 'console' || to.name === 'players' || to.name === 'mods' || to.name === 'config' || to.name === 'backups' || to.name === 'server-settings') {
    const id = to.params.id as string;
    const exists = servers.items.some((server) => server.id === id);
    if (!exists) {
      if (servers.items.length > 0) {
        return { path: serverSectionPath(servers.items[0].id, String(to.meta.section ?? 'dashboard')) };
      }
      return { name: 'welcome' };
    }
  }

  return true;
});

router.afterEach((to) => {
  const key = to.meta.titleKey ?? (to.name === 'not-found' ? 'router.blockedRoad' : undefined);
  const title = key ? i18n.global.t(key as never) : i18n.global.t('app.spiffoPanel');
  document.title = i18n.global.t('app.documentTitle', {
    title,
    panel: i18n.global.t('app.spiffoPanel'),
  });
});

export { sections };