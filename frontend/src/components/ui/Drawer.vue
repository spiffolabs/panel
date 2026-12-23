<script setup lang="ts">
import { nextTick, onBeforeUnmount, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { X } from 'lucide-vue-next';
import IconButton from './IconButton.vue';
import { lockScroll, unlockScroll } from '@/lib/scrollLock';

const props = withDefaults(
  defineProps<{
    open: boolean;
    title: string;
    eyebrow?: string;
    description?: string;
    width?: 'sm' | 'md' | 'lg';
  }>(),
  { width: 'md' },
);

const emit = defineEmits<{ close: [] }>();
const { t } = useI18n();
const panelRef = ref<HTMLElement | null>(null);
let previousFocus: HTMLElement | null = null;
let wasOpen = false;
let scrollLocked = false;

const widths = { sm: 'max-w-md', md: 'max-w-xl', lg: 'max-w-3xl' };

function focusableItems(): HTMLElement[] {
  if (!panelRef.value) return [];
  return Array.from(
    panelRef.value.querySelectorAll<HTMLElement>(
      'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])',
    ),
  ).filter((element) => element.offsetParent !== null);
}

function isTopmostDialog(): boolean {
  const dialogs = document.querySelectorAll<HTMLElement>('[role="dialog"]');
  return dialogs.length > 0 && dialogs[dialogs.length - 1] === panelRef.value;
}

function onKeydown(event: KeyboardEvent) {
  if (!isTopmostDialog()) return;
  if (event.key === 'Escape') {
    event.preventDefault();
    event.stopPropagation();
    emit('close');
    return;
  }
  if (event.key !== 'Tab') return;
  const items = focusableItems();
  if (!items.length) {
    event.preventDefault();
    panelRef.value?.focus();
    return;
  }
  const first = items[0];
  const last = items[items.length - 1];
  const active = document.activeElement;
  if (event.shiftKey && (active === first || active === panelRef.value)) {
    event.preventDefault();
    last.focus();
  } else if (!event.shiftKey && active === last) {
    event.preventDefault();
    first.focus();
  }
}

watch(
  () => props.open,
  async (open) => {
    if (open) {
      wasOpen = true;
      previousFocus = document.activeElement as HTMLElement | null;
      if (!scrollLocked) {
        lockScroll();
        scrollLocked = true;
      }
      document.addEventListener('keydown', onKeydown);
      await nextTick();
      panelRef.value?.focus();
    } else {
      if (scrollLocked) {
        unlockScroll();
        scrollLocked = false;
      }
      document.removeEventListener('keydown', onKeydown);
      const previous = previousFocus;
      previousFocus = null;
      if (wasOpen && previous?.isConnected) {
        await nextTick();
        previous.focus();
      }
      wasOpen = false;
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
      enter-active-class="transition-opacity duration-[160ms] ease-standard"
      enter-from-class="opacity-0"
      leave-active-class="transition-opacity duration-[120ms] ease-exit"
      leave-to-class="opacity-0"
    >
      <div v-if="open" class="fixed inset-0 z-[75]">
        <div class="absolute inset-0 bg-overlay" aria-hidden="true" @click="$emit('close')" />
        <aside
          ref="panelRef"
          role="dialog"
          aria-modal="true"
          :aria-label="title"
          tabindex="-1"
          class="absolute inset-y-0 right-0 flex w-full animate-slide-in-right flex-col border-l border-linehi bg-panel shadow-lift outline-none sm:inset-y-3 sm:right-3 sm:rounded-xl sm:border"
          :class="widths[width]"
        >
          <header class="flex items-start justify-between gap-3 border-b border-line px-5 py-5">
            <div class="min-w-0">
              <h2 class="text-[18px] font-semibold leading-snug tracking-[-0.01em] text-ink">{{ title }}</h2>
              <p v-if="description" class="mt-1.5 text-[14px] leading-relaxed text-muted">{{ description }}</p>
            </div>
            <IconButton :label="t('ui.drawer.closePanel')" size="sm" @click="$emit('close')"><X /></IconButton>
          </header>
          <div class="flex-1 overflow-y-auto px-5 py-5">
            <slot />
          </div>
          <footer v-if="$slots.footer" class="border-t border-line bg-panel px-5 py-3.5">
            <slot name="footer" />
          </footer>
        </aside>
      </div>
    </Transition>
  </Teleport>
</template>