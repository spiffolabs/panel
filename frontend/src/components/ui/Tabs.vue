<script setup lang="ts">
import { nextTick, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import type { TabItem } from './types';

const props = withDefaults(
  defineProps<{
    modelValue: string;
    tabs: TabItem[];
    ariaLabel?: string;
  }>(),
  { ariaLabel: undefined },
);

const { t } = useI18n();

const emit = defineEmits<{ 'update:modelValue': [value: string] }>();
const tabRefs = ref<HTMLButtonElement[]>([]);

function select(value: string) {
  emit('update:modelValue', value);
}

watch(
  () => props.modelValue,
  async () => {
    await nextTick();
  },
);

function onKeydown(event: KeyboardEvent, index: number) {
  if (event.key !== 'ArrowRight' && event.key !== 'ArrowLeft' && event.key !== 'Home' && event.key !== 'End') {
    return;
  }
  event.preventDefault();
  const count = props.tabs.length;
  let next = index;
  if (event.key === 'ArrowRight') next = (index + 1) % count;
  if (event.key === 'ArrowLeft') next = (index - 1 + count) % count;
  if (event.key === 'Home') next = 0;
  if (event.key === 'End') next = count - 1;
  const tab = props.tabs[next];
  if (!tab) return;
  select(tab.value);
  tabRefs.value[next]?.focus();
}
</script>

<template>
  <div class="tabs-strip flex min-w-0 items-center gap-1 overflow-x-auto border-b border-line" role="tablist" :aria-label="ariaLabel ?? t('ui.tabs.defaultLabel')">
    <button
      v-for="(tab, index) in tabs"
      :key="tab.value"
      ref="tabRefs"
      type="button"
      role="tab"
      :aria-selected="modelValue === tab.value"
      class="relative -mb-px flex min-h-10 shrink-0 items-center gap-1.5 border-b-2 px-2.5 py-2.5 text-[13px] font-medium transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-orange sm:gap-2 sm:px-3 sm:text-[13px]"
      :class="
        modelValue === tab.value
          ? 'border-orange text-ink'
          : 'border-transparent text-faint hover:text-muted'
      "
      @click="select(tab.value)"
      @keydown="onKeydown($event, index)"
    >
      <component :is="tab.icon" v-if="tab.icon" :size="15" :stroke-width="1.8" class="hidden sm:block" />
      {{ tab.label }}
      <span
        v-if="tab.count !== undefined"
        class="rounded bg-panel2 px-1.5 font-mono text-[12px] tabular-nums text-muted"
        :class="modelValue === tab.value ? 'bg-blood/20 text-blood-hi' : ''"
      >
        {{ tab.count }}
      </span>
    </button>
  </div>
</template>