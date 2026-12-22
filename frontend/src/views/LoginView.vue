<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { useI18n } from 'vue-i18n';
import { AlertCircle, ArrowRight, Clock } from 'lucide-vue-next';
import SpiffoWordmark from '@/components/brand/SpiffoWordmark.vue';
import Input from '@/components/ui/Input.vue';
import Button from '@/components/ui/Button.vue';
import LocaleSwitcher from '@/components/ui/LocaleSwitcher.vue';
import { useAuthStore } from '@/stores/auth';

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
  <div class="relative flex min-h-screen flex-col bg-bg px-4 py-4">
    <header class="flex items-center justify-between">
      <SpiffoWordmark size="sm" />
      <LocaleSwitcher />
    </header>

    <main class="flex flex-1 items-center justify-center py-8">
      <section class="w-full max-w-sm rounded-xl border border-line bg-panel p-6 shadow-card">
        <h1 class="text-[22px] font-semibold tracking-[-0.015em] text-ink">
          {{ t('login.heading') }}
        </h1>

        <div
          v-if="errorMessage"
          class="mt-4 flex items-start gap-2 rounded border border-red/40 bg-red/10 px-3 py-2.5 text-[12px] leading-relaxed text-red-hi"
          role="alert"
        >
          <AlertCircle :size="14" class="mt-0.5 shrink-0" />
          <span>{{ errorMessage }}</span>
        </div>

        <form class="mt-5 space-y-4" @submit.prevent="submit">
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

          <div v-if="cooldown > 0" class="flex items-center gap-1.5 font-mono text-[11px] text-amber" role="status">
            <Clock :size="11" />
            {{ t('login.retryIn', { s: cooldown }) }}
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

        <p class="mt-5 flex items-start gap-2 text-[11px] leading-relaxed text-faint">
          <span
            class="mt-1.5 h-1.5 w-1.5 shrink-0 rounded-full"
            :class="apiOnline ? 'bg-lime' : 'bg-red'"
            aria-hidden="true"
          />
          <span>{{ apiOnline ? t('login.apiOnline') : t('login.apiUnreachable') }}</span>
        </p>
      </section>
    </main>
  </div>
</template>
