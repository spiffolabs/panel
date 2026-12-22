<script setup lang="ts">
withDefaults(
  defineProps<{
    padded?: boolean;
    hover?: boolean;
    tone?: 'default' | 'flat' | 'accent';
    class?: string;
  }>(),
  { padded: true, hover: false, tone: 'default' },
);
</script>

<template>
  <div
    class="relative rounded-lg border"
    :class="[
      tone === 'flat' ? 'border-line/70 bg-bg' : 'border-line bg-panel shadow-card',
      tone === 'accent' ? 'border-orange/35' : '',
      padded ? 'p-4' : '',
      hover ? 'transition-colors hover:border-linehi' : '',
      $props.class,
    ]"
  >
    <slot />
  </div>
</template>