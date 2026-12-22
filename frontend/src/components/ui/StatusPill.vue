<script setup lang="ts">
import { computed } from 'vue';

const props = withDefaults(
  defineProps<{
    status: string;
    label?: string;
    pulse?: boolean;
    compact?: boolean;
  }>(),
  { pulse: false, compact: false },
);

const normalized = computed(() => props.status.toLowerCase());

const toneMap: Record<string, 'lime' | 'amber' | 'red' | 'muted' | 'cyan' | 'violet' | 'orange'> = {
  running: 'lime',
  healthy: 'lime',
  pass: 'lime',
  online: 'lime',
  completed: 'lime',
  success: 'lime',
  live: 'lime',
  starting: 'amber',
  stopping: 'amber',
  restarting: 'amber',
  degraded: 'amber',
  warn: 'amber',
  warning: 'amber',
  paused: 'amber',
  connecting: 'amber',
  reconnecting: 'amber',
  error: 'red',
  failed: 'red',
  failure: 'red',
  fail: 'red',
  unhealthy: 'red',
  critical: 'red',
  offline: 'muted',
  stopped: 'muted',
  unknown: 'muted',
  disconnected: 'muted',
  info: 'cyan',
  cyan: 'cyan',
  admin: 'violet',
};

const labels: Record<string, string> = {
  running: 'Running',
  healthy: 'Healthy',
  pass: 'Pass',
  online: 'Online',
  completed: 'Completed',
  success: 'Success',
  live: 'Live',
  starting: 'Starting',
  stopping: 'Stopping',
  restarting: 'Restarting',
  degraded: 'Degraded',
  warn: 'Warn',
  warning: 'Warning',
  paused: 'Paused',
  connecting: 'Connecting',
  reconnecting: 'Reconnecting',
  error: 'Error',
  failed: 'Failed',
  failure: 'Failed',
  fail: 'Fail',
  unhealthy: 'Unhealthy',
  critical: 'Critical',
  offline: 'Offline',
  stopped: 'Stopped',
  unknown: 'Unknown',
  disconnected: 'Disconnected',
  info: 'Info',
};

const tone = computed(() => toneMap[normalized.value] ?? 'muted');
const text = computed(() => props.label ?? labels[normalized.value] ?? props.status);
const shouldPulse = computed(
  () => props.pulse || normalized.value === 'live' || normalized.value === 'connecting',
);

const toneClasses: Record<string, string> = {
  lime: 'border-lime/25 bg-lime/[0.08] text-lime',
  amber: 'border-amber/25 bg-amber/[0.08] text-amber',
  red: 'border-red/30 bg-red/[0.08] text-red',
  muted: 'border-line bg-elev text-faint',
  cyan: 'border-cyan/25 bg-cyan/[0.08] text-cyan',
  violet: 'border-violet/25 bg-violet/[0.08] text-violet',
  orange: 'border-orange/30 bg-orange/[0.08] text-orange-hi',
};

const dotClasses: Record<string, string> = {
  lime: 'bg-lime shadow-[0_0_6px_rgba(184,243,74,0.8)]',
  amber: 'bg-amber',
  red: 'bg-red',
  muted: 'bg-faint',
  cyan: 'bg-cyan',
  violet: 'bg-violet',
  orange: 'bg-orange',
};
</script>

<template>
  <span
    class="inline-flex items-center gap-1.5 rounded border font-mono uppercase tracking-[0.08em]"
    :class="[toneClasses[tone], compact ? 'px-1.5 py-0.5 text-[9px]' : 'px-2 py-1 text-[10px]']"
  >
    <span class="relative flex h-1.5 w-1.5 shrink-0">
      <span
        v-if="shouldPulse"
        class="absolute inset-0 animate-pulse-ring rounded-full"
        :class="dotClasses[tone]"
      />
      <span class="relative h-1.5 w-1.5 rounded-full" :class="dotClasses[tone]" />
    </span>
    {{ text }}
  </span>
</template>