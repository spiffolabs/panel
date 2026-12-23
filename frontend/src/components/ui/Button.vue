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
      'border-orange bg-[#b64d2b] text-on-accent shadow-[inset_0_1px_0_rgba(255,255,255,0.12)] hover:border-orange-hi hover:bg-[#a84422] active:translate-y-px active:brightness-95',
    secondary:
      'border-linehi bg-panel2 text-ink hover:border-linehi hover:bg-line/40 active:translate-y-px',
    outline:
      'border-line bg-transparent text-muted hover:border-linehi hover:bg-panel2 hover:text-ink active:translate-y-px',
    ghost: 'border-transparent bg-transparent text-muted hover:bg-panel2 hover:text-ink',
    danger:
      'border-red bg-red text-on-danger shadow-[inset_0_1px_0_rgba(255,255,255,0.08)] hover:border-blood-hi hover:bg-[#96383d] active:translate-y-px active:brightness-95',
    'danger-outline':
      'border-red/60 bg-blood/10 text-blood-hi hover:border-blood-hi hover:bg-blood/20 active:translate-y-px',
  };
  const sizes: Record<string, string> = {
    sm: 'h-10 px-3.5 text-[14px]',
    md: 'h-11 px-4 text-[14px]',
    lg: 'h-12 px-5 text-[15px]',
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