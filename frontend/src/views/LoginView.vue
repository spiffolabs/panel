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
const runtime = computed(() => auth.health?.runtime ?? '—');
const version = computed(() => auth.health?.version ?? '0.1.0');
const uptime = computed(() => formatUptime(auth.health?.uptimeSec));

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
    const redirect =
      typeof route.query.redirect === 'string' && route.query.redirect.startsWith('/')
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
  <div class="relative min-h-screen overflow-hidden bg-bg">
    <div
      class="pointer-events-none absolute inset-y-0 left-0 hidden w-[44%] border-r border-blood/15 blood-hatch lg:block"
      aria-hidden="true"
    />
    <div
      class="pointer-events-none absolute -left-40 top-1/4 h-[460px] w-[460px] rounded-full bg-blood/[0.08] blur-3xl"
      aria-hidden="true"
    />

    <div class="relative mx-auto flex min-h-screen w-full max-w-[1240px] flex-col px-5 sm:px-8">
      <header class="flex h-16 shrink-0 items-center justify-between border-b border-line/70">
        <SpiffoWordmark tagline />
        <div class="flex items-center gap-3">
          <LocaleSwitcher />
          <span class="hidden font-mono text-[12px] text-faint sm:inline">v{{ version }}</span>
        </div>
      </header>

      <div class="grid flex-1 items-center gap-10 py-10 lg:grid-cols-[1.06fr_0.94fr] lg:gap-16 lg:py-14">
        <section class="relative order-2 lg:order-1">
          <div class="mb-5 flex items-center gap-3">
            <span class="section-marker" aria-hidden="true" />
            <p class="eyebrow text-blood-hi">{{ t('login.eyebrow') }}</p>
          </div>

          <h1 class="max-w-xl text-[clamp(2.5rem,5vw,4.4rem)] font-semibold leading-[0.98] tracking-[-0.04em] text-ink">
            {{ t('login.heroLine1') }}<br />
            {{ t('login.heroLine2') }}<br />
            <span class="relative inline-block text-blood-hi">
              {{ t('login.heroLine3') }}
              <span class="absolute -bottom-1 left-0 h-[3px] w-[min(100%,320px)] stripe-accent opacity-70" />
            </span>
          </h1>

          <p class="mt-6 max-w-lg text-[15px] leading-relaxed text-muted sm:text-[16px]">
            {{ t('login.description') }}
          </p>

          <ul class="mt-7 grid max-w-lg grid-cols-1 gap-2.5 text-[14px] text-muted sm:grid-cols-2">
            <li v-for="key in ['login.featureRcon', 'login.featureArchives', 'login.featureIni', 'login.featureCloud']" :key="key" class="flex items-center gap-2.5">
              <span class="flex h-5 w-5 shrink-0 items-center justify-center rounded-full border border-blood/40 bg-blood/10 text-blood-hi">
                <Check :size="12" :stroke-width="2.2" />
              </span>
              {{ t(key as never) }}
            </li>
          </ul>

          <div class="mt-8 max-w-lg overflow-hidden rounded-lg border border-line bg-panel/70">
            <div class="flex items-center justify-between border-b border-line/80 px-4 py-2.5">
              <span class="flex items-center gap-2 font-mono text-[12px] font-semibold tracking-[0.04em] text-muted">
                <Signal :size="13" class="text-blood-hi" />
                {{ t('login.ribbonTitle') }}
              </span>
              <span class="font-mono text-[12px] text-faint">/api/v1/health</span>
            </div>
            <dl class="grid grid-cols-2 divide-x divide-y divide-line/70 sm:grid-cols-4 sm:divide-y-0">
              <div class="px-4 py-3">
                <dt class="font-mono text-[12px] text-faint">{{ t('login.statusApi') }}</dt>
                <dd class="mt-1 flex items-center gap-1.5 font-mono text-[14px]" :class="apiOnline ? 'text-lime' : 'text-blood-hi'">
                  <span class="h-1.5 w-1.5 rounded-full" :class="apiOnline ? 'bg-lime' : 'bg-blood-hi'" />
                  {{ apiOnline ? t('login.statusOk') : t('login.statusDown') }}
                </dd>
              </div>
              <div class="px-4 py-3">
                <dt class="font-mono text-[12px] text-faint">{{ t('login.statusRuntime') }}</dt>
                <dd class="mt-1 font-mono text-[14px] text-ink">{{ runtime }}</dd>
              </div>
              <div class="px-4 py-3">
                <dt class="font-mono text-[12px] text-faint">{{ t('login.statusBuild') }}</dt>
                <dd class="mt-1 font-mono text-[14px] text-ink">{{ version }}</dd>
              </div>
              <div class="px-4 py-3">
                <dt class="font-mono text-[12px] text-faint">{{ t('login.statusUptime') }}</dt>
                <dd class="mt-1 flex items-center gap-1.5 font-mono text-[14px] text-ink">
                  <Clock :size="12" class="text-faint" />
                  {{ uptime }}
                </dd>
              </div>
            </dl>
          </div>

          <p class="mt-5 font-mono text-[12px] tracking-[0.02em] text-faint">
            {{ t('login.tagline') }}
          </p>
        </section>

        <section class="relative order-1 w-full justify-self-center lg:order-2 lg:max-w-[480px]">
          <div class="operational-header">
            <span class="control-rail control-rail-blood hidden animate-rail-draw sm:block" aria-hidden="true" />
            <div class="p-6 sm:p-8 sm:pl-9">
              <div class="flex items-center justify-between gap-3">
                <p class="eyebrow text-blood-hi">{{ t('login.adminAccess') }}</p>
                <span class="flex h-10 w-10 items-center justify-center rounded-md border border-line bg-inset text-blood-hi">
                  <LockKeyhole :size="18" />
                </span>
              </div>
              <h2 class="mt-3 text-[26px] font-semibold leading-[1.15] tracking-[-0.025em] text-ink sm:text-[28px]">
                {{ t('login.heading') }}
              </h2>
              <p class="mt-2.5 text-[14px] leading-relaxed text-muted sm:text-[15px]">
                {{ t('login.signInDescription') }}
              </p>

              <div
                v-if="errorMessage"
                class="incident-band mt-5 flex animate-incident-in items-start gap-2.5 px-3.5 py-3 text-[14px] leading-relaxed text-blood-hi"
                role="alert"
              >
                <AlertCircle :size="17" class="mt-0.5 shrink-0" />
                <span>{{ errorMessage }}</span>
              </div>

              <form class="mt-6 space-y-5" @submit.prevent="submit">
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

                <div class="flex flex-wrap items-center justify-between gap-x-3 gap-y-1.5 pt-0.5">
                  <span
                    v-if="cooldown > 0"
                    class="flex items-center gap-2 font-mono text-[13px] text-blood-hi"
                    role="status"
                  >
                    <Clock :size="14" />
                    {{ t('login.retryIn', { s: cooldown }) }}
                  </span>
                  <span v-else class="flex min-w-0 items-center gap-2 font-mono text-[12px] text-faint">
                    <ShieldCheck :size="14" />
                    {{ t('login.rateLimited') }}
                  </span>
                  <span class="shrink-0 whitespace-nowrap font-mono text-[12px] text-faint">JWT / HS256</span>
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
                    <ArrowRight :size="17" />
                  </template>
                </Button>
              </form>

              <div class="mt-6 flex items-center justify-between gap-3 border-t border-line/70 pt-4 font-mono text-[12px] text-faint">
                <span class="flex items-center gap-2">
                  <span class="h-1.5 w-1.5 rounded-full" :class="apiOnline ? 'bg-lime' : 'bg-blood-hi'" aria-hidden="true" />
                  {{ apiOnline ? t('login.apiOnline') : t('login.apiUnreachable') }}
                </span>
                <span class="hidden sm:inline">{{ t('login.selfHosted') }}</span>
              </div>
            </div>
          </div>
        </section>
      </div>
    </div>
  </div>
</template>
