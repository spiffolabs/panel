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
      <span class="section-marker mb-3 block" aria-hidden="true" />
      <div class="flex items-center gap-2.5">
        <component v-if="icon" :is="icon" :size="20" class="shrink-0 text-blood-hi" />
        <h1 class="page-title">
          {{ title }}
        </h1>
      </div>
      <p v-if="description" class="mt-2 max-w-2xl text-[14px] leading-relaxed text-muted sm:text-[15px]">
        {{ description }}
      </p>
    </div>
    <div v-if="$slots.actions" class="flex flex-wrap items-center gap-2">
      <slot name="actions" />
    </div>
  </div>
</template>
