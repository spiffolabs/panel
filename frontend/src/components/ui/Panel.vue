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
      class="flex flex-wrap items-start justify-between gap-3 border-b border-line/80 bg-panel2/25"
      :class="padded ? 'px-5 py-4' : 'px-4 py-3'"
    >
      <div class="flex min-w-0 items-start gap-3">
        <div
          v-if="icon"
          class="mt-0.5 flex h-8 w-8 shrink-0 items-center justify-center rounded-md border border-blood/25 bg-blood/[0.08] text-blood-hi"
        >
          <component :is="icon" :size="16" :stroke-width="1.8" />
        </div>
        <div class="min-w-0">
          <h2 v-if="title" class="truncate card-title">
            {{ title }}
          </h2>
          <p v-if="description" class="mt-1 text-[13px] leading-relaxed text-muted">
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
      :class="[padded ? 'p-5' : '', bodyClass]"
    >
      <slot />
    </div>
    <slot v-else />
    <footer v-if="$slots.footer" class="border-t border-line/70 px-5 py-3.5">
      <slot name="footer" />
    </footer>
  </section>
</template>