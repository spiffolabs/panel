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
      tone === 'flat' ? 'border-line/70 bg-inset' : 'border-line bg-panel shadow-card',
      tone === 'accent' ? 'border-orange/50' : '',
      padded ? 'p-5' : '',
      hover ? 'transition-[border-color,background-color] duration-150 ease-standard hover:border-linehi hover:bg-panel2/50' : '',
      $props.class,
    ]"
  >
    <slot />
  </div>
</template>