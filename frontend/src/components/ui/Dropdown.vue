<script setup lang="ts">
import { nextTick, onBeforeUnmount, onMounted, reactive, ref, useId, watch } from 'vue';
import { useI18n } from 'vue-i18n';

const props = withDefaults(
  defineProps<{
    align?: 'start' | 'end';
    width?: string;
    disabled?: boolean;
    label?: string;
  }>(),
  { align: 'end', width: '13rem', disabled: false, label: undefined },
);

const { t } = useI18n();

const open = ref(false);
const triggerRef = ref<HTMLElement | null>(null);
const contentRef = ref<HTMLElement | null>(null);
const menuId = `menu-${useId()}`;

const position = reactive({
  top: 0,
  left: 'auto' as string,
  right: 'auto' as string,
  openUp: false,
});

function place() {
  const trigger = triggerRef.value;
  if (!trigger) return;
  const rect = trigger.getBoundingClientRect();
  position.openUp = rect.bottom > window.innerHeight - 240;
  position.top = position.openUp ? rect.top - 6 : rect.bottom + 6;
  if (props.align === 'end') {
    position.left = 'auto';
    position.right = `${Math.max(8, window.innerWidth - rect.right)}px`;
  } else {
    position.right = 'auto';
    position.left = `${Math.max(8, Math.min(rect.left, window.innerWidth - 220))}px`;
  }
}

function triggerElement(): HTMLElement | null {
  return triggerRef.value?.querySelector<HTMLElement>('button, a[href], [tabindex]') ?? null;
}

function setTriggerA11y(expanded: boolean) {
  const trigger = triggerElement();
  if (!trigger) return;
  trigger.setAttribute('aria-haspopup', 'menu');
  trigger.setAttribute('aria-expanded', String(expanded));
  trigger.setAttribute('aria-controls', menuId);
  if (props.disabled) trigger.setAttribute('aria-disabled', 'true');
}

function menuItems(): HTMLElement[] {
  if (!contentRef.value) return [];
  return Array.from(
    contentRef.value.querySelectorAll<HTMLElement>('button, a[href], [role="menuitem"]'),
  ).filter((item) => !item.hasAttribute('disabled') && item.getAttribute('aria-disabled') !== 'true');
}

function focusItem(index: number) {
  const items = menuItems();
  if (!items.length) return;
  const clamped = (index + items.length) % items.length;
  const item = items[clamped];
  item.focus();
  item.scrollIntoView({ block: 'nearest' });
}

function toggle() {
  if (props.disabled) return;
  open.value = !open.value;
}

function close(returnFocus = false) {
  if (!open.value) return;
  open.value = false;
  if (returnFocus) {
    void nextTick(() => triggerElement()?.focus());
  }
}

function onDocumentPointer(event: PointerEvent) {
  const target = event.target as Node;
  if (triggerRef.value?.contains(target) || contentRef.value?.contains(target)) return;
  close(false);
}

function onDocumentKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape') {
    event.preventDefault();
    close(true);
  }
}

function onTriggerKeydown(event: KeyboardEvent) {
  if (props.disabled) return;
  if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
    event.preventDefault();
    if (!open.value) open.value = true;
    const items = menuItems();
    if (items.length) {
      void nextTick(() => focusItem(event.key === 'ArrowUp' ? items.length - 1 : 0));
    }
    return;
  }
  if (event.key === 'Escape' && open.value) {
    event.preventDefault();
    close(true);
  }
}

function onMenuKeydown(event: KeyboardEvent) {
  const items = menuItems();
  if (!items.length) return;
  const currentIndex = items.indexOf(document.activeElement as HTMLElement);
  if (event.key === 'ArrowDown') {
    event.preventDefault();
    focusItem(currentIndex < 0 ? 0 : currentIndex + 1);
  } else if (event.key === 'ArrowUp') {
    event.preventDefault();
    focusItem(currentIndex < 0 ? items.length - 1 : currentIndex - 1);
  } else if (event.key === 'Home') {
    event.preventDefault();
    focusItem(0);
  } else if (event.key === 'End') {
    event.preventDefault();
    focusItem(items.length - 1);
  } else if (event.key === 'Escape') {
    event.preventDefault();
    event.stopPropagation();
    close(true);
  } else if (event.key === 'Tab') {
    event.preventDefault();
    close(true);
  }
}

function onMenuClick(event: MouseEvent) {
  const target = event.target as HTMLElement;
  if (!target.closest('button, a, [data-dropdown-close]')) return;
  close(false);
  // Only recover focus if the action did not open a dialog/confirm or navigate.
  window.setTimeout(() => {
    if (document.querySelector('[role="dialog"]')) return;
    if (document.activeElement === document.body && triggerElement()?.isConnected) {
      triggerElement()?.focus();
    }
  }, 0);
}

function prepareMenu() {
  if (!contentRef.value) return;
  const items = Array.from(contentRef.value.querySelectorAll<HTMLElement>('button, a[href]'));
  for (const item of items) {
    item.setAttribute('role', 'menuitem');
    item.setAttribute('tabindex', '-1');
    item.style.minHeight = '40px';
    if (item.hasAttribute('disabled')) item.setAttribute('aria-disabled', 'true');
  }
}

watch(open, async (value) => {
  if (value) {
    await nextTick();
    place();
    setTriggerA11y(true);
    prepareMenu();
    focusItem(0);
    window.addEventListener('pointerdown', onDocumentPointer);
    window.addEventListener('keydown', onDocumentKeydown);
    window.addEventListener('resize', place);
    window.addEventListener('scroll', place, true);
  } else {
    setTriggerA11y(false);
    window.removeEventListener('pointerdown', onDocumentPointer);
    window.removeEventListener('keydown', onDocumentKeydown);
    window.removeEventListener('resize', place);
    window.removeEventListener('scroll', place, true);
  }
});

onMounted(() => setTriggerA11y(false));

onBeforeUnmount(() => {
  window.removeEventListener('pointerdown', onDocumentPointer);
  window.removeEventListener('keydown', onDocumentKeydown);
  window.removeEventListener('resize', place);
  window.removeEventListener('scroll', place, true);
});

defineExpose({ close });
</script>

<template>
  <div class="inline-flex">
    <div ref="triggerRef" class="inline-flex" @keydown="onTriggerKeydown">
      <slot name="trigger" :open="open" :toggle="toggle" />
    </div>
    <Teleport to="body">
      <Transition
        enter-active-class="transition duration-100 ease-out"
        enter-from-class="translate-y-1 opacity-0"
        leave-active-class="transition duration-75 ease-in"
        leave-to-class="translate-y-1 opacity-0"
      >
        <div
          v-if="open"
          :id="menuId"
          ref="contentRef"
          role="menu"
          :aria-label="label ?? t('ui.dropdown.defaultLabel')"
          class="fixed z-[90] overflow-hidden rounded-md border border-linehi bg-panel p-1 shadow-lift"
          :style="{
            top: `${position.top}px`,
            left: position.left,
            right: position.right,
            width: props.width,
            transform: position.openUp ? 'translateY(-100%)' : undefined,
          }"
          @keydown="onMenuKeydown"
          @click="onMenuClick"
        >
          <slot name="content" :close="close" />
        </div>
      </Transition>
    </Teleport>
  </div>
</template>