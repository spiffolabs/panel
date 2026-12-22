<script setup lang="ts">
import { nextTick, onBeforeUnmount, reactive, ref, useId, watch } from 'vue';

const props = withDefaults(
  defineProps<{
    content: string;
    side?: 'top' | 'bottom' | 'left' | 'right';
    delay?: boolean;
  }>(),
  { side: 'top', delay: true },
);

const id = `tooltip-${useId()}`;
const open = ref(false);
const triggerRef = ref<HTMLElement | null>(null);
const bubbleRef = ref<HTMLElement | null>(null);
let showTimer: number | undefined;

const position = reactive({ top: 0, left: 0, ready: false });

function isTouch(): boolean {
  return window.matchMedia('(hover: none)').matches;
}

function place() {
  const trigger = triggerRef.value;
  const bubble = bubbleRef.value;
  if (!trigger || !bubble) return;
  const rect = trigger.getBoundingClientRect();
  const bw = bubble.offsetWidth;
  const bh = bubble.offsetHeight;
  const gap = 8;
  const margin = 8;
  const vw = window.innerWidth;
  const vh = window.innerHeight;

  let side = props.side;
  if (side === 'top' && rect.top - gap - bh < margin && rect.bottom + gap + bh <= vh - margin) {
    side = 'bottom';
  } else if (side === 'bottom' && rect.bottom + gap + bh > vh - margin && rect.top - gap - bh >= margin) {
    side = 'top';
  } else if (side === 'left' && rect.left - gap - bw < margin && rect.right + gap + bw <= vw - margin) {
    side = 'right';
  } else if (side === 'right' && rect.right + gap + bw > vw - margin && rect.left - gap - bw >= margin) {
    side = 'left';
  }

  let top = 0;
  let left = 0;
  if (side === 'top') {
    top = rect.top - gap - bh;
    left = rect.left + rect.width / 2 - bw / 2;
  } else if (side === 'bottom') {
    top = rect.bottom + gap;
    left = rect.left + rect.width / 2 - bw / 2;
  } else if (side === 'left') {
    top = rect.top + rect.height / 2 - bh / 2;
    left = rect.left - gap - bw;
  } else {
    top = rect.top + rect.height / 2 - bh / 2;
    left = rect.right + gap;
  }

  position.left = Math.max(margin, Math.min(left, vw - bw - margin));
  position.top = Math.max(margin, Math.min(top, vh - bh - margin));
  position.ready = true;
}

function show(immediate = false) {
  window.clearTimeout(showTimer);
  const run = () => {
    open.value = true;
    void nextTick(place);
  };
  if (immediate || !props.delay) run();
  else showTimer = window.setTimeout(run, 400);
}

function hide() {
  window.clearTimeout(showTimer);
  open.value = false;
  position.ready = false;
}

function onPointerEnter() {
  if (!isTouch()) show(false);
}

function onPointerLeave() {
  if (!isTouch()) hide();
}

function onFocusIn() {
  show(true);
}

function onFocusOut(event: FocusEvent) {
  if (!triggerRef.value?.contains(event.relatedTarget as Node | null)) hide();
}

function onTriggerClick() {
  if (!isTouch()) return;
  if (open.value) hide();
  else show(true);
}

function onDocumentPointer(event: PointerEvent) {
  if (triggerRef.value?.contains(event.target as Node)) return;
  hide();
}

function onDocumentKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape') hide();
}

watch(open, (value) => {
  if (value) {
    window.addEventListener('scroll', place, true);
    window.addEventListener('resize', place);
    document.addEventListener('pointerdown', onDocumentPointer);
    document.addEventListener('keydown', onDocumentKeydown);
  } else {
    window.removeEventListener('scroll', place, true);
    window.removeEventListener('resize', place);
    document.removeEventListener('pointerdown', onDocumentPointer);
    document.removeEventListener('keydown', onDocumentKeydown);
  }
});

onBeforeUnmount(() => {
  window.clearTimeout(showTimer);
  window.removeEventListener('scroll', place, true);
  window.removeEventListener('resize', place);
  document.removeEventListener('pointerdown', onDocumentPointer);
  document.removeEventListener('keydown', onDocumentKeydown);
});
</script>

<template>
  <span
    ref="triggerRef"
    class="inline-flex"
    :aria-describedby="open ? id : undefined"
    @mouseenter="onPointerEnter"
    @mouseleave="onPointerLeave"
    @focusin="onFocusIn"
    @focusout="onFocusOut"
    @click="onTriggerClick"
  >
    <slot />
  </span>
  <Teleport to="body">
    <span
      v-if="open"
      :id="id"
      ref="bubbleRef"
      role="tooltip"
      class="pointer-events-none fixed z-[120] w-max max-w-[260px] whitespace-pre-line rounded border border-linehi bg-inset px-2.5 py-1.5 text-[11px] leading-relaxed text-ink shadow-lift"
      :style="{
        top: `${position.top}px`,
        left: `${position.left}px`,
        opacity: position.ready ? 1 : 0,
      }"
    >
      {{ content }}
    </span>
  </Teleport>
</template>
