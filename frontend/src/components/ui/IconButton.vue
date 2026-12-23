<script setup lang="ts">
import { computed } from 'vue';

const props = withDefaults(
  defineProps<{
    label: string;
    variant?: 'ghost' | 'outline' | 'solid' | 'danger';
    size?: 'sm' | 'md' | 'lg';
    type?: 'button' | 'submit';
    disabled?: boolean;
    active?: boolean;
  }>(),
  { variant: 'ghost', size: 'md', type: 'button', disabled: false, active: false },
);

defineEmits<{ click: [event: MouseEvent] }>();

const classes = computed(() => {
  const sizes = {
    sm: 'h-10 w-10 sm:h-8 sm:w-8 [&>svg]:h-3.5 [&>svg]:w-3.5',
    md: 'h-10 w-10 [&>svg]:h-4 [&>svg]:w-4',
    lg: 'h-11 w-11 [&>svg]:h-[18px] [&>svg]:w-[18px]',
  };
  const variants = {
    ghost: 'text-muted hover:bg-panel2 hover:text-ink',
    outline: 'border border-line bg-panel text-muted hover:border-linehi hover:text-ink',
    solid: 'bg-panel2 text-ink hover:bg-line/40',
    danger: 'text-red-hi hover:bg-red/10',
  };
  return [
    'inline-flex shrink-0 items-center justify-center rounded transition-[color,background-color,border-color,transform] duration-150 ease-standard focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-orange disabled:pointer-events-none disabled:opacity-55',
    sizes[props.size],
    variants[props.variant],
    props.active ? 'bg-panel2 text-ink' : '',
  ];
});
</script>

<template>
  <button
    :type="type"
    :class="classes"
    :aria-label="label"
    :title="label"
    :disabled="disabled"
    @click="$emit('click', $event)"
  >
    <slot />
  </button>
</template>