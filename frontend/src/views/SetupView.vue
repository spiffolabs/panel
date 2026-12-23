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
  if (strength.value <= 1) return 'bg-red';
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
  <div class="relative flex min-h-screen flex-col bg-bg px-4 py-4">
    <header class="flex items-center justify-between">
      <SpiffoWordmark size="sm" />
      <LocaleSwitcher />
    </header>

    <main class="flex flex-1 items-center justify-center py-8">
      <section class="w-full max-w-lg rounded-xl border border-line bg-panel p-6 shadow-card">
        <h1 class="text-[22px] font-semibold tracking-[-0.015em] text-ink">
          {{ t('setup.heading') }}
        </h1>
        <p class="mt-1 text-[12px] leading-relaxed text-muted">
          {{ t('setup.credentialsWarning') }}
        </p>

        <div
          v-if="auth.error"
          class="mt-4 flex items-start gap-2 rounded border border-red/40 bg-red/10 px-3 py-2.5 text-[12px] leading-relaxed text-red-hi"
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
              <span class="w-12 text-right font-mono text-[11px] " :class="strength >= 3 ? 'text-lime' : strength === 2 ? 'text-amber' : 'text-faint'">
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

          <div class="rounded border border-line bg-inset/50 px-3 py-2.5">
            <p class="mb-1.5 text-[11px] font-medium text-muted">
              {{ t('setup.passwordRequirements') }}
            </p>
            <div class="grid grid-cols-1 gap-1 sm:grid-cols-2">
              <span
                v-for="requirement in requirements"
                :key="requirement.label"
                class="flex items-center gap-1.5 text-[11px]"
                :class="requirement.met ? 'text-lime' : 'text-faint'"
              >
                <Check v-if="requirement.met" :size="10" />
                <Circle v-else :size="8" />
                {{ requirement.label }}
                <span v-if="requirement.required" class="text-orange-hi" :aria-label="t('common.required')">*</span>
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

        <p class="mt-5 flex items-start gap-2 border-t border-line pt-4 text-[11px] leading-relaxed text-faint">
          <ShieldCheck :size="13" class="mt-0.5 shrink-0 text-lime" />
          {{ t('setup.oneShot') }}
        </p>
      </section>
    </main>
  </div>
</template>
