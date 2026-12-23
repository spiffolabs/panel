<script setup lang="ts">
import { Info } from 'lucide-vue-next';
import Tooltip from './Tooltip.vue';

withDefaults(
  defineProps<{
    content: string;
    label: string;
    side?: 'top' | 'bottom' | 'left' | 'right';
  }>(),
  { side: 'top' },
);
</script>

<template>
  <Tooltip :content="content" :side="side" :delay="false">
    <button
      type="button"
      class="relative inline-flex h-7 w-7 items-center justify-center rounded text-faint after:absolute after:-inset-1.5 after:content-[''] transition-colors hover:bg-panel2 hover:text-ink focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-orange"
      :aria-label="label"
    >
      <Info :size="14" :stroke-width="1.8" aria-hidden="true" />
    </button>
  </Tooltip>
</template>
