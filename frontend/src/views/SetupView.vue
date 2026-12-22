<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { useRouter } from 'vue-router';
import { useI18n } from 'vue-i18n';
import {
  AlertCircle,
  ArrowRight,
  Check,
  Circle,
  Container,
  HardDrive,
  LockKeyhole,
  ShieldCheck,
  X,
} from 'lucide-vue-next';
import SpiffoMark from '@/components/brand/SpiffoMark.vue';
import SpiffoWordmark from '@/components/brand/SpiffoWordmark.vue';
import Input from '@/components/ui/Input.vue';
import Button from '@/components/ui/Button.vue';
import LocaleSwitcher from '@/components/ui/LocaleSwitcher.vue';
import { useAuthStore } from '@/stores/auth';
import { useUiStore } from '@/stores/ui';

const auth = useAuthStore();
const ui = useUiStore();
const router = useRouter();
const { t } = useI18n();

const panelName = ref('Spiffo Control');
const username = ref('admin');
const password = ref('');
const confirm = ref('');
const touched = ref(false);

const requirements = computed(() => [
  { label: t('setup.requirementLength'), met: password.value.length >= 8, required: true },
  { label: t('setup.requirementCase'), met: /[a-z]/.test(password.value) && /[A-Z]/.test(password.value), required: true },
  { label: t('setup.requirementNumber'), met: /[\d\W]/.test(password.value), required: true },
  { label: t('setup.requirementRecommended'), met: password.value.length >= 12, required: false },
]);

const usernameError = computed(() => {
  if (!username.value.trim()) return touched.value ? t('setup.usernameRequired') : '';
  if (username.value.trim().length < 3) return t('setup.usernameTooShort');
  return '';
});

const passwordError = computed(() => {
  if (!password.value) return touched.value ? t('setup.passwordRequired') : '';
  const missing = requirements.value.filter((item) => item.required && !item.met);
  if (missing.length) return t('setup.passwordMissing', { count: missing.length });
  return '';
});

const confirmError = computed(() => {
  if (!confirm.value) return touched.value ? t('setup.confirmRequired') : '';
  if (confirm.value !== password.value) return t('setup.confirmMismatch');
  return '';
});

const strength = computed(() => requirements.value.filter((item) => item.met).length);
const strengthLabel = computed(() => {
  if (!password.value) return t('setup.strengthWaiting');
  if (strength.value <= 1) return t('setup.strengthWeak');
  if (strength.value === 2) return t('setup.strengthFair');
  if (strength.value === 3) return t('setup.strengthGood');
  return t('setup.strengthStrong');
});
const strengthColor = computed(() => {
  if (strength.value <= 1) return 'bg-red';
  if (strength.value === 2) return 'bg-amber';
  return 'bg-lime';
});

const allRequiredPasswordChecks = computed(
  () => requirements.value.filter((item) => item.required).every((item) => item.met),
);

const canSubmit = computed(
  () =>
    Boolean(username.value.trim().length >= 3) &&
    allRequiredPasswordChecks.value &&
    confirm.value === password.value,
);

async function submit() {
  touched.value = true;
  if (!canSubmit.value || auth.loading) return;
  try {
    await auth.setup({
      panelName: panelName.value.trim() || undefined,
      username: username.value.trim(),
      password: password.value,
    });
    ui.success(t('setup.createdTitle'), t('setup.createdMessage'));
    await router.replace('/');
  } catch {
    /* auth.error is rendered below */
  }
}

onMounted(() => {
  void auth.loadHealth();
});
</script>

<template>
  <div class="relative min-h-screen overflow-hidden">
    <div
      class="pointer-events-none absolute inset-0"
      style="background-image: radial-gradient(ellipse 52% 55% at 12% 28%, rgba(255,107,44,0.1), transparent 70%), radial-gradient(ellipse 40% 40% at 88% 90%, rgba(184,243,74,0.045), transparent 70%)"
      aria-hidden="true"
    />
    <SpiffoMark
      :size="560"
      class="pointer-events-none absolute -left-48 bottom-0 hidden opacity-[0.045] sm:block"
      aria-hidden="true"
    />
    <div class="pointer-events-none absolute inset-0 halftone opacity-[0.16]" aria-hidden="true" />

    <div class="relative mx-auto flex min-h-screen w-full max-w-[1180px] flex-col px-5 sm:px-8">
      <header class="flex h-16 shrink-0 items-center justify-between border-b border-line/60">
        <SpiffoWordmark tagline />
        <div class="flex items-center gap-3">
          <span class="flex items-center gap-2 rounded border border-orange/25 bg-orange/[0.06] px-2.5 py-1">
            <span class="h-1 w-1 animate-pulse-dot rounded-full bg-orange" />
            <span class="font-mono text-[9px] uppercase tracking-[0.16em] text-orange-hi">
              {{ t('setup.firstRunDetected') }}
            </span>
          </span>
          <LocaleSwitcher />
        </div>
      </header>

      <div class="grid flex-1 items-center gap-10 py-10 lg:grid-cols-[1fr_1.04fr] lg:gap-16 lg:py-12">
        <section class="relative order-2 lg:order-1">
          <div class="mb-5 flex items-center gap-2.5">
            <span class="h-px w-7 bg-orange" />
            <p class="eyebrow text-orange/90">{{ t('setup.eyebrow') }}</p>
          </div>
          <h1 class="max-w-lg text-[clamp(2.6rem,5vw,4.4rem)] font-semibold leading-[0.96] tracking-[-0.045em] text-ink">
            {{ t('setup.headingLine1') }}<br />{{ t('setup.headingLine2') }}
          </h1>
          <p class="mt-5 max-w-md text-[13px] leading-relaxed text-muted">
            {{ t('setup.description') }}
          </p>

          <ol class="mt-8 max-w-md space-y-4">
            <li class="flex gap-3">
              <span class="flex h-6 w-6 shrink-0 items-center justify-center rounded border border-orange/30 bg-orange/[0.07] font-mono text-[10px] text-orange">01</span>
              <div>
                <p class="text-[12.5px] font-medium text-ink">{{ t('setup.step1Title') }}</p>
                <p class="mt-0.5 text-[11px] leading-relaxed text-muted">{{ t('setup.step1Description') }}</p>
              </div>
            </li>
            <li class="flex gap-3">
              <span class="flex h-6 w-6 shrink-0 items-center justify-center rounded border border-line bg-panel font-mono text-[10px] text-muted">02</span>
              <div>
                <p class="text-[12.5px] font-medium text-ink">{{ t('setup.step2Title') }}</p>
                <p class="mt-0.5 text-[11px] leading-relaxed text-muted">{{ t('setup.step2Description') }}</p>
              </div>
            </li>
            <li class="flex gap-3">
              <span class="flex h-6 w-6 shrink-0 items-center justify-center rounded border border-line bg-panel font-mono text-[10px] text-muted">03</span>
              <div>
                <p class="text-[12.5px] font-medium text-ink">{{ t('setup.step3Title') }}</p>
                <p class="mt-0.5 text-[11px] leading-relaxed text-muted">{{ t('setup.step3Description') }}</p>
              </div>
            </li>
          </ol>

          <div class="mt-8 grid max-w-md grid-cols-2 gap-2">
            <div class="rounded border border-line bg-panel/60 px-3 py-2.5">
              <p class="font-mono text-[8px] uppercase tracking-widest text-faint">{{ t('setup.runtimeDetected') }}</p>
              <p class="mt-1 flex items-center gap-1.5 font-mono text-[11px] uppercase text-ink">
                <Container :size="11" class="text-cyan" />
                {{ auth.health?.runtime ?? t('setup.runtimeUnknown') }}
              </p>
            </div>
            <div class="rounded border border-line bg-panel/60 px-3 py-2.5">
              <p class="font-mono text-[8px] uppercase tracking-widest text-faint">{{ t('setup.dataDirectory') }}</p>
              <p class="mt-1 flex items-center gap-1.5 font-mono text-[11px] text-ink">
                <HardDrive :size="11" class="text-faint" />
                /data
              </p>
            </div>
          </div>

          <p class="mt-5 flex items-center gap-1.5 font-mono text-[9px] uppercase tracking-[0.15em] text-faint">
            <LockKeyhole :size="10" />
            {{ t('setup.setupCloses') }}
          </p>
        </section>

        <section class="relative order-1 w-full lg:order-2">
          <div class="pointer-events-none absolute -inset-4 rounded-xl bg-orange/[0.025] blur-xl" />
          <div class="relative overflow-hidden rounded-lg border border-linehi bg-[#0f1713]/95 shadow-lift backdrop-blur">
            <div class="h-px bg-gradient-to-r from-transparent via-orange/70 to-transparent" />
            <div class="p-6 sm:p-7">
              <div class="flex items-center justify-between">
                <p class="eyebrow text-orange/90">{{ t('setup.panelIdentity') }}</p>
                <span class="rounded border border-line bg-elev px-1.5 py-0.5 font-mono text-[8px] uppercase tracking-wider text-faint">
                  {{ t('setup.stepCounter') }}
                </span>
              </div>
              <h2 class="mt-2 text-[24px] font-semibold tracking-[-0.025em] text-ink">
                {{ t('setup.heading') }}
              </h2>
              <p class="mt-1.5 text-[12px] leading-relaxed text-muted">
                {{ t('setup.credentialsWarning') }}
              </p>

              <div
                v-if="auth.error"
                class="mt-5 flex items-start gap-2 rounded border border-red/30 bg-red/[0.07] px-3 py-2.5 text-[11.5px] leading-relaxed text-red"
                role="alert"
              >
                <AlertCircle :size="14" class="mt-0.5 shrink-0" />
                <span>{{ auth.error }}</span>
              </div>

              <form class="mt-5 space-y-4" @submit.prevent="submit">
                <Input
                  v-model="panelName"
                  :label="t('setup.panelNameLabel')"
                  placeholder="Spiffo Control"
                  :hint="t('setup.panelNameHint')"
                  data-autofocus
                />
                <Input
                  v-model="username"
                  :label="t('setup.usernameLabel')"
                  placeholder="admin"
                  autocomplete="username"
                  :error="usernameError"
                  required
                  @blur="touched = true"
                />
                <div>
                  <Input
                    v-model="password"
                    :label="t('setup.passwordLabel')"
                    type="password"
                    :placeholder="t('setup.passwordPlaceholder')"
                    autocomplete="new-password"
                    revealable
                    :error="passwordError"
                    required
                    @blur="touched = true"
                  />
                  <div class="mt-2 flex items-center gap-2">
                    <div class="flex flex-1 gap-1">
                      <span
                        v-for="n in 4"
                        :key="n"
                        class="h-1 flex-1 rounded-full transition-colors"
                        :class="n <= strength ? strengthColor : 'bg-line'"
                      />
                    </div>
                    <span class="w-12 text-right font-mono text-[9px] uppercase tracking-wider" :class="strength >= 3 ? 'text-lime' : strength === 2 ? 'text-amber' : 'text-faint'">
                      {{ strengthLabel }}
                    </span>
                  </div>
                </div>
                <Input
                  v-model="confirm"
                  :label="t('setup.confirmLabel')"
                  type="password"
                  :placeholder="t('setup.confirmPlaceholder')"
                  autocomplete="new-password"
                  :error="confirmError"
                  required
                  @blur="touched = true"
                />

                <div class="rounded border border-line bg-elev/70 px-3 py-2.5">
                  <p class="mb-1.5 font-mono text-[8px] uppercase tracking-[0.15em] text-faint">
                    {{ t('setup.passwordRequirements') }}
                  </p>
                  <div class="grid grid-cols-1 gap-1 sm:grid-cols-2">
                    <span
                      v-for="requirement in requirements"
                      :key="requirement.label"
                      class="flex items-center gap-1.5 text-[10.5px]"
                      :class="requirement.met ? 'text-lime' : 'text-faint'"
                    >
                      <Check v-if="requirement.met" :size="10" />
                      <Circle v-else :size="8" />
                      {{ requirement.label }}
                      <span v-if="requirement.required" class="text-orange/70" :aria-label="t('common.required')">*</span>
                    </span>
                  </div>
                </div>

                <Button
                  type="submit"
                  variant="primary"
                  size="lg"
                  block
                  :loading="auth.loading"
                  :disabled="!canSubmit"
                >
                  {{ t('setup.createPanel') }}
                  <template #trailing>
                    <ArrowRight :size="15" />
                  </template>
                </Button>
              </form>

              <div class="mt-5 flex items-start gap-2 border-t border-line/70 pt-4">
                <ShieldCheck :size="13" class="mt-0.5 shrink-0 text-lime" />
                <p class="text-[10.5px] leading-relaxed text-faint">
                  {{ t('setup.oneShot') }}
                </p>
              </div>
            </div>
          </div>
        </section>
      </div>
    </div>
  </div>
</template>