<script setup lang="ts">
import type { Component } from 'vue';
import { Inbox } from 'lucide-vue-next';

withDefaults(
  defineProps<{
    title: string;
    description?: string;
    icon?: Component;
    compact?: boolean;
  }>(),
  { compact: false },
);
</script>

<template>
  <div
    class="relative flex flex-col items-center justify-center overflow-hidden rounded-lg border border-dashed border-line bg-inset/40 text-center"
    :class="compact ? 'px-5 py-8' : 'px-6 py-14'"
  >
    <div class="relative mb-3 flex h-10 w-10 items-center justify-center rounded-lg border border-line bg-panel text-faint">
      <component :is="icon || Inbox" :size="20" :stroke-width="1.5" />
    </div>
    <p class="relative text-[14px] font-medium text-ink">{{ title }}</p>
    <p v-if="description" class="relative mt-1.5 max-w-sm text-[12px] leading-relaxed text-muted">
      {{ description }}
    </p>
    <div v-if="$slots.default" class="relative mt-4">
      <slot />
    </div>
  </div>
</template>