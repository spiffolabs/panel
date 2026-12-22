<script setup lang="ts">
import type { Component } from 'vue';
import { computed } from 'vue';
import { ArrowDownRight, ArrowUpRight } from 'lucide-vue-next';
import Sparkline from './Sparkline.vue';
import Skeleton from './Skeleton.vue';

const props = withDefaults(
  defineProps<{
    label: string;
    value: string | number;
    unit?: string;
    icon?: Component;
    tone?: 'orange' | 'lime' | 'cyan' | 'amber' | 'red' | 'violet' | 'muted';
    sparkline?: number[];
    delta?: string;
    deltaTone?: 'good' | 'bad' | 'neutral';
    footnote?: string;
    loading?: boolean;
    hrefLabel?: string;
  }>(),
  { tone: 'orange', deltaTone: 'neutral', loading: false },
);

const toneText: Record<string, string> = {
  orange: 'text-orange',
  lime: 'text-lime',
  cyan: 'text-cyan',
  amber: 'text-amber',
  red: 'text-red',
  violet: 'text-violet',
  muted: 'text-muted',
};

const toneIconBox: Record<string, string> = {
  orange: 'border-orange/20 bg-orange/[0.07] text-orange',
  lime: 'border-lime/20 bg-lime/[0.07] text-lime',
  cyan: 'border-cyan/20 bg-cyan/[0.07] text-cyan',
  amber: 'border-amber/20 bg-amber/[0.07] text-amber',
  red: 'border-red/20 bg-red/[0.07] text-red',
  violet: 'border-violet/20 bg-violet/[0.07] text-violet',
  muted: 'border-line bg-elev text-muted',
};

const deltaClass = computed(() => {
  if (props.deltaTone === 'good') return 'text-lime';
  if (props.deltaTone === 'bad') return 'text-red';
  return 'text-muted';
});
</script>

<template>
  <div class="group relative overflow-hidden rounded-lg border border-line bg-panel shadow-card transition-colors hover:border-linehi">
    <div class="pointer-events-none absolute inset-x-0 top-0 h-px bg-gradient-to-r from-transparent via-white/[0.06] to-transparent" />
    <div class="flex items-start justify-between gap-3 px-4 pt-4 sm:px-5">
      <p class="eyebrow text-[10px] text-muted">{{ label }}</p>
      <span
        v-if="icon"
        class="flex h-7 w-7 shrink-0 items-center justify-center rounded border"
        :class="toneIconBox[tone]"
      >
        <component :is="icon" :size="14" :stroke-width="1.8" />
      </span>
    </div>
    <div class="px-4 pb-3 sm:px-5">
      <Skeleton v-if="loading" class="mt-2 h-8 w-24" />
      <div v-else class="mt-1 flex items-baseline gap-1.5">
        <span class="text-[28px] font-semibold leading-none tracking-[-0.03em] text-ink tabular-nums sm:text-[30px]">
          {{ value }}
        </span>
        <span v-if="unit" class="text-[11px] font-medium text-faint">{{ unit }}</span>
      </div>
      <div class="mt-2 flex min-h-4 flex-wrap items-center gap-x-2 gap-y-0.5">
        <span v-if="delta" class="inline-flex items-center gap-0.5 text-[11px] font-medium" :class="deltaClass">
          <ArrowUpRight v-if="deltaTone === 'good'" :size="11" />
          <ArrowDownRight v-else-if="deltaTone === 'bad'" :size="11" />
          {{ delta }}
        </span>
        <span v-if="footnote" class="text-[11px] text-faint">{{ footnote }}</span>
      </div>
    </div>
    <div v-if="sparkline && sparkline.length > 0" class="mt-auto px-1 pb-1">
      <Sparkline
        :data="sparkline"
        :tone="tone"
        :width="280"
        :height="38"
        :stroke-width="1.25"
        class="h-[38px] w-full opacity-90"
      />
    </div>
    <div v-else class="h-2" />
  </div>
</template>