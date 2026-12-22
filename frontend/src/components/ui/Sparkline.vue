<script setup lang="ts">
import { computed, useId } from 'vue';

const props = withDefaults(
  defineProps<{
    data: number[];
    tone?: 'orange' | 'lime' | 'cyan' | 'amber' | 'red' | 'violet' | 'muted';
    height?: number;
    width?: number;
    strokeWidth?: number;
    filled?: boolean;
    showLast?: boolean;
  }>(),
  { tone: 'orange', height: 36, width: 120, strokeWidth: 1.5, filled: true, showLast: false },
);

const gradientId = `spark-${useId().replace(/[^a-zA-Z0-9_-]/g, '')}`;

const colors: Record<string, string> = {
  orange: '#ff6b2c',
  lime: '#b8f34a',
  cyan: '#5ad7e8',
  amber: '#ffc247',
  red: '#ff5062',
  violet: '#b58cff',
  muted: '#93a398',
};

const geometry = computed(() => {
  const values = props.data.length > 1 ? props.data : [props.data[0] ?? 0, props.data[0] ?? 0];
  const min = Math.min(...values);
  const max = Math.max(...values);
  const range = max - min || 1;
  const pad = 2;
  const usableW = props.width - pad * 2;
  const usableH = props.height - pad * 2;
  const step = usableW / (values.length - 1);
  const points = values.map((value, index) => {
    const x = pad + index * step;
    const y = pad + usableH - ((value - min) / range) * usableH;
    return [Number(x.toFixed(2)), Number(y.toFixed(2))] as const;
  });
  const line = points.map(([x, y], i) => `${i === 0 ? 'M' : 'L'}${x},${y}`).join(' ');
  const area = `${line} L${points[points.length - 1][0]},${props.height} L${points[0][0]},${props.height} Z`;
  return { points, line, area };
});
</script>

<template>
  <svg
    :viewBox="`0 0 ${width} ${height}`"
    :width="width"
    :height="height"
    fill="none"
    aria-hidden="true"
    class="block max-w-full"
    preserveAspectRatio="none"
  >
    <defs>
      <linearGradient :id="gradientId" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0%" :stop-color="colors[tone]" stop-opacity="0.28" />
        <stop offset="100%" :stop-color="colors[tone]" stop-opacity="0" />
      </linearGradient>
    </defs>
    <path v-if="filled" :d="geometry.area" :fill="`url(#${gradientId})`" />
    <path
      :d="geometry.line"
      :stroke="colors[tone]"
      :stroke-width="strokeWidth"
      stroke-linecap="square"
      stroke-linejoin="round"
      vector-effect="non-scaling-stroke"
    />
    <circle
      v-if="showLast && geometry.points.length"
      :cx="geometry.points[geometry.points.length - 1][0]"
      :cy="geometry.points[geometry.points.length - 1][1]"
      r="2.2"
      :fill="colors[tone]"
    />
  </svg>
</template>