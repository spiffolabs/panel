<script setup lang="ts">
withDefaults(
  defineProps<{
    tone?: 'default' | 'orange' | 'lime' | 'cyan' | 'amber' | 'red' | 'violet' | 'muted';
    dot?: boolean;
  }>(),
  { tone: 'default', dot: false },
);

const tones: Record<string, string> = {
  default: 'border-linehi/60 bg-panel2 text-muted',
  orange: 'border-orange/30 bg-orange/10 text-orange-hi',
  lime: 'border-lime/25 bg-lime/10 text-lime',
  cyan: 'border-cyan/25 bg-cyan/10 text-cyan',
  amber: 'border-amber/25 bg-amber/10 text-amber',
  red: 'border-red/30 bg-red/10 text-red-hi',
  violet: 'border-violet/30 bg-violet/10 text-violet',
  muted: 'border-line bg-panel2 text-muted',
};

const dots: Record<string, string> = {
  default: 'bg-muted',
  orange: 'bg-orange',
  lime: 'bg-lime',
  cyan: 'bg-cyan',
  amber: 'bg-amber',
  red: 'bg-red',
  violet: 'bg-violet',
  muted: 'bg-faint',
};
</script>

<template>
  <span
    class="inline-flex items-center gap-1.5 rounded border px-1.5 py-0.5 font-mono text-[11px] font-medium leading-[18px] tracking-[0.04em]"
    :class="tones[tone]"
  >
    <span v-if="dot" class="h-1 w-1 rounded-full" :class="dots[tone]" />
    <slot />
  </span>
</template>