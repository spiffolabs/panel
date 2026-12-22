<script setup lang="ts">
import type { Component } from 'vue';

withDefaults(
  defineProps<{
    title: string;
    description?: string;
    eyebrow?: string;
    icon?: Component;
  }>(),
  {},
);
</script>

<template>
  <div class="mb-6 flex flex-col gap-4 sm:flex-row sm:items-end sm:justify-between">
    <div class="min-w-0">
      <div v-if="eyebrow" class="mb-2 flex items-center gap-2">
        <component v-if="icon" :is="icon" :size="12" class="text-orange" />
        <span class="eyebrow text-orange/80">{{ eyebrow }}</span>
      </div>
      <h1 class="text-[26px] font-semibold leading-[1.1] tracking-[-0.025em] text-ink sm:text-[30px]">
        {{ title }}
      </h1>
      <p v-if="description" class="mt-1.5 max-w-2xl text-[13px] leading-relaxed text-muted">
        {{ description }}
      </p>
    </div>
    <div v-if="$slots.actions" class="flex flex-wrap items-center gap-2">
      <slot name="actions" />
    </div>
  </div>
</template>