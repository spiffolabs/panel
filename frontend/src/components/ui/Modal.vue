<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, useId, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { X } from 'lucide-vue-next';
import IconButton from './IconButton.vue';
import { lockScroll, unlockScroll } from '@/lib/scrollLock';

const props = withDefaults(
  defineProps<{
    open: boolean;
    title: string;
    description?: string;
    size?: 'sm' | 'md' | 'lg' | 'xl';
    closeOnBackdrop?: boolean;
    hideClose?: boolean;
  }>(),
  { size: 'md', closeOnBackdrop: true, hideClose: false },
);

const emit = defineEmits<{ close: [] }>();
const { t } = useI18n();
const uid = useId();
const panelRef = ref<HTMLElement | null>(null);
let previousFocus: HTMLElement | null = null;
let scrollLocked = false;

const widths = {
  sm: 'max-w-sm',
  md: 'max-w-lg',
  lg: 'max-w-2xl',
  xl: 'max-w-4xl',
};

const titleId = computed(() => `modal-title-${uid}`);

function close() {
  emit('close');
}

function onBackdrop() {
  if (props.closeOnBackdrop) close();
}

function isTopmostDialog(): boolean {
  const dialogs = document.querySelectorAll<HTMLElement>('[role="dialog"]');
  return dialogs.length > 0 && dialogs[dialogs.length - 1] === panelRef.value;
}

function onKeydown(event: KeyboardEvent) {
  if (!isTopmostDialog()) return;
  if (event.key === 'Escape') {
    event.preventDefault();
    close();
    return;
  }
  if (event.key !== 'Tab' || !panelRef.value) return;
  const focusable = panelRef.value.querySelectorAll<HTMLElement>(
    'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])',
  );
  if (!focusable.length) return;
  const first = focusable[0];
  const last = focusable[focusable.length - 1];
  if (event.shiftKey && document.activeElement === first) {
    event.preventDefault();
    last.focus();
  } else if (!event.shiftKey && document.activeElement === last) {
    event.preventDefault();
    first.focus();
  }
}

watch(
  () => props.open,
  async (open) => {
    if (open) {
      previousFocus = document.activeElement as HTMLElement | null;
      if (!scrollLocked) {
        lockScroll();
        scrollLocked = true;
      }
      document.addEventListener('keydown', onKeydown);
      await nextTick();
      const target =
        panelRef.value?.querySelector<HTMLElement>('[data-autofocus]') ??
        panelRef.value?.querySelector<HTMLElement>(
          'button, input, select, textarea, [tabindex]',
        );
      (target ?? panelRef.value)?.focus();
    } else {
      if (scrollLocked) {
        unlockScroll();
        scrollLocked = false;
      }
      document.removeEventListener('keydown', onKeydown);
      previousFocus?.focus?.();
    }
  },
  { immediate: true },
);

onBeforeUnmount(() => {
  if (scrollLocked) {
    unlockScroll();
    scrollLocked = false;
  }
  document.removeEventListener('keydown', onKeydown);
});
</script>

<template>
  <Teleport to="body">
    <Transition
      enter-active-class="transition-opacity duration-[140ms] ease-standard"
      enter-from-class="opacity-0"
      leave-active-class="transition-opacity duration-100 ease-exit"
      leave-to-class="opacity-0"
    >
      <div v-if="open" class="fixed inset-0 z-[80] flex items-start justify-center overflow-y-auto p-4 pb-16 pt-[8vh] sm:pt-[12vh]">
        <div class="fixed inset-0 bg-overlay" aria-hidden="true" @click="onBackdrop" />
        <div
          ref="panelRef"
          role="dialog"
          aria-modal="true"
          :aria-labelledby="titleId"
          tabindex="-1"
          class="relative w-full animate-slide-up rounded-xl border border-linehi bg-panel shadow-lift outline-none"
          :class="widths[size]"
          @click.stop
        >
          <header class="flex items-start justify-between gap-4 border-b border-line px-5 py-4 sm:px-6 sm:py-5">
            <div class="min-w-0">
              <h2 :id="titleId" class="text-[18px] font-semibold leading-snug tracking-[-0.01em] text-ink">
                {{ title }}
              </h2>
              <p v-if="description" class="mt-1.5 text-[14px] leading-relaxed text-muted">
                {{ description }}
              </p>
            </div>
            <IconButton v-if="!hideClose" :label="t('ui.modal.closeDialog')" size="sm" @click="close">
              <X />
            </IconButton>
          </header>
          <div class="px-5 py-5 sm:px-6 sm:py-6">
            <slot />
          </div>
          <footer v-if="$slots.footer" class="flex flex-wrap items-center justify-end gap-2 border-t border-line/70 bg-inset/50 px-5 py-4 sm:px-6">
            <slot name="footer" />
          </footer>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>