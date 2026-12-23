<script setup lang="ts">
import { computed } from 'vue';
import { Loader2 } from 'lucide-vue-next';

const props = withDefaults(
  defineProps<{
    variant?: 'primary' | 'secondary' | 'ghost' | 'danger' | 'danger-outline' | 'outline';
    size?: 'sm' | 'md' | 'lg';
    type?: 'button' | 'submit' | 'reset';
    loading?: boolean;
    disabled?: boolean;
    block?: boolean;
  }>(),
  { variant: 'secondary', size: 'md', type: 'button', loading: false, disabled: false, block: false },
);

defineEmits<{ click: [event: MouseEvent] }>();

const classes = computed(() => {
  const base =
    'relative inline-flex select-none items-center justify-center gap-2 rounded-md border font-medium transition-[color,background-color,border-color,transform,box-shadow] duration-150 ease-standard focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-orange disabled:pointer-events-none disabled:opacity-55';
  const variants: Record<string, string> = {
    primary:
      'border-orange bg-orange text-on-accent hover:border-orange-hi hover:bg-orange-hi active:translate-y-px active:brightness-95',
    secondary:
      'border-linehi bg-panel2 text-ink hover:border-linehi hover:bg-line/40 active:translate-y-px',
    outline:
      'border-line bg-transparent text-muted hover:border-linehi hover:bg-panel2 hover:text-ink active:translate-y-px',
    ghost: 'border-transparent bg-transparent text-muted hover:bg-panel2 hover:text-ink',
    danger:
      'border-red bg-red text-on-danger hover:bg-red-hi hover:border-red-hi active:translate-y-px active:brightness-95',
    'danger-outline':
      'border-red/50 bg-red/10 text-red-hi hover:border-red-hi hover:bg-red/20 active:translate-y-px',
  };
  const sizes: Record<string, string> = {
    sm: 'h-10 px-3 text-xs sm:h-9',
    md: 'h-10 px-4 text-[13px]',
    lg: 'h-11 px-5 text-sm',
  };
  return [base, variants[props.variant], sizes[props.size], props.block ? 'w-full' : ''];
});
</script>

<template>
  <button
    :type="type"
    :class="classes"
    :disabled="disabled || loading"
    :aria-busy="loading || undefined"
    @click="$emit('click', $event)"
  >
    <Loader2 v-if="loading" :size="14" class="animate-spin" aria-hidden="true" />
    <slot v-else name="icon" />
    <slot />
    <slot name="trailing" />
  </button>
</template>