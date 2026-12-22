<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import SpiffoMark from './SpiffoMark.vue';

const props = withDefaults(
  defineProps<{
    compact?: boolean;
    size?: 'sm' | 'md' | 'lg';
    tagline?: boolean;
    name?: string;
  }>(),
  { compact: false, size: 'md', tagline: false, name: '' },
);

const { t } = useI18n();
const subtitle = computed(() => props.name?.trim() || t('app.panel'));

const markSizes = { sm: 24, md: 30, lg: 44 };
</script>

<template>
  <span class="inline-flex items-center gap-2.5">
    <SpiffoMark :size="markSizes[size]" title="Spiffo" />
    <span v-if="!compact" class="flex min-w-0 flex-col leading-none">
      <span
        class="font-bold tracking-[-0.02em] text-ink"
        :class="size === 'lg' ? 'text-2xl' : 'text-[17px]'"
      >
        SPIFFO<span class="text-orange">.</span>
      </span>
      <span class="mt-1 flex items-center gap-1.5">
        <span class="max-w-[160px] truncate font-mono text-[9px] uppercase tracking-[0.16em] text-faint">{{ subtitle }}</span>
        <span v-if="tagline" class="h-px w-4 bg-line" />
        <span v-if="tagline" class="font-mono text-[9px] uppercase tracking-[0.12em] text-faint">
          {{ t('app.controlRoom') }}
        </span>
      </span>
    </span>
  </span>
</template>