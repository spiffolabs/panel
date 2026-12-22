<script setup lang="ts">
withDefaults(defineProps<{ class?: string }>(), { class: 'h-4 w-full' });
</script>

<template>
  <div class="skeleton" :class="$props.class" aria-hidden="true" />
</template>