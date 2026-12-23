<script setup lang="ts">
import { onMounted, onBeforeUnmount } from 'vue';
import { useI18n } from 'vue-i18n';
import { AlertTriangle, CheckCircle2, Info, X, XCircle } from 'lucide-vue-next';
import type { Toast } from '@/stores/ui';

const props = defineProps<{ toast: Toast }>();
const emit = defineEmits<{ dismiss: [id: number] }>();
const { t } = useI18n();

let timer: number | undefined;

const icons = {
  success: CheckCircle2,
  error: XCircle,
  info: Info,
  warning: AlertTriangle,
};

const accents = {
  success: 'border-l-lime/70 text-lime',
  error: 'border-l-red/80 text-red-hi',
  info: 'border-l-cyan/70 text-cyan',
  warning: 'border-l-amber/80 text-amber',
};

onMounted(() => {
  if (props.toast.duration > 0) {
    timer = window.setTimeout(() => emit('dismiss', props.toast.id), props.toast.duration);
  }
});

onBeforeUnmount(() => {
  if (timer) window.clearTimeout(timer);
});
</script>

<template>
  <div
    class="pointer-events-auto flex w-full animate-toast-in items-start gap-3 rounded-md border border-linehi border-l-[3px] bg-panel p-4 shadow-lift"
    :class="accents[toast.tone]"
    :role="toast.tone === 'error' ? 'alert' : 'status'"
  >
    <component :is="icons[toast.tone]" :size="15" class="mt-0.5 shrink-0" />
    <div class="min-w-0 flex-1">
      <p class="text-[13px] font-semibold leading-5 text-ink">{{ toast.title }}</p>
      <p v-if="toast.message" class="mt-0.5 text-[12px] leading-relaxed text-muted">{{ toast.message }}</p>
    </div>
    <button
      type="button"
      class="mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded text-faint transition-colors hover:bg-panel2 hover:text-ink"
      :aria-label="t('common.dismiss')"
      @click="emit('dismiss', toast.id)"
    >
      <X :size="12" />
    </button>
  </div>
</template>