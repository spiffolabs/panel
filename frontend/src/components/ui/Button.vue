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
    'relative inline-flex select-none items-center justify-center gap-2 rounded-md border font-medium transition-all duration-150 focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-orange disabled:pointer-events-none disabled:opacity-45';
  const variants: Record<string, string> = {
    primary:
      'border-orange bg-orange text-[#160a04] shadow-[0_6px_24px_-10px_rgba(255,107,44,0.7)] hover:border-orange-hi hover:bg-orange-hi active:translate-y-px',
    secondary:
      'border-linehi bg-panel2 text-ink hover:border-[#486052] hover:bg-[#1c2a23] active:translate-y-px',
    outline:
      'border-line bg-transparent text-muted hover:border-linehi hover:bg-panel2 hover:text-ink',
    ghost: 'border-transparent bg-transparent text-muted hover:bg-panel2 hover:text-ink',
    danger:
      'border-red bg-red text-[#1a0508] shadow-[0_6px_24px_-10px_rgba(255,80,98,0.6)] hover:bg-red-hi hover:border-red-hi active:translate-y-px',
    'danger-outline':
      'border-red/40 bg-red/[0.07] text-red hover:border-red/70 hover:bg-red/15',
  };
  const sizes: Record<string, string> = {
    sm: 'h-8 px-3 text-xs',
    md: 'h-9 px-4 text-[13px]',
    lg: 'h-10 px-5 text-sm',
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