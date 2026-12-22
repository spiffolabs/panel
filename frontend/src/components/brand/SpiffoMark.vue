<script setup lang="ts">
withDefaults(
  defineProps<{
    size?: number;
    variant?: 'color' | 'mono';
    title?: string;
  }>(),
  { size: 32, variant: 'color', title: 'Spiffo' },
);
</script>

<template>
  <svg
    :width="size"
    :height="size"
    viewBox="0 0 64 64"
    fill="none"
    xmlns="http://www.w3.org/2000/svg"
    :role="title ? 'img' : 'presentation'"
    :aria-label="title || undefined"
    class="shrink-0"
  >
    <path
      d="M13 20 10 7l15 8z"
      :fill="variant === 'color' ? '#b85d36' : 'currentColor'"
    />
    <path
      d="M51 20 54 7 39 15z"
      :fill="variant === 'color' ? '#b85d36' : 'currentColor'"
    />
    <path
      d="M32 12c14 0 22 11 22 23 0 13-9 21-22 21S10 48 10 35c0-12 8-23 22-23Z"
      :fill="variant === 'color' ? '#b85d36' : 'currentColor'"
    />
    <path
      d="M12 32c8-3 13 2 20 2s12-5 20-2c-1 8-8 12-20 12S13 40 12 32Z"
      :fill="variant === 'color' ? '#171815' : 'var(--bg)'"
    />
    <path
      d="M19 30l7 4-7 2z"
      :fill="variant === 'color' ? '#8b9b62' : 'var(--bg)'"
    />
    <path
      d="M45 30l-7 4 7 2z"
      :fill="variant === 'color' ? '#8b9b62' : 'var(--bg)'"
    />
    <path d="m32 43-4 5h8z" :fill="variant === 'color' ? '#171815' : 'var(--bg)'" />
    <path
      d="M27 52c3 2 7 2 10 0"
      :stroke="variant === 'color' ? '#171815' : 'var(--bg)'"
      stroke-width="2"
      stroke-linecap="round"
    />
  </svg>
</template>