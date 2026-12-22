<script setup lang="ts">
import type { Component } from 'vue';

withDefaults(
  defineProps<{
    title?: string;
    eyebrow?: string;
    description?: string;
    icon?: Component;
    padded?: boolean;
    flush?: boolean;
    class?: string;
    bodyClass?: string;
  }>(),
  { padded: true, flush: false, class: undefined, bodyClass: undefined },
);
</script>

<template>
  <section
    class="relative overflow-hidden rounded-lg border border-line bg-panel shadow-card"
    :class="$props.class"
  >
    <header
      v-if="title || eyebrow || $slots.actions"
      class="flex flex-wrap items-start justify-between gap-3 border-b border-line/80"
      :class="padded ? 'px-4 py-3.5 sm:px-5' : 'px-4 py-3 sm:px-5'"
    >
      <div class="flex min-w-0 items-start gap-2.5">
        <div
          v-if="icon"
          class="mt-0.5 flex h-7 w-7 shrink-0 items-center justify-center rounded border border-line bg-elev text-muted"
        >
          <component :is="icon" :size="14" :stroke-width="1.8" />
        </div>
        <div class="min-w-0">
          <p v-if="eyebrow" class="eyebrow mb-1">{{ eyebrow }}</p>
          <h2 v-if="title" class="truncate text-[14px] font-semibold leading-5 text-ink">
            {{ title }}
          </h2>
          <p v-if="description" class="mt-0.5 text-xs leading-relaxed text-muted">
            {{ description }}
          </p>
        </div>
      </div>
      <div v-if="$slots.actions" class="flex shrink-0 items-center gap-2">
        <slot name="actions" />
      </div>
    </header>
    <div
      v-if="!flush"
      :class="[padded ? 'p-4 sm:p-5' : '', bodyClass]"
    >
      <slot />
    </div>
    <slot v-else />
    <footer v-if="$slots.footer" class="border-t border-line/80 px-4 py-3 sm:px-5">
      <slot name="footer" />
    </footer>
  </section>
</template>