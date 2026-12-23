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
      class="flex flex-wrap items-start justify-between gap-3 border-b border-line/70"
      :class="padded ? 'px-4 py-3' : 'px-3 py-2.5'"
    >
      <div class="flex min-w-0 items-start gap-2.5">
        <div
          v-if="icon"
          class="mt-0.5 flex h-6 w-6 shrink-0 items-center justify-center text-faint"
        >
          <component :is="icon" :size="14" :stroke-width="1.8" />
        </div>
        <div class="min-w-0">
          <h2 v-if="title" class="truncate text-[14px] font-semibold leading-5 tracking-[-0.005em] text-ink">
            {{ title }}
          </h2>
          <p v-if="description" class="mt-0.5 text-[12px] leading-relaxed text-muted">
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
      :class="[padded ? 'p-4' : '', bodyClass]"
    >
      <slot />
    </div>
    <slot v-else />
    <footer v-if="$slots.footer" class="border-t border-line/70 px-4 py-3">
      <slot name="footer" />
    </footer>
  </section>
</template>