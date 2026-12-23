<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { useRouter } from 'vue-router';
import { useI18n } from 'vue-i18n';
import { AlertCircle, ArrowRight, Check, Circle, ShieldCheck } from 'lucide-vue-next';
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

const USERNAME_PATTERN = /^[A-Za-z0-9._-]{3,32}$/;
// The API contract requires 8+ characters. Case/number cues are recommendations
// used for the strength meter, not hard blockers.
const requirements = computed(() => [
  { label: t('setup.requirementLength'), met: password.value.length >= 8, required: true },
  { label: t('setup.requirementCase'), met: /[a-z]/.test(password.value) && /[A-Z]/.test(password.value), required: false },
  { label: t('setup.requirementNumber'), met: /[\d\W]/.test(password.value), required: false },
  { label: t('setup.requirementRecommended'), met: password.value.length >= 12, required: false },
]);

const usernameError = computed(() => {
  if (!username.value.trim()) return touched.value ? t('setup.usernameRequired') : '';
  if (username.value.trim().length < 3) return t('setup.usernameTooShort');
  if (!USERNAME_PATTERN.test(username.value.trim())) return t('setup.usernameInvalid');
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
  if (strength.value <= 1) return 'bg-blood';
  if (strength.value === 2) return 'bg-amber';
  return 'bg-lime';
});

const allRequiredPasswordChecks = computed(
  () => requirements.value.filter((item) => item.required).every((item) => item.met),
);

const canSubmit = computed(
  () =>
    USERNAME_PATTERN.test(username.value.trim()) &&
    allRequiredPasswordChecks.value &&
    password.value.length <= 200 &&
    confirm.value === password.value,
);

const runtime = computed(() => auth.health?.runtime ?? t('setup.runtimeUnknown'));
const version = computed(() => auth.health?.version ?? '0.1.0');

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
  <div class="relative min-h-screen overflow-hidden bg-bg">
    <div
      class="pointer-events-none absolute inset-y-0 left-0 hidden w-[44%] border-r border-blood/15 blood-hatch lg:block"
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

      <div class="grid flex-1 items-center gap-10 py-10 lg:grid-cols-[1fr_0.95fr] lg:gap-16 lg:py-12">
        <section class="relative order-2 lg:order-1">
          <div class="mb-5 flex items-center gap-3">
            <span class="section-marker" aria-hidden="true" />
            <p class="eyebrow text-blood-hi">{{ t('setup.firstRunDetected') }}</p>
          </div>
          <h1 class="max-w-xl text-[clamp(2.3rem,4.5vw,3.9rem)] font-semibold leading-[1] tracking-[-0.04em] text-ink">
            {{ t('setup.headingLine1') }}<br />
            <span class="text-blood-hi">{{ t('setup.headingLine2') }}</span>
          </h1>
          <p class="mt-5 max-w-lg text-[15px] leading-relaxed text-muted sm:text-[16px]">
            {{ t('setup.description') }}
          </p>

          <div class="mt-8 max-w-lg space-y-4">
            <div class="flex gap-3.5">
              <span class="flex h-8 w-8 shrink-0 items-center justify-center rounded-md border border-blood/40 bg-blood/10 font-mono text-[13px] font-semibold text-blood-hi">1</span>
              <div>
                <p class="text-[14px] font-semibold text-ink">{{ t('setup.step1Title') }}</p>
                <p class="mt-0.5 text-[13px] leading-relaxed text-muted">{{ t('setup.step1Description') }}</p>
              </div>
            </div>
            <div class="flex gap-3.5">
              <span class="flex h-8 w-8 shrink-0 items-center justify-center rounded-md border border-blood/40 bg-blood/10 font-mono text-[13px] font-semibold text-blood-hi">2</span>
              <div>
                <p class="text-[14px] font-semibold text-ink">{{ t('setup.step2Title') }}</p>
                <p class="mt-0.5 text-[13px] leading-relaxed text-muted">{{ t('setup.step2Description') }}</p>
              </div>
            </div>
            <div class="flex gap-3.5">
              <span class="flex h-8 w-8 shrink-0 items-center justify-center rounded-md border border-blood/40 bg-blood/10 font-mono text-[13px] font-semibold text-blood-hi">3</span>
              <div>
                <p class="text-[14px] font-semibold text-ink">{{ t('setup.step3Title') }}</p>
                <p class="mt-0.5 text-[13px] leading-relaxed text-muted">{{ t('setup.step3Description') }}</p>
              </div>
            </div>
          </div>

          <div class="mt-7 flex max-w-lg items-center gap-3 rounded-md border border-line bg-panel/70 px-4 py-3">
            <span class="h-2 w-2 rounded-full" :class="auth.health ? 'bg-lime' : 'bg-blood-hi'" aria-hidden="true" />
            <div class="min-w-0">
              <p class="font-mono text-[12px] text-faint">{{ t('setup.runtimeDetected') }}</p>
              <p class="font-mono text-[14px] text-ink">{{ runtime }} · v{{ version }}</p>
            </div>
          </div>
        </section>

        <section class="relative order-1 w-full justify-self-center lg:order-2 lg:max-w-[500px]">
          <div class="operational-header">
            <span class="control-rail control-rail-blood hidden animate-rail-draw sm:block" aria-hidden="true" />
            <div class="p-6 sm:p-8 sm:pl-9">
              <p class="eyebrow text-blood-hi">{{ t('setup.panelIdentity') }}</p>
              <h2 class="mt-2.5 text-[26px] font-semibold leading-[1.15] tracking-[-0.025em] text-ink">
                {{ t('setup.heading') }}
              </h2>
              <p class="mt-2 text-[14px] leading-relaxed text-muted">
                {{ t('setup.credentialsWarning') }}
              </p>

              <div
                v-if="auth.error"
                class="incident-band mt-5 flex animate-incident-in items-start gap-2.5 px-3.5 py-3 text-[14px] leading-relaxed text-blood-hi"
                role="alert"
              >
                <AlertCircle :size="17" class="mt-0.5 shrink-0" />
                <span>{{ auth.error }}</span>
              </div>

              <form class="mt-6 space-y-5" @submit.prevent="submit">
                <Input
                  v-model="panelName"
                  :label="t('setup.panelNameLabel')"
                  :placeholder="t('setup.panelNamePlaceholder')"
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
                  <div class="mt-2.5 flex items-center gap-3">
                    <div class="flex flex-1 gap-1.5">
                      <span
                        v-for="n in 4"
                        :key="n"
                        class="h-1.5 flex-1 rounded-full transition-colors"
                        :class="n <= strength ? strengthColor : 'bg-line'"
                      />
                    </div>
                    <span class="w-16 text-right font-mono text-[12px]" :class="strength >= 3 ? 'text-lime' : strength === 2 ? 'text-amber' : 'text-faint'">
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

                <div class="rounded-md border border-line bg-inset/60 px-4 py-3">
                  <p class="mb-2 text-[13px] font-medium text-muted">
                    {{ t('setup.passwordRequirements') }}
                  </p>
                  <div class="grid grid-cols-1 gap-1.5 sm:grid-cols-2">
                    <span
                      v-for="requirement in requirements"
                      :key="requirement.label"
                      class="flex items-center gap-2 text-[13px]"
                      :class="requirement.met ? 'text-lime' : 'text-faint'"
                    >
                      <Check v-if="requirement.met" :size="13" />
                      <Circle v-else :size="10" />
                      {{ requirement.label }}
                      <span v-if="requirement.required" class="text-blood-hi" :aria-label="t('common.required')">*</span>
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
                    <ArrowRight :size="17" />
                  </template>
                </Button>
              </form>

              <p class="mt-5 flex items-start gap-2.5 border-t border-line/70 pt-4 text-[13px] leading-relaxed text-faint">
                <ShieldCheck :size="15" class="mt-0.5 shrink-0 text-lime" />
                {{ t('setup.oneShot') }}
              </p>
            </div>
          </div>
        </section>
      </div>
    </div>
  </div>
</template>
