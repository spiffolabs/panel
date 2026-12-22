<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { useI18n } from 'vue-i18n';
import {
  AlertCircle,
  ArrowRight,
  Check,
  Clock,
  LockKeyhole,
  ShieldCheck,
  Signal,
} from 'lucide-vue-next';
import SpiffoMark from '@/components/brand/SpiffoMark.vue';
import SpiffoWordmark from '@/components/brand/SpiffoWordmark.vue';
import Input from '@/components/ui/Input.vue';
import Button from '@/components/ui/Button.vue';
import LocaleSwitcher from '@/components/ui/LocaleSwitcher.vue';
import { useAuthStore } from '@/stores/auth';
import { formatUptime } from '@/lib/format';

const auth = useAuthStore();
const router = useRouter();
const route = useRoute();
const { t } = useI18n();

const username = ref('');
const password = ref('');
const cooldown = ref(0);
let countdownTimer: number | undefined;

const apiOnline = computed(() => Boolean(auth.health));
const errorMessage = computed(() => auth.error);
const runtime = computed(() => auth.health?.runtime?.toUpperCase() ?? '—');
const version = computed(() => auth.health?.version ?? '—');
const uptime = computed(() =>
  auth.health ? formatUptime(auth.health.uptimeSec) : t('login.offline'),
);

function startCooldown(seconds: number) {
  cooldown.value = Math.max(1, Math.round(seconds));
  window.clearInterval(countdownTimer);
  countdownTimer = window.setInterval(() => {
    cooldown.value = Math.max(0, cooldown.value - 1);
    if (cooldown.value === 0) window.clearInterval(countdownTimer);
  }, 1000);
}

async function submit() {
  if (cooldown.value > 0 || auth.loading) return;
  try {
    await auth.login(username.value, password.value);
    const redirect = typeof route.query.redirect === 'string' && route.query.redirect.startsWith('/')
      ? route.query.redirect
      : '/';
    await router.replace(redirect);
  } catch {
    if (auth.retryAfter) startCooldown(auth.retryAfter);
  }
}

onMounted(() => {
  void auth.loadHealth();
});

onBeforeUnmount(() => {
  window.clearInterval(countdownTimer);
});
</script>

<template>
  <div class="relative min-h-screen overflow-hidden">
    <div
      class="pointer-events-none absolute inset-0 opacity-60"
      style="background-image: radial-gradient(ellipse 50% 60% at 18% 35%, rgba(255,107,44,0.1), transparent 70%), radial-gradient(ellipse 40% 50% at 85% 85%, rgba(90,215,232,0.05), transparent 70%)"
      aria-hidden="true"
    />
    <div class="pointer-events-none absolute inset-0 halftone opacity-[0.18]" aria-hidden="true" />
    <SpiffoMark
      :size="620"
      class="pointer-events-none absolute -right-44 top-20 hidden opacity-[0.045] sm:block sm:-right-32 lg:opacity-[0.06]"
      aria-hidden="true"
    />

    <div class="relative mx-auto flex min-h-screen w-full max-w-[1180px] flex-col px-5 sm:px-8">
      <header class="flex h-16 shrink-0 items-center justify-between border-b border-line/60">
        <SpiffoWordmark tagline />
        <div class="flex items-center gap-3">
          <span
            class="hidden items-center gap-1.5 font-mono text-[9px] uppercase tracking-[0.16em] sm:flex"
            :class="apiOnline ? 'text-lime' : 'text-red'"
          >
            <span class="relative flex h-1.5 w-1.5">
              <span
                v-if="apiOnline"
                class="absolute inset-0 animate-pulse-ring rounded-full bg-lime"
              />
              <span class="relative h-1.5 w-1.5 rounded-full" :class="apiOnline ? 'bg-lime' : 'bg-red'" />
            </span>
            {{ apiOnline ? t('login.apiOnline') : t('login.apiUnreachable') }}
          </span>
          <LocaleSwitcher />
          <span class="h-4 w-px bg-line" />
          <span class="font-mono text-[9px] uppercase tracking-[0.14em] text-faint">
            v{{ version }}
          </span>
        </div>
      </header>

      <div class="grid flex-1 items-center gap-10 py-10 lg:grid-cols-[1.08fr_0.92fr] lg:gap-16 lg:py-12">
        <section class="relative order-2 lg:order-1">
          <div class="mb-5 flex items-center gap-2.5">
            <span class="h-px w-7 bg-orange" />
            <p class="eyebrow text-orange/90">{{ t('login.eyebrow') }}</p>
          </div>

          <h1 class="max-w-xl text-[clamp(2.7rem,5.4vw,4.75rem)] font-semibold leading-[0.94] tracking-[-0.045em] text-ink">
            {{ t('login.heroLine1') }}<br />
            {{ t('login.heroLine2') }}<br />
            <span class="relative inline-block text-orange">
              {{ t('login.heroLine3') }}
              <span class="absolute -bottom-1 left-0 h-[3px] w-[min(100%,300px)] stripe-accent opacity-60" />
            </span>
          </h1>

          <p class="mt-6 max-w-md text-[13.5px] leading-relaxed text-muted">
            {{ t('login.description') }}
          </p>

          <ul class="mt-7 grid max-w-md grid-cols-1 gap-2.5 text-[12px] text-muted sm:grid-cols-2">
            <li class="flex items-center gap-2">
              <Check :size="12" class="text-lime" />
              {{ t('login.featureRcon') }}
            </li>
            <li class="flex items-center gap-2">
              <Check :size="12" class="text-lime" />
              {{ t('login.featureArchives') }}
            </li>
            <li class="flex items-center gap-2">
              <Check :size="12" class="text-lime" />
              {{ t('login.featureIni') }}
            </li>
            <li class="flex items-center gap-2">
              <Check :size="12" class="text-lime" />
              {{ t('login.featureCloud') }}
            </li>
          </ul>

          <div class="mt-9 max-w-md overflow-hidden rounded-md border border-line bg-panel/60">
            <div class="flex items-center justify-between border-b border-line/70 px-3 py-2">
              <span class="flex items-center gap-1.5 font-mono text-[9px] uppercase tracking-[0.15em] text-faint">
                <Signal :size="10" class="text-cyan" />
                {{ t('login.ribbonTitle') }}
              </span>
              <span class="font-mono text-[8px] uppercase tracking-widest text-faint">/api/v1/health</span>
            </div>
            <dl class="grid grid-cols-2 divide-x divide-y divide-line/60 sm:grid-cols-4 sm:divide-y-0">
              <div class="px-3 py-2.5">
                <dt class="font-mono text-[8px] uppercase tracking-widest text-faint">{{ t('login.statusApi') }}</dt>
                <dd
                  class="mt-1 flex items-center gap-1.5 font-mono text-[11px]"
                  :class="apiOnline ? 'text-lime' : 'text-red'"
                >
                  <span class="h-1 w-1 rounded-full" :class="apiOnline ? 'bg-lime' : 'bg-red'" />
                  {{ apiOnline ? t('login.statusOk') : t('login.statusDown') }}
                </dd>
              </div>
              <div class="px-3 py-2.5">
                <dt class="font-mono text-[8px] uppercase tracking-widest text-faint">{{ t('login.statusRuntime') }}</dt>
                <dd class="mt-1 font-mono text-[11px] text-ink">{{ runtime }}</dd>
              </div>
              <div class="px-3 py-2.5">
                <dt class="font-mono text-[8px] uppercase tracking-widest text-faint">{{ t('login.statusBuild') }}</dt>
                <dd class="mt-1 font-mono text-[11px] text-ink">{{ version }}</dd>
              </div>
              <div class="px-3 py-2.5">
                <dt class="font-mono text-[8px] uppercase tracking-widest text-faint">{{ t('login.statusUptime') }}</dt>
                <dd class="mt-1 flex items-center gap-1 font-mono text-[11px] text-ink">
                  <Clock :size="9" class="text-faint" />
                  {{ uptime }}
                </dd>
              </div>
            </dl>
          </div>

          <p class="mt-5 font-mono text-[9px] uppercase tracking-[0.16em] text-faint">
            {{ t('login.tagline') }}
          </p>
        </section>

        <section class="relative order-1 w-full lg:order-2">
          <div class="pointer-events-none absolute -inset-4 rounded-xl bg-orange/[0.025] blur-xl" />
          <div class="relative overflow-hidden rounded-lg border border-linehi bg-[#0f1713]/95 shadow-lift backdrop-blur">
            <div class="h-px bg-gradient-to-r from-transparent via-orange/70 to-transparent" />
            <div class="p-6 sm:p-7">
              <div class="flex items-center justify-between">
                <p class="eyebrow text-orange/90">{{ t('login.adminAccess') }}</p>
                <span class="flex h-7 w-7 items-center justify-center rounded border border-line bg-elev text-faint">
                  <LockKeyhole :size="13" />
                </span>
              </div>
              <h2 class="mt-2 text-[24px] font-semibold tracking-[-0.025em] text-ink">
                {{ t('login.heading') }}
              </h2>
              <p class="mt-1.5 text-[12px] leading-relaxed text-muted">
                {{ t('login.signInDescription') }}
              </p>

              <div
                v-if="errorMessage"
                class="mt-5 flex items-start gap-2 rounded border border-red/30 bg-red/[0.07] px-3 py-2.5 text-[11.5px] leading-relaxed text-red"
                role="alert"
              >
                <AlertCircle :size="14" class="mt-0.5 shrink-0" />
                <span>{{ errorMessage }}</span>
              </div>

              <form class="mt-6 space-y-4" @submit.prevent="submit">
                <Input
                  v-model="username"
                  :label="t('login.username')"
                  :placeholder="t('login.usernamePlaceholder')"
                  autocomplete="username"
                  data-autofocus
                  required
                />
                <Input
                  v-model="password"
                  :label="t('login.password')"
                  type="password"
                  placeholder="••••••••••••"
                  autocomplete="current-password"
                  revealable
                  required
                />

                <div class="flex items-center justify-between gap-3 pt-0.5">
                  <span
                    v-if="cooldown > 0"
                    class="flex items-center gap-1.5 font-mono text-[10px] text-amber"
                    role="status"
                  >
                    <Clock :size="11" />
                    {{ t('login.retryIn', { s: cooldown }) }}
                  </span>
                  <span v-else class="flex items-center gap-1.5 font-mono text-[9px] uppercase tracking-wider text-faint">
                    <ShieldCheck :size="11" />
                    {{ t('login.rateLimited') }}
                  </span>
                  <span class="font-mono text-[9px] uppercase tracking-wider text-faint">JWT / HS256</span>
                </div>

                <Button
                  type="submit"
                  variant="primary"
                  size="lg"
                  block
                  :loading="auth.loading"
                  :disabled="cooldown > 0"
                >
                  {{ cooldown > 0 ? t('login.lockedForMoment') : t('login.openPanel') }}
                  <template #trailing>
                    <ArrowRight :size="15" />
                  </template>
                </Button>
              </form>

              <div class="mt-6 flex items-center justify-between border-t border-line/70 pt-4">
                <span class="font-mono text-[9px] uppercase tracking-wider text-faint">
                  {{ t('login.selfHosted') }}
                </span>
                <span class="font-mono text-[9px] uppercase tracking-wider text-faint">
                  v{{ version }}
                </span>
              </div>
            </div>
          </div>

          <p class="mt-4 px-1 text-[10px] leading-relaxed text-faint">
            {{ t('login.firstRunHint') }}
          </p>
        </section>
      </div>
    </div>
  </div>
</template>