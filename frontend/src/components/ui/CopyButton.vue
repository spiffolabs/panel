<script setup lang="ts">
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { Check, Copy } from 'lucide-vue-next';

const props = withDefaults(
  defineProps<{
    value: string;
    label?: string;
    showLabel?: boolean;
    size?: 'sm' | 'md';
  }>(),
  { label: '', showLabel: false, size: 'sm' },
);

const { t } = useI18n();
const copyLabel = computed(() =>
  t('common.copyItem', { item: props.label || t('ui.copyButton.defaultLabel') }),
);

const copied = ref(false);
let timer: number | undefined;

async function copy() {
  try {
    await navigator.clipboard.writeText(props.value);
  } catch {
    const area = document.createElement('textarea');
    area.value = props.value;
    area.style.position = 'fixed';
    area.style.opacity = '0';
    document.body.appendChild(area);
    area.select();
    document.execCommand('copy');
    area.remove();
  }
  copied.value = true;
  window.clearTimeout(timer);
  timer = window.setTimeout(() => {
    copied.value = false;
  }, 1500);
}
</script>

<template>
  <button
    type="button"
    class="relative z-[1] inline-flex shrink-0 items-center gap-1 rounded font-mono text-faint transition-colors hover:text-ink focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-orange"
    :class="size === 'sm' ? '-m-2.5 h-10 w-10 justify-center' : '-m-2 h-10 px-2'"
    :aria-label="copyLabel"
    :title="copied ? t('common.copied') : copyLabel"
    @click.stop="copy"
  >
    <Check v-if="copied" :size="size === 'sm' ? 12 : 13" class="text-lime" />
    <Copy v-else :size="size === 'sm' ? 12 : 13" />
    <span v-if="showLabel" class="text-[10px] uppercase tracking-wide">{{ copied ? t('common.copied') : t('common.copy') }}</span>
  </button>
</template>