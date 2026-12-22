<script setup lang="ts">
import { computed, useId } from 'vue';

const props = withDefaults(
  defineProps<{
    content: string;
    side?: 'top' | 'bottom' | 'left' | 'right';
    delay?: boolean;
  }>(),
  { side: 'top', delay: true },
);

const id = `tooltip-${useId()}`;

const positionClasses = computed(() => {
  switch (props.side) {
    case 'bottom':
      return 'left-1/2 top-full mt-2 -translate-x-1/2';
    case 'left':
      return 'right-full top-1/2 mr-2 -translate-y-1/2';
    case 'right':
      return 'left-full top-1/2 ml-2 -translate-y-1/2';
    default:
      return 'bottom-full left-1/2 mb-2 -translate-x-1/2';
  }
});
</script>

<template>
  <span class="group/tt relative inline-flex" :aria-describedby="id">
    <slot />
    <span
      :id="id"
      role="tooltip"
      class="pointer-events-none absolute z-[70] w-max max-w-[220px] rounded border border-linehi bg-[#0a100d] px-2 py-1 text-[11px] leading-relaxed text-ink opacity-0 shadow-lift transition-opacity duration-150 group-hover/tt:opacity-100 group-focus-within/tt:opacity-100"
      :class="[positionClasses, delay ? 'delay-300 group-hover/tt:delay-300' : '']"
    >
      {{ content }}
    </span>
  </span>
</template>