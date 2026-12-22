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
  red: 'text-red-hi',
  violet: 'text-violet',
  muted: 'text-muted',
};

const toneIconBox: Record<string, string> = {
  orange: 'border-orange/30 bg-orange/10 text-orange-hi',
  lime: 'border-lime/30 bg-lime/10 text-lime',
  cyan: 'border-cyan/30 bg-cyan/10 text-cyan-hi',
  amber: 'border-amber/30 bg-amber/10 text-amber',
  red: 'border-red/40 bg-red/10 text-red-hi',
  violet: 'border-violet/30 bg-violet/10 text-violet-hi',
  muted: 'border-line bg-bg text-muted',
};

const deltaClass = computed(() => {
  if (props.deltaTone === 'good') return 'text-lime';
  if (props.deltaTone === 'bad') return 'text-red-hi';
  return 'text-muted';
});
</script>

<template>
  <div class="relative overflow-hidden rounded-lg border border-line bg-panel shadow-card transition-colors hover:border-linehi">
    <div class="flex items-start justify-between gap-3 px-4 pt-3.5">
      <p class="text-[11px] font-medium text-muted">{{ label }}</p>
      <span
        v-if="icon"
        class="flex h-6 w-6 shrink-0 items-center justify-center rounded border"
        :class="toneIconBox[tone]"
      >
        <component :is="icon" :size="14" :stroke-width="1.8" />
      </span>
    </div>
    <div class="px-4 pb-3">
      <Skeleton v-if="loading" class="mt-2 h-8 w-24" />
      <div v-else class="mt-1 flex items-baseline gap-1.5">
        <span class="text-[26px] font-semibold leading-none tracking-[-0.02em] text-ink tabular-nums">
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