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
let resizeObserver: ResizeObserver | null = null;

const position = reactive({
  top: 0,
  left: 0,
  maxHeight: 0,
  placed: false,
});

function viewport() {
  const vv = window.visualViewport;
  return {
    width: vv?.width ?? window.innerWidth,
    height: vv?.height ?? window.innerHeight,
    offsetTop: vv?.offsetTop ?? 0,
    offsetLeft: vv?.offsetLeft ?? 0,
  };
}

function place() {
  const trigger = triggerRef.value;
  const menu = contentRef.value;
  if (!trigger || !menu) return;

  const rect = trigger.getBoundingClientRect();
  const vp = viewport();
  const margin = 8;
  const gap = 6;

  const menuWidth = Math.min(menu.offsetWidth || 208, vp.width - margin * 2);
  const menuHeight = menu.scrollHeight || menu.offsetHeight || 0;
  const availableBelow = vp.offsetTop + vp.height - rect.bottom - gap - margin;
  const availableAbove = rect.top - vp.offsetTop - gap - margin;
  const openUp = availableBelow < Math.min(menuHeight, 240) && availableAbove > availableBelow;

  const maxHeight = Math.max(120, Math.floor(openUp ? availableAbove : availableBelow));
  const height = Math.min(menuHeight, maxHeight);
  const top = openUp ? Math.max(margin, rect.top - gap - height) : Math.min(rect.bottom + gap, vp.offsetTop + vp.height - margin - height);

  const preferredLeft = props.align === 'start' ? rect.left : rect.right - menuWidth;
  const left = Math.max(
    vp.offsetLeft + margin,
    Math.min(preferredLeft, vp.offsetLeft + vp.width - menuWidth - margin),
  );

  position.top = top;
  position.left = left;
  position.maxHeight = maxHeight;
  position.placed = true;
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
  item.focus({ preventScroll: true });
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

function bindListeners() {
  window.addEventListener('pointerdown', onDocumentPointer);
  window.addEventListener('keydown', onDocumentKeydown);
  window.addEventListener('resize', place);
  window.addEventListener('scroll', place, true);
  window.visualViewport?.addEventListener('resize', place);
  window.visualViewport?.addEventListener('scroll', place);
  if (contentRef.value && 'ResizeObserver' in window) {
    resizeObserver = new ResizeObserver(() => place());
    resizeObserver.observe(contentRef.value);
    if (triggerRef.value) resizeObserver.observe(triggerRef.value);
  }
}

function unbindListeners() {
  window.removeEventListener('pointerdown', onDocumentPointer);
  window.removeEventListener('keydown', onDocumentKeydown);
  window.removeEventListener('resize', place);
  window.removeEventListener('scroll', place, true);
  window.visualViewport?.removeEventListener('resize', place);
  window.visualViewport?.removeEventListener('scroll', place);
  resizeObserver?.disconnect();
  resizeObserver = null;
}

watch(open, async (value) => {
  if (value) {
    await nextTick();
    if (!contentRef.value) return;
    prepareMenu();
    place();
    bindListeners();
    setTriggerA11y(true);
    // Re-measure once fonts/content settle, then focus the first item.
    requestAnimationFrame(() => {
      place();
      focusItem(0);
    });
  } else {
    setTriggerA11y(false);
    unbindListeners();
    position.placed = false;
  }
});

onMounted(() => setTriggerA11y(false));

onBeforeUnmount(() => {
  unbindListeners();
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
        enter-from-class="opacity-0"
        leave-active-class="transition duration-75 ease-in"
        leave-to-class="opacity-0"
      >
        <div
          v-if="open"
          :id="menuId"
          ref="contentRef"
          role="menu"
          :aria-label="label ?? t('ui.dropdown.defaultLabel')"
          class="fixed z-[90] overflow-y-auto overflow-x-hidden rounded-md border border-linehi bg-panel p-1 shadow-lift"
          :style="{
            top: `${position.top}px`,
            left: `${position.left}px`,
            width: props.width,
            maxWidth: 'calc(100vw - 16px)',
            maxHeight: `${position.maxHeight || 400}px`,
            opacity: position.placed ? 1 : 0,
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
