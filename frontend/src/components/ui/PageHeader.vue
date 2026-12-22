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
  <div class="mb-5 flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
    <div class="min-w-0">
      <div class="flex items-center gap-2">
        <component v-if="icon" :is="icon" :size="17" class="shrink-0 text-orange" />
        <h1 class="text-[22px] font-semibold leading-tight tracking-[-0.015em] text-ink sm:text-[24px]">
          {{ title }}
        </h1>
      </div>
      <p v-if="description" class="mt-1 max-w-2xl text-[12px] leading-relaxed text-muted">
        {{ description }}
      </p>
    </div>
    <div v-if="$slots.actions" class="flex flex-wrap items-center gap-2">
      <slot name="actions" />
    </div>
  </div>
</template>
